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
import { forms } from './form.js';
import { texts } from './texts.js';
import { home as listing, keep as store } from './home.js';
import { fonts } from './fonts.js';
import { versions, waiting } from './history.js';
import { far as onServer, near as inBrowser, originals } from './originals.js';
import { theme, THEMES } from './theme.js';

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
let mode = 'edit', tab = 'style', picked = null, dpr = 1, viewing = false, state, frame = 0, propsOpen = false, editing = null, savedRev = -1;
let look;
const looks = () => { look = { shadow: theme.dark ? '#00000030' : '#1c234010', accent: '#2b6cf0', dpr }; };

const NAMES = { rect: 'Rectangle', ellipse: 'Ellipse', line: 'Line', path: 'Drawing', text: 'Text', image: 'Picture', chart: 'Chart', table: 'Table', custom: 'Lua widget', html: 'Web content', video: 'Video', input: 'Input', component: 'Component' };

function toast(msg) {
  $('toast').textContent = msg = t(msg);
  $('toast').hidden = false;
  clearTimeout(toast.t);
  toast.t = setTimeout(() => { $('toast').hidden = true; }, 3000 + msg.length * 40);
}
/** Run something that may fail, and say so if it does. */
function attempt(f) { try { return f(); } catch (e) { toast(e.message); } }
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
  if (editing) placeEditor();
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
  $('quick').hidden = !some || (!wide.matches && !!editing);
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

const table = n => state.tables.find(t => t.name === n);
const lines = v => (Array.isArray(v) ? v : []).join('\n');
// key, label, type, extra
const FIELDS = {
  text: [['size', 'Size', 'number'], ['font', 'Font', letters.names()], ['align', 'Align', ['left', 'center', 'right']], ['leading', 'Line height', 'number'], ['fill', 'Color', 'color'], ['bold', 'Bold', 'check'], ['italic', 'Italic', 'check'], ['md', 'Use **bold**, # headings, - lists', 'check', 1], ['text', 'Text', 'area']],
  rect: [['fill', 'Fill', 'paint'], ['stroke', 'Border', 'paint'], ['stroke_w', 'Border width', 'number'], ['radius', 'Corner radius', 'number']],
  ellipse: [['fill', 'Fill', 'paint'], ['stroke', 'Border', 'paint'], ['stroke_w', 'Border width', 'number']],
  line: [['stroke', 'Color', 'color'], ['stroke_w', 'Thickness', 'number']],
  path: [['stroke', 'Color', 'paint'], ['stroke_w', 'Thickness', 'number'], ['fill', 'Fill', 'paint'], ['closed', 'Close the shape', 'check']],
  image: [['src', 'Picture', 'image']],
  component: [['each', 'Repeat for each row of', 'each', 1, 'rows(products)'], ['only', 'Charts in a copy show only its own', 'anycol'], ['columns', 'Columns', 'number'], ['gap', 'Gap', 'number']],
  chart: [['title', 'Title', 'text', 1], ['type', 'Type', ['bar', 'hbar', 'stacked', 'line', 'area', 'pie', 'radar', 'scatter']], ['data', 'Data table', 'table'], ['xcol', 'Group by', 'col'], ['agg', 'Combine by', ['sum', 'avg', 'count', 'min', 'max']], ['by', 'Split by', 'mycol'], ['sort', 'Order', ['none', 'value', 'label']], ['limit', 'Show at most (0 = all)', 'number'], ['goal', 'Goal line', 'maybe'], ['top', 'Axis goes up to', 'maybe', 1], ['colors', 'Series colors, one a line', 'lines'], ['unit', 'Unit after numbers', 'text'], ['names', 'Names of the values, one a line', 'lines'], ['size', 'Text size', 'number'], ['ycols', 'Values', 'cols']],
  table: [['data', 'Data table', 'table'], ['size', 'Text size', 'number'], ['total', 'Totals row', 'check'], ['clip', 'Only rows that fit, no extra PDF pages', 'check', 1], ['cols', 'Columns (none ticked shows all)', 'cols'], ['heads', 'Headings, one a line', 'lines'], ['style', 'Lua for each cell: value, col, row', 'code']],
  custom: [['code', 'Lua that draws the widget', 'code']],
  html: [['html', 'HTML. {{ }} and {% %} work here', 'code'], ['fill', 'Text color', 'color'], ['live', 'Run as a web page', ['auto', 'always', 'never']], ['paper', 'HTML for the PDF, if it should differ', 'code']],
  video: [['video', 'Address: YouTube, Vimeo or a file', 'text', 1, 'https://…'], ['title', 'Title', 'text', 1], ['src', 'Poster', 'image']],
  input: [['control', 'Control', ['select', 'toggle', 'slider', 'text']], ['input', 'Name in Lua: input.…', 'text'], ['label', 'Label', 'text'], ['column', 'Filter by column', 'anycol'], ['min', 'Slider from', 'number'], ['max', 'Slider to', 'number'], ['size', 'Text size', 'number'], ['options', 'Choices, one a line', 'lines']],
};
const COMMON = [['x', 'X', 'number'], ['y', 'Y', 'number'], ['w', 'Width', 'number'], ['h', 'Height', 'number'], ['rot', 'Rotation', 'number'], ['opacity', 'Opacity, 0 to 1', 'number'], ['shadow', 'Shadow', 'number'], ['dash', 'Dashes (0 = solid)', 'number'], ['name', 'Name in the layer list', 'text', 1], ['locked', 'Lock on the canvas', 'check', 1],
  ['on', 'Show on', ['both', 'screen', 'paper']], ['show', 'Show only when (Lua)', 'text', 1, "input.region == 'North'"], ['link', 'Link, page (#2) or action (input.tab=costs)', 'text', 1, 'https://…'], ['repeat', 'Repeat on pages added for long tables', 'check', 1], ['every', 'Show on every page', 'check', 1]];
let propsKey = '';
const opened = new Set(), closed = new Set();

/** Fill the side panel: what is selected, the layers, the settings, or the customize form. */
function showPanel(n) {
  if (mode === 'fill') return showForm();
  const box = $('props');
  if (tab === 'style' && n) return showProps(n);
  const key = JSON.stringify([tab, state.ids, state.rev]);
  if (key === propsKey && box.children.length) return;
  propsKey = key;
  const top = box.scrollTop;
  box.replaceChildren(tabs(), tab === 'layers' ? layers() : tab === 'settings' ? settingsList() : el('p', { className: 'hint' }, 'Select something to change it, or add an element from the toolbar.'));
  box.scrollTop = top;
}
function tabs() {
  const t = el('div', { className: 'title' }, ...[['style', 'Element'], ['layers', 'Layers'], ['settings', 'Settings']].map(([k, l]) => {
    const b = el('button', { onclick: () => { tab = k; propsKey = ''; changed(); } }, l);
    b.setAttribute('aria-pressed', tab === k);
    return b;
  }));
  const shut = el('button', { className: 'icon shut', onclick: () => { propsOpen = false; tab = 'style'; changed(); } }, icon(ICONS.close));
  shut.setAttribute('aria-label', 'Close panel');
  t.append(shut);
  return t;
}
const label = n => n.name || (n.kind === 'text' ? n.text.replace(/\s+/g, ' ').slice(0, 40) : n.kind === 'component' ? n.use : n.title || NAMES[n.kind]);
function layers() {
  const all = E.call('list').nodes.slice(-400).reverse(), on = new Set(state.ids);
  return el('div', { className: 'layers' }, ...all.map(n => {
    const b = el('button', { onclick: e => cmd('select', { ids: e.shiftKey || e.ctrlKey ? (on.has(n.id) ? state.ids.filter(i => i !== n.id) : [...state.ids, n.id]) : [n.id] }), ondblclick: () => { tab = 'style'; propsKey = ''; changed(); } }, icon(ICONS[n.kind === 'path' ? 'pen' : n.kind]), el('span', {}, label(n)));
    b.setAttribute('aria-pressed', on.has(n.id));
    const l = el('button', { className: 'icon', title: n.locked ? 'Unlock' : 'Lock', onclick: () => cmd('set', { ids: [n.id], locked: !n.locked }) }, icon(ICONS.lock));
    l.setAttribute('aria-pressed', !!n.locked);
    l.setAttribute('aria-label', n.locked ? 'Unlock' : 'Lock');
    return el('div', {}, b, l);
  }));
}

// ---- settings: made by the author, filled in by others

