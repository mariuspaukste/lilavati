// The document beside PDFs that another system made. Each person has a payload
// and an old PDF. For all of them at once it is told what still differs, and
// one can be looked at with both PDFs beside or on top of each other. Without
// old PDFs it makes the PDFs for a list of people.
import { el } from './dom.js';
import { t } from './i18n.js';
import { zip } from './zip.js';

const BADGE = { same: 'Same', close: 'Close', different: 'Different', failed: 'Failed', waiting: '…', 'no original': 'No old PDF' };
const row = (...c) => el('div', { className: 'row' }, ...c), button = (label, onclick, className = '') => el('button', { onclick, className }, label);
const fill = (s, ...v) => t(s).replace(/\{(\d)\}/g, (_, i) => v[i]);
export const short = r => ({ is: r.is, score: r.score, pages: r.pages, gone: r.gone?.length, added: r.added?.length, moved: r.moved?.length, styles: r.styles?.reduce((n, s) => n + s.words, 0), things: (r.gone_things?.length ?? 0) + (r.added_things?.length ?? 0), error: r.error });

/** What differs, in a few words. */
export function brief(r) {
  if (r.error) return r.error;
  if (r.is === 'waiting' || r.is === 'no original') return '';
  const o = [];
  if (r.pages && r.pages[0] !== r.pages[1]) o.push(fill('Pages: {0}, not {1}', r.pages[1], r.pages[0]));
  if (r.gone) o.push(fill('Missing words: {0}', r.gone));
  if (r.added) o.push(fill('Extra words: {0}', r.added));
  if (r.moved) o.push(fill('Moved words: {0}', r.moved));
  if (r.styles) o.push(fill('Other letters: {0}', r.styles));
  if (r.things) o.push(fill('Lines or fills: {0}', r.things));
  return o.join(' · ');
}
/** Two PDFs for the engine, with what may differ. */
export function packed(old, now, may) {
  const head = new TextEncoder().encode(JSON.stringify({ ...may, old: old.length })), raw = new Uint8Array(4 + head.length + old.length + now.length);
  new DataView(raw.buffer).setUint32(0, head.length, true);
  raw.set(head, 4); raw.set(old, 4 + head.length); raw.set(now, 4 + head.length + old.length);
  return raw;
}
/** The differences on a page as lines of words, those that stand together in one. */
export function places(r, page) {
  const out = [];
  for (const [k, kind] of [['gone', 'gone'], ['added', 'added']]) for (const [p, x, y, w, h, s] of r[k] ?? []) {
    if (p !== page) continue;
    const l = out.at(-1);
    if (l?.kind === kind && Math.abs(l.box[1] - y) < 2 && x - l.box[0] - l.box[2] < 12 && x > l.box[0]) { l.text += ' ' + s; l.box[2] = x + w - l.box[0]; } else out.push({ kind, text: s, box: [x, y, w, h] });
  }
  const steps = (r.steps ?? []).filter(s => s.page === page).map(s => ({ kind: 'moved', step: s, box: [0, s.y - 10, 9999, 12] }));
  out.push(...steps);
  const moved = (r.moved ?? []).filter(m => m[0] === page);
  // What everything after a step has in common isn't told word by word.
  if (!steps.length) out.push(...moved.slice(0, 12).map(([, x, y, nx, ny, w, h, s]) => ({ kind: 'moved', text: s, by: [nx - x, ny - y], box: [nx, ny, w, h] })));
  for (const [k, kind] of [['gone_things', 'gone'], ['added_things', 'added']]) for (const g of r[k] ?? []) if (g.page === page) out.push({ kind, thing: g, box: [g.x, g.y, g.w, g.h] });
  return out;
}

let lib = null;
/** The library that draws PDFs. It is large, so only when one is looked at. */
const load = () => lib ??= import('./lib/pdf.js').then(m => { m.GlobalWorkerOptions.workerSrc = new URL('./lib/pdf.worker.js', import.meta.url).href; return m; }, e => { lib = null; throw e; });
const read = async bytes => (await load()).getDocument({ data: bytes.slice(), isEvalSupported: false, enableXfa: false, verbosity: 0 }).promise;
async function paint(pdf, n, wide, ink = '') {
  const c = el('canvas', {});
  if (n > pdf.numPages) return c;
  const p = await pdf.getPage(n), v = p.getViewport({ scale: wide / p.getViewport({ scale: 1 }).width });
  c.width = Math.round(v.width); c.height = Math.round(v.height);
  const x = c.getContext('2d');
  await p.render({ canvasContext: x, viewport: v, background: '#fff' }).promise;
  // What is dark takes the color, and white stays white.
  if (ink) { x.globalCompositeOperation = 'lighten'; x.fillStyle = ink; x.fillRect(0, 0, c.width, c.height); }
  return c;
}
const jpeg = c => new Promise(ok => c.toBlob(b => b ? b.arrayBuffer().then(a => ok(new Uint8Array(a))) : ok(null), 'image/jpeg', .82));

