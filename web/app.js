// The page: starts the engine, passes it what hands and keys do, and shows the panels,
// menus and dialogs around the document.
import { LANGS, choose, nameOf, reader, t, translate, ui } from './i18n.js';
import { zip } from './zip.js';
import { draw, FAMILY, forgetPictures } from './draw.js';
import { $, el, icon, ICONS } from './dom.js';
import { fromWasm } from './engine.js';
import * as charts from './charts.js';
import { devices, DEVICES } from './device.js';
import { chat } from './claude.js';
import { live } from './live.js';
import { together } from './together.js';
import { editor, statement } from './code.js';
import { read as readGuide } from './guide.js';
import { texts } from './texts.js';
import { home as listing, keep as store } from './home.js';
import { fonts } from './fonts.js';
import { versions, waiting } from './history.js';
import { far as onServer, near as inBrowser, originals } from './originals.js';
import { theme, THEMES } from './theme.js';
import { download, pick, picture, tableName, textOf } from './file.js';
import { attempt, closePop, done, pop, sheet, toast } from './sheet.js';
import { BLANK, EXAMPLES } from './examples.js';
import { dialogs } from './dialogs.js';
import { hands } from './hands.js';
import { panel } from './panel.js';

// ---- start the engine

const native = new URLSearchParams(location.search).has('native');
const E = charts.charted(native ? (await import('./engine-native.js')).connect() : await fromWasm(await fetch('lilavati.wasm')));
await Promise.all(FAMILY.map(async (_, i) => document.fonts.add(await new FontFace('lila' + i, E.bytes('@font', '' + i).slice().buffer).load())));

// Fonts that somebody brought in. What was laid out with others is made anew.
const letters = fonts({ E, keep: store, sheet: (...a) => sheet(...a), done: () => done(), toast: m => toast(m), pick: (...a) => pick(...a), far: () => shelf.fonts(), again: () => { const s = E.text('@save'); if (state?.script) E.text('@write', s); else E.text('@resume', s); forgetPictures(); changed(); } });
await letters.start();

const scene = $('scene'), overlay = $('overlay'), stage = $('stage');
const sc = scene.getContext('2d'), oc = overlay.getContext('2d');
const wide = matchMedia('(min-width: 900px), (min-width: 600px) and (orientation: landscape)');
let presenting = false;
let mode = 'edit', picked = null, dpr = 1, viewing = false, state, frame = 0, propsOpen = false, savedRev = -1;
let look;
const looks = () => { look = { shadow: theme.dark ? '#00000030' : '#1c234010', accent: '#2b6cf0', dpr }; };

const cmd = (name, arg = {}) => { const r = attempt(() => E.call(name, arg)); if (name === 'setting' && shared?.may === 'fill') shared.customize(arg.name, arg.value); changed(); return r; };

/** Charts that the engine waits for. The library comes when the first one is there. */
function drawCharts() {
  if (charts.ready()) { if (charts.settle(E)) changed(); } else if (E.text('@charts', '?') !== '0') charts.load().then(() => repaint(1), () => toast('The library for charts didn’t load.'));
}
let flags = 0;
function repaint(f = 3) {
  flags |= f;
  frame ||= requestAnimationFrame(() => {
    // Drawing may ask for another frame.
    const f = flags;
    frame = flags = 0;
    if (f & 1) draw(sc, E.paint(0), look, i => E.text('@asset', '' + i), full);
    if (f & 1) { layer.follow(); drawCharts(); }
    if (f & 2) draw(oc, E.paint(1), look);
    if (framed.length) outline(framed);
  });
}
E.text('@reader', reader);
translate(document.body);
const layer = live($('live'), { E, repaint, say: toast, pan: (x, y) => send(4, x * dpr, y * dpr), set: (name, value) => cmd('input', { name, value }), tall: (id, h) => { if (E.text('@measured', JSON.stringify([id, h])) === 'true') changed(); } });
const device = devices({ stage, E, shoot: () => layer.shoot(), draw: (c, list, loaded) => draw(c.getContext('2d'), list, null, i => E.text('@asset', '' + i), loaded) });
/** Dots for a pixel of the page. Fewer than `dpr` where a computer's screen is shown on a phone. */
let grain = 1;
const full = () => { send(6, scene.width, scene.height, grain); };
/** Pass an event to the engine and act on its answer. */
function send(...a) {
  const f = E.input(...a);
  if (f & 3) repaint(f & 3);
  if (f & 4) editText();
  return f;
}

function resize() {
  const old = dpr;
  dpr = Math.min(devicePixelRatio || 1, 3);
  looks();
  const was = grain;
  grain = device.fit(viewing && !presenting);
  const w = Math.round(stage.clientWidth * dpr), h = Math.round(stage.clientHeight * dpr);
  if (!w || !h || (scene.width === w && scene.height === h && old === dpr && was === grain)) return;
  const first = scene.width === 300;
  for (const c of [scene, overlay]) { c.width = w; c.height = h; }
  full();
  if (first || viewing) fit();
  // A new width may mean the phone layout, or the end of it.
  if (!first) changed();
  if (canvas.editing) placeEditor();
}
const show = i => send(12, i, presenting || innerWidth < 700 ? 0 : 12 * dpr, presenting && state?.page.single ? 1 : 0);
const fit = () => {
  if (viewing) show(E.call('@state').page.current);
  else send(9, 0, (wide.matches ? 32 : 10) * dpr, wide.matches ? 0 : 1);
};
/** Turn to a page. In the editor this only scrolls there. */
function turn(i) {
  $('tip').hidden = true;
  if (viewing) { show(i); changed(); } else send(9, i, 10 * dpr, 1);
}

// ---- what the parts of the page get to know of each other

let tab = 'style', propsKey = '';
/** The page as its parts see it. What changes is read when it is needed, never kept. */
const app = {
  E, scene, overlay, stage, letters, wide, cmd, changed, repaint, send, fit, turn, outline, save, exportPdf, setMode, addPicture, added, sendPayload, takeFile, watchData,
  get state() { return state; }, get viewing() { return viewing; }, get dpr() { return dpr; }, get code() { return code; }, get mode() { return mode; },
  get tab() { return tab; }, set tab(v) { tab = v; }, get picked() { return picked; }, set picked(v) { picked = v; },
  /** Whether the panel is open on a small screen, and what it was drawn for. Without the second it is drawn anew. */
  get propsOpen() { return propsOpen; }, set propsOpen(v) { propsOpen = v; }, get propsKey() { return propsKey; }, set propsKey(v) { propsKey = v; },
};
const { show: showPanel, NAMES, repeatSheet, componentSheet, showItem } = panel(app);
app.showItem = showItem;
const canvas = hands(app), { at, editText, placeEditor, finishText } = canvas;
const { styleSheet, dataSheet, luaSheet, pageSheet, checkSheet, eachSheet, shareSheet } = dialogs(app);