const KINDS = { text: 'Text', long: 'Long text', color: 'Color', number: 'Number', toggle: 'Yes or no', choice: 'Choice', image: 'Picture' };
const EMPTY = { text: '', long: '', color: '#257de0', number: 0, toggle: false, choice: '', image: '' };
const byGroup = (list, other) => { const g = new Map(); for (const s of list) { const k = s.group || other; g.set(k, [...(g.get(k) ?? []), s]); } return [...g]; };
const { control, fill, show: showItem } = forms({ E, pick, picture, sheet, done: () => done(), toast: m => toast(m), say: (name, value) => cmd('setting', { name, value }) });
let form = null;
/** Customize: only what the author exposed. */
function showForm() {
  const box = $('props'), n = picked && attempt(() => E.call('get', { id: picked })), comp = n && state.components.find(c => c.name === n.use);
  const key = JSON.stringify(['fill', state.settings, state.placed, n]);
  if (key === propsKey && box.children.length) return;
  propsKey = key;
  if (!form?.isConnected) {
    form = el('div', {});
    form.copy = el('div', {});
    form.none = el('p', { className: 'hint' }, 'The author has not exposed any settings yet. In the editor, press the link next to a property to make it one.');
    const shut = el('button', { className: 'icon shut', onclick: () => { propsOpen = false; changed(); } }, icon(ICONS.close));
    shut.setAttribute('aria-label', 'Close form');
    box.replaceChildren(el('div', { className: 'title' }, el('h2', {}, 'Customize'), shut), form.copy, form, form.none, el('div', { className: 'row' }, el('button', { onclick: () => exportPdf() }, 'Export PDF'), el('button', { onclick: save }, 'Save')));
  }
  form.copy.replaceChildren(...comp?.settings.length ? [el('h3', {}, 'This ' + comp.name.toLowerCase()), el('div', { className: 'fields' }, ...comp.settings.map(s => control(s, n.props?.[s.name] ?? s.value, v => cmd('set', { id: n.id, props: { [s.name]: v } }))))] : state.components.some(c => c.settings.length) ? [el('p', { className: 'hint' }, 'Tap a block in the document to change it on its own.')] : []);
  form.none.hidden = fill(form, state.settings, state.placed) || form.copy.children.length > 0;
}
function settingsList() {
  const box = el('div', {}, el('p', { className: 'hint' }, 'What people can change in Customize, without this editor. Link a property to a setting with the chain next to it.'));
  for (const [g, list] of byGroup(state.settings.filter(s => s.type !== 'panel' && s.type !== 'slot'), 'Settings')) box.append(el('h3', {}, g), el('div', { className: 'fields' }, ...list.map(s => el('div', { className: 'setrow full' }, control(s, s.value, v => cmd('setting', { name: s.name, value: v })), el('button', { onclick: () => settingSheet(s) }, 'Edit')))));
  box.append(el('div', { className: 'row' }, el('button', { onclick: () => settingSheet() }, 'Add setting'), el('button', { onclick: () => setMode('fill') }, 'Try Customize')));
  box.append(el('h3', {}, 'Components'), state.components.length ? el('div', { className: 'tables' }, ...state.components.map(c => el('div', {}, el('span', {}, el('b', {}, c.name), el('p', { className: 'hint' }, c.settings.length ? 'Each copy sets: ' + c.settings.map(s => s.label).join(', ') : 'Same in every copy')),
    el('span', { className: 'row' }, el('button', { onclick: () => { const v = state.view, id = cmd('add', { kind: 'component', use: c.name, x: Math.round((scene.width / 2 - v.x) / v.zoom - c.w / 2), y: Math.round((scene.height / 2 - v.y) / v.zoom - c.h / 2) }); if (id != null) cmd('select', { id }); } }, 'Add'), el('button', { className: 'bad', onclick: () => cmd('component', { name: c.name, remove: true }) }, 'Delete')))))
    : el('p', { className: 'hint' }, 'Select some elements and press the cube to make a reusable block.'));
  return box;
}
/** Add or change a setting. `link` is the property it should drive. */
function settingSheet(s, link) {
  const old = !!s?.name;
  s = { name: '', label: '', type: 'text', value: '', group: 'Branding', ...s };
  const lab = el('input', { value: s.label, placeholder: 'Brand color' }), name = el('input', { value: s.name, placeholder: 'brand_color', disabled: old, autocapitalize: 'off', spellcheck: false }), group = el('input', { value: s.group ?? '' });
  const type = el('select', { disabled: old || !!link }, ...Object.entries(KINDS).map(([k, l]) => el('option', { value: k, selected: k === s.type }, l)));
  const opts = el('textarea', { rows: 3, value: (s.options ?? []).join('\n') }), ol = el('label', { className: 'full', hidden: s.type !== 'choice' }, 'Choices, one a line', opts);
  type.onchange = () => { ol.hidden = type.value !== 'choice'; };
  lab.oninput = () => { if (!old) name.value = slug(lab.value); };
  sheet(old ? 'Change setting' : 'New setting', `Use it anywhere as setting.${s.name || 'name'} in Lua, or {{ setting.${s.name || 'name'} }} in text.`, el('div', { className: 'fields' }, el('label', { className: 'full' }, 'Label people see', lab), el('label', {}, 'Name in Lua', name), el('label', {}, 'Type', type), el('label', {}, 'Heading', group), ol),
    el('div', { className: 'row' }, old ? el('button', { className: 'bad', onclick: () => { done(); cmd('setting', { name: s.name, remove: true }); } }, 'Delete') : null, el('button', { onclick: done }, 'Cancel'), el('button', { className: 'main', onclick: () => {
      if (!name.value) return lab.focus();
      if (!old && state.settings.some(x => x.name === name.value)) return toast(`There is already a setting named ${name.value}.`);
      const options = opts.value.split('\n').map(x => x.trim()).filter(Boolean), a = { name: name.value, label: lab.value || name.value, group: group.value, type: type.value, options };
      if (!old) a.value = link ? s.value : type.value === 'choice' ? options[0] ?? '' : EMPTY[type.value];
      const ok = attempt(() => { E.call('setting', a); if (link) E.call('set', { ids: link.ids, bind: { [link.key]: 'setting.' + a.name } }); return true; });
      changed();
      if (ok) done();
    } }, old ? 'Save' : 'Create')));
  lab.focus();
}
/** The chain next to a property: link it to a setting or to Lua. */
function linkMenu(b, n, k, type, value) {
  const now = n.bind?.[k], ids = state.ids, fits = state.settings.filter(s => s.type === type || (type === 'text' && ['choice', 'long'].includes(s.type)) || (type === 'choice' && s.type === 'text'));
  const r = b.getBoundingClientRect(), to = e => cmd('set', { ids, bind: { [k]: e } });
  pop([r.right, r.bottom], [
    ['Make it a setting', () => settingSheet({ type, value, name: '', label: '', options: type === 'choice' ? CHOICES[k] ?? [] : undefined }, { key: k, ids })],
    ...(fits.length ? ['-', ...fits.map(s => [s.label, () => to('setting.' + s.name), now === 'setting.' + s.name])] : []), '-',
    ['Lua expression', () => { const t = el('input', { value: now ?? '', placeholder: 'setting.size * 2', autocapitalize: 'off', spellcheck: false }); sheet('Compute this property', 'Any Lua expression. It can use setting, input and your data.', t, el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel'), el('button', { className: 'main', onclick: () => { done(); to(t.value); } }, 'Apply'))); t.focus(); }],
    ...(now ? [['Unlink', () => to('')]] : []),
  ], true);
}
const CHOICES = { font: ['sans', 'serif', 'mono'], align: ['left', 'center', 'right'], type: ['bar', 'hbar', 'stacked', 'line', 'area', 'pie', 'radar', 'scatter'], agg: ['sum', 'avg', 'count', 'min', 'max'], sort: ['none', 'value', 'label'] };
const ident = s => /^[A-Za-z_]\w*$/.test(s);
const dot = (a, b) => ident(b) ? `${a}.${b}` : `${a}[${JSON.stringify(b)}]`;
/** A menu that puts live values into a text, for people who don't know Lua. */
function values(area, apply) {
  const put = t => { const at = area.selectionStart ?? area.value.length; if (t.startsWith('{%') && at && area.value[at - 1] !== '\n') t = '\n' + t; area.value = area.value.slice(0, at) + t + area.value.slice(area.selectionEnd ?? at); apply(); };
  const s = el('select', { onchange: () => { const t = s.value; s.selectedIndex = 0; put(t); } }, el('option', { value: '' }, 'Insert a live value…'));
  const group = (name, list) => { if (list.length) s.append(el('optgroup', { label: name }, ...list.map(([l, v]) => el('option', { value: v }, l)))); };
  for (const t of state.tables.filter(t => ident(t.name) && t.cols.length)) {
    group(t.name, [
      ['How many rows', `{{ #${dot(t.name, t.cols[0])} }}`],
      ...t.cols.map(c => t.numbers?.includes(c) ? ['Total of ' + c, `{{ sum(${dot(t.name, c)}) }}`] : ['First ' + c, `{{ ${dot(t.name, c)}[1] }}`]),
      ['A line for every row', `{% for _, r in ipairs(rows(${t.name})) do %}\n${t.cols.slice(0, 3).map(c => `{{ ${dot('r', c)} }}`).join(', ')}\n{% end %}`],
    ]);
  }
  // [path, what it holds, first keys of its rows]
  group('Payload', (state.payload ?? []).flatMap(([p, is, keys]) => {
    if (is !== 'list') return [[p, `{{ ${p} }}`]];
    const line = keys.length ? keys.slice(0, 3).map(k => `{{ ${dot('r', k)} }}`).join(', ') : '{{ r }}', out = [['Every one of ' + p, `{% for _, r in ipairs(${p}) do %}\n${line}\n{% end %}`]];
    const by = keys.find(k => /score|value|amount|total|percent|rating|points/i.test(k));
    if (by) for (const [say, f, n] of [['Top 3 of ', 'top', 3], ['Lowest 5 of ', 'bottom', 5]]) out.push([say + p, `{% for _, r in ipairs(${f}(${p}, ${n}, ${JSON.stringify(by)})) do %}\n${line}\n{% end %}`]);
    return out;
  }));
  group('Settings', state.settings.filter(x => ident(x.name)).map(x => [x.label || x.name, `{{ setting.${x.name} }}`]));
  group('Page', [['Page number', '{page}'], ['Number of pages', '{pages}'], ['Today', "{{ datefmt(today()) }}"]]);
  s.setAttribute('aria-label', 'Insert a live value');
  return s;
}
/** Turn the selection into a card that is drawn once for every row of a table. */
function repeatSheet(first) {
  const good = state.tables.filter(t => ident(t.name) && t.cols.length);
  if (!good.length) return toast('Add a table first, with Data in the menu.');
  const parts = state.ids.map(id => E.call('get', { id })), texts = parts.filter(n => n.kind === 'text');
  const w = Math.max(...parts.map(n => n.x + n.w)) - Math.min(...parts.map(n => n.x)), left = Math.min(...parts.map(n => n.x));
  const fits = Math.max(1, Math.floor((state.page.w - 2 * Math.min(left, state.page.w / 4) + 16) / (w + 16)));
  const from = el('select', { onchange: () => map() }, ...good.map(t => el('option', { selected: t.name === first }, t.name)));
  const cols = el('input', { type: 'number', min: 1, max: 50, value: fits }), name = el('input', { value: 'Card' }), list = el('div', { className: 'fields' });
  for (let i = 2; state.components.some(c => c.name === name.value); i++) name.value = 'Card ' + i;
  let picks = [];
  const map = () => {
    const t = table(from.value), used = new Set();
    picks = texts.map(n => {
      // A text that is a column's name, or its first value, most likely stands for it.
      const s = n.text.trim().toLowerCase();
      const guess = t.cols.find((c, i) => !used.has(c) && (c.toLowerCase() === s || ('' + (t.first?.[i] ?? '')).toLowerCase() === s));
      if (guess) used.add(guess);
      return [n, el('select', {}, el('option', { value: '' }, 'Keep these words'), ...t.cols.map(c => el('option', { value: c, selected: c === guess }, 'Show ' + c)))];
    });
    list.replaceChildren(...picks.map(([n, s]) => el('label', { className: 'full' }, '“' + n.text.replace(/\s+/g, ' ').slice(0, 50) + '”', s)));
  };
  map();
  sheet('Repeat for each row', 'The selection becomes a card. It is drawn once for every row, with the values you pick here.', el('div', { className: 'fields' }, el('label', {}, 'Table', from), el('label', {}, 'Side by side', cols), el('label', { className: 'full' }, 'Name of the card', name)),
    texts.length ? el('h3', {}, 'What the texts show') : '', list,
    el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel'), el('button', { className: 'main', onclick: () => {
      const q = s => JSON.stringify(s), k = Math.max(1, Math.min(50, +cols.value || 1)), t = name.value.trim();
      if (!t) return name.focus();
      if (state.components.some(c => c.name === t)) return toast(`There is already a component named ${t}.`);
      const ok = attempt(() => E.text('@lua', [...picks.filter(p => p[1].value).map(([n, s]) => `doc.set(${n.id}, { text = ${q(`{{ ${dot('prop', s.value)} }}`)} })`),
        `local id = doc.component{ name = ${q(t)}, ids = { ${state.ids.join()} } }`, `doc.set(id, { each = ${q(`rows(${from.value})`)}, columns = ${k}, gap = 16, w = ${w * k + 16 * (k - 1)} })`].join('\n')));
      changed();
      if (ok != null) done();
    } }, 'Repeat')));
}
function componentSheet() {
  const name = el('input', { placeholder: 'Price card' }), used = JSON.stringify(state.ids.map(id => E.call('get', { id })));
  const own = state.settings.filter(s => new RegExp(`setting\\.${s.name}\\b`).test(used)).map(s => [s.name, el('input', { type: 'checkbox' }), s.label]);
  sheet('Make a component', 'The selection becomes a block you can add again and again. Give it the name of an existing component to replace that one everywhere.', el('label', {}, 'Name', name),
    own.length ? el('p', { className: 'hint' }, 'Settings used here. Tick the ones each copy should have for itself; the rest stay shared, like branding.') : el('p', { className: 'hint' }, 'Tip: link properties to settings first, and each copy can have its own values.'),
    ...own.map(([, c, l]) => el('label', { className: 'check' }, c, l)),
    el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel'), el('button', { className: 'main', onclick: () => { if (!name.value.trim()) return name.focus(); if (cmd('component', { name: name.value, own: own.filter(o => o[1].checked).map(o => o[0]) }) != null) done(); } }, 'Create')));
  name.focus();
}

function showProps(n) {
  const box = $('props');
  const key = JSON.stringify([n, state.count, state.settings, state.tables.map(t => [t.name, t.cols])]);
  // Leave the panel alone while its values are current, so focus isn't lost.
  if (key === propsKey && box.children.length) return;
  propsKey = key;
  const focus = document.activeElement?.dataset?.key, top = box.scrollTop;
  const set = (k, v) => cmd('set', { [k]: v });
  const LINKS = { number: 'number', maybe: 'number', check: 'toggle', color: 'color', paint: 'color', text: 'text', area: 'long', lines: 'long' };
  /** A property with its chain. Linked ones show where the value comes from. */
  const field = f => {
    const [k, name, type] = f, t = Array.isArray(type) ? 'choice' : LINKS[type], e = plain(f), now = n.bind?.[k];
    if (!t || k === 'show' || k === 'name' || k === 'locked' || k === 'input') return e;
    const b = el('button', { className: 'chain', title: now ? 'Linked to ' + now : 'Link to a setting' }, icon(ICONS.link));
    b.setAttribute('aria-label', now ? `${name}: linked to ${now}` : `Link ${name} to a setting`);
    b.setAttribute('aria-pressed', !!now);
    b.onclick = x => { x.preventDefault(); linkMenu(b, n, k, t, n[k] ?? EMPTY[t]); };
    const w = el('div', { className: 'field' + (e.classList.contains('full') ? ' full' : '') }, e, b);
    if (now) { w.classList.add('linked'); w.querySelectorAll('input, select, textarea, .color button').forEach(i => { i.disabled = true; }); w.append(el('small', {}, now)); }
    return w;
  };
  const plain = ([k, label, type, fullWidth, hint]) => {
    const v = n[k];
    if (Array.isArray(type)) {
      const s = el('select', { onchange: () => set(k, s.value) }, ...type.map(o => el('option', { value: o, selected: o === v }, o)));
      s.dataset.key = k;
      return el('label', {}, label, s);
    }
    if (type === 'check') {
      const c = el('input', { type: 'checkbox', checked: !!v, onchange: () => set(k, c.checked) });
      c.dataset.key = k;
      return el('label', { className: 'check' + (fullWidth ? ' full' : '') }, c, label);
    }
    if (type === 'color' || type === 'paint') {
      const none = v === 'none', c = el('input', { type: 'color', value: none ? '#ffffff' : v.slice(0, 7), onchange: () => set(k, c.value + (none ? '' : v.slice(7))) });
      c.setAttribute('aria-label', label);
      c.dataset.key = k;
      const off = type === 'paint' ? el('button', { onclick: () => set(k, none ? '#257de0' : 'none') }, 'None') : null;
      off?.setAttribute('aria-pressed', none);
      return el('div', {}, el('label', {}, label), el('div', { className: 'color' }, c, off));
    }
    if (type === 'table' || type === 'col' || type === 'mycol' || type === 'anycol') {
      const opts = type === 'table' ? state.tables.map(t => t.name) : type === 'col' ? table(n.data)?.cols ?? [] : type === 'mycol' ? ['', ...(table(n.data)?.cols ?? [])] : ['', ...new Set(state.tables.flatMap(t => t.cols))];
      if (!opts.includes(v)) opts.unshift(v);
      const s = el('select', { onchange: () => set(k, s.value) }, ...opts.map(o => el('option', { value: o, selected: o === v }, o || 'None')));
      s.dataset.key = k;
      return el('label', {}, label, s);
    }
    if (type === 'each') {
      // A plain table is a choice; anything cleverer stays editable as Lua.
      const names = state.tables.map(t => t.name), now = /^rows\((\w+)\)$/.exec(v)?.[1], own = v && !names.includes(now);
      const i = el('input', { value: v, placeholder: hint, hidden: !own, autocapitalize: 'off', spellcheck: false, onchange: () => set(k, i.value) });
      const s = el('select', { onchange: () => { if (s.value === '\n') { i.hidden = false; i.focus(); } else set(k, s.value && `rows(${s.value})`); } }, el('option', { value: '' }, 'Nothing, draw it once'), ...names.filter(ident).map(t => el('option', { value: t, selected: t === now }, t)), el('option', { value: '\n', selected: own }, 'Lua…'));
      i.dataset.key = k;
      return el('label', { className: 'full' }, label, s, i);
    }
    if (type === 'cols') {
      const all = table(n.data)?.cols ?? [], on = Array.isArray(v) ? v : [];
      const f = el('fieldset', { className: 'full' }, el('legend', {}, label));
      for (const c of all) {
        const b = el('input', { type: 'checkbox', checked: on.includes(c), onchange: () => set(k, b.checked ? [...on, c] : on.filter(x => x !== c)) });
        b.dataset.key = k + ':' + c;
        f.append(el('label', { className: 'check' }, b, c));
      }
      return f;
    }
    if (type === 'image') return el('div', { className: 'full' }, el('button', { onclick: () => window.pickFile('image/png,image/jpeg', async f => { const p = await picture(f); if (p) set('src', p.src); }) }, 'Replace picture'));
    if (type === 'area' || type === 'code' || type === 'lines') {
      const a = el('textarea', { value: type === 'lines' ? lines(v) : v, rows: type === 'code' ? 12 : 3, spellcheck: type === 'area', className: type === 'code' ? 'code' : '', onchange: () => set(k, type === 'lines' ? a.value.split('\n').map(s => s.trim()).filter(Boolean) : a.value) });
      a.dataset.key = k;
      if (type === 'area') return el('div', { className: 'full' }, el('label', {}, label, a), values(a, () => set(k, a.value)));
      return el('label', { className: 'full' }, label, a);
    }
    if (type === 'maybe') {
      const i = el('input', { type: 'number', step: 'any', value: v ?? '', onchange: () => set(k, i.value === '' ? '' : +i.value) });
      i.dataset.key = k;
      return el('label', {}, label, i);
    }
    const i = el('input', { type, value: type === 'number' ? +(+v || 0).toFixed(2) : v ?? '', step: 'any', placeholder: hint ?? '', autocomplete: 'off', autocapitalize: 'off', spellcheck: false, onchange: () => { if (type !== 'number') set(k, i.value); else if (i.value !== '') set(k, +i.value); } });
    if (k === 'opacity') i.value = +(n.opacity ?? 1).toFixed(2);
    i.dataset.key = k;
    return el('label', { className: fullWidth ? 'full' : '' }, label, i);
  };
  const many = state.count > 1;
  const align = el('div', { className: 'row full' }, ...['left', 'center', 'right', 'top', 'middle', 'bottom'].map(to => el('button', { onclick: () => cmd('align', { to }) }, to[0].toUpperCase() + to.slice(1))));
  const alignBox = [el('p', { className: 'hint full' }, many ? 'Align with each other' : 'Align on the page'), align];
  const list = !many ? [] : [['fill', 'Fill', 'paint'], ['stroke', 'Border', 'paint'], ['opacity', 'Opacity, 0 to 1', 'number']].map(field)
  const comp = !many && n.kind === 'component' ? state.components.find(c => c.name === n.use) : null;
  const own = comp?.settings.length ? comp.settings.map(s => control(s, n.props?.[s.name] ?? s.value, v => cmd('set', { props: { [s.name]: v } }))) : [];
  const section = (name, items, open = true) => { const d = el('details', { open: closed.has(name) ? false : opened.has(name) || open, ontoggle: () => { (d.open ? opened : closed).add(name); (d.open ? closed : opened).delete(name); } }, el('summary', {}, name), el('div', { className: 'fields' }, ...items)); return items.length ? d : ''; };
  const pick = (...ks) => COMMON.filter(f => ks.includes(f[0]) && !(n.kind === 'text' && f[0] === 'h')).map(field);
  box.replaceChildren(tabs(), el('h2', {}, many ? `${state.count} items` : comp ? n.use : label(n)),
    !many && n.shown === false ? el('p', { className: 'hint' }, 'Hidden right now by its condition.') : '',
    ...(many ? [el('div', { className: 'fields' }, ...list, ...alignBox)] : [
      section(comp ? 'This copy' : 'Element', [...own, ...FIELDS[n.kind].map(field)]),
      section('Position', [...pick('x', 'y', 'w', 'h', 'rot'), ...alignBox]),
      section('Look', pick('opacity', ...(['rect', 'ellipse', 'image', 'component'].includes(n.kind) ? ['shadow'] : []), ...(['rect', 'ellipse', 'line', 'path'].includes(n.kind) ? ['dash'] : []))),
      section('Behaviour', pick('name', 'on', 'show', 'link', 'every', 'repeat', 'locked'), false)]));
  box.scrollTop = top;
  if (focus) box.querySelector(`[data-key="${CSS.escape(focus)}"]`)?.focus({ preventScroll: true });
}

// ---- typing on the canvas

function editText() {
  changed();
  const n = state.nodes[0];
  if (!n || n.kind !== 'text' || editing) return;
  const t = el('textarea', { id: 'editor', value: n.text, spellcheck: false });
  t.setAttribute('aria-label', 'Text');
  const face = (['sans', 'serif', 'mono'].indexOf(n.font) * 2) + +n.bold;
  Object.assign(t.style, { font: `${n.italic ? 'italic ' : ''}${n.size}px lila${face}, ${FAMILY[face]}`, lineHeight: 1.3, color: n.fill, textAlign: n.align });
  editing = { t, n };
  propsOpen = false;
  t.oninput = () => { t.style.height = 0; t.style.height = t.scrollHeight + 'px'; placeEditor(); };
  t.onblur = finishText;
  t.onkeydown = e => { e.stopPropagation(); if (e.key === 'Escape') t.blur(); };
  stage.append(t);
  send(10, n.id);
  placeEditor();
  t.oninput();
  t.focus({ preventScroll: true });
  t.select();
  changed();
}
function placeEditor() {
  const { t, n } = editing, v = E.call('@state').view, z = v.zoom / dpr;
  t.style.width = n.w + 'px';
  // The box turns about its center, which moves as the text grows.
  const h = t.offsetHeight || n.h, a = (n.rot || 0) * Math.PI / 180, cos = Math.cos(a), sin = Math.sin(a);
  const cx = n.x + n.w / 2, cy = n.y + h / 2;
  const x = cx + (-n.w / 2 * cos + h / 2 * sin), y = cy + (-n.w / 2 * sin - h / 2 * cos);
  t.style.transform = `translate(${v.x / dpr + x * z}px,${v.y / dpr + y * z}px) scale(${z}) rotate(${n.rot || 0}deg)`;
}
function finishText() {
  if (!editing) return;
  const { t, n } = editing;
  editing = null;
  t.onblur = null;
  t.remove();
  send(10, 0);
  if (!t.value.trim()) cmd('delete', { id: n.id });
  else if (t.value !== n.text) cmd('set', { id: n.id, text: t.value });
  changed();
}

// ---- pointers on the canvas

const at = e => { const r = overlay.getBoundingClientRect(); return [(e.clientX - r.left) * dpr, (e.clientY - r.top) * dpr]; };
const mods = e => (e.shiftKey ? 1 : 0) | (e.pointerType === 'touch' ? 2 : 0) | (e.altKey ? 4 : 0);
let glide = 0, trail = [];
/** Keep scrolling a little after a flick. */
function coast() {
  const a = trail[0], b = trail.at(-1);
  if (!a || b.t - a.t < 10 || performance.now() - b.t > 60) return;
  let vx = (b.p[0] - a.p[0]) / (b.t - a.t), vy = (b.p[1] - a.p[1]) / (b.t - a.t), last = performance.now();
  const go = now => {
    const dt = Math.min(40, now - last);
    last = now;
    send(4, vx * dt, vy * dt);
    const k = Math.exp(-dt / 325);
    vx *= k;
    vy *= k;
    glide = Math.hypot(vx, vy) > .03 ? requestAnimationFrame(go) : 0;
  };
  glide = requestAnimationFrame(go);
}
const fingers = new Map();
let pinch = null, slider = null, started = null, panning = false;

overlay.addEventListener('pointerdown', e => {
  closePop();
  cancelAnimationFrame(glide);
  trail = [];
  if (editing) { finishText(); if (e.pointerType === 'touch') return; }
  if (document.activeElement !== overlay) document.activeElement?.blur?.();
  overlay.focus({ preventScroll: true });
  if (e.button === 2) return;
  attempt(() => overlay.setPointerCapture(e.pointerId));
  const p = at(e);
  fingers.set(e.pointerId, p);
  if (fingers.size === 2) {
    // A second finger turns a drag into a pinch.
    send(3);
    slider = started = null;
    const [a, b] = [...fingers.values()];
    pinch = { d: Math.hypot(a[0] - b[0], a[1] - b[1]), m: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2] };
    return;
  }
  if (fingers.size > 2) return;
  started = { p, moved: false };
  if (viewing) {
    const h = E.call('@tip', p);
    if (h.input?.control === 'slider') { slider = h; slide(p); return; }
  }
  if (e.button === 1) { send(7, 1); panning = true; }
  send(0, ...p, mods(e));
});
overlay.addEventListener('pointermove', e => {
  const p = at(e);
  if (!fingers.has(e.pointerId)) { if (viewing && e.pointerType === 'mouse') hover(p); return; }
  fingers.set(e.pointerId, p);
  if (pinch) {
    if (fingers.size < 2) return;
    const [a, b] = [...fingers.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]), m = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    send(4, m[0] - pinch.m[0], m[1] - pinch.m[1]);
    if (pinch.d > 1 && d > 1) send(5, ...m, d / pinch.d);
    pinch = { d, m };
    return;
  }
  if (!started) return;
  if (Math.hypot(p[0] - started.p[0], p[1] - started.p[1]) > 6 * dpr) started.moved = true;
  if (slider) return slide(p);
  if (viewing) { trail.push({ p, t: performance.now() }); while (trail.length > 1 && performance.now() - trail[0].t > 90) trail.shift(); $('tip').hidden = true; }
  send(1, ...p, mods(e));
});
function lift(e) {
  if (!fingers.delete(e.pointerId)) return;
  if (pinch) { if (!fingers.size) pinch = null; return; }
  if (!started) return;
  const p = at(e), tap = !started.moved;
  started = null;
  if (slider) { slider = null; changed(); return; }
  if (e.type === 'pointercancel') send(3); else send(2, ...p, mods(e));
  if (panning) { panning = false; send(7, 0); }
  if (viewing && !tap && e.pointerType === 'touch') coast();
  if (viewing && tap && e.type !== 'pointercancel') press(p); else if (!editing) changed();
}
overlay.addEventListener('pointerup', lift);
overlay.addEventListener('pointercancel', lift);
overlay.addEventListener('pointerleave', () => { $('tip').hidden = true; });
overlay.addEventListener('contextmenu', e => e.preventDefault());
overlay.addEventListener('wheel', e => {
  e.preventDefault();
  $('tip').hidden = true;
  const k = e.deltaMode ? 24 : 1;
  if (e.ctrlKey || e.metaKey) send(5, ...at(e), Math.exp(-e.deltaY * k * .008));
  else if (e.shiftKey && !e.deltaX) send(4, -e.deltaY * k * dpr, 0);
  else send(4, -e.deltaX * k * dpr, -e.deltaY * k * dpr);
  if (editing) placeEditor();
}, { passive: false });

