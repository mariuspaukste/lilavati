// The listing page. Someone who is signed in has the templates in the database
// of a server, see server.js. Without that they are kept in this browser: made,
// opened, copied, renamed, brought in and taken out here. Changes save
// themselves, and a few earlier states of each are kept.
import { el, icon, ICONS, $ } from './dom.js';
import { t } from './i18n.js';
import { server } from './server.js';
import { loadFor } from './charts.js';
import { diff } from './diff.js';
import { versions } from './history.js';

const KEEP = 20;
function shelf(mode, use) {
  return new Promise((ok, no) => {
    const o = indexedDB.open('lilavati', 1);
    o.onupgradeneeded = () => o.result.createObjectStore('docs');
    o.onerror = () => no(o.error);
    o.onsuccess = () => {
      const t = o.result.transaction('docs', mode), r = use(t.objectStore('docs'));
      t.oncomplete = () => { ok(r?.result); o.result.close(); };
      t.onerror = t.onabort = () => { no(t.error); o.result.close(); };
    };
  });
}
const get = k => shelf('readonly', s => s.get(k)), put = (k, v) => shelf('readwrite', s => s.put(v, k));
/** The same place, for fonts. */
export const keep = { get, put, drop: k => shelf('readwrite', s => s.delete(k)), keys: () => shelf('readonly', s => s.getAllKeys()) };
const fresh = () => Date.now().toString(36) + Math.random().toString(36).slice(2, 7);
const when = ms => { const d = new Date(ms), days = Math.floor((new Date().setHours(24, 0, 0, 0) - ms) / 864e5); return days < 1 ? d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) : d.toLocaleDateString([], { day: 'numeric', month: 'short', ...days > 300 && { year: 'numeric' } }); };
const same = (a, b) => typeof a === typeof b && (typeof a === 'string' ? a === b : a.length === b.length && a.every((x, i) => x === b[i]));

/**
 * E: the engine. open(body, name): show it in the editor. now(): what is open, as text or bytes.
 * Everything else comes from the page: menus, dialogs, files.
 */
