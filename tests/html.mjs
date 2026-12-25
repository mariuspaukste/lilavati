// HTML that is drawn (on the page and in PDFs) against the same HTML in
// Chrome: every word has to stand in the same place.
//   node tests/html.mjs dist            a folder with the built page
//   node tests/html.mjs http://127.0.0.1:8080/?native [part of a name…]
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { chrome, site, suite } from './chrome.mjs';

const [where = 'dist', ...only] = process.argv.slice(2);
const cases = readFileSync(new URL('html/cases.html', import.meta.url), 'utf8').split(/^<!-- (.*) -->$/m).slice(1);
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
  const ours = `:host { display: block; font: 16px/1.4 lila-sans; font-kerning: none; color: #000; white-space: normal }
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
      measure.font = font.font; measure.fontKerning = 'none';
      const from = x - { left: 0, center: .5, right: 1 }[font.textAlign] * measure.measureText(s).width;
      said.push(...words(s, (i, word) => ({ word, x: m[0] * (from + measure.measureText(s.slice(0, i)).width) + m[4], y: m[3] * y + m[5] })));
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
    root.innerHTML = `<style>${ours}</style><div style="display:flow-root" id="all">${html}</div>`;
    const said = [], range = document.createRange();
    const walk = document.createTreeWalker(root.getElementById('all'), NodeFilter.SHOW_TEXT);
    // Margins at the edges of the page are left out, as on paper.
    const all = root.getElementById('all'), top = all.getBoundingClientRect().top;
    let first = [...all.children].find(e => !['STYLE'].includes(e.tagName));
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
          const r = range.getClientRects()[0];
          if (!r || !r.width) continue;
          const y = r.top - top + (r.height - size) / 2 + f.fontBoundingBoxAscent;
          if (parts.length && Math.abs(parts.at(-1).y - y) < 1) parts.at(-1).word += word[k]; else parts.push({ word: word[k], x: r.left, y });
        }
        return parts;
      }).flat());
    }
    const shift = first && !all.firstChild.data?.trim() ? 0 : 0;
    return said.map(s => ({ ...s, y: s.y - shift }));
  };
}, where.includes('native'));

const checks = {};
for (let i = 0; i < cases.length; i += 2) checks[cases[i]] = async () => {
  const html = cases[i + 1].trim();
  const [a, b] = await page.run((h, w) => [real(h, w), drawn(h, w)], html, 500);
  // Bullets and numbers of lists aren't text in Chrome, and hyphens that appear at the end of a line neither.
  const join = l => l.flatMap(p => p.word.length ? [p] : []);
  const mine = join(b).filter(w => !/^(•|\d+\.)$/.test(w.word) || a.some(o => o.word === w.word)), theirs = join(a);
  const off = [];
  // The first line is moved to the top: margins vanish at the edge of a page.
  const dy = theirs.length && mine.length ? theirs[0].y - mine[0].y : 0;
  for (let k = 0; k < Math.max(mine.length, theirs.length); k++) {
    const [m, t] = [mine[k], theirs[k]];
    if (!m || !t || m.word.replace(/-$/, '') !== t.word.replace(/-$/, '') || Math.abs(m.x - t.x) > 1.5 || Math.abs(m.y + dy - t.y) > 1.5) off.push(`${t ? `${t.word} at ${t.x.toFixed(1)}, ${t.y.toFixed(1)}` : 'nothing'} but drawn ${m ? `${m.word} at ${m.x.toFixed(1)}, ${(m.y + dy).toFixed(1)}` : 'nothing'}`);
    if (off.length > 3) break;
  }
  if (off.length) throw Object.assign(new Error(off.join('\n')), { stack: off.join('\n') });
};
await suite('Drawn HTML as in Chrome', checks, only);
await browser.stop();
place.stop();