// ---- view mode: hover values, filters, controls

function hover(p) {
  const h = E.call('@tip', p);
  overlay.style.cursor = h.input || h.link || h.column ? 'pointer' : '';
  showTip(h.text, p);
}
function showTip(text, p) {
  const t = $('tip');
  t.hidden = !text;
  if (!text) return;
  t.textContent = text;
  const x = p[0] / dpr, y = p[1] / dpr;
  t.style.left = Math.max(4, Math.min(x + 12, stage.clientWidth - t.offsetWidth - 4)) + 'px';
  t.style.top = (y - t.offsetHeight - 12 < 0 ? y + 18 : y - t.offsetHeight - 12) + 'px';
}
function slide(p) {
  const { x, w, min, max, size, input: name } = slider.input, v = E.call('@state').view, r = size * .55;
  const k = Math.max(0, Math.min(1, ((p[0] - v.x) / v.zoom - x - r) / (w - 2 * r)));
  const step = max - min >= 5 ? 1 : (max - min) / 100;
  attempt(() => E.call('input', { name, value: +(min + Math.round(k * (max - min) / step) * step).toFixed(4) }));
  repaint(3);
}
function press(p) {
  const h = E.call('@tip', p), i = h.input;
  // Beside the script, a tap shows the lines that make what was tapped. Choices still work.
  if (mode === 'script') {
    if (h.line) { code.go(h.line, true); outline([h.on_id]); } else { code.go(0, true); outline([]); }
    if (!i && !h.column) return showTip(h.text, p);
  }
  if (mode === 'fill' && !i && !h.link && h.on_id) {
    // An element that someone put in opens in the form.
    const at = state.placed?.placed?.find(p => p[0] === h.on_id);
    if (at) { showItem(at[1], at[2] - 1); propsOpen = true; propsKey = ''; changed(); requestAnimationFrame(() => $('props').querySelector('.item.on')?.scrollIntoView({ block: 'nearest', behavior: 'smooth' })); return; }
  }
  if (mode === 'fill' && !i && !h.link) { picked = h.component ?? null; if (picked && !wide.matches) propsOpen = true; }
  if (i) {
    const set = value => { closePop(); cmd('input', { name: i.input, value }); };
    if (i.control === 'toggle') return set(h.value !== true);
    const v = E.call('@state').view, r = overlay.getBoundingClientRect();
    const spot = [r.left + (v.x + i.x * v.zoom) / dpr, r.top + (v.y + (i.y + i.h) * v.zoom) / dpr];
    if (i.control === 'select') {
      const all = i.column ? ['', ...h.choices] : h.choices;
      return pop(spot, all.map(c => [c === '' ? 'All' : '' + c, () => set(c), c === h.value]));
    }
    const t = el('input', { value: h.value ?? '', onchange: () => set(t.value), onkeydown: e => { if (e.key === 'Enter') t.blur(); } });
    t.setAttribute('aria-label', i.label || i.input);
    pop(spot, [t]);
    return t.focus();
  }
  const act = /^input\.\w+=/.test(h.link ?? '') && h.link.slice(6).split(/&(?=\w+=)/).map(s => [s.slice(0, s.indexOf('=')), s.slice(s.indexOf('=') + 1)]);
  if (act) { for (const [name, v] of act) cmd('input', { name, value: v === 'true' ? true : v === 'false' ? false : v !== '' && !isNaN(v) ? +v : v }); return; }
  const at = /^#(\d+)(?::(\d+))?$/.exec(h.link ?? '');
  if (at) { turn(at[1] - 1); if (at[2] && viewing) { send(14, +at[2], 0, 0); changed(); } return; }
  if (h.link) return void el('a', { href: h.link, target: '_blank', rel: 'noopener noreferrer' }).click();
  if (h.column) cmd('filter', h.on ? { column: h.column } : { column: h.column, value: h.value });
  changed();
  showTip(h.text, p);
  if (h.text) { clearTimeout(press.t); press.t = setTimeout(() => { $('tip').hidden = true; }, 2500); }
}