export function home({ E, give, feed, open, now, title, blank, sheet, done, toast, pop, pick, download, port, examples, themes, site, readable, letters }) {
  let current = null, body = null, held = Promise.resolve();
  /** One after another, so that a quick second save never overtakes the first. */
  const queue = f => (held = held.then(f, f));
  const read = async () => (await shelf('readonly', s => s.getAll(IDBKeyRange.bound('item:', 'item;')))).sort((a, b) => b.changed - a.changed);

  /** Puts something new on the list, and gives it. */
  async function add(name, text, more = {}) {
    const i = { id: fresh(), name: name || t('Untitled'), body: text, made: Date.now(), changed: Date.now(), old: [], ...more };
    await put('item:' + i.id, i);
    return i;
  }
  /** Changes what is on the list. The state before is kept if the text is another one. */
  const change = (id, f) => queue(async () => {
    const i = await get('item:' + id);
    if (!i) return null;
    const was = i.body;
    f(i);
    if (!same(was, i.body)) { i.changed = Date.now(); i.cover = null; }
    await put('item:' + id, i);
    return i;
  });
  /** The open document changed. */
  async function save() {
    const text = now(), name = title();
    if (current && body && same(body, text)) return;
    body = text;
    if (!current) { const i = await add(name, text); current = i.id; await put('last', { id: i.id }); return; }
    if (!await change(current, i => { i.body = text; i.name = i.named || name; })) { const i = await add(name, text); current = i.id; }
  }
  async function start(i, quiet) {
    // What it was when it was opened can be brought back later.
    await change(i.id, x => { if (!x.old.length || !same(x.old[0].body, x.body)) x.old = [{ time: x.changed, body: x.body }, ...x.old].slice(0, KEEP); });
    [current, body] = [i.id, i.body];
    await put('last', { id: i.id });
    if (!open(i.body, i.name)) { current = null; return false; }
    if (!quiet) hide(true);
    return true;
  }
  /** What was open the last time. Older versions kept the document itself there. */
  async function last() {
    let l = await get('last');
    try { l ??= localStorage.getItem('lilavati.doc'); } catch { /* storage is off */ }
    if (!l) return null;
    if (l.id) return await get('item:' + l.id) ?? null;
    const i = await add('', l);
    await put('last', { id: i.id });
    return i;
  }

  // ---- the page

  const box = $('home'), list = el('div', { className: 'list' }), find = el('input', { type: 'search', placeholder: 'Search', oninput: () => fill() });
  find.setAttribute('aria-label', 'Search templates');
  let all = [];
  const here = el('div', { className: 'move', hidden: true }, el('p', {}, 'These are still only in this browser:'), el('button', { className: 'main', onclick: () => far.move() }, 'Move all to the database'));
  const cover = async i => { try { const s = await text_of(i); await feed(s); await loadFor(s); return URL.createObjectURL(new Blob([E.bytes('@cover', s).slice()], { type: 'image/png' })); } catch { return null; } };
  const covers = new Map(), text_of = async i => typeof i.body === 'function' ? i.body() : i.body;
  /** One on a list: its first page, its name, and a menu. */
  function tile(i, menu) {
    const img = el('img', { alt: '' }), key = i.key;
    const draw = async () => { if (typeof i.body === 'object') return img.replaceWith(el('span', { className: 'blank' }, i.name)); if (!covers.has(key)) covers.set(key, cover(i)); const src = await covers.get(key); if (src) img.src = src; else img.replaceWith(el('span', { className: 'blank' }, i.name)); };
    if (covers.has(key)) draw(); else new IntersectionObserver((e, o) => { if (e.some(x => x.isIntersecting)) { o.disconnect(); setTimeout(draw); } }, { root: box, rootMargin: '200px' }).observe(img);
    const go = el('button', { onclick: i.open }, img), more = el('button', { className: 'icon' }, icon(ICONS.menu));
    go.setAttribute('aria-label', t('Open') + ' ' + i.name);
    more.setAttribute('aria-label', `${i.name}: ${t('more')}`);
    more.onclick = () => { const r = more.getBoundingClientRect(); pop([r.right, r.bottom], menu, true); };
    return el('div', { className: 'doc' }, go, el('div', { className: 'line' }, el('div', {}, el('b', {}, i.name), i.note ? el('small', { className: i.bad ? 'wait bad' : 'wait' }, i.note) : el('small', {}, when(i.changed))), more));
  }
  const card = i => tile({ ...i, key: i.id + ':' + i.changed, open: () => start(i) }, [
      ['Open', () => start(i)],
      ['Rename', () => rename(i)],
      ['Make a copy', async () => { await add(`${i.name} (${t('copy')})`, i.body, { named: `${i.name} (${t('copy')})` }); show(); }],
      ...(i.old.length ? [['History', () => earlier(i)]] : []),
      ['Save to a file', () => file(i)],
      '-',
      ['Delete', () => remove(i)],
  ]);

  const drop = k => shelf('readwrite', s => s.delete(k));
  const far = server({ letters, site, give, find, tile, sheet, done, toast, pop, pick, file: i => file(i), download, get, put, drop, changed: () => show(), readable, copy: async (name, text) => start(await add(name, text, { named: name })), local: { read, remove: async id => { await drop('item:' + id); if (current === id) { current = null; body = null; await drop('last'); } } } });
  /** Something new, where templates are kept now. */
  const signed = async () => far.on || !!await get('word') && far.show();
  /** A document beside the one that is open, and the way to it by its name. `online`: that one is on a server. */
  const place = async (name, text, online) => {
    if (await signed()) return far.place(name, text);
    if (online) throw new Error(t('Only the owner of the server can add a document to it. Sign in under All templates first'));
    const all = await read();
    let n = name, i = 1;
    while (all.some(x => x.name === n)) n = `${name} (${++i})`;
    await add(n, text, { named: n });
    return n;
  };
  const visit = async name => { if (await signed()) return far.visit(name); const i = (await read()).find(i => i.name === name); if (!i) throw new Error(`${t('There is no document of this name here')}: ${name}`); await save(); return start(i, true); };
  const begin = async (text, name = '') => await signed() ? far.make(name, text) : start(await add(name, text));

  function fill() {
    far.draw();
    const q = find.value.toLowerCase().trim(), some = all.filter(i => i.name.toLowerCase().includes(q) || q.length > 2 && typeof i.body === 'string' && i.body.toLowerCase().includes(q));
    list.replaceChildren(...some.map(card));
    if (!some.length) list.replaceChildren(el('p', { className: 'none' }, all.length ? 'Nothing fits these words.' : 'Nothing here yet. Make something new, bring in a file, or begin with an example.'));
  }
  function rename(i) {
    const n = el('input', { value: i.name, onkeydown: e => { if (e.key === 'Enter') go(); } });
    const go = async () => { const name = n.value.trim(); if (!name) return n.focus(); await change(i.id, x => { x.name = x.named = name; }); done(); show(); };
    sheet('Rename', '', el('label', { className: 'full' }, 'Name', n), el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel'), el('button', { className: 'main', onclick: go }, 'Rename')));
    n.select();
  }
  function remove(i) {
    sheet(`${t('Delete')} “${i.name}”?`, 'It is kept only in this browser, so it will be gone for good.', el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel'), el('button', { onclick: () => file(i) }, 'Save to a file'), el('button', { className: 'bad', onclick: async () => { await shelf('readwrite', s => { s.delete('item:' + i.id); s.delete('may:' + i.id); return s.delete(IDBKeyRange.bound(`old:${i.id}|`, `old:${i.id}|\uffff`)); }); if (current === i.id) current = null; done(); show(); } }, 'Delete')));
  }
  function earlier(i) {
    // A document made by hand has no lines to compare. What it says is close enough.
    const all = [{ time: i.changed, body: i.body }, ...i.old], text = rev => readable(all.find(o => o.time === rev).body);
    versions({ sheet, done, toast }, i.name, {
      versions: () => all.map((o, n) => { const c = n + 1 < all.length ? diff(text(all[n + 1].time), text(o.time)) : { added: 0, removed: 0 }; return { rev: o.time, time: o.time, by: '', there: true, added: c.added, removed: c.removed }; }),
      compare: (from, to) => diff(text(from), text(to)),
      restore: async rev => { const x = await change(i.id, x => { const o = x.old.find(y => y.time === rev); x.old = [{ time: x.changed, body: x.body }, ...x.old.filter(y => y !== o)].slice(0, KEEP); x.body = o.body; }); start(x); },
    });
  }
  const plain = n => n.replace(/[^\p{L}\p{N} ._-]+/gu, ' ').trim() || 'template';
  const file = i => typeof i.body === 'string' ? download(i.body, plain(i.name) + '.lua', 'text/x-lua') : download(i.body, plain(i.name) + '.lila', 'application/octet-stream');
  const b64 = b => { let s = ''; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(s); };
  async function everything() {
    const items = (await read()).map(i => ({ name: i.name, changed: new Date(i.changed).toISOString(), ...typeof i.body === 'string' ? { script: i.body } : { packed: b64(i.body) } }));
    download(JSON.stringify({ lilavati_templates: 1, items }, null, 1), 'lilavati-templates.json', 'application/json');
  }
  /** Files become templates. One that has the name of another replaces it only if told to. */
  async function bring(files) {
    const news = [];
    try {
      const one = await port(files);
      if (one) news.push(one);
      else for (const f of files) {
        if (/\.lila$/i.test(f.name)) { news.push({ name: f.name.replace(/\.\w+$/, ''), body: new Uint8Array(await f.arrayBuffer()) }); continue; }
        const s = await f.text(), bundle = /\.json$/i.test(f.name) && JSON.parse(s);
        if (bundle?.lilavati_templates) news.push(...bundle.items.map(i => ({ name: '' + i.name, body: typeof i.script === 'string' ? i.script : Uint8Array.from(atob(i.packed), c => c.charCodeAt(0)) })));
        else if (/\.lua$/i.test(f.name) || bundle?.lilavati) news.push({ name: f.name.replace(/\.\w+$/, ''), body: s });
        else throw new Error(`${f.name}: ${t('this kind of file can’t become a template')}`);
      }
    } catch (e) { return toast(e.message); }
    const have = far.on ? [] : await read(), again = news.filter(n => far.on ? far.has(n.name) : have.some(h => h.name === n.name && !same(h.body, n.body)));
    const go = async replace => {
      done();
      if (far.on) return far.take(news, replace);
      let one;
      for (const n of news) {
        const h = have.find(h => h.name === n.name);
        if (h && same(h.body, n.body)) { one = h; continue; }
        one = h && replace ? await change(h.id, x => { x.old = [{ time: x.changed, body: x.body }, ...x.old].slice(0, KEEP); x.body = n.body; }) : await add(n.name, n.body, { named: n.name });
      }
      if (news.length === 1 && one) return start(one);
      show();
      toast(news.length === 1 ? 'Imported.' : `${news.length} ${t('imported')}.`);
    };
    if (!again.length) return go(false);
    sheet(again.length === 1 ? `“${again[0].name}” ${t('is here already')}` : t('Some are here already'), 'An update keeps the version before it, under Earlier versions.', el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel'), el('button', { onclick: () => go(false) }, 'Keep both'), el('button', { className: 'main', onclick: () => go(true) }, 'Update')));
  }

  let ready = false;
  async function show() {
    if (!ready) {
      ready = true;
      const look = el('button', {}, 'Look'), acc = '.lua,.lila,.json,.md,.markdown,.qmd,.ipynb,.tex,.bib,.html,.htm,.css,.docx,.psd,.svg,.csv,.xlsx,.png,.jpg,.jpeg';
      look.onclick = () => { const r = look.getBoundingClientRect(); pop([r.right, r.bottom], themes(), true); };
      box.replaceChildren(far.login, el('header', {}, el('img', { className: 'logo', src: 'logo.svg', alt: '' }), el('h1', {}, 'Lilavati'), far.badge, look), el('main', {}, el('div', { className: 'bar' }, find,
        el('button', { className: 'main', onclick: () => begin(blank) }, 'New'),
        el('button', { onclick: () => pick(acc, bring, true) }, 'Import'), el('button', { onclick: () => everything() }, 'Export all')),
      far.box, here, list, el('h2', {}, 'Begin with an example'), examples(begin)));
      box.ondragover = e => e.preventDefault();
      box.ondrop = e => { e.preventDefault(); e.stopPropagation(); if (e.dataTransfer.files.length) bring([...e.dataTransfer.files]); };
    }
    // Nothing of the list is seen before it is known whose it is.
    if (box.hidden) { far.login.hidden = true; }
    all = await read().catch(() => { toast('This browser won’t keep documents. Save them to files.'); return []; });
    box.hidden = false;
    try { sessionStorage.removeItem('lilavati.open'); } catch { /* storage is off */ }
    const kept = await far.show();
    far.gate();
    list.hidden = kept && !all.length;
    here.hidden = !kept || !all.length;
    fill();
  }
  function hide(step) {
    if (box.hidden) return;
    box.hidden = true;
    try { sessionStorage.setItem('lilavati.open', '1'); } catch { /* storage is off */ }
    if (step) history.pushState({ open: 1 }, '');
    dispatchEvent(new Event('resize'));
  }
  addEventListener('popstate', e => { if (!e.state?.open && box.hidden && current) show(); });
  /** The text of the newest one with this name. */
  const text = async name => (await read()).find(i => i.name === name && typeof i.body === 'string')?.body ?? null;
  return { text, show, begin, place, visit, signed, join: far.join, fonts: far.fonts,
    /** Whether the list comes first when the page is opened: someone has to sign in, or is. */
    first: async () => !!(await get('word') || (await get('server') ?? site) && !await get('alone')),
    hide, save, last, start, add, bring, get id() { return current; }, leave: () => { current = null; body = null; }, adopt: i => { [current, body] = [i.id, i.body]; }, get listed() { return !box.hidden; }, count: async () => (await read()).length };
}
