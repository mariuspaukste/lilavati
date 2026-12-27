// spec: web.tree, document.html
// HTML that is drawn (on the page and in PDFs) against the same HTML in
// Chrome: every word has to stand in the same place.
//   node tests/html.mjs dist            a folder with the built page
//   node tests/html.mjs http://127.0.0.1:8080/?native [part of a name…]
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { chrome, site, suite } from './chrome.mjs';

const [where = 'dist', ...only] = process.argv.slice(2);
const read = f => readFileSync(process.env.CASES ?? new URL('html/' + f, import.meta.url), 'utf8').split(/^<!-- (.*) -->$/m).slice(1);
// Our own cases, and those of WeasyPrint. What differs on purpose, or isn't
// done yet, is in known.json with the reason. When one of those comes right,
// it has to be taken out there, so that it stays right.
const cases = process.env.CASES ? read() : [...read('cases.html'), ...read('weasyprint.html')];
const known = JSON.parse(readFileSync(new URL('html/known.json', import.meta.url), 'utf8'));
const place = await site(where), browser = await chrome();
const page = await browser.open(new URL('blank', place.url).href, { width: 700, height: 900 });
await page.run(async native => {
  const { fromWasm } = await import('/engine.js');
  const { draw } = await import('/draw.js');
  const E = native ? (await import('/engine-native.js')).connect() : await fromWasm(await fetch('/lilavati.wasm'));
  for (let i = 0; i < 6; i++) document.fonts.add(await new FontFace('lila' + i, E.bytes('@font', '' + i).slice().buffer, {}).load());
  const faces = [['lila-sans', 0], ['lila-serif', 2], ['lila-mono', 4]];
  for (const [name, i] of faces) for (const k of [0, 1]) for (const style of ['normal', 'italic'])
    document.fonts.add(await new FontFace(name, E.bytes('@font', '' + (i + k)).slice().buffer, { weight: k ? '700' : '400', style }).load());
  // What HTML looks like in documents before any style: as in Chrome but for
  // these. They are on purpose and stand in the guide.
  const ours = `:host { display: block; font: 16px/1.4 lila-sans; font-kerning: normal; color: #000; white-space: normal }
    h1, h2, h3, h4, h5, h6 { line-height: 1.25 } code, pre, kbd, samp { font-family: lila-mono; font-size: 1em }
    ul, ol { padding-left: 28px } blockquote, figure { margin-left: 28px; margin-right: 28px } dd { margin-left: 28px }
    table { border-collapse: collapse } td, th { padding: 2px } th { text-align: center } td { vertical-align: middle } small { font-size: .83em }`;
  const measure = document.createElement('canvas').getContext('2d');
  /** The words of a text and where each begins. */
  const words = (s, at) => [...s.matchAll(/[^\s\u00a0]+/g)].map(m => at(m.index, m[0]));
  window.drawn = (html, w) => {
    E.text('@load', `page{ w = ${w}, h = 1100, margin = 0 }\nhtml(${JSON.stringify(html).replace(/\\u([0-9a-f]{4})/g, '\\u{$1}')})`);
    const said = [], font = {};
    let m = [1, 0, 0, 1, 0, 0];
    const ctx = new Proxy(font, { get: (_, k) => k === 'setTransform' ? (...a) => { m = a; } : k === 'fillText' ? (s, x, y) => {
      measure.font = font.font; measure.fontKerning = font.fontKerning;
      const from = x - { left: 0, center: .5, right: 1 }[font.textAlign] * measure.measureText(s).width;
      // A piece that is read from the right has its first word at the right.
      const turned = s[0] === '\u2067', whole = measure.measureText(s).width;
      if (turned) s = s.slice(1, -1);
      for (const n of words(s, (i, word) => ({ word, w: measure.measureText(word).width, x: m[0] * (turned ? from + whole - measure.measureText(s.slice(0, i + word.length)).width : from + measure.measureText(s.slice(0, i)).width) + m[4], y: m[3] * y + m[5] }))) {
        // Letters that are set apart come one by one.
        const p = said.at(-1);
        if (p && s.length === 1 && Math.abs(p.y - n.y) < .1 && n.x - p.x - p.w < 3 && n.x > p.x) { p.word += n.word; p.w = n.x + n.w - p.x; } else said.push(n);
      }
    } : () => 0, set: (_, k, v) => { font[k] = v; return true; } });
    draw(ctx, E.paint(2, 0, 1), {}, () => '', () => 0);
    return said;
  };
  window.real = (html, w) => {
    const box = document.createElement('div');
    document.body.replaceChildren(box);
    document.body.style.margin = 0;
    box.style.width = w + 'px';
    const root = box.attachShadow({ mode: 'open' });
    root.innerHTML = `<style>${ours}${/border-spacing/.test(html) ? 'table { border-collapse: separate }' : ''}</style><div style="display:flow-root" id="all">${html.replace(/(^|[\s,>}])(html|body)(?=\s*[{,])/g, '$1#all')}</div>`;
    const said = [], range = document.createRange();
    const walk = document.createTreeWalker(root.getElementById('all'), NodeFilter.SHOW_TEXT);
    const all = root.getElementById('all'), top = all.getBoundingClientRect().top;
    for (let n; (n = walk.nextNode());) {
      if (n.parentElement.closest('style')) continue;
      const css = getComputedStyle(n.parentElement);
      measure.font = `${css.fontWeight} ${css.fontSize} ${css.fontFamily}`;
      const f = measure.measureText('x'), size = f.fontBoundingBoxAscent + f.fontBoundingBoxDescent;
      const text = css.textTransform === 'uppercase' ? n.data.toUpperCase() : n.data;
      said.push(...words(text, (i, word) => {
        const parts = [];
        for (let k = 0; k < word.length; k++) {
          range.setStart(n, i + k); range.setEnd(n, i + k + 1);
          const r = [...range.getClientRects()].at(-1);
          if (!r || !r.width) continue;
          const y = r.top - top + (r.height - size) / 2 + f.fontBoundingBoxAscent;
          if (parts.length && Math.abs(parts.at(-1).y - y) < 1) { const p = parts.at(-1), end = Math.max(p.x + p.w, r.right); p.word += word[k]; p.x = Math.min(p.x, r.left); p.w = end - p.x; } else parts.push({ word: word[k], x: r.left, y, w: r.width });
        }
        return parts;
      }).flat());
    }
    return said;
  };
}, where.includes('native'));