/** Kept in this browser, for a document that is only here. */
export function near(keep, id) {
  const k = n => `old:${id}|${n}`, about = async n => await keep.get(k(n)) ?? { name: n };
  return {
    async list() { const p = k(''), all = (await keep.keys()).filter(x => typeof x === 'string' && x.startsWith(p)); const o = []; for (const x of all.sort((a, b) => a.localeCompare(b, 'en', { numeric: true }))) { const { pdf, payload, result, name } = await keep.get(x); o.push({ name, payload: !!payload, original: !!pdf, is: pdf ? 'waiting' : 'no original', ...result }); } return { originals: o, may: await keep.get('may:' + id) ?? {} }; },
    put: async (n, what, v) => { const a = await about(n); await keep.put(k(n), { ...a, [what]: what === 'payload' && typeof v === 'string' ? JSON.parse(v) : v, ...(what === 'result' ? {} : { result: undefined }) }); },
    get: async (n, what) => (await about(n))[what] ?? null,
    drop: n => keep.drop(k(n)),
    may: m => keep.put('may:' + id, m),
    // What is known holds only for the script that it was asked with.
    results: false,
  };
}
/** Kept on a server beside the document, where Claude sees it too. */
export function far(address) {
  const ask = async (path, o) => { const r = await fetch(address + path, o); if (!r.ok) throw new Error((await r.json().catch(() => ({}))).error ?? r.status); return r; }, at = (n, what) => `/${encodeURIComponent(n)}${what ? '/' + what : ''}`;
  return {
    list: async () => (await ask('')).json(),
    put: (n, what, v) => ask(at(n, what), { method: 'PUT', body: what === 'pdf' || what.startsWith('page/') ? v : typeof v === 'string' ? v : JSON.stringify(v) }),
    get: async (n, what) => { const r = await ask(at(n, what)); return what === 'payload' ? r.json() : new Uint8Array(await r.arrayBuffer()); },
    drop: n => ask(at(n), { method: 'DELETE' }),
    may: m => ask('', { method: 'PUT', body: JSON.stringify(m) }),
    results: true, pictures: true,
  };
}