/** A small menu. Items are [label, action, checked, note], '-', or elements. */
function pop([x, y], items, right) {
  const box = $('pop');
  box.replaceChildren(...items.filter(Boolean).map(i => {
    if (i === '-') return el('hr');
    if (i instanceof Node) return i;
    const b = el('button', { onclick: () => { closePop(); i[1](); } }, i[0], i[3] ? el('small', {}, i[3]) : null);
    b.setAttribute('role', i[2] == null ? 'menuitem' : 'menuitemradio');
    if (i[2] != null) b.setAttribute('aria-checked', i[2]);
    return b;
  }));
  box.setAttribute('role', 'menu');
  box.hidden = false;
  box.style.left = Math.max(8, Math.min(right ? x - box.offsetWidth : x, innerWidth - box.offsetWidth - 8)) + 'px';
  box.style.top = Math.max(8, Math.min(y + 4, innerHeight - box.offsetHeight - 8)) + 'px';
  box.querySelector('[aria-checked=true], button')?.focus();
}
const closePop = () => { $('pop').hidden = true; };
addEventListener('pointerdown', e => { if (!$('pop').hidden && !$('pop').contains(e.target)) closePop(); }, true);

// ---- the toolbar: tap to add, or drag onto the page

const TOOLS = [['select', 'Select', 0], ['hand', 'Pan', 1], ['text', 'Text'], ['chart', 'Chart'], ['table', 'Table'], ['input', 'Input'], ['image', 'Picture'], ['rect', 'Box', 2], ['ellipse', 'Ellipse', 3], ['line', 'Line', 4], ['pen', 'Draw', 5], ['custom', 'Lua'], ['html', 'HTML'], ['video', 'Video']];
const SIZE = { text: [240, 31], chart: [360, 240], table: [480, 300], input: [180, 52], rect: [160, 100], ellipse: [120, 120], custom: [240, 140], html: [360, 200], video: [480, 270], line: [160, 0] };