/** The first words that stand elsewhere, if any. */
async function off(html, by = 1.5) {
  const [real, mine] = await page.run((h, w) => {
    const same = l => l.map(p => ({ ...p, word: p.word.replace(/\u00ad$/, '-') }));
    return [same(real(h, w)), same(drawn(h, w))];
  }, html, 500);
  // Words that touch are one, whatever elements they come from.
  // Bullets and numbers of lists aren't text in Chrome.
  const joined = l => l.reduce((o, p) => { const a = o.at(-1); if (a && Math.abs(a.y - p.y) < 1 && Math.abs(a.end - p.x) < 1.2) { a.word += p.word; a.end = p.x + p.w; } else o.push({ ...p, end: p.x + p.w }); return o; }, []);
  const own = joined(mine).filter(w => !/^(•|\d+\.)$/.test(w.word) || real.some(o => o.word === w.word));
  const theirs = joined(real);
  // The first line is moved to the top: margins vanish at the edge of a page.
  const dy = theirs.length && own.length ? theirs[0].y - own[0].y : 0, out = [];
  // Things may be drawn in another order than they are written, as from right to left.
  const line = (l, dy) => [...l].sort((a, b) => Math.round((a.y + dy) / 4) - Math.round((b.y + dy) / 4) || a.x - b.x);
  if (own.length !== theirs.length || own.some((m, k) => m.word !== theirs[k].word)) { own.splice(0, own.length, ...line(own, dy)); theirs.splice(0, theirs.length, ...line(theirs, 0)); }
  // Without a space between them, where one word ends is a matter of taste. What a line says isn't.
  const same = l => l.reduce((o, p) => { const a = o.at(-1); if (a && Math.abs(a.y - p.y) < 1) a.word += p.word; else o.push({ ...p }); return o; }, []);
  if (own.length !== theirs.length) { own.splice(0, own.length, ...same(own)); theirs.splice(0, theirs.length, ...same(theirs)); }
  const say = (w, dy) => w ? `${w.word} at ${w.x.toFixed(1)}, ${(w.y + dy).toFixed(1)}` : 'nothing';
  for (let k = 0; k < Math.max(own.length, theirs.length) && out.length < 4; k++) {
    const [m, t] = [own[k], theirs[k]];
    // Words from the right are cut in other pieces, so there the letters of a line count.
    const letters = w => /[\u0590-\u08ff]/.test(w) ? [...w].sort().join('') : w;
    if (!m || !t || letters(m.word) !== letters(t.word) || Math.abs(m.x - t.x) > by || Math.abs(m.y + dy - t.y) > by) out.push(`${say(t, 0)} but drawn ${say(m, dy)}`);
  }
  return out;
}

const checks = {};
for (let i = 0; i < cases.length; i += 2) checks[cases[i]] = async () => {
  const wrong = await off(cases[i + 1].trim()), why = known[cases[i]];
  if (why && !process.env.CASES) {
    if (!wrong.length) throw new Error('is right now: take it out of tests/html/known.json');
    return;
  }
  if (wrong.length) throw Object.assign(new Error(), { stack: wrong.join('\n') });
};