// ---- panels that follow the document

/** Call after anything that may have changed the document. */
let spoken = '';
function changed() {
  repaint(3);
  if (typeof code !== 'undefined' && mode === 'script') code.parts(E.text('@parts'));
  layer.sync(viewing);
  device.changed();
  state = E.call('@state');
  // Another document may not know the language that was on show.
  if (spoken && !state.speaks.includes(spoken)) { spoken = ''; E.text('@reader', reader); state = E.call('@state'); }
  if (typeof code !== 'undefined') code.speech(state.speaks.length > 1 ? spoken || state.speaking : '');
  document.title = `${state.title} – Lilavati`;
  if (document.activeElement !== $('title')) $('title').value = state.title;
  $('undo').disabled = mode !== 'script' && !state.undo;
  $('redo').disabled = mode !== 'script' && !state.redo;
  $('title').readOnly = state.script;
  for (const b of $('tools').children) b.setAttribute('aria-pressed', b.dataset.tool === '' + state.tool);
  $('chips').replaceChildren(...(state.filters.filter(f => !f.column.startsWith('sort ')).map(f => {
    const b = el('button', { onclick: () => cmd('filter', { column: f.column }) }, `${f.column}: ${f.value} ✕`);
    b.setAttribute('aria-label', `Clear filter ${f.column}`);
    return b;
  })));
  const n = state.nodes[0], some = state.count > 0 && !viewing;
  $('quick').hidden = !some || (!wide.matches && !!canvas.editing);
  if (some) {
    $('quick').replaceChildren(
      el('button', { className: 'wide', onclick: () => { propsOpen = !propsOpen; changed(); if (propsOpen) reveal(); } }, propsOpen ? 'Done' : 'Edit ' + (state.count > 1 ? state.count + ' items' : NAMES[n.kind].toLowerCase())),
      ...[...(state.count > 1 ? [['group', 'Group or ungroup', 'group', { on: !n.group }]] : []), ['copy', 'Duplicate', 'duplicate', {}], ['up', 'Bring forward', 'order', { to: 'up' }], ['down', 'Send backward', 'order', { to: 'down' }], ['block', n.kind === 'component' ? 'Take the component apart' : 'Make a component', '', {}], ...(n.kind === 'component' && state.count === 1 ? [] : [['repeat', 'Repeat for each row of data', repeatSheet, {}]]), ['trash', 'Delete', 'delete', {}]]
        .map(([i, l, c, a]) => { const b = el('button', { className: 'icon', title: l, onclick: () => (typeof c === 'function' ? c() : c ? cmd(c, a) : n.kind === 'component' && state.count === 1 ? cmd('detach') : componentSheet()) }, icon(ICONS[i])); b.setAttribute('aria-label', l); return b; }));
  }
  const many = viewing && state.page.single && state.page.count > 1;
  $('pager').hidden = !many;
  if (many) {
    const step = (d, i, l) => { const b = el('button', { className: 'icon', disabled: state.page.current + d < 0 || state.page.current + d >= state.page.count, onclick: () => turn(state.page.current + d) }, icon(ICONS[i])); b.setAttribute('aria-label', l); return b; };
    $('pager').replaceChildren(step(-1, 'prev', 'Previous page'), `${state.page.current + 1} / ${state.page.count}`, step(1, 'next', 'Next page'));
  }
  const talk = !$('chat').hidden;
  if (!some && tab === 'style' && mode === 'edit') propsOpen = false;
  $('props').hidden = talk || !(mode === 'fill' ? wide.matches || propsOpen : mode === 'edit' && (wide.matches || propsOpen));
  if (!$('props').hidden) showPanel(n);
  $('fillbar').hidden = mode !== 'fill' || wide.matches;
  document.body.classList.toggle('side', !$('props').hidden || talk);
  document.body.classList.toggle('talk', talk);
  document.body.classList.toggle('viewing', viewing);
  document.body.classList.toggle('fill', mode === 'fill');
  document.body.classList.toggle('script', mode === 'script');
  if (mode === 'script' && !typing) code.set(E.text('@save'), state.mistake);
  shared?.touch();
  if (state.rev !== savedRev) { clearTimeout(changed.t); changed.t = setTimeout(keep, 700); }
}

/** Move the view so the open settings sheet doesn't cover the selected element. */
function reveal() {
  const n = state.nodes[0], v = state.view;
  if (wide.matches || !n) return;
  const room = $('props').getBoundingClientRect().top - stage.getBoundingClientRect().top;
  const top = (v.y + n.y * v.zoom) / dpr, bottom = (v.y + (n.y + n.h) * v.zoom) / dpr;
  if (bottom > room - 12 || top < 12) send(4, 0, (Math.max(12, (room - (bottom - top)) / 2) - top) * dpr);
}

// Set while showing someone's link, so it never replaces your own document.
/** Fingers and buttons that are down, so nothing moves under them. */
let pressed = 0;
addEventListener('pointerdown', () => pressed++, true);
for (const t of ['pointerup', 'pointercancel']) addEventListener(t, () => { pressed = Math.max(0, pressed - 1); }, true);
let guest = false, limited = false, shared = null;
let warned = false;
function keep() {
  if (guest || shared || state.rev === savedRev) return;
  const rev = state.rev;
  savedRev = rev;
  shelf.save().then(() => { warned = false; }, () => {
    savedRev = -1;
    if (!warned) toast("This browser won't keep the document. Save it to a file from the menu.");
    warned = true;
  });
}
addEventListener('visibilitychange', () => { if (document.hidden) keep(); });

// ---- files