/** store(): where they are kept, near or far. */
export function originals({ E, sheet, done, toast, pop, download, store, fileName, settled }) {
  let run = 0, held = null, may = {}, all = [], known = new Map(), script = '';
  const bytes = new Map(), old = async n => { if (!bytes.has(n)) { if (bytes.size > 40) bytes.delete(bytes.keys().next().value); bytes.set(n, await held.get(n, 'pdf')); } return bytes.get(n); };
  const breathe = () => new Promise(ok => setTimeout(ok));
  const tell = f => async (...a) => { try { return await f(...a); } catch (e) { toast(e.message); } };
  const filled = async n => { const p = n && all.find(o => o.name === n)?.payload ? await held.get(n, 'payload') : null; return E.bytes('@filled', JSON.stringify(p ? { payload: p } : {})).slice(); };
  async function judge(n) {
    let r, now = null;
    try { now = await filled(n); r = E.call('@compare', packed(await old(n), now, may)); } catch (e) { r = { is: 'failed', score: 0, error: e.message }; }
    known.set(n, { ...r, now });
    return r;
  }

  /** Files as they were chosen: name.pdf and name.json belong together. A list in a .json is many people. */
  async function take(files) {
    let n = 0, pictured = all.filter(o => o.pictures).length;
    for (const f of files) {
      const name = f.name.replace(/\.\w+$/, '').replace(/[.\-_ ]?(old|original)$/i, '').slice(0, 80) || f.name;
      try {
        if (/\.pdf$/i.test(f.name)) {
          const b = new Uint8Array(await f.arrayBuffer());
          await held.put(name, 'pdf', b);
          bytes.set(name, b); n++;
          // Claude can't open PDFs, so it gets pictures of the first ones.
          if (held.pictures && pictured++ < 5) await (async () => { const p = await read(b); for (let i = 1; i <= Math.min(p.numPages, 12); i++) { const j = await jpeg(await paint(p, i, 900)); if (j) await held.put(name, 'page/' + i, j); } })().catch(() => {});
        } else if (/\.json$/i.test(f.name)) {
          const v = JSON.parse(await f.text());
          if (!Array.isArray(v)) { await held.put(name, 'payload', v); n++; }
          else {
            // Two with the same name stay two.
            const seen = new Set();
            for (const [i, x] of v.entries()) {
              const id = [x?.id, x?.name].find(v => typeof v === 'string' && v.trim() || typeof v === 'number'), called = String(id ?? `${name} ${i + 1}`).replace(/[\s/\\]+/g, ' ').trim().slice(0, 70);
              let own = called; for (let k = 2; seen.has(own); k++) own = `${called} ${k}`;
              seen.add(own); await held.put(own, 'payload', x); n++;
            }
          }
        } else toast('Only .pdf and .json files belong here.');
      } catch (e) { toast(`${f.name}: ${e.message}`); }
    }
    if (n) { ({ originals: all, may } = await held.list()); show(); }
  }
  const choose = () => { const i = el('input', { type: 'file', multiple: true, accept: '.pdf,.json' }); i.onchange = () => take([...i.files]); i.click(); };

  function show(back) {
    const me = ++run;
    if (script !== E.text('@save')) { script = E.text('@save'); known.clear(); }
    const olds = all.filter(o => o.original), people = all.filter(o => o.payload);
    const line = el('p', { className: 'tally', ariaLive: 'polite' }), bar = el('progress', { max: olds.length || 1 }), list = el('div', { className: 'people' });
    const of = o => known.has(o.name) ? short(known.get(o.name)) : held.results || o.is === 'no original' ? o : { is: 'waiting' };
    const tally = () => {
      const c = {}; for (const o of olds) { const i = of(o).is; c[i] = (c[i] ?? 0) + 1; }
      line.replaceChildren(...['same', 'close', 'different', 'failed'].filter(k => c[k]).map(k => el('span', { className: 'badge ' + k }, `${c[k]} ${t(BADGE[k])}`)));
      bar.value = olds.length - (c.waiting ?? 0); bar.hidden = !c.waiting;
    };
    const rows = new Map(all.map(o => [o.name, el('button', { className: 'person', onclick: () => o.original ? look(o.name) : single(o.name) })]));
    const write = o => { const r = of(o); rows.get(o.name).replaceChildren(el('b', {}, o.name), el('span', { className: 'badge ' + r.is.replace(' ', '-') }, BADGE[r.is]), el('small', {}, brief(r) || (o.payload ? '' : 'No .json, so the sample of the script is used'))); };
    /** The worst first, once all are known. */
    const order = () => { const rank = { failed: 0, different: 1, close: 2, waiting: 3, same: 4, 'no original': 5 }; list.replaceChildren(...[...all].sort((a, b) => rank[of(a).is] - rank[of(b).is] || (of(a).score ?? 0) - (of(b).score ?? 0)).map(o => rows.get(o.name))); };
    all.forEach(write); order(); tally();
    sheet.kind = 'wide';
    const body = all.length ? [row(button('Add files', choose, olds.length ? '' : 'main'), ...(people.length ? [button('PDFs for all', tell(everyone))] : []), button('What may differ', allowed)), line, bar, list]
      : [el('p', {}, 'Moving a report over from another system? Bring its old PDFs, and the data of each person as a .json file with the same name: asha.pdf and asha.json. You see at once what still differs.'), el('p', {}, 'Without old PDFs, a .json file with a list of people makes a PDF for each.'), row(button('Choose files', choose, 'main'))];
    const d = sheet('Compare with originals', '', ...body), top = back?.top;
    d.classList.add('drop'); d.ondragover = e => e.preventDefault(); d.ondrop = e => { e.preventDefault(); e.stopPropagation(); take([...e.dataTransfer.files]); };
    if (top) d.scrollTop = top;
    (async () => {
      for (const o of olds) {
        if (of(o).is !== 'waiting') continue;
        await breathe();
        if (me !== run || !d.open) return;
        const r = await judge(o.name);
        if (me !== run) return;
        write(o); tally();
        if (held.results) held.put(o.name, 'result', short(r)).then(() => Object.assign(o, short(r)), () => {});
      }
      if (me === run) order();
    })();
  }
  /** Somebody without an old PDF. */
  const single = tell(async n => download(await filled(n), n + '.pdf', 'application/pdf'));
  async function everyone() {
    const people = all.filter(o => o.payload), files = [], bad = [];
    const bar = el('progress', { max: people.length, value: 0 });
    let stop = false;
    run++;
    sheet.back = () => { stop = true; show(); };
    sheet('PDFs for all', fill('People: {0}', people.length), bar);
    for (const o of people) {
      await breathe();
      if (stop || !bar.isConnected) return;
      try { files.push([o.name + '.pdf', await filled(o.name)]); } catch (e) { bad.push({ name: o.name, error: e.message }); }
      bar.value++;
    }
    if (bad.length) files.push(['mistakes.json', JSON.stringify(bad, null, 1)]);
    download(zip(files), fileName('.zip'), 'application/zip');
    toast(bad.length ? fill('{0} PDFs. {1} didn’t work, see mistakes.json', files.length - 1, bad.length) : fill('{0} PDFs in one file', files.length));
    show();
  }
  /** Words and places that may be others, such as the date of today. */
  function allowed() {
    run++;
    const words = el('textarea', { rows: 5, value: (may.ignore ?? []).join('\n'), autocapitalize: 'off', spellcheck: false, placeholder: '##.##.20##' }), by = el('input', { type: 'number', min: .5, max: 100, step: .5, value: may.tolerance ?? 2 }), areas = may.areas ?? [];
    let left = areas;
    const spots = el('div', { className: 'spots' }), draw = () => spots.replaceChildren(...left.map(a => el('span', { className: 'badge' }, fill('page {0}: {1} × {2} points', a[0] || t('all'), Math.round(a[3]), Math.round(a[4])), el('button', { ariaLabel: 'Delete', onclick: () => { left = left.filter(x => x !== a); draw(); } }, '✕'))));
    draw();
    sheet.back = () => show();
    sheet('What may differ', 'It holds for all people of this document.', el('label', {}, 'Words, one a line. * is anything, # is a digit', words), el('label', {}, 'Points that a word may be off', by), ...(areas.length ? [el('label', {}, 'Places'), spots] : []),
      row(button('Save', tell(async () => { await permit({ ignore: words.value.split('\n').map(s => s.trim()).filter(Boolean), tolerance: +by.value || 2, areas: left }); show(); }), 'main')));
  }
  async function permit(m) { await held.may(m); may = m; known.clear(); for (const o of all) if (o.original) o.is = 'waiting'; }

  /** One of them: both PDFs, and what differs on each page. */
  const look = tell(async (n, page = 1, way) => {
    const me = ++run, top = document.getElementById('sheet').scrollTop;
    const narrow = innerWidth < 760;
    way ??= look.way ?? 'over';
    const r = known.get(n)?.now ? known.get(n) : (await judge(n), known.get(n));
    if (me !== run) return;
    sheet.back = () => show({ top });
    sheet.kind = 'full';
    if (r.error) { sheet(n, '', el('p', {}, r.error)); return; }
    const pages = Math.max(...r.pages), view = el('div', { className: 'both ' + way }), list = el('div', { className: 'places' }), many = p => places(r, p).length;
    const WAYS = [['old', 'Old'], ['new', 'New'], ...(narrow ? [] : [['beside', 'Side by side']]), ['over', 'On top']];
    const again = (p, w) => { page = p; way = look.way = w; draw(); };
    const tabs = el('div', { className: 'ways' }), nav = el('div', { className: 'pages' });
    const others = () => { const i = all.filter(o => o.original), k = i.findIndex(o => o.name === n); return i[(k + 1) % i.length]?.name; };
    sheet(n, '', el('p', { className: 'tally' }, el('span', { className: 'badge ' + r.is }, BADGE[r.is]), ' ', brief(short(r)) || t('Nothing is different.')), el('div', { className: 'looker' }, tabs, ...(pages > 1 ? [nav] : [])), view, list,
      row(button('Delete', () => { sheet.back = () => look(n, page, way); sheet(`${t('Delete')} “${n}”?`, 'The old PDF and the data are taken away. The document stays.', row(button('Cancel', () => look(n, page, way)), button('Delete', tell(async () => { await held.drop(n); all = all.filter(o => o.name !== n); show(); }), 'main'))); }, 'bad'), button('Save both', tell(async () => { download(await old(n), n + '.old.pdf', 'application/pdf'); download(r.now, n + '.pdf', 'application/pdf'); })), ...(others() !== n ? [button('Next', () => look(others(), 1, way), 'main')] : [])));
    let a = null, b = null, turn = 0;
    async function draw() {
      const now = ++turn, here = places(r, page), size = r.sizes[0][page - 1] ?? r.sizes[1][page - 1];
      tabs.replaceChildren(...WAYS.map(([w, label]) => { const x = button(label, () => again(page, w)); x.setAttribute('aria-pressed', w === way); return x; }));
      nav.replaceChildren(...Array.from({ length: pages }, (_, i) => { const x = button(`${i + 1}`, () => again(i + 1, way), many(i + 1) ? 'has' : ''); x.setAttribute('aria-pressed', i + 1 === page); x.setAttribute('aria-label', fill('Page {0}', i + 1)); return x; }));
      view.className = 'both ' + way;
      const marks = which => here.map((p, i) => {
        if (which === 'old' && p.kind === 'added' || which === 'new' && p.kind === 'gone') return null;
        const m = el('i', { className: p.kind }), [x, y, w, h] = p.box, pct = (v, of) => v / of * 100 + '%';
        m.style.cssText = `left:${pct(Math.min(x, size[0]), size[0])};top:${pct(y, size[1])};width:${pct(Math.min(w, size[0] - x), size[0])};height:${pct(Math.max(h, 2), size[1])}`;
        m.dataset.n = i;
        return m;
      }).filter(Boolean);
      list.replaceChildren(...here.length ? here.map((p, i) => said(p, i)) : [el('p', {}, r.styles?.length && page === 1 ? '' : 'Nothing is different on this page.')], ...(page === 1 ? (r.styles ?? []).slice(0, 8).map(s => el('div', { className: 'place' }, el('span', {}, fill('Words such as “{1}” ({0}): {2} instead of {3}', s.words, s.such_as, letters(s.new), letters(s.old))))) : []));
      try {
        [a, b] = [a ?? await read(await old(n)), b ?? await read(r.now)];
        const wide = Math.min(2000, Math.round((way === 'beside' ? view.clientWidth / 2 - 6 : view.clientWidth) * Math.min(devicePixelRatio || 1, 2)));
        const frame = (c, ...m) => { const f = el('div', { className: 'leaf' }); f.append(...[c].flat(), ...m); return f; };
        let to;
        if (way === 'over') { const [x, y] = [await paint(a, page, wide, '#e8452c'), await paint(b, page, wide, '#1f8ae0')]; to = [frame([x, y], ...marks('both'))]; }
        else { to = []; if (way !== 'new') to.push(frame(await paint(a, page, wide), ...marks('old'))); if (way !== 'old') to.push(frame(await paint(b, page, wide), ...marks('new'))); }
        if (now === turn && me === run) view.replaceChildren(...to);
      } catch (e) { if (now === turn) view.replaceChildren(el('p', {}, `${t('This PDF can’t be drawn here')}: ${e.message}`)); }
    }
    const letters = s => `${s.size} pt${s.bold ? ' ' + t('bold') : ''} ${s.color ?? ''}`.trim();
    function said(p, i) {
      const words = p.step ? fill('From “{0}” on, everything is {1} points {2}', p.step.word, Math.abs(p.step.lower), t(p.step.lower > 0 ? 'lower' : 'higher')) : p.thing ? fill(p.kind === 'gone' ? 'Only in the old one: {0}, {1} × {2} points' : 'Only in the new one: {0}, {1} × {2} points', t({ line: 'a line', fill: 'a fill', picture: 'a picture' }[p.thing.is]), p.thing.w, p.thing.h)
        : p.by ? fill('“{0}” is {1} points to the right and {2} lower', p.text, +p.by[0].toFixed(1), +p.by[1].toFixed(1)) : p.text;
      const b = el('button', { onclick: () => { view.querySelectorAll('i').forEach(m => m.classList.toggle('on', +m.dataset.n === i)); view.querySelector('i.on')?.scrollIntoView({ block: 'center', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }); } }, words);
      const ok = p.kind === 'gone' || p.kind === 'added' ? button('May differ', tell(async () => {
        const few = p.text && p.text.split(' ').length < 7;
        await permit({ ...may, ...(few ? { ignore: [...new Set([...(may.ignore ?? []), ...p.text.split(' ').map(w => w.replace(/\d/g, '#'))])] } : { areas: [...(may.areas ?? []), [page, p.box[0] - 3, p.box[1] - 3, p.box[2] + 6, p.box[3] + 6]] }) });
        look(n, page, way);
      })) : null;
      return el('div', { className: 'place ' + p.kind }, b, ok);
    }
    draw();
  });

  return {
    open: tell(async () => {
      await settled?.();
      held = await store();
      bytes.clear();
      ({ originals: all, may } = await held.list());
      show();
    }),
  };
}