// The same for pages thrown together by chance, always the same ones. Chrome's
// tables and a few odd mixtures are out of reach, so most have to be right.
let seed = 1;
const rnd = n => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return (seed >> 8) % n; };
const pick = a => a[rnd(a.length)];
const W = 'one two three some longer words here extraordinary a b item value total Vilnius 12,340 and then more'.split(' ');
const text = () => Array.from({ length: 1 + rnd(pick([3, 3, 14])) }, () => pick(W)).join(' ');
const px = m => rnd(m) + 'px';
const box = () => { const s = []; if (!rnd(3)) s.push('margin:' + pick([px(30), px(20) + ' ' + px(40), '0 auto', '-5px 0 10px'])); if (!rnd(3)) s.push('padding:' + pick([px(20), px(10) + ' ' + px(30)])); if (!rnd(4)) s.push(`border:${1 + rnd(5)}px solid red`); if (!rnd(5)) s.push('width:' + pick(['50%', '180px', '300px', 'calc(100% - 60px)'])); if (!rnd(7)) s.push('box-sizing:border-box'); if (!rnd(8)) s.push('text-align:' + pick(['center', 'right'])); if (!rnd(8)) s.push('font-size:' + pick(['12px', '22px', '1.5em'])); if (!rnd(12)) s.push('line-height:' + pick(['1', '1.8', '30px'])); if (!rnd(12)) s.push('height:' + px(90)); if (!rnd(12)) s.push('max-width:200px'); if (!rnd(12)) s.push('min-height:60px'); if (!rnd(9)) s.push('background:#eee'); return s; };
const inl = d => { let o = ''; for (let i = 0; i < 1 + rnd(3); i++) o += pick([() => text(), () => ` <b>${text()}</b> `, () => ` <span style="${pick(['padding:0 8px', 'font-size:20px', 'margin-left:12px', 'background:#ff0'])}">${text()}</span>`, () => ` <span style="display:inline-block;${box().join(';')}">${pick(W)}</span> `, () => '<br>', () => ` <code>${pick(W)}</code>`])(); return o; };
const block = d => {
  const st = a => { const s = [...a, ...box()].join(';'); return s ? ` style="${s}"` : ''; };
  const kids = n => Array.from({ length: 1 + rnd(n) }, () => d > 0 ? block(d - 1) : `<div>${text()}</div>`).join('');
  return pick([() => `<p${st([])}>${inl(d)}</p>`, () => `<div${st([])}>${inl(d)}</div>`, () => `<div${st([])}>${kids(3)}</div>`, () => `<h${1 + rnd(4)}${st([])}>${text()}</h${1}>`.replace(/<h(\d)([^]*)<\/h1>/, '<h$1$2</h$1>'),
    () => `<ul${st([])}>${Array.from({ length: 1 + rnd(3) }, () => `<li>${inl(d)}</li>`).join('')}</ul>`,
    () => `<div${st(['display:flex', ...pick([[], ['gap:' + px(20)], ['flex-wrap:wrap']]), ...pick([[], [], ['justify-content:' + pick(['center', 'space-between', 'flex-end', 'space-around'])]]), ...pick([[], [], ['align-items:' + pick(['center', 'flex-end', 'flex-start', 'baseline'])]]), ...pick([[], [], [], ['flex-direction:column']])])}>${Array.from({ length: 1 + rnd(4) }, () => `<div${st(pick([[], [], ['flex:1'], ['flex:0 0 90px'], ['flex-grow:2']]))}>${rnd(4) || !d ? text() : block(d - 1)}</div>`).join('')}</div>`,
    () => `<div${st(['display:grid', 'grid-template-columns:' + pick(['1fr 1fr', '100px 1fr', 'repeat(3,1fr)', 'auto 1fr', '1fr 2fr']), ...pick([[], ['gap:' + px(20)]])])}>${Array.from({ length: 1 + rnd(6) }, () => `<div${st(pick([[], [], [], ['grid-column:span 2']]))}>${text()}</div>`).join('')}</div>`,
    () => `<table${pick(['', ' style="width:100%"'])}>${(c => Array.from({ length: 1 + rnd(3) }, () => `<tr>${Array.from({ length: c }, () => `<td${pick(['', '', ' style="padding:6px 10px"', ' style="text-align:right"'])}>${text()}</td>`).join('')}</tr>`).join(''))(1 + rnd(4))}</table>`])();
};
checks['300 pages by chance'] = async () => {
  let right = 0;
  for (let i = 0; i < 300; i++) right += !(await off(Array.from({ length: 1 + rnd(3) }, () => block(1)).join(''), 2.5)).length;
  console.log(`        ${right} of 300`);
  if (right < 275) throw new Error(`only ${right} of 300, not 275`);
};
await suite('Drawn HTML as in Chrome', checks, only);
await browser.stop();
place.stop();