const FOREIGN = /\.(md|markdown|qmd|ipynb|tex|html?|docx|psd)$/i, BINARY = /\.(docx|psd|xlsx)$/i, LOOSE = /\.(xlsx|svg|csv|tsv)$/i;
/** A document of another tool becomes a script. Files that come with it, such as pictures, are put in. */
async function ported(files) {
  // A spreadsheet beside a document belongs to it, and is one itself only when alone.
  const f = files.find(f => FOREIGN.test(f.name)) ?? files.find(f => LOOSE.test(f.name));
  if (!f) return null;
  const b64 = async o => { const b = new Uint8Array(await o.arrayBuffer()); let s = ''; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(s); };
  const beside = {};
  for (const o of files) if (o !== f) beside[o.name] = await b64(o);
  const whole = BINARY.test(f.name) ? { data: await b64(f) } : { text: await textOf(f) };
  return { name: f.name.replace(/\.\w+$/, ''), text: E.text('@port', JSON.stringify({ name: f.name, ...whole, beside })) };
}
async function takeForeign(files) {
  if (!files.some(f => FOREIGN.test(f.name) && (state.script || !/(html?|svg)$/i.test(f.name)) || /\.xlsx$/i.test(f.name))) return false;
  try {
    const r = await ported(files);
    // A document that others see too can become what the file is, or stay.
    if (shared && !limited) {
      const into = await new Promise(ok => sheet('Put it into this shared document?', 'Everyone who has it open, and Claude, get it instead of what is here now.', el('div', { className: 'row' }, el('button', { onclick: () => { done(); ok(null); } }, 'Cancel'), el('button', { onclick: () => { done(); ok(false); } }, 'Open as a new one'), el('button', { className: 'main', onclick: () => { done(); ok(true); } }, 'Replace it'))));
      if (into === null) return true;
      if (into) { E.text('@write', r.text); forgetPictures(); fit(); changed(); setMode('script'); return true; }
    }
    shelf.leave(); if (load(r.text, r.name)) { setMode('script'); toast(`Imported ${r.name}. It is an ordinary script now.`); } } catch (e) { toast(e.message); }
  return true;
}
async function addPicture(file, p) {
  const c = await picture(file);
  if (!c) return;
  {
    const src = c.src, v = state.view, w = Math.min(c.w, state.page.w * .5), h = w * c.h / c.w;
    const id = cmd('add', { kind: 'image', src, w, h, x: (p[0] - v.x) / v.zoom - w / 2, y: (p[1] - v.y) / v.zoom - h / 2 });
    if (id != null) cmd('select', { id });
  }
}
function added(name, r) { toast(`Added table "${name}" with ${r.rows} row${r.rows === 1 ? '' : 's'}.${r.notes ? ' ' + r.notes[0].toUpperCase() + r.notes.slice(1) + '.' : ''}`); }
async function takeFile(f, p = [scene.width / 2, scene.height / 2]) {
  if (/\.svg$/i.test(f.name)) return dropHtml((await f.text()).replace(/<\?xml[^>]*>|<!DOCTYPE[^>]*>/gi, ''), p);
  if (f.type.startsWith('image/')) return addPicture(f, p);
  if (/\.lila$/i.test(f.name)) return load(new Uint8Array(await f.arrayBuffer()), f.name);
  const s = await textOf(f);
  if (/\.lua$/i.test(f.name)) return load(s, f.name);
  if (/\.(csv|tsv|txt)$/i.test(f.name) || f.type.includes('csv')) {
    const name = tableName(f.name), r = cmd('data', { name, csv: s });
    if (r) added(name, r);
    return;
  }
  if (/\.json$/i.test(f.name)) {
    const name = tableName(f.name), rows = attempt(() => JSON.parse(s));
    if (rows?.lilavati) return load(s, f.name);
    // One object is a payload, a list of rows is a table.
    if (rows && !Array.isArray(rows)) return sendPayload(rows) && toast('Filled in from ' + f.name + '. Undo brings the old payload back.');
    const r = rows && cmd('data', { name, rows });
    if (r) toast(`Added table "${name}" with ${r.rows} rows.`);
    return;
  }
  if (/\.html?$/i.test(f.name)) return dropHtml(s, p);
  toast(`${f.name}: use .lua or .lila documents, .csv or .json data, .html, or PNG and JPEG pictures.`);
}
/** Documents whose components a script uses: from the same server, or from an address. */
let home = '';
const asked = new Set();
function given(l) {
  asked.delete(l.name);
  const m = E.call('@share', l);
  forgetPictures();
  changed();
  if (mode === 'script') code.told(m);
}
/** A document that shares its components: { name, text }, or why it can't be had. First one of this browser with that name, then an address. */
async function shareOf(name) {
  if (name.startsWith('query:')) return { name, why: `"${name.slice(6)}" is a query on a server. Only documents that are kept there get its answer` };
  const own = await shelf.text(name.replace(/\.lua$/, '')).catch(() => null), says = (text, why) => text && E.text('@shares', text) === 'true' ? { name, text } : { name, why: text ? `"${name}" doesn't share its components. Put library() at its top` : why };
  if (own) return says(own);
  let why = `"${name}" can't be found. use takes the name of one of your templates, or an address that ends in .lua`;
  if (/\.lua$/.test(name.split(/[?#]/)[0])) for (const from of [home || location.href, new URL('examples/', location.href)]) try {
    const u = new URL(name, from);
    if (u.protocol !== 'https:' && u.origin !== location.origin) continue;
    const r = await fetch(u);
    if (r.ok) return says(await r.text());
    why = `"${name}" answered with error ${r.status}`;
  } catch (e) { why = `"${name}" can't be loaded: ${e.message}`; }
  return { name, why };
}
async function gather(src) {
  for (const name of E.call('@needs', src)) {
    if (asked.has(name)) continue;
    asked.add(name);
    if (shared) { shared.ask(name); setTimeout(() => asked.delete(name), 5000); continue; }
    const l = await shareOf(name);
    given(l);
    if (l.text) await gather(src);
  }
}
function sendPayload(value) { const ok = attempt(() => { E.call('payload', { value }); return true; }); changed(); return ok; }
function load(src, name, from = '') {
  // Another document has nothing to do with the one that was shared.
  if (shared) { shared.leave(); shared = null; }
  home = from;
  // A script that waits for others opens as it is, and is made when they are here.
  try { if (typeof src === 'string' && E.call('@needs', src).length) { E.text('@resume', src); gather(src); } else E.text(typeof src === 'string' ? '@load' : '@unpack', src); } catch (e) { toast(`Can't open ${name}: ${e.message}`); return false; }
  forgetPictures();
  guest = false;
  fit();
  changed();
  watchData();
  if (state.notes.length) toast(`Opened, but not everything is understood: ${state.notes[0]}${state.notes.length > 1 ? `, and ${state.notes.length - 1} more` : ''}. Saving keeps it.`);
  return true;
}
addEventListener('dragover', e => e.preventDefault());
addEventListener('drop', async e => {
  e.preventDefault();
  const p = at(e), files = [...e.dataTransfer.files], text = e.dataTransfer.getData('text/plain');
  if (await takeForeign(files)) return;
  for (const f of files) await takeFile(f, p);
  if (!files.length && text) dropText(text, p);
});
function dropHtml(html, p) {
  const v = state.view, id = cmd('add', { kind: 'html', html: html.slice(0, 500000), w: 600, h: 400, x: Math.max(0, (p[0] - v.x) / v.zoom - 300), y: Math.max(0, (p[1] - v.y) / v.zoom - 40) });
  if (id != null) cmd('select', { id });
}
function dropText(text, p) {
  if (/^\s*<(!doctype|html|[a-z][a-z0-9]*[\s>])/i.test(text) && /<\/|\/>/.test(text)) return dropHtml(text, p);
  const v = state.view, id = cmd('add', { kind: 'text', text: text.slice(0, 20000), size: 16, w: 320, x: (p[0] - v.x) / v.zoom - 160, y: (p[1] - v.y) / v.zoom });
  if (id != null) cmd('select', { id });
}
const fileName = ext => (state.title.replace(/[^\p{L}\p{N} _-]+/gu, '').trim() || 'document') + ext;

/** A saved page needs nothing else, so the library D3 goes into it where it is used. */
const alone = async h => { const tag = '&lt;script src=&quot;d3&quot;&gt;'; return h.includes(tag) ? h.split(tag).join('&lt;script&gt;' + (await (await fetch('lib/d3.js')).text()).replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;')) : h; };
async function exportPdf(column = '') {
  // Things that run show the PDF how they look right now.
  await layer.shoot().catch(() => {});
  attempt(() => {
    const b = E.bytes('@pdf', column), n = new DataView(b.buffer, b.byteOffset).getUint32(0, true);
    const info = JSON.parse(new TextDecoder().decode(b.subarray(4, 4 + n)));
    download(b.slice(4 + n), fileName('.pdf'), 'application/pdf');
    toast(info.missing ? `Saved, but the PDF fonts lack these characters: ${info.missing}` : `Saved a ${info.pages}-page PDF.`);
  });
}
/** One PDF for each language, together in one file. */
async function eachTongue() {
  await layer.shoot().catch(() => {});
  const was = spoken, files = [];
  try {
    for (const c of choice()) {
      E.text('@reader', '!' + c);
      const b = E.bytes('@pdf', ''), n = new DataView(b.buffer, b.byteOffset).getUint32(0, true);
      files.push([fileName(`.${c}.pdf`), b.slice(4 + n)]);
      await new Promise(f => setTimeout(f));
    }
    download(zip(files), fileName('.zip'), 'application/zip');
    toast(`${files.length} ${t('PDFs in one file')}: ${choice().join(', ')}`);
  } catch (e) { toast(e.message); }
  speak(was);
}
function exportPng() {
  const v = state.view, page = Math.max(0, Math.min(state.page.count - 1, Math.floor(((scene.height / 2 - v.y) / v.zoom) / (state.page.h + 40))));
  const k = Math.min(2, 8000 / Math.max(state.page.w, state.page.h)), c = el('canvas', { width: Math.round(state.page.w * k), height: Math.round(state.page.h * k) });
  const list = E.paint(2, page, k), x = c.getContext('2d');
  draw(x, list, null, i => E.text('@asset', '' + i), () => {});
  c.toBlob(b => b && download(b, fileName('.png'), 'image/png'));
}

// ---- dialogs

/** Another document takes the place on the screen. The one before it stays on the list. */
async function replaceDoc(what, go) {
  if (!guest && !shared) await shelf.save().catch(() => {});
  shelf.leave();
  go();
}
function save() {
  download(E.text('@save'), fileName('.lua'), 'text/x-lua');
}

// ---- top bar and keys

$('undo').append(icon(ICONS.undo));
$('redo').append(icon(ICONS.redo));
$('ask').append(icon(ICONS.ask));
$('menu').append(icon(ICONS.menu));
$('undo').onclick = () => mode === 'script' ? code.undo() : cmd('undo');
$('redo').onclick = () => mode === 'script' ? code.redo() : cmd('redo');
$('title').onchange = () => cmd('page', { title: $('title').value.trim() || 'Untitled' });
$('title').onkeydown = e => { if (e.key === 'Enter') $('title').blur(); };
/** The script and its result side by side. Typing shows at once. */
let typing = false;
/** Where there is room beside the script the page is shown whole, and otherwise as on a phone, until someone chooses. */
let phone = null;
const beside = () => $('code').offsetLeft + $('code').offsetWidth < innerWidth - 10, small = () => device.now ? device.now === 'phone' : phone ?? (!beside() || stage.clientWidth < 560);
const shapeUp = () => { send(13, viewing && device.now ? +(device.now !== 'phone') : mode === 'script' && !small() ? 1 : 0); code.shape(small()); changed(); fit(); };
readGuide(E.text('@guide'));
const code = editor($('code'), {
  el, picture: s => E.bytes('@sketch', s), ask: () => E.call('@names'), value: q => E.call('@value', JSON.stringify(q)), tidy: s => E.text('@tidy', s),
  tables: () => state.tables.map(t => ({ ...t, number: t.numbers?.[0], text: t.cols.find(c => !t.numbers?.includes(c)) })),
  write(src) {
    let m = E.call('@write', src);
    gather(src);
    typing = true;
    savedRev = -1;
    forgetPictures();
    changed();
    typing = false;
    return m;
  },
  library: (n, q) => library.open(n, q),
  tongue(b) { const r = b.getBoundingClientRect(); pop([r.right, r.top], tongues(), true); },
  look() { phone = !small(); if (device.now) seeAs(''); else shapeUp(); },
  /** The cursor is on this line. Show what it makes, and go there if it is out of sight. */
  at(n, text) {
    // The statement may begin above.
    let from = n;
    for (let i = n; i > 0 && i > n - 60; i--) { const [a, z] = statement(text, i); if (z >= n && state.lines.some(l => l[1] >= a && l[1] <= z)) from = i; }
    const [a, z] = statement(text, from);
    outline(state.lines.filter(l => l[1] >= a && l[1] <= z).map(l => l[0]), true);
  },
  // Move the line between the two. Without a place, it was let go.
  moved(x, y) {
    if (x == null) { try { localStorage.setItem('lilavati.split', document.body.style.getPropertyValue('--split')); } catch { /* storage is off */ } return; }
    const f = beside() ? x / innerWidth : 1 - y / innerHeight;
    document.body.style.setProperty('--split', Math.max(18, Math.min(82, f * 100)).toFixed(1) + '%');
  },
});
try { const s = localStorage.getItem('lilavati.split'); if (/^\d+(\.\d+)?%$/.test(s)) document.body.style.setProperty('--split', s); } catch { /* storage is off */ }
// The keyboard of a phone covers the page. Use what is left.
// The keyboard of a phone lies over the page, and Safari moves the page up for it.
// What is seen stays all that there is, with the last row right above the keys.
/** A field of a panel that would be under the keyboard comes to the middle of what is left. */
const in_sight = () => {
  const e = document.activeElement;
  if (!e?.matches('input, textarea, select, [contenteditable]') || e.id === 'overlay' || code.focused) return;
  for (let p = e.parentElement; p && p !== document.body; p = p.parentElement) {
    if (p.scrollHeight <= p.clientHeight + 1 || !/auto|scroll/.test(getComputedStyle(p).overflowY)) continue;
    const a = e.getBoundingClientRect(), b = p.getBoundingClientRect();
    if (a.top < b.top + 24 || a.bottom > b.bottom - 8) p.scrollTop += a.top + a.height / 2 - b.top - b.height / 2;
  }
};
let raised = false;
const keyboard = () => {
  const v = visualViewport, up = innerHeight - v.height > 120 && v.scale < 1.05, own = up && matchMedia('(max-width: 899px)').matches && code.focused, c = document.body.classList;
  c.toggle('peek', own === 'script' && v.height >= 330 && v.height > v.width * .8);
  c.toggle('words', own === 'words');
  document.body.style.height = up ? v.height + 'px' : '';
  document.body.style.transform = up && v.offsetTop > 0 ? `translateY(${v.offsetTop}px)` : '';
  c.toggle('up', up && !own && innerWidth < 900);
  // Dialogs don't belong to the page's height, so they are told what is left.
  c.toggle('over', up);
  document.body.style.setProperty('--seen', v.height + 'px');
  document.body.style.setProperty('--push', v.offsetTop + 'px');
  if (up && !own) requestAnimationFrame(in_sight);
  if (raised && !up) { code.rested(); scrollTo(0, 0); }
  raised = up;
  if (c.toggle('keys', !!own) || up) requestAnimationFrame(code.seen);
};
for (const e of ['resize', 'scroll']) visualViewport?.addEventListener(e, keyboard);
document.addEventListener('focusout', () => setTimeout(keyboard, 60));
document.addEventListener('focusin', () => { if (raised) setTimeout(keyboard, 60); });
/** Frames around elements, as long as their lines are marked. */
let framed = [];
function outline(ids, follow) {
  framed = ids;
  const v = E.call('@state').view, b = ids.length ? E.call('@boxes', ids.slice(0, 60)) : [];
  $('marks').replaceChildren(...b.map(([x, y, w, h]) => { const d = el('div'); d.style.cssText = `left:${(v.x + x * v.zoom) / dpr - 4}px;top:${(v.y + y * v.zoom) / dpr - 4}px;width:${w * v.zoom / dpr + 8}px;height:${h * v.zoom / dpr + 8}px`; return d; }));
  if (!follow || !b.length) return;
  const top = Math.min(...b.map(r => r[1])), end = Math.max(...b.map(r => r[1] + r[3])), t = (v.y + top * v.zoom) / dpr, e = (v.y + end * v.zoom) / dpr, room = stage.clientHeight;
  if (e < 30 || t > room - 30) { send(4, 0, (Math.max(20, (room - (e - t)) / 3) - t) * dpr); outline(ids); }
}
function setMode(m) {
  finishText();
  outline([]);
  code.flush();
  if (m === 'edit' && state?.script) m = 'script';
  const v = m !== 'edit';
  if (!v) device.choose('');
  mode = m;
  picked = null;
  propsKey = '';
  propsOpen = false;
  if (['edit', 'script'].includes(m) && guest && !shared) toast('This is a copy. Use Save in the menu to keep your changes.');
  viewing = v;
  $('mode').textContent = t({ script: 'Script', edit: 'Arrange', fill: 'Customize', view: DEVICES[device.now]?.[0] ?? 'View' }[m]) + ' ▾';
  $('tip').hidden = true;
  overlay.style.cursor = '';
  send(8, v ? 1 : 0);
  changed();
  requestAnimationFrame(() => { resize(); shapeUp(); });
}
/** Look at the result as on another screen, or on paper. '' is this one. */
/** The language that the document is shown in, whatever its payload says. Nothing is written anywhere. */
function speak(c) { spoken = c; E.text('@reader', c ? '!' + c : reader); forgetPictures(); changed(); if (device.now) seeAs(device.now); }
// A document with a menu of its own for this needs no second one.
const choice = () => state.speaks.length > 1 ? state.speaks : [];
const tongues = () => [['As the document says', () => speak(''), !spoken], ...choice().map(c => [nameOf(c), () => speak(c), spoken === c, c])];
function seeAs(d) {
  device.choose(d);
  if (!(mode === 'fill' || mode === 'script' && wide.matches)) setMode('view');
  else { changed(); requestAnimationFrame(() => { resize(); shapeUp(); }); }
}
/** One page fills the screen, with nothing around it. Arrow keys and the pager turn pages. */
async function present() {
  device.choose('');
  if (mode !== 'view') setMode('view');
  presenting = true;
  document.body.classList.add('present');
  // iPhones have no full screen for pages. Hiding the bar still helps there.
  await document.documentElement.requestFullscreen?.().catch(() => {});
  requestAnimationFrame(() => { resize(); fit(); });
}
function endPresent() {
  presenting = false;
  document.body.classList.remove('present');
  if (document.fullscreenElement) document.exitFullscreen();
  requestAnimationFrame(() => { resize(); fit(); });
}
document.addEventListener('fullscreenchange', () => { if (!document.fullscreenElement && presenting) endPresent(); else requestAnimationFrame(() => { resize(); fit(); }); });
$('endshow').onclick = endPresent;
$('mode').textContent = t('Edit') + ' ▾';
$('mode').onclick = () => {
  const r = $('mode').getBoundingClientRect();
  pop([r.right, r.bottom], [...(limited ? [] : [['Script', () => setMode('script'), mode === 'script', 'beside the result'], ...(state.script ? [] : [['Arrange', () => setMode('edit'), mode === 'edit', 'by hand']])]), ['Customize', () => setMode('fill'), mode === 'fill', 'exposed settings'], ['View', () => { device.choose(''); setMode('view'); }, mode === 'view' && !device.now, 'read and filter'], ['Present', present, null, 'full screen'], '-', ...[['', 'This screen'], ...Object.entries(DEVICES).map(([k, d]) => [k, d[0]])].slice(mode === 'view' ? 1 : 0).map(([k, n]) => [n, () => seeAs(k), viewing && device.now === k, { paper: 'as in the PDF' }[k] ?? (DEVICES[k] ? DEVICES[k][1] + ' px' : '')]), ...(choice().length && mode !== 'script' ? ['-', ...tongues()] : [])], true);
};
$('fillbar').onclick = () => { propsOpen = !propsOpen; propsKey = ''; changed(); };
const talk = chat($('chat'), { engine: E, el, icon: n => icon(ICONS[n]), changed, close: () => { $('chat').hidden = true; changed(); } });
$('ask').onclick = () => { $('chat').hidden = !$('chat').hidden; changed(); if (!$('chat').hidden) talk.open(); };
/** Old PDFs are kept beside the document: on its server, or in this browser. */
const olds = originals({ E, sheet, done, toast, pop, download, fileName, settled: async () => { code.flush(); if (!shared) await shelf.save(); if (state.script && /\becharts\b/.test(E.text('@save'))) await charts.load().catch(() => {}); },
  store: () => shared?.may === 'edit' ? onServer(String(shared.address).replace(/^ws/, 'http').replace('/live/', '/originals/')) : inBrowser(store, shelf.id ?? state.title) });
$('menu').onclick = () => {
  const r = $('menu').getBoundingClientRect();
  if (limited) return pop([r.right, r.bottom], [['Fit to screen', fit], ['Export PDF', () => exportPdf()], ['Export picture', exportPng, null, 'PNG'], ['Save', save, null, '.lua']], true);
  // What is needed most stands first and all of it fits on a phone. The rest is one step further.
  const at = [r.right, r.bottom], further = (name, items, hint) => [name + ' …', () => pop(at, [['‹ ' + t('Back'), $('menu').onclick], '-', ...items], true), null, hint];
  const less = k => !$(k).offsetParent;
  pop(at, [
    ...(less('redo') ? [['Redo', () => $('redo').onclick()]] : []), ...(less('ask') ? [['Ask Claude', () => $('ask').onclick()]] : []), ...(less('redo') ? ['-'] : []),
    ['Texts', () => library.open(), null, state.texts.length ? '' + state.texts.length : ''],
    ['Data', dataSheet, null, state.tables.length ? '' + state.tables.length : ''],
    ['Settings and components', () => { tab = 'settings'; if (mode === 'script') setMode('fill'); propsOpen = true; propsKey = ''; changed(); }],
    ...(state.script ? [['Style', styleSheet, null, 'try and choose']] : []),
    ['Fonts', () => letters.open()],
    ['Check layout', checkSheet],
    ['Compare with originals', olds.open, null, 'old PDFs, many people'], '-',
    ['Export PDF', () => exportPdf()],
    further('Export', [
      ...(choice().length ? [['PDF in each language', eachTongue, null, '.zip']] : []),
      ['Export PDF for each…', eachSheet],
      ['Export web page', async () => { await layer.measure().catch(() => {}); download(await alone(E.text('@html')), fileName('.html'), 'text/html'); }, null, 'HTML'],
      ['Export picture', exportPng, null, 'PNG'],
      ['Save', save, null, '.lua, readable'],
      ...(state.script ? [] : [['Save packed', () => download(E.bytes('@pack').slice(), fileName('.lila'), 'application/octet-stream'), null, '.lila, small']]),
    ], 'web page, picture, file'),
    ['Share or publish', shareSheet],
    ...(guest || shared ? [['Keep a copy here', async () => { if (await shelf.signed()) { shelf.begin(state.script ? E.text('@save') : E.bytes('@pack').slice(), state.title); return; } const i = await shelf.add(state.title, state.script ? E.text('@save') : E.bytes('@pack').slice()); toast('It is among your templates now.'); if (!shared) { guest = false; shelf.adopt(i); } }]] : []),
    ...(shared && !limited && shared.may === 'edit' ? [['History', () => versions({ sheet, done, toast }, state.title, { versions: () => shared.history({ versions: true }), compare: (from, to) => shared.history({ from, to }), mark: (rev, label) => shared.history({ rev, label }), restore: async rev => { const { script } = await shared.history({ rev }); E.text('@write', script); changed(); shared.touch(); } }).catch(e => toast(e.message))]] : []), '-',
    ['All templates', () => $('back').onclick()],
    ['New document', () => { shelf.leave(); shelf.begin(BLANK); }],
    further('Open or import', [
      ['Open', () => pick('.lua,.lila,.csv,.tsv,.json,.html', f => /\.(lua|lila)$/i.test(f.name) ? replaceDoc('Open ' + f.name, () => takeFile(f)) : takeFile(f))],
      ['Import', () => pick('.docx,.psd,.svg,.xlsx,.csv,.md,.markdown,.qmd,.ipynb,.tex,.bib,.html,.htm,.css,.png,.jpg,.jpeg', takeForeign, true), null, 'Word, Photoshop, SVG, LaTeX'],
      ['Examples', examplesSheet],
    ], 'file, Word, examples'),
    further('More', [
      ['Fit to screen', fit],
      ['Pages', pageSheet],
      state.script ? null : ['Layers', () => { tab = 'layers'; propsOpen = true; propsKey = ''; changed(); }],
      ...(state.script ? [] : [['Run a command script', luaSheet]]),
      ['Look of the tool', () => pop([r.right, r.bottom], THEMES.map(([k, l]) => [l, () => theme.choose(k), theme.chosen === k]), true), null, THEMES.find(t => t[0] === theme.chosen)[1]],
      ...(Object.keys(LANGS).length > 1 ? [['Language of this app', () => pop([innerWidth - 220, 60], Object.entries(LANGS).map(([c, n]) => [n, () => choose(c), c === ui])), null, LANGS[ui]]] : []),
    ]),
  ], true);
};
const example = async () => load(await (await fetch('examples/script.lua')).text(), 'the example');
const library = texts({ E, sheet, done, toast, pick, download, changed: () => { forgetPictures(); changed(); if (mode === 'script') code.told(state.mistake); }, limited: () => limited, fill: p => sendPayload(p), speak,
  place: async (name, text) => { const n = await shelf.place(name, text, !!shared); return n; }, give: (name, text) => E.text('@share', JSON.stringify({ name, text })), visit: name => { code.flush(); done(); return shelf.visit(name).catch(e => toast(e.message)); }, title: () => state.title });
/** The server of this page, whose owner signs in. On one's own computer it can be told in the address. */
const SITE = (m => location.host === m?.dataset.for ? m.content : ['localhost', '127.0.0.1'].includes(location.hostname) ? new URLSearchParams(location.search).get('server') : null)(document.querySelector('meta[name=lilavati-server]'));
/** Templates and documents, in the database or in this browser. */
const shelf = listing({ letters,
  E, sheet, done, toast, pop, pick, download, give: l => E.text('@share', JSON.stringify(l)),
  open: (body, name) => { if (!load(body, name)) return false; guest = false; limited = false; savedRev = state.rev; setMode(state.script ? 'script' : 'edit'); return true; },
  now: () => state.script ? E.text('@save') : E.bytes('@pack').slice(),
  title: () => state.title,
  blank: BLANK,
  site: SITE,
  // Packed ones are written out. For that they are opened, so this isn't for while something is edited.
  readable: body => { if (typeof body === 'string') return body; E.text('@unpack', body); return E.text('@save'); },
  port: async files => { const r = await ported(files); return r && { name: r.name, body: r.text }; },
  feed: async text => { for (let i = 0; i < 6; i++) { const all = E.call('@needs', text); if (!all.length) return; for (const n of all) E.text('@share', JSON.stringify(await shareOf(n))); } },
  themes: () => THEMES.map(([k, l]) => [l, () => theme.choose(k), theme.chosen === k]),
  examples: use => el('div', { className: 'cards' }, ...EXAMPLES.map(([f, n, d]) => el('button', { onclick: async () => use(await (await fetch(f)).text(), n) }, el('b', {}, n), el('small', {}, d)))),
});
$('back').append(icon(ICONS.home));
$('back').onclick = async () => { code.flush(); if (!guest && !shared && state.rev !== savedRev) { await shelf.save().catch(() => {}); savedRev = state.rev; } shelf.show(); };
function examplesSheet() {
  sheet('Examples', 'Open one to see how it is made. All data in them is made up. What you have open stays on your list.', el('div', { className: 'cards' }, ...EXAMPLES.map(([f, n, d]) => el('button', { onclick: () => { done(); replaceDoc('Open ' + n, async () => load(await (await fetch(f)).text(), n, new URL(f, location.href).href)); } }, el('b', {}, n), el('small', {}, d)))));
}
// ---- data that loads itself

const allowed = new Set();
let timers = [];
/** Start loading tables that have an address. Other sites are asked about once. */
function watchData(sure = false) {
  timers.forEach(clearInterval);
  timers = [];
  const live = state.tables.filter(t => t.url);
  const far = [...new Set(live.map(t => new URL(t.url, location.href).origin))].filter(o => o !== location.origin && !allowed.has(o));
  if (sure) far.forEach(o => allowed.add(o));
  else if (far.length) {
    sheet('Load live data?', `This document gets data from ${far.map(o => new URL(o).host).join(', ')}. That site will see your network address.`,
      el('div', { className: 'row' }, el('button', { onclick: done }, 'Not now'), el('button', { className: 'main', onclick: () => { done(); watchData(true); } }, 'Load')));
  }
  for (const t of live) {
    if (!allowed.has(new URL(t.url, location.href).origin) && new URL(t.url, location.href).origin !== location.origin) continue;
    let failed = false;
    const get = async () => {
      if (document.hidden) return;
      try {
        const r = await fetch(new URL(t.url, location.href), { cache: 'no-store', credentials: 'omit' });
        if (!r.ok) throw new Error('error ' + r.status);
        const s = await r.text(), a = { name: t.name };
        if (/^\s*[[{]/.test(s)) { const j = JSON.parse(s); a.rows = Array.isArray(j) ? j : Object.values(j).find(Array.isArray); if (!a.rows) throw new Error('no list of rows in the JSON'); } else a.csv = s;
        E.text('@data', a);
        failed = false;
        repaint(3);
        if (!canvas.editing) changed();
        if ($('sheet').open && $('sheet').dataset.kind === 'data' && !$('sheet').querySelector('textarea').value) dataSheet();
      } catch (e) {
        if (!failed) toast(`Can't load ${t.name}: ${e instanceof TypeError ? 'the site did not answer, or does not allow other pages to read it' : e.message}`);
        failed = true;
      }
    };
    get();
    if (t.every > 0) timers.push(setInterval(get, Math.max(5, t.every) * 1000));
  }
}

addEventListener('pointerdown', () => stage.classList.remove('keys'), true);
addEventListener('keydown', e => {
  if (e.key === 'Tab') stage.classList.add('keys');
  if (e.key === 'Escape') { closePop(); if (presenting) endPresent(); }
  const mod = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
  if (mod && k === 's') { e.preventDefault(); return save(); }
  if (e.target.closest?.('input, textarea, select, dialog, #chat')) return;
  const go = f => { e.preventDefault(); f(); };
  if (mod && k === 'z') return go(() => cmd(e.shiftKey ? 'redo' : 'undo'));
  if (mod && k === 'y') return go(() => cmd('redo'));
  if (viewing) {
    const turnBy = { arrowright: 1, pagedown: 1, ' ': 1, arrowleft: -1, pageup: -1 }[k];
    if (turnBy && state.page.single && state.page.count > 1 && !mod) return go(() => turn(Math.max(0, Math.min(state.page.count - 1, state.page.current + (e.shiftKey ? -turnBy : turnBy)))));
    if (turnBy && !mod && !k.startsWith('arrow')) return go(() => { send(4, 0, -turnBy * (e.shiftKey ? -1 : 1) * scene.height * 0.85); });
    if (k === 'escape' && !limited && !presenting && mode !== 'script') setMode('script');
    return;
  }
  if (mod && k === 'g') return go(() => cmd('group', { on: !e.shiftKey }));
  if (mod && k === 'd') return go(() => cmd('duplicate'));
  if (mod && k === 'a') return go(() => cmd('select', { ids: E.call('list').nodes.map(n => n.id) }));
  if (mod) return;
  if (k === 'delete' || k === 'backspace') return go(() => cmd('delete'));
  if (k === 'escape') return go(() => { send(3); send(7, 0); cmd('select', { ids: [] }); });
  if (k === 'enter' && state.nodes[0]?.kind === 'text' && e.target === overlay) return go(editText);
  const step = { arrowleft: [-1, 0], arrowright: [1, 0], arrowup: [0, -1], arrowdown: [0, 1] }[k];
  if (step && state.count) go(() => {
    const d = e.shiftKey ? 10 : 1;
    attempt(() => E.text('@lua', `for _, id in ipairs{${selected().join()}} do local n = doc.get(id) doc.set(id, { x = n.x + ${step[0] * d}, y = n.y + ${step[1] * d} }) end`));
    changed();
  });
});
const selected = () => state.ids;
overlay.addEventListener('dblclick', () => { if (!viewing && state.nodes[0]?.kind === 'text') editText(); });
addEventListener('paste', e => {
  if (viewing || e.target.closest?.('input, textarea, dialog')) return;
  const mid = [scene.width / 2, scene.height / 2], f = [...e.clipboardData.files], t = e.clipboardData.getData('text/plain');
  if (f.length) f.forEach(x => takeFile(x, mid)); else if (t.trim()) dropText(t, mid);
});

// ---- go

/** Scripts can ask for today's date. It changes at midnight, so look now and then. */
const tellDate = () => { const d = new Date(), p = n => ('' + n).padStart(2, '0'); E.text('@today', `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`); if (state) repaint(3); };
tellDate();
setInterval(tellDate, 600000);

looks();
theme.follow(() => { looks(); full(); if (mode === 'fill') { propsKey = ''; changed(); } });
wide.addEventListener('change', () => changed());
new ResizeObserver(resize).observe(stage);
// Browsers scroll to whatever gets the focus. Move the document there instead.
stage.addEventListener('scroll', () => { const x = stage.scrollLeft, y = stage.scrollTop; if (x || y) { stage.scrollTo(0, 0); send(4, -x * dpr, -y * dpr); } });
resize();
const opens = new URLSearchParams(location.search).get('open');
let shown = false;
if (opens) {
  try {
    const u = new URL(opens, location.href);
    if (u.protocol !== 'https:' && u.origin !== location.origin) throw new Error('the address must start with https://');
    const r = await fetch(u, { credentials: 'omit' });
    if (!r.ok) throw new Error('error ' + r.status);
    const n = u.pathname.split('/').pop();
    // The payload may come from an address of its own, or from the page around this one.
    shown = load(/\.lila$/i.test(n) ? new Uint8Array(await r.arrayBuffer()) : await r.text(), n, r.url);
    guest = shown;
    const more = new URLSearchParams(location.search).get('payload');
    if (shown && more) {
      const p = new URL(more, location.href);
      if (p.protocol !== 'https:' && p.origin !== location.origin) throw new Error('the payload address must start with https://');
      const r = await fetch(p, { credentials: 'omit' });
      if (!r.ok) throw new Error('the payload answered with error ' + r.status);
      sendPayload(await r.text());
      guest = true;
    }
  } catch (e) { toast(`Can't open the link: ${e.message}`); }
}
// The address of a shared document stands after the #, where servers don't see it.
const met = () => new URLSearchParams(location.hash.slice(1)).get('live'), meet = met();
// Another live link in the same tab changes only the part after #. That's another document.
addEventListener('hashchange', () => { if (met() && met() !== meet) location.reload(); else joins(); });
// The address of a server whose documents belong on the list.
const joins = () => { const a = new URLSearchParams(location.hash.slice(1)).get('shelf'); if (!a) return false; history.replaceState(null, '', location.pathname + location.search); shelf.show().then(() => shelf.join(a)); return true; };
if (meet && !shown) {
  try {
    const u = new URL(meet);
    const near = ['localhost', '127.0.0.1'].includes(u.hostname);
    if (u.protocol !== 'https:' && !(near && u.protocol === 'http:')) throw new Error('the address must start with https://');
    u.protocol = u.protocol === 'https:' ? 'wss:' : 'ws:';
    const badge = $('live-badge'), WORDS = { connecting: 'Connecting…', offline: 'Offline. Your changes wait', edit: 'Together', fill: 'Together', view: 'Live' };
    // Changes by Claude that wait for a yes. The pages that look otherwise are shown before and after.
    const beside = (old, now) => {
      const j = E.call('@beside', JSON.stringify({ old, now })), png = (script, { page, top, high }) => URL.createObjectURL(new Blob([E.bytes('@shot', JSON.stringify({ script, page, top, high, w: 900 })).slice()], { type: 'image/png' }));
      return j.pages.slice(0, 6).map(p => ({ page: p.page, why: j.why, old: p.page < j.old && png(old, p), now: p.page < j.now && png(now, p) }));
    };
    const suggests = w => {
      $('suggest')?.remove();
      if (!w) return;
      const see = () => waiting({ sheet, done }, w, (keep, only) => { shared.decide(keep, w.time, only); if (!only) toast(keep ? 'The changes are in the document.' : 'The document stays as it was.'); }, beside);
      $('stage').append(el('div', { id: 'suggest', role: 'status' }, el('span', {}, 'Claude suggests changes'), el('button', { className: 'main', onclick: see }, 'See')));
    };
    let mark = 0;
    shown = await new Promise(ok => {
      const late = setTimeout(() => { toast("The shared document doesn't answer. Check the connection and open the link again."); shared?.leave(); shared = null; ok(false); }, 8000);
      shared = together({
        E, address: u, say: toast, library: given, waiting: suggests, fonts: async list => { if (await letters.take(list, async id => { const r = await fetch(u.href.replace(/^ws/, 'http').replace('/live/', '/font/') + '/' + id); if (!r.ok) throw 0; return new Uint8Array(await r.arrayBuffer()); })) letters.again(); },
        busy: () => { code.flush(); return !!canvas.editing || pressed > 0; },
        status: s => { badge.hidden = !s; badge.textContent = t(WORDS[s] ?? ''); badge.dataset.on = s ?? ''; },
        start: m => { E.text('@resume', m.text); forgetPictures(); fit(); changed(); watchData(); guest = true; clearTimeout(late); limited = m.may === 'fill'; setMode({ edit: 'script', fill: 'fill' }[m.may] ?? 'view'); ok(true); },
        update: by => { forgetPictures(); changed(); watchData(); if (by === 'Claude' && Date.now() - mark > 20000) { mark = Date.now(); toast('Claude is changing the document.'); } },
      });
    });
  } catch (e) { toast(`Can't open the shared document: ${e.message}`); }
}
let kept = null, listed = false;
if (!shown) try { kept = await shelf.last(); listed = await shelf.first() || await shelf.count() > 0 && !sessionStorage.getItem('lilavati.open'); } catch { /* storage is off */ }
if (!shown && !(kept && load(kept.body, 'your last document') && (shelf.adopt(kept), true))) await example();
changed();
if (shown && !shared) { limited = new URLSearchParams(location.search).has('customize'); setMode(limited ? 'fill' : 'view'); }
else if (!shown) setMode('script');
savedRev = state.rev;
$('back').hidden = limited;
if (!shown && !joins() && listed) await shelf.show();
document.documentElement.dataset.ready = '1';
/** A site that shows a document in a frame or window of its own may fill it in. Only a copy opened by a link takes part. */
const around = parent !== window ? parent : opener;
if (shown && around) {
  addEventListener('message', e => {
    if (e.source !== around || !e.data?.lilavati || typeof e.data.lilavati.payload !== 'object') return;
    e.source.postMessage({ lilavati: { filled: !!sendPayload(e.data.lilavati.payload) } }, e.origin === 'null' ? '*' : e.origin);
  });
  around.postMessage({ lilavati: { ready: true } }, '*');
}