function place(kind, p) {
  if (kind === 'image') { place.at = p; return pick('image/png,image/jpeg', f => addPicture(f, p)); }
  const v = E.call('@state').view, [w, h] = SIZE[kind];
  const x = Math.round((p[0] - v.x) / v.zoom - w / 2), y = Math.round((p[1] - v.y) / v.zoom - h / 2);
  // Adding something ends whatever drawing tool was on.
  send(7, 0);
  const id = cmd('add', { kind, x, y, w, h });
  if (id == null) return;
  cmd('select', { id });
  if (kind === 'text') editText();
}
/** Where to put a tapped element: the free spot nearest the middle of the view, or the middle. */
function freeSpot(kind) {
  const mid = [scene.width / 2, scene.height / 2];
  if (kind === 'image' || state.total > 3000) return mid;
  const v = E.call('@state').view, p = state.page, [w, h] = SIZE[kind], gap = 12, step = 16;
  const taken = E.call('list').nodes.map(n => [n.x - gap, n.y - gap, n.x + n.w + gap, n.y + n.h + gap]);
  const c = [(mid[0] - v.x) / v.zoom, (mid[1] - v.y) / v.zoom], half = [mid[0] / v.zoom, mid[1] / v.zoom];
  const i = Math.max(0, Math.min(p.count - 1, Math.floor(c[1] / (p.h + 40)))), top = i * (p.h + 40);
  let best = null, far = Infinity;
  for (let y = top + 24; y + h <= top + p.h - 24; y += step) for (let x = 24; x + w <= p.w - 24; x += step) {
    const dx = Math.abs(x + w / 2 - c[0]), dy = Math.abs(y + h / 2 - c[1]);
    if (dx + w / 2 > half[0] || dy + h / 2 > half[1] || dx + dy >= far) continue;
    if (taken.some(t => x < t[2] && x + w > t[0] && y < t[3] && y + h > t[1])) continue;
    far = dx + dy;
    best = [x + w / 2, y + h / 2];
  }
  return best ? [best[0] * v.zoom + v.x, best[1] * v.zoom + v.y] : mid;
}
for (const [kind, label, tool] of TOOLS) {
  const b = el('button', {}, icon(ICONS[kind]), label);
  if (tool != null) b.dataset.tool = tool;
  let drag = null;
  b.addEventListener('pointerdown', e => {
    if (tool === 0 || tool === 1 || tool === 5) return;
    drag = { x: e.clientX, y: e.clientY, ghost: null };
    // Mice drag any way; fingers scroll the bar sideways and drag upwards.
    if (e.pointerType === 'mouse') e.preventDefault();
    attempt(() => b.setPointerCapture(e.pointerId));
  });
  b.addEventListener('pointermove', e => {
    if (!drag) return;
    if (!drag.ghost && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 10) { drag.ghost = el('div', { id: 'ghost' }, icon(ICONS[kind])); document.body.append(drag.ghost); }
    if (drag.ghost) Object.assign(drag.ghost.style, { left: e.clientX + 'px', top: e.clientY + 'px' });
  });
  const end = e => {
    const d = drag;
    drag = null;
    if (!d?.ghost) return;
    d.ghost.remove();
    b.dragged = true;
    setTimeout(() => { b.dragged = false; }, 50);
    const r = overlay.getBoundingClientRect();
    if (e.type === 'pointerup' && e.clientX > r.left && e.clientX < r.right && e.clientY > r.top && e.clientY < r.bottom) place(kind, at(e));
  };
  b.addEventListener('pointerup', end);
  b.addEventListener('pointercancel', end);
  b.addEventListener('click', () => {
    if (b.dragged) return;
    if (tool != null) { send(7, tool); return changed(); }
    finishText();
    place(kind, freeSpot(kind));
  });
  $('tools').append(b);
}

// ---- files

let saver = null;
window.claude?.use?.('downloads').then(d => { saver = d; });

window.pickFile = pick;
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
function pick(accept, use, all) {
  const f = $('file');
  f.multiple = !!all;
  f.accept = accept;
  f.value = '';
  f.onchange = () => { if (f.files[0]) use(all ? [...f.files] : f.files[0]); };
  f.click();
}
/** Read a picture file, no larger than it needs to be. */
async function picture(file) {
  try {
    const bmp = await createImageBitmap(file), k = Math.min(1, 2000 / Math.max(bmp.width, bmp.height));
    const c = el('canvas', { width: Math.max(1, bmp.width * k | 0), height: Math.max(1, bmp.height * k | 0) }), x = c.getContext('2d');
    x.drawImage(bmp, 0, 0, c.width, c.height);
    // Photos stay small as JPEG. Anything see-through has to be PNG.
    const px = file.type === 'image/png' ? x.getImageData(0, 0, c.width, c.height).data : [];
    let clear = false;
    for (let i = 3; i < px.length; i += 4) if (px[i] < 255) { clear = true; break; }
    const src = clear ? c.toDataURL('image/png') : c.toDataURL('image/jpeg', .88);
    return { src, w: c.width, h: c.height };
  } catch { toast(`${file.name} isn't a picture this browser can read.`); }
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
/** A name Lua can use: "Mūsų komanda" becomes musu_komanda. */
const slug = s => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[^A-Za-z0-9]+/g, '_').replace(/^_+|_+$/g, '').replace(/^\d/, 'n$&').toLowerCase();
const tableName = s => slug(s.replace(/\.(csv|tsv|json|txt)$/i, '')) || 'data';
/** Text of a file, also from spreadsheets that don't write UTF-8. */
async function textOf(f) {
  const b = new Uint8Array(await f.arrayBuffer());
  if (b[0] === 0xff && b[1] === 0xfe) return new TextDecoder('utf-16le').decode(b);
  try { return new TextDecoder('utf-8', { fatal: true }).decode(b); } catch {}
  const by = { lt: 1257, lv: 1257, et: 1257, pl: 1250, cs: 1250, sk: 1250, hu: 1250, sl: 1250, hr: 1250, ro: 1250, ru: 1251, uk: 1251, bg: 1251, el: 1253, tr: 1254 };
  return new TextDecoder('windows-' + ((navigator.languages ?? [navigator.language]).map(l => by[l.slice(0, 2)]).find(Boolean) ?? 1252)).decode(b);
}
const added = (name, r) => toast(`Added table "${name}" with ${r.rows} row${r.rows === 1 ? '' : 's'}.${r.notes ? ' ' + r.notes[0].toUpperCase() + r.notes.slice(1) + '.' : ''}`);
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
const sendPayload = value => { const ok = attempt(() => { E.call('payload', { value }); return true; }); changed(); return ok; };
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
function download(data, name, type) {
  // Inside claude.ai, saving a file goes through the app.
  if (saver) return void saver.save({ filename: name, data: new Blob([data], { type }) }).catch(e => toast(e.message || 'The file was not saved.'));
  const url = URL.createObjectURL(new Blob([data], { type }));
  el('a', { href: url, download: name }).click();
  setTimeout(() => URL.revokeObjectURL(url), 60000);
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

function sheet(title, hint, ...body) {
  const d = $('sheet');
  d.dataset.kind = sheet.kind ?? '';
  sheet.kind = '';
  // Always in reach, however long it is: closing it, or one step back.
  const back = sheet.back, x = el('button', { type: 'button', className: 'icon', ariaLabel: back ? 'Back' : 'Close', onclick: () => back ? back() : done() }, icon(ICONS[back ? 'prev' : 'close']));
  sheet.back = null;
  d.oncancel = e => { if (back) { e.preventDefault(); back(); } };
  d.replaceChildren(el('header', {}, el('h2', {}, title), x), hint ? el('p', { className: 'hint' }, hint) : '', ...body);
  if (!d.open) d.showModal();
  // Ready to type with a keyboard. On a phone the keys would cover what there is to read.
  const first = matchMedia('(pointer: coarse)').matches ? null : d.querySelector(':scope > :not(header) :is(input, select, textarea, button), :scope > :is(input, button)'), name = d.querySelector('h2');
  name.tabIndex = -1;
  (first ?? name).focus({ preventScroll: true });
  d.scrollTop = 0;
  return d;
}
const done = () => $('sheet').close();

function dataSheet() {
  const csv = el('textarea', { className: 'code', rows: 8, placeholder: 'month,amount\nJan,120\nFeb,90' });
  csv.setAttribute('aria-label', 'CSV data');
  const name = el('input', { placeholder: 'sales', autocapitalize: 'off', autocomplete: 'off' });
  const HINTS = { csv: ['Paste CSV, or cells copied from a spreadsheet', 'month,amount\nJan,120\nFeb,90'], lua: ['Lua that returns rows, made from other tables', "return pivot(sales, 'region', 'month', 'amount')"], url: ['Address of a CSV or JSON file', 'https://example.com/data.csv'], payload: ['JSON of any shape, read as payload.customer.name', '{ "customer": { "name": "Rasa" }, "items": [ { "name": "Lamp", "score": 8 } ] }'] };
  const every = el('input', { type: 'number', min: 0, value: 60 }), often = el('label', { hidden: true }, 'Reload every … seconds (0 = once)', every), what = el('span');
  const kind = el('select', { onchange: () => { [what.textContent, csv.placeholder] = HINTS[kind.value]; often.hidden = kind.value !== 'url'; name.disabled = kind.value === 'payload'; if (kind.value === 'payload' && !csv.value.trim() && state.payload) csv.value = JSON.stringify(E.call('payload', {}), null, 1); } }, el('option', { value: 'csv' }, 'Paste data'), el('option', { value: 'url' }, 'Load from an address'), el('option', { value: 'lua' }, 'Compute in Lua'), el('option', { value: 'payload' }, 'One JSON payload'));
  kind.onchange();
  const list = el('div', { className: 'tables' }, ...state.tables.map(t => el('div', {}, el('span', {}, el('b', {}, t.name), el('p', { className: 'hint' }, t.error || `${t.rows} rows: ${t.cols.join(', ')}${t.lua ? '. Computed in Lua' : t.url ? `. Loads from ${t.url}` : ''}`)),
    t.lua ? el('button', { onclick: () => { kind.value = 'lua'; name.value = t.name; csv.value = t.lua; kind.onchange(); } }, 'Edit') : null,
    el('button', { className: 'bad', onclick: () => { cmd('data', { name: t.name, remove: true }); dataSheet(); } }, 'Remove'))));
  if (state.payload) list.prepend(el('div', {}, el('span', {}, el('b', {}, 'payload'), el('p', { className: 'hint' }, state.payload.map(p => p[0]).slice(0, 12).join(', '))), el('button', { onclick: () => { csv.value = ''; kind.value = 'payload'; kind.onchange(); } }, 'Edit'), el('button', { className: 'bad', onclick: () => { cmd('payload', { remove: true }); dataSheet(); } }, 'Remove')));
  sheet.kind = 'data';
  sheet('Data', 'Charts, tables and live text read these. A table with a name already in use is replaced.', list,
    el('div', { className: 'fields' }, el('label', {}, 'Table name', name), el('label', {}, 'Source', kind), often), el('label', {}, what, csv),
    el('div', { className: 'row' }, 
      el('button', { onclick: () => pick('.csv,.tsv,.json,text/csv', async f => { await takeFile(f); dataSheet(); }) }, 'Choose file'),
      el('button', { className: 'main', onclick: () => { if (!csv.value.trim()) return csv.focus(); if (kind.value === 'payload') { if (sendPayload(csv.value)) dataSheet(); return; } const v = csv.value, k = kind.value, a = { name: k === 'lua' ? name.value || 'computed' : tableName(name.value || 'data') }; a[k] = k === 'url' ? v.trim() : v; if (k === 'url') a.every = +every.value; const r = attempt(() => E.call('data', a) ?? {}); changed(); if (r) { if (r.notes) added(a.name, r); dataSheet(); if (k === 'url') watchData(true); } } }, 'Add table')));
}
let script = `-- Every command is doc.<name>{...}. One run is one undo step.
for i = 0, 11 do
  local a = i / 12 * 2 * math.pi
  doc.ellipse{ x = 380 + 90 * math.cos(a), y = 300 + 90 * math.sin(a),
    w = 34, h = 34, fill = "#257de0", opacity = 0.3 + i / 18 }
end`;
function luaSheet() {
  const code = el('textarea', { className: 'code', rows: 14, value: script, spellcheck: false, autocapitalize: 'off', oninput: () => { script = code.value; } });
  code.setAttribute('aria-label', 'Lua script');
  const out = el('pre', { hidden: true });
  const say = (s, bad) => { out.hidden = !s; out.textContent = s; out.className = bad ? 'bad' : ''; };
  const run = () => { try { say(E.text('@lua', code.value) || 'Done.'); } catch (e) { say(e.message, true); } changed(); };
  code.onkeydown = e => { if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') run(); };
  sheet('Lua script', 'Changes the document. If it fails, nothing changes.', code, out,
    el('div', { className: 'row' }, el('button', { className: 'main', onclick: run }, 'Run')));
}
const PAPER = { 'A4 portrait': [794, 1123], 'A4 landscape': [1123, 794], 'Screen 16:9': [1280, 720], 'Phone': [390, 844], 'Square': [1080, 1080], 'Letter': [816, 1056] };
/** Every rule of a language is configuration: names, order, signs, plurals. */
function languageSheet(code) {
  const all = E.call('language', { code }), box = el('textarea', { className: 'code', rows: 16, spellcheck: false, autocapitalize: 'off', value: JSON.stringify(all, null, 1) });
  box.setAttribute('aria-label', 'Language configuration');
  const out = el('pre', { hidden: true, className: 'bad' });
  sheet(all.name, 'How this document writes numbers, dates, money and built-in words. Change the code and name to add another language. Only what differs is saved.', box, out,
    el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel'), el('button', { className: 'main', onclick: () => {
      try { const j = JSON.parse(box.value); if (j.code !== code) j.like ??= code; E.call('language', j); done(); if (j.code !== code) cmd('page', { lang: j.code }); } catch (e) { out.hidden = false; out.textContent = e.message; }
      changed();
    } }, 'Apply')));
}
function pageSheet() {
  // While viewing, the page may be rearranged for a phone. This is about the design.
  if (viewing) setMode('edit');
  const p = state.page, w = el('input', { type: 'number', value: p.w }), h = el('input', { type: 'number', value: p.h }), n = el('input', { type: 'number', min: 1, value: p.count });
  const c = el('input', { type: 'color', value: p.color === 'none' ? '#ffffff' : p.color.slice(0, 7) });
  const one = el('input', { type: 'checkbox', checked: p.single }), fixed = el('input', { type: 'checkbox', checked: p.fixed });
  // A document can also look its language up, such as in payload.language.
  const own = p.lang && !state.langs.some(l => l[0] === p.lang), lang = el('select', {}, ...state.langs.map(([v, t]) => el('option', { value: v, selected: v === (p.lang || 'en') }, t)), ...(own ? [el('option', { value: p.lang, selected: true }, p.lang)] : []), el('option', { value: 'payload.language or en' }, 'From the payload: payload.language'), el('option', { value: 'input.language or en' }, 'From an input named language'));
  const flow = el('select', {}, ...[['off', 'Everything stays in place'], ['pages', 'Move the rest down, on to new pages'], ['taller', 'Move the rest down, make the page taller']].map(([v, t]) => el('option', { value: v, selected: v === p.flow }, t)));
  const s = el('select', { onchange: () => { if (PAPER[s.value]) [w.value, h.value] = PAPER[s.value]; } }, el('option', {}, 'Custom'), ...Object.entries(PAPER).map(([k, [a, b]]) => el('option', { selected: a === p.w && b === p.h }, k)));
  const edit = el('button', { onclick: () => languageSheet(state.langs.some(l => l[0] === lang.value) ? lang.value : 'en') }, 'Change how it is written');
  sheet('Pages', 'All pages share one size, in pixels. 96 px is one inch.', el('div', { className: 'fields' }, el('label', { className: 'full' }, 'Size', s), el('label', {}, 'Width', w), el('label', {}, 'Height', h), el('label', {}, 'Pages', n), el('label', {}, 'Color', c), el('label', { className: 'full' }, 'When text, tables or repeated blocks grow (seen in View and exports)', flow), el('label', { className: 'full' }, 'Language of numbers, dates and sorting', lang), el('div', { className: 'full' }, edit), el('label', { className: 'check full' }, one, 'Show one page at a time, like a website'), el('label', { className: 'check full' }, fixed, 'On phones keep the layout, don\'t rearrange it')),
    el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel'), el('button', { className: 'main', onclick: () => { done(); cmd('page', { w: +w.value, h: +h.value, count: +n.value, color: c.value, single: one.checked, fixed: fixed.checked, flow: flow.value, lang: lang.value }); fit(); } }, 'Apply')));
}
/** Another document takes the place on the screen. The one before it stays on the list. */
async function replaceDoc(what, go) {
  if (!guest && !shared) await shelf.save().catch(() => {});
  shelf.leave();
  go();
}
const save = () => {
  download(E.text('@save'), fileName('.lua'), 'text/x-lua');
};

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
const BLANK = 'page{ size = "A4", title = "Untitled" }\n\nheading("Hello")\ntext("Write here. **Guide** has every word, with examples to put in.")\n';
const EXAMPLES = [['examples/narrative.lua', 'Report in sentences', 'Scores choose the words, in two languages. Another person, and pages end elsewhere'], ['examples/teashop.lua', 'Sales dashboard with ECharts', 'Rings, flows and a calendar. Press a city and all follow'], ['examples/hiring.lua', 'Hiring report with ECharts', 'Three pages for paper, charts stay sharp'], ['examples/atlas.lua', 'Drawings with D3', 'Chords, circles and ridges of your own'],
  ['examples/paper.lua', 'Annual programme on paper', 'Merged cells, and rules for where pages end'], ['examples/audiences.lua', 'One assessment, three reports', 'For the candidate, the manager and the interviewer, in two languages'], ['examples/trips.lua', 'Trips in three languages', 'Components and words from a shared brand kit'], ['examples/brand.lua', 'Brand kit', 'Components that other documents use'], ['examples/shortlist.lua', 'Shortlist', 'Weigh the skills, and the ranking follows'], ['examples/board.lua', 'Monthly review', 'Trends, steps to profit, sentences that write themselves'], ['examples/web.lua', 'Web page with your own CSS', 'HTML, CSS and scripts, filled in by Lua'], ['examples/script.lua', 'Sales, as a script', 'Start here: settings, cards, loops'], ['examples/talent.lua', 'Assessment report', 'Scores against a norm, strengths, interview questions'], ['examples/insights.lua', 'Assessment insights', 'Nine-box grid, heat map, funnel, by department'], ['examples/offer.lua', 'Offer from a payload', 'Totals, two languages, a discount rule'], ['examples/studio.lua', 'Dance studio website', 'Cards from data, a filter, one tall page'], ['examples/pulse.lua', 'Support dashboard', 'The script follows a slider'], ['sample.lua', 'Sales report', 'Filters, live text, a goal slider'], ['examples/finance.lua', 'Annual results', 'Four pages, pivot table, contents'], ['examples/operations.lua', 'Deliveries dashboard', 'Heat map, targets, worst days'],
  ['examples/invoice.lua', 'Invoice', 'Adds up lines and VAT'], ['examples/languages.lua', 'Invoice in six languages', 'Words, dates and money follow the customer'], ['examples/website.lua', 'Pottery website', 'Menu, pages, price calculator'], ['examples/template.lua', 'Price sheet template', 'Branding settings, reusable cards'], ['examples/project.lua', 'Project plan', 'Gantt chart, dates, tabs'], ['examples/explorer.lua', 'Café explorer', 'Tap to drill down'], ['examples/loan.lua', 'Loan calculator', 'Sliders and a full schedule'], ['examples/certificate.lua', 'Certificates', 'One page for each person'], ['examples/shop.lua', 'Bookshop website', 'Loops, menu, categories'], ['examples/letters.lua', 'Letters', 'Text with loops and conditions'], ['examples/inspection.lua', 'Inspection report', 'Grows on to new pages'], ['examples/branches.lua', 'Library branches', 'A panel for each branch'], ['examples/slides.lua', 'Talk with slides', 'Live charts, Present mode'], ['examples/lesson.lua', 'Lesson', 'HTML, a live experiment, a video'], ['examples/assessment.lua', 'Assessment report', 'Competencies, tests, interview questions'], ['examples/feedback360.lua', '360° feedback', 'Radar, gaps, comments'], ['examples/newsletter.lua', 'Newsletter to assemble', 'Others search for elements and fill them in, in Customize'], ['examples/drivers.lua', 'Motivation report, 11 pages', 'Cover, summary, a ruled table for each driver'], ['examples/motivation.lua', 'Motivation report', 'Top 3 and lowest 5 from a payload'], ['examples/leadership.lua', 'Leadership style', 'Nine-square map from a payload'], ['examples/workstyle.lua', 'Work style summary', 'Statements chosen by score'], ['examples/factsheet.lua', 'Fund factsheet', 'Returns and risk from monthly prices']];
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
const PROBLEMS = { overlap: 'Words overlap', covered: 'Hidden behind something', 'cut off': 'Runs off the page', tiny: 'Too small to read', faint: 'Hard to tell from its background', 'missing letter': 'The PDF font lacks a letter', 'not understood': 'Kept in the file, but not used', 'not in the payload': 'The payload has no such field', 'not translated': 'No translation for this language', error: 'Error' };
/** What a reader would stumble over, on the page, on a phone and on paper. */
function checkSheet() {
  const found = cmd('check') ?? [];
  const show = p => {
    done();
    if (state.script) { setMode('script'); const l = state.lines.find(l => l[0] === p.id)?.[1]; if (l) code.go(l); return; }
    setMode('edit');
    requestAnimationFrame(() => {
      // Copies on a phone or on later sheets go by numbers of their own.
      const own = p.id && attempt(() => E.call('get', { id: p.id }));
      if (!own) return;
      cmd('select', { ids: [p.id] });
      send(9, Math.max(0, Math.floor(own.y / (state.page.h + 40))), 10 * dpr, 1);
      changed();
    });
  };
  sheet('Check layout', found.length ? 'What a reader could stumble over. Tap one to go there.' : 'All good: no words overlap, are cut off, hidden or too small, on the page, on a phone or in the PDF.',
    el('div', { className: 'cards' }, ...found.map(p => el('button', { onclick: () => show(p) },
      el('b', {}, PROBLEMS[p.problem] ?? p.problem), el('small', {}, `${p.in === 'phone' ? 'On a phone' : (p.in === 'paper' ? 'PDF page ' : 'Page ') + p.page}: ${p.text.slice(0, 120)}`)))));
}
function eachSheet() {
  const cols = [...new Set(state.tables.filter(t => !t.lua).flatMap(t => t.cols))];
  if (!cols.length) return toast('Add a data table first.');
  const s = el('select', {}, ...cols.map(c => el('option', {}, c)));
  sheet('A PDF for each value', 'Prints the document once for every value of a column, filtered to it. For example, one report per region, or one statement per customer.', el('label', {}, 'Column', s),
    el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel'), el('button', { className: 'main', onclick: () => { done(); exportPdf(s.value); } }, 'Export')));
}
function shareSheet() {
  const base = location.origin + location.pathname, u = el('input', { placeholder: 'https://raw.githubusercontent.com/you/repo/main/report.lua', autocapitalize: 'off', spellcheck: false }), out = el('pre', { hidden: true });
  const how = el('select', { onchange: () => make() }, el('option', { value: '' }, 'Read it'), el('option', { value: '&customize' }, 'Fill in the exposed settings'));
  const make = () => { const v = u.value.trim(); out.hidden = !v; out.textContent = v ? `${base}?open=${encodeURIComponent(v)}${how.value}` : ''; };
  u.oninput = make;
  sheet('Share or publish', 'Save the document, put the .lua file anywhere public, such as a GitHub repository, and paste its address here. The link opens it ready to read, as a report or a website. Anyone with the link can see the document and its data.',
    el('label', {}, 'Address of the .lua file', u), el('label', {}, 'People can', how), out,
    el('div', { className: 'row' }, el('button', { onclick: save }, 'Save the file'), el('button', { className: 'main', onclick: async () => { if (!out.textContent) return u.focus(); try { await navigator.clipboard.writeText(out.textContent); toast('Link copied.'); } catch { toast('Select the link and copy it.'); } } }, 'Copy link')));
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
        if (!editing) changed();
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
        busy: () => { code.flush(); return !!editing || pressed > 0; },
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
