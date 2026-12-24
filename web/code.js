// The script of the document, beside what it makes.
import { t as say } from './i18n.js';
import { OPTIONS, SHAPES } from './words.js';
const WORDS = new Set('and break do else elseif end false for function goto if in local nil not or repeat return then true until while'.split(' '));
const OURS = new Set('contents map grouped waterfall treemap facts scales gauge bell heatmap grid funnel spread mix page title theme setting customized data sample text heading note words language component library use html web raw json image video draw line box chart table input row column card kpi space newpage footer header sum avg min max count unique groupby sortby top bottom without where pivot rows fmt money datefmt today days adddays addmonths plural tr payload filter'.split(' '));
const TOKEN = /(--\[(=*)\[[\s\S]*?(?:\]\2\]|$)|--[^\n]*)|("(?:\\[\s\S]|[^"\\\n])*"?|'(?:\\[\s\S]|[^'\\\n])*'?|\[(=*)\[[\s\S]*?(?:\]\4\]|$))|(\b0x[\da-fA-F]+|\b\d+\.?\d*(?:[eE][-+]?\d+)?)|([A-Za-z_]\w*)|([^\w"'[-]+|[[-])/g;
const safe = s => s.replace(/[&<]/g, c => c === '&' ? '&amp;' : '&lt;');
/** The words with their places, and for each the call it stands in. */
function parts(src, from = 0) {
  const out = [], open = [];
  for (const m of src.matchAll(TOKEN)) {
    const kind = m[1] ? 'note' : m[3] ? 'text' : m[5] ? 'number' : m[6] ? 'word' : 'sign';
    const add = (s, i, k) => out.push({ s, at: from + i, to: from + i + s.length, kind: k, fn: open.at(-1)?.fn, depth: open.length });
    if (kind !== 'sign') { if (kind !== 'note') add(m[0], m.index, kind); continue; }
    for (let i = 0; i < m[0].length; i++) {
      const c = m[0][i];
      if (/\s/.test(c)) continue;
      if ('({['.includes(c)) {
        const was = out.at(-1);
        add(c, m.index + i, 'sign');
        // text("a", { … }) and chart{ … }: the options belong to the word before.
        const named = was?.kind === 'word' && !WORDS.has(was.s) && was.to === from + m.index + i;
        open.push({ fn: named ? was.s : c === '{' && was && ',('.includes(was.s) && was.fn && src[was.at - from] !== '{' && open.at(-1)?.call ? open.at(-1).fn : null, call: named && c === '(' });
      } else { if (')}]'.includes(c)) open.pop(); add(c, m.index + i, 'sign'); }
    }
  }
  return { out, open };
}
const color = (k, s) => k ? `<i class="${k}">${safe(s)}</i>` : safe(s);
const LUA = /(\{\{[\s\S]*?\}\}|\{%[\s\S]*?%\})/;
const lua = s => `<b class="t">${color('k', s.slice(0, 2))}${paint(s.slice(2, -2)).slice(0, -1)}${color('k', s.slice(-2))}</b>`;
// What each kind of text holds, besides the Lua in it.
const INSIDE = {
  html: [/(<!--[\s\S]*?(?:-->|$))|(<\/?[\w-]+|\/?>)|("[^"<>]*")|([\w:-]+(?==))/g, ['c', 'k', 's', 'o']],
  style: [/(\/\*[\s\S]*?(?:\*\/|$))|(@[\w-]+|[.#][A-Za-z][\w-]*)|("[^"\n]*")|((?:--)?[\w-]+(?=\s*:))|(#[\da-f]{3,8}\b|\b\d[\w.%]*)/gi, ['c', 'k', 's', 'o', 'n']],
  script: [/(\/\*[\s\S]*?(?:\*\/|$)|\/\/[^\n]*)|\b(const|let|var|function|return|if|else|for|of|in|while|new|class|async|await|true|false|null|undefined|this|typeof|import|export|from|try|catch|throw)\b|("(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\[\s\S]|[^`\\])*`)|(\b[\w$]+(?=\())|(\b\d[\d.]*)/g, ['c', 'k', 's', 'o', 'n']],
};
function tint(src, kind) {
  const [re, names] = INSIDE[kind];
  let out = '', at = 0;
  for (const m of src.matchAll(re)) { out += safe(src.slice(at, m.index)) + color(names[m.slice(1).findIndex(Boolean)], m[0]); at = m.index + m[0].length; }
  return out + safe(src.slice(at));
}
/** HTML with its styles, its scripts and the Lua between them. */
function markup(src) {
  let inside = 'html';
  return src.split(LUA).map((part, i) => i % 2 ? lua(part) : part.split(/((?<=<(?:style|script)\b[^>]*>)|(?=<\/(?:style|script)>))/i).filter(Boolean).map(s => {
    if (/^<\/(style|script)>/i.test(s)) inside = 'html';
    const out = tint(s, inside), m = inside === 'html' && /<(style|script)\b[^>]*>$/i.exec(s);
    if (m) inside = m[1].toLowerCase();
    return out;
  }).join('')).join('');
}
/** Colors for the words. */
export function paint(src) {
  let out = '';
  for (const [all, note, , str, , num, word] of src.matchAll(TOKEN)) {
    if (str && (all[0] === '[' && /<\/?[a-z]/i.test(all) || /\{\{|\{%/.test(all))) {
      const n = /^\[=*\[|^./.exec(all)[0].length, e = /\]=*\]$|["']$/.exec(all.slice(n))?.[0].length ?? 0, body = all.slice(n, all.length - e);
      out += color('s', all.slice(0, n)) + (all[0] === '[' && /<\/?[a-z]/i.test(all) ? markup(body) : body.split(LUA).map((p, i) => i % 2 ? lua(p) : p && color('s', p)).join('')) + (e ? color('s', all.slice(-e)) : '');
      continue;
    }
    const k = note ? 'c' : str ? 's' : num ? 'n' : word ? WORDS.has(word) ? 'k' : OURS.has(word) ? 'o' : '' : '';
    out += k ? `<i class="${k}">${safe(all)}</i>` : safe(all);
  }
  return out + '\n';
}
/** Components of the document: their options help like those of any element. */
let own = [];
function learn(json) {
  for (const p of own) { delete OPTIONS[p.name]; delete SHAPES[p.name]; OURS.delete(p.name); }
  const list = JSON.parse(json);
  own = (Array.isArray(list) ? list : []).map(p => ({ ...p, props: Array.isArray(p.props) ? p.props : [] }));
  const KIND = { toggle: 'flag', choice: 'text' };
  for (const p of own) {
    OURS.add(p.name);
    OPTIONS[p.name] = Object.fromEntries(p.props.map(o => [o.name, o.options ?? KIND[o.type] ?? o.type]));
    SHAPES[p.name] = `${p.name}{ ${sketch(p)} }`;
  }
}
const lit = v => typeof v === 'string' ? JSON.stringify(v) : Array.isArray(v) || (v && typeof v === 'object') ? '{ }' : '' + v;
const sketch = p => p.props.filter(o => o.required || ['text', 'number', 'choice'].includes(o.type)).slice(0, 4).map((o, i) => `${o.name} = ${typeof o.value === 'string' && !i ? `"|${o.value}"` : lit(o.value ?? '')}`).join(', ');
const PIECES = [
  ['Heading', 'heading("New part")'], ['Text', 'text("Some **words**.")'], ['Row of cards', 'row{\n  kpi("First", "12"),\n  kpi("Second", "34"),\n}'],
  ['Card', 'card{\n  text("**In a box**"),\n  text("With words below"),\n}'], ['Chart', 'chart{ "TABLE", x = "COLUMN", y = "NUMBER", type = "bar" }'], ['Table', 'table{ "TABLE", total = true }'],
  ['Component of your own', 'component("Tile", { title = "Title", value = 1, color = "#1d7a66" }, function(p)\n  return card{ note(p.title), text(p.value, { size = 24, bold = true, color = p.color }), p.inside }\nend)\nrow{ Tile{ title = "First", value = 12 }, Tile{ title = "Second", value = 34 } }'], ['Languages', 'words{\n  en = { hello = "Hello, {name}", days = { "{n} day", "{n} days" } },\n  lt = { hello = "Labas, {name}", days = { "{n} diena", "{n} dienos", "{n} dienų" } },\n}\nlanguage{ w = 180 }\ntext(tr("hello", { name = "Ieva" }) .. " · " .. tr("days", { n = 3 }))'],
  ['Data', 'data("costs", [[\nitem,amount\nRent,900\nFood,450\n]])'], ['Setting for others', 'local color = setting("color", "#1d7a66", { label = "Brand color", group = "Branding" })'],
  ['Choice for readers', 'input{ name = "region", label = "Region", options = { "All", "North", "South" } }'], ['Repeat for every row', 'for i, r in ipairs(rows(TABLE)) do\n  text(i .. ". " .. r.COLUMN)\nend'],
  ['Scores on a scale', 'scales{\n  { name = "First skill", note = "a strength", value = 8, target = 7 },\n  { name = "Second skill", value = 4, target = 6 },\n  norm = { 4, 7 },\n}'],
  ['Between two poles', 'scales{\n  { left = "Reserved", right = "Outgoing", value = 6 },\n  { left = "Likes the known", right = "Looks for the new", value = 3 },\n  norm = { 4, 7 },\n}'],
  ['Gauge', 'gauge{ 78, unit = " %", bands = { { to = 40, label = "Low" }, { to = 70, label = "Fair" }, { to = 100, label = "High" } }, w = 260 }'], ['Percentile on a curve', 'bell(72, { group = "1200 people", w = 320 })'],
  ['Number with a trend', 'kpi("Sales", "1 240", { change = 0.12, note = "than last month", trend = { 8, 9, 7, 11, 12 } })'], ['Steps to a result', 'waterfall{ { "2025", 120 }, { "New", 45 }, { "Left", -18 }, { "2026", total = true } }'], ['Parts of a whole', 'treemap{ "TABLE", name = "COLUMN", value = "NUMBER" }'],
  ['Heat map', 'heatmap{ "TABLE", x = "COLUMN", y = "OTHER", value = "NUMBER" }'], ['Funnel', 'funnel{ { "Invited", 260 }, { "Interviewed", 41 }, { "Offered", 9 } }'], ['Spread of scores', 'spread{ "TABLE", x = "NUMBER", bins = 8 }'],
  ['Web content', 'web[[\n<style>\n  .tiles { display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 16px; }\n  .tiles div { padding: 18px; border-radius: 12px; background: #eef3f8; }\n</style>\n<div class="tiles">\n  {% for i = 1, 3 do %}\n  <div><b>Tile {{ i }}</b></div>\n  {% end %}\n</div>\n]]'],
  ['HTML', 'html([[\n<p>Any <b>HTML</b> with <span style="color:#c5352b">styles</span></p>\n]])'], ['New page', 'newpage()'], ['Page number', 'footer("Page {page} of {pages}")'],
];

/** The lines of the statement that a line belongs to: brackets and blocks that are open go on. */
export function statement(lines, n) {
  const bare = l => l.replace(/"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|--.*$/g, '');
  const open = l => (bare(l).match(/[({[]/g)?.length ?? 0) - (bare(l).match(/[)}\]]/g)?.length ?? 0);
  let end = n, depth = open(lines[n - 1] ?? '');
  while (depth > 0 && end < lines.length) depth += open(lines[end++]);
  return [n, end];
}

export function editor(box, { el, pop, write, moved, tables, look, at }) {
  const area = el('textarea', { spellcheck: false, autocapitalize: 'off', autocomplete: 'off' }), under = el('pre', {}), nums = el('pre', { className: 'nums' });
  area.setAttribute('aria-label', 'Script');
  under.setAttribute('aria-hidden', 'true');
  nums.setAttribute('aria-hidden', 'true');
  const said = el('button', { className: 'said', onclick: () => { if (wrong) go(wrong); } }), add = el('button', { onclick: () => insert() }, '+ Insert'), seek = el('button', { onclick: () => search(box.querySelector('.find').hidden), title: 'Find, replace, and jump (Ctrl+F)' }, 'Find');
  const band = el('div', { className: 'band', hidden: true }), page = el('div', { className: 'sheet' }, band, nums, under, area), view = el('div', { className: 'scroll' }, page), grip = el('div', { className: 'grip' });
  const shape = el('button', { onclick: () => look() });
  const strip = el('div', { className: 'strip', hidden: true });
  const what = el('input', { type: 'search', placeholder: 'Find', ariaLabel: 'Find', autocapitalize: 'off', autocomplete: 'off', spellcheck: false }), by = el('input', { placeholder: 'Replace with', ariaLabel: 'Replace with', autocapitalize: 'off', autocomplete: 'off', spellcheck: false });
  const count = el('small', { ariaLive: 'polite' }), parts_ = el('div', { className: 'jump' }), marks = el('div', { className: 'hits' });
  const find = el('div', { className: 'find', hidden: true },
    el('div', {}, what, count, el('button', { onclick: () => step(-1), ariaLabel: 'Previous' }, '↑'), el('button', { onclick: () => step(1), ariaLabel: 'Next' }, '↓'), el('button', { onclick: () => search(false), ariaLabel: 'Close' }, '✕')),
    el('div', {}, by, el('button', { onclick: () => swap(false) }, 'Replace'), el('button', { onclick: () => swap(true) }, 'All')), parts_);
  page.prepend(marks);
  box.append(grip, view, strip, find, el('div', { className: 'bar' }, add, seek, said, shape));
  let timer = 0, wrong = 0, marked = 0, last = null;

  function show() {
    const t = area.value;
    if (t !== last) {
      last = t;
      // Very long files stay quick without colors.
      if (t.length < 300000) under.innerHTML = paint(t); else under.textContent = t + '\n';
    }
    const n = t.split('\n').length;
    nums.innerHTML = Array.from({ length: n }, (_, i) => i + 1 === wrong ? `<b>${i + 1}</b>` : i + 1 === marked ? `<u>${i + 1}</u>` : i + 1).join('\n');
  }
  // Undo that also knows changes made without typing, and by others.
  let past = [], ahead = [], now = { text: '', at: 0 }, since = 0;
  const note = () => {
    const t = area.value;
    if (t === now.text) { now.at = area.selectionStart; return; }
    // Typing goes together until there is a pause.
    if (Date.now() - since > 700 || Math.abs(t.length - now.text.length) > 3) past.push(now);
    since = Date.now();
    now = { text: t, at: area.selectionStart };
    ahead = [];
    if (past.length > 300) past.shift();
  };
  const back = (from, to) => {
    note();
    const s = from.pop();
    if (!s) return;
    to.push(now);
    now = s;
    since = 0;
    area.value = s.text;
    area.setSelectionRange(s.at, s.at);
    mark(0); show(); clearTimeout(timer); timer = 1; flush();
  };
  /** Put `s` in place of what stands from `a` to `z`, without a keyboard coming up. */
  const put = (a, z, s, cursor) => {
    note();
    since = 0;
    area.setRangeText(s, a, z, 'end');
    if (cursor != null) area.setSelectionRange(a + cursor, a + cursor);
    note(); show(); clearTimeout(timer); timer = 1; flush();
  };
  function flush() {
    if (!timer) return;
    clearTimeout(timer);
    timer = 0;
    tell(write(area.value));
  }
  function tell(m) {
    wrong = m?.line ?? 0;
    said.textContent = m ? (m.line ? `Line ${m.line}: ` : '') + m.what : say('Works');
    said.classList.toggle('bad', !!m);
    show();
  }
  const changed = () => { if (!find.hidden) queueMicrotask(look_up); note(); mark(0); show(); help(); clearTimeout(timer); timer = setTimeout(flush, 180); };
  area.oninput = changed;
  const type = s => put(area.selectionStart, area.selectionEnd, s);
  area.onkeydown = e => {
    const { selectionStart: a, selectionEnd: b, value: t } = area, start = t.lastIndexOf('\n', a - 1) + 1;
    if ((e.ctrlKey || e.metaKey) && /^[zy]$/i.test(e.key)) { e.preventDefault(); return e.shiftKey || e.key.toLowerCase() === 'y' ? api.redo() : api.undo(); }
    if (e.key === 'Tab' && !e.ctrlKey && !e.altKey) {
      e.preventDefault();
      if (offer && !e.shiftKey && a === b) return offer();
      if (a === b && !e.shiftKey) return type('  ');
      const end = t.indexOf('\n', b - (b > a ? 1 : 0)) < 0 ? t.length : t.indexOf('\n', b - (b > a ? 1 : 0)), part = t.slice(start, end);
      const next = part.split('\n').map(l => e.shiftKey ? l.replace(/^ {1,2}/, '') : '  ' + l).join('\n');
      put(start, end, next); area.setSelectionRange(start, start + next.length);
    } else if (e.key === 'Enter' && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      const before = t.slice(start, a), pad = before.match(/^\s*/)[0], opens = /(\bdo|\bthen|\belse|\{|\(|\bfunction\b.*\))\s*$/.test(before);
      type('\n' + pad + (opens ? '  ' : ''));
    } else if (e.key === '/' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      const end = t.indexOf('\n', b) < 0 ? t.length : t.indexOf('\n', b), part = t.slice(start, end), off = part.split('\n').every(l => /^\s*(--|$)/.test(l));
      put(start, end, part.split('\n').map(l => off ? l.replace(/^(\s*)-- ?/, '$1') : l.trim() ? '-- ' + l : l).join('\n'));
    } else if (e.key === 'Escape') { if (offer) { offer = null; strip.hidden = true; } else area.blur(); }
  };
  /** Show a line, such as the one that made what was tapped. */
  function go(n, only) {
    const t = area.value.split('\n'), at = t.slice(0, n - 1).join('\n').length + (n > 1 ? 1 : 0);
    if (only) { mark(n); if (!n) return show(); } else { area.focus({ preventScroll: true }); area.setSelectionRange(at, at + (t[n - 1] ?? '').length); }
    const h = parseFloat(getComputedStyle(area).lineHeight);
    view.scrollTo({ top: Math.max(0, (n - 1) * h - view.clientHeight / 2 + h), behavior: 'auto' });
  }
  /** Color the lines of a statement. */
  function mark(n) {
    marked = n;
    band.hidden = !n;
    if (!n) { strip.hidden = true; return; }
    const [a, z] = statement(area.value.split('\n'), n), h = parseFloat(getComputedStyle(area).lineHeight);
    band.style.marginTop = 10 + (a - 1) * h + 'px';
    band.style.height = (z - a + 1) * h + 'px';
    show();
    values(n);
  }
  /** What fits where the cursor is. Tab takes the first. */
  let offer = null;
  function help() {
    offer = null;
    const at = area.selectionStart, t = area.value;
    if (at !== area.selectionEnd || t.length > 300000) return;
    const { out, open } = parts(t.slice(0, at)), last = out.at(-1), fn = open.at(-1)?.fn, before = out.at(-2);
    if (!last || last.to !== at) { if (!last || last.s !== '=') return values(0); }
    const chips = [], take = (label, from, s, small) => chips.push({ label, small, do: () => { const c = s.indexOf('|'), z = area.selectionStart; put(from, s.endsWith('"') && area.value[z] === '"' ? z + 1 : z, s.replace('|', ''), c < 0 ? undefined : c); area.focus({ preventScroll: true }); help(); } });
    const kind = k => OPTIONS[fn]?.[k], all = tables();
    const choose = (k, from, typed, quote) => {
      const list = Array.isArray(kind(k)) ? kind(k) : kind(k) === 'column' ? [...new Set(all.flatMap(t => t.cols))] : kind(k) === 'table' ? all.map(t => t.name) : [];
      for (const c of list) if (c.toLowerCase().startsWith(typed.toLowerCase()) && c !== typed) take(c, from, quote + c + '"');
    };
    if (last.kind === 'word') {
      const w = last.s, inside = open.length && fn && OPTIONS[fn] && ['{', ','].includes(before?.s);
      if (inside) for (const k of Object.keys(OPTIONS[fn])) if (k.startsWith(w) && k !== w) take(k, last.at, k + ' = ' + ({ text: '"|"', color: '"#|"', list: '{ | }', column: '"|"', table: '"|"' }[kind(k)] ?? (Array.isArray(kind(k)) ? '"|"' : kind(k) === 'flag' ? 'true' : '|')), 'option');
      if (before?.s === '.') { const t = all.find(t => t.name === out.at(-3)?.s); for (const c of t?.cols ?? []) if (c.startsWith(w) && c !== w) take(c, last.at, c, 'column'); }
      else if (w.length > 1) {
        for (const k of Object.keys(SHAPES)) if (k.startsWith(w) && !k.includes('_')) take(k, last.at, SHAPES[k]);
        for (const x of all) if (x.name.startsWith(w) && x.name !== w) take(x.name, last.at, x.name, 'data');
        for (const [, x] of t.matchAll(/\blocal\s+(?:function\s+)?([A-Za-z_]\w*)/g)) if (x.startsWith(w) && x !== w && !chips.some(c => c.label === x)) take(x, last.at, x, 'yours');
      }
    } else if (last.s === '.' && before?.kind === 'word') for (const c of all.find(t => t.name === before.s)?.cols ?? []) take(c, at, c, 'column');
    else if (last.kind === 'text' && !/^".*"$/s.test(last.s) && last.s[0] === '"') {
      const typed = last.s.slice(1);
      if (before?.s === '=') choose(out.at(-3)?.s, last.at, typed, '"');
      else if (['chart', 'table', 'heatmap', 'grid', 'spread', 'treemap', 'facts'].includes(fn)) for (const x of all) if (x.name.startsWith(typed)) take(x.name, last.at, `"${x.name}"`, 'data');
    } else if (last.s === '=' && before?.kind === 'word') choose(before.s, at, '', (t[at - 1] === ' ' ? '' : ' ') + '"');
    if (!chips.length) return values(0);
    offer = chips[0].do;
    strip.replaceChildren(...chips.slice(0, 14).map((c, i) => el('button', { className: i ? '' : 'first', onpointerdown: e => e.preventDefault(), onclick: c.do }, c.label, c.small ? el('small', {}, c.small) : null)));
    strip.hidden = false;
    strip.scrollLeft = 0;
  }
  /** The values of a statement, to change without typing. */
  function values(n) {
    offer = null;
    if (!n) { strip.hidden = true; return; }
    const lines = area.value.split('\n'), [a, z] = statement(lines, n), from = lines.slice(0, a - 1).join('\n').length + (a > 1 ? 1 : 0), src = lines.slice(a - 1, z).join('\n');
    const { out } = parts(src, from), chips = [], met = new Set();
    const again = () => { mark(n); };
    const set = (p, s) => { put(p.at, p.to, s); again(); };
    out.forEach((p, i) => {
      if (chips.length > 24) return;
      const key = out[i - 1]?.s === '=' && out[i - 2]?.kind === 'word' ? out[i - 2].s : '', kind = OPTIONS[p.fn]?.[key];
      const text = p.kind === 'text' && /^"[^"\\]*"$/.test(p.s) ? p.s.slice(1, -1) : null;
      const name = key || (p.fn ?? '');
      if (text != null && /^#[\da-f]{6}$/i.test(text)) {
        const c = el('input', { type: 'color', value: text, onchange: () => set(p, `"${c.value}"`) });
        c.oninput = () => { clearTimeout(c.t); c.t = setTimeout(() => { put(p.at, p.to, `"${c.value}"`); }, 120); };
        chips.push(el('label', {}, name, c));
      } else if (text != null && (Array.isArray(kind) || kind === 'column')) {
        const list = kind === 'column' ? (tables().find(t => t.cols.includes(text) && src.includes(`"${t.name}"`)) ?? { cols: [] }).cols : kind;
        chips.push(el('label', {}, key, el('select', { onchange: e => set(p, `"${e.target.value}"`) }, ...[...new Set([text, ...list])].map(k => el('option', { selected: k === text }, k)))));
      } else if (p.kind === 'number' && (key || /^(space|gauge|bell)$/.test(p.fn))) {
        const v = +p.s * (out[i - 1]?.s === '-' ? -1 : 1), step = Math.abs(v) < 2 && v % 1 ? 0.1 : Math.abs(v) >= 100 ? 10 : 1;
        const by = d => () => set(p, '' + +(+p.s + d).toFixed(4));
        chips.push(el('span', {}, name, el('button', { onclick: by(-step), ariaLabel: `Less ${name}` }, '−'), el('b', {}, p.s), el('button', { onclick: by(step), ariaLabel: `More ${name}` }, '+')));
      } else if (p.kind === 'word' && /^(true|false)$/.test(p.s) && key) {
        chips.push(el('label', {}, key, el('input', { type: 'checkbox', checked: p.s === 'true', onchange: () => set(p, p.s === 'true' ? 'false' : 'true') })));
      } else if (text != null && (kind === 'text' || (!key && ['text', 'heading', 'note', 'kpi', 'footer', 'header'].includes(p.fn)))) {
        const f = el('input', { value: text, size: Math.max(6, Math.min(26, text.length)), onchange: () => set(p, JSON.stringify(f.value).replace(/\\u[\da-f]{4}/g, '')) });
        chips.push(el('label', {}, key || 'words', f));
      } else if (p.kind === 'word' && !met.has(p.s) && out[i + 1]?.s !== '=') {
        // A setting that is used here is set somewhere else.
        const at = lines.findIndex(l => new RegExp(`^\\s*local\\s+${p.s}\\s*=\\s*setting\\b`).test(l));
        if (at >= 0 && (at + 1 < a || at + 1 > z)) { met.add(p.s); chips.push(el('button', { onclick: () => go(at + 1, true) }, lines[at].match(/label\s*=\s*"([^"]*)"/)?.[1] ?? p.s, el('small', {}, `setting, line ${at + 1}`))); }
      }
    });
    for (const p of own) if (out.some((o, i) => o.kind === 'word' && o.s === p.name && out[i + 1]?.s !== '=') && (p.from || p.line < a || p.line > z)) chips.push(el('button', { onclick: () => go(p.line, true) }, p.name, el('small', {}, p.from ? `component from ${p.from}` : `component, line ${p.line}`)));
    if (/^(card|row|column|text|heading|kpi|image|box|chart|draw|web|html)\b/.test(lines[a - 1])) chips.push(el('button', { onclick: () => reuse(a, z) }, 'Make reusable'));
    strip.replaceChildren(...chips);
    strip.hidden = !chips.length;
    strip.scrollLeft = 0;
  }
  /** Turn a statement into a component. Its words, colors and numbers become options. */
  function reuse(a, z) {
    const lines = area.value.split('\n'), from = lines.slice(0, a - 1).join('\n').length + (a > 1 ? 1 : 0), src = lines.slice(a - 1, z).join('\n');
    const { out } = parts(src, from), props = [], taken = new Set();
    let body = '', at = from;
    out.forEach((p, i) => {
      const key = out[i - 1]?.s === '=' && out[i - 2]?.kind === 'word' ? out[i - 2].s : '', text = p.kind === 'text' && /^"[^"\\]*"$/.test(p.s) ? p.s.slice(1, -1) : null;
      const color = text != null && /^#[\da-f]{6}$/i.test(text), words = text != null && (!key || ['title', 'text', 'label', 'note'].includes(key)) && ['text', 'heading', 'note', 'kpi', 'chart'].includes(p.fn);
      // Values that say how it looks stay. Those that say what it is become options.
      const number = p.kind === 'number' && (!key && p.fn === 'kpi' || ['value', 'goal'].includes(key));
      if (!color && !words && !number || props.length > 11) return;
      // Names of tables and columns belong to the chart.
      if (words && p.fn === 'chart' && key !== 'title') return;
      let name = color ? 'color' : key || { text: 'text', heading: 'title', note: 'note', kpi: number ? 'value' : taken.has('label') ? 'value' : 'label' }[p.fn] || 'text';
      const same = props.find(o => o.src === p.s && o.color === color && color);
      if (!same) { const base = name; for (let n = 2; taken.has(name); n++) name = base + n; taken.add(name); props.push({ name, src: p.s, color }); } else name = same.name;
      body += area.value.slice(at, p.at) + 'p.' + name;
      at = p.to;
    });
    body += area.value.slice(at, from + src.length);
    let name = 'Block';
    for (let n = 2; own.some(p => p.name === name) || new RegExp(`\\b${name}\\b`).test(area.value); n++) name = 'Block' + n;
    const def = `component("${name}", { ${props.map(o => `${o.name} = ${o.src}`).join(', ')} }, function(p)\n  return ${body.split('\n').join('\n  ')}\nend)\n${name}{ ${props.filter(o => !o.color).map(o => `${o.name} = ${o.src}`).join(', ')} }`.replace('{  }', '{ }').replace('{  }', '{ }');
    put(from, from + src.length, def);
    go(area.value.slice(0, from + def.lastIndexOf('\n')).split('\n').length + 1, true);
  }
  // The other way round: the lines at the cursor show their elements.
  let where = 0;
  document.addEventListener('selectionchange', () => {
    if (document.activeElement !== area) return;
    const n = area.value.slice(0, area.selectionStart).split('\n').length;
    if (n === where) return;
    where = n;
    clearTimeout(document.at);
    document.at = setTimeout(() => { const l = area.value.split('\n'); at(n, l); if (!offer && l[n - 1]?.trim()) values(n); }, 120);
  });
  // ---- find, replace, and the parts of the script to jump to
  let hits = [], hit = 0;
  /** The places where the words stand. Small letters find large ones too. */
  function look_up() {
    const q = what.value, t = area.value;
    hits = [];
    if (q) {
      const same = q !== q.toLowerCase(), a = same ? t : t.toLowerCase(), b = same ? q : q.toLowerCase();
      // Some letters change length when made small, and then places would be off.
      if (a.length === t.length) for (let i = a.indexOf(b); i >= 0 && hits.length < 5000; i = a.indexOf(b, i + b.length)) hits.push(i);
    }
    hit = Math.min(hit, Math.max(0, hits.length - 1));
    count.textContent = q ? hits.length ? say(`${hit + 1} of ${hits.length}`) : say('none') : '';
    draw_hits();
    parts_.hidden = !!q;
    if (!q) outline();
  }
  function draw_hits() {
    const h = parseFloat(getComputedStyle(area).lineHeight), t = area.value;
    marks.replaceChildren(...find.hidden ? [] : hits.slice(0, 400).map((p, i) => {
      const start = t.lastIndexOf('\n', p - 1) + 1, n = t.slice(0, p).split('\n').length;
      const b = el('b', { className: i === hit ? 'on' : '' });
      b.style.cssText = `top:${10 + (n - 1) * h}px;left:calc(10px + ${p - start}ch);width:${Math.min(what.value.length, 200)}ch;height:${h}px`;
      return b;
    }));
  }
  function step(d) {
    if (!hits.length) return;
    hit = (hit + d + hits.length) % hits.length;
    look_up();
    const n = area.value.slice(0, hits[hit]).split('\n').length;
    go(n, true);
    draw_hits();
    const on = marks.querySelector('.on');
    if (on) view.scrollLeft = Math.max(0, on.offsetLeft - view.clientWidth * 0.6);
    at(n, area.value.split('\n'));
  }
  function swap(all) {
    if (!hits.length) return;
    const q = what.value.length, t = area.value;
    if (all) {
      const n = hits.length;
      let out = '', from = 0;
      for (const p of hits) { out += t.slice(from, p) + by.value; from = p + q; }
      put(0, t.length, out + t.slice(from), 0);
      look_up();
      count.textContent = say(`${n} replaced`);
    } else {
      const p = hits[hit];
      put(p, p + q, by.value);
      look_up();
      // On to the next one after what was just put in.
      const next = hits.findIndex(x => x >= p + by.value.length);
      hit = next < 0 ? 0 : next;
      look_up();
    }
  }
  function outline() {
    const seen = [];
    area.value.split('\n').forEach((l, i) => {
      const m = /^\s*(?:local\s+\w+\s*=\s*)?(heading|data|sample|setting|newpage|page)\s*[({]?\s*"?([^"]*)/.exec(l), f = /^\s*(?:local\s+)?function\s+([\w.:]+)/.exec(l), c = /^-- +(.{2,40}?)\.?$/.exec(l);
      const h = !m && /\bheading\s*\(\s*"([^"]+)"/.exec(l);
      if (h) seen.push([h[1], 'heading', i + 1]);
      else if (f) seen.push([f[1] + '()', 'function', i + 1]);
      else if (m && m[1] === 'newpage') seen.push(['New page', '', i + 1]);
      else if (m && m[1] === 'page') seen.push(['Page', 'size', i + 1]);
      else if (m && m[1] === 'sample') seen.push(['Payload', 'example', i + 1]);
      else if (m && (m[1] !== 'heading' || /"/.test(l))) seen.push([m[1] === 'setting' ? /label\s*=\s*"([^"]*)"/.exec(l)?.[1] ?? m[2] : m[2], m[1], i + 1]);
      else if (c && i > 1) seen.push([c[1], '', i + 1]);
    });
    parts_.replaceChildren(...seen.slice(0, 200).map(([name, kind, n]) => el('button', { onclick: () => { if (box.clientWidth < 460) search(false); go(n, true); at(n, area.value.split('\n')); } }, name.slice(0, 40) || '…', el('small', {}, `${kind} ${n}`.trim()))));
  }
  function search(open) {
    find.hidden = !open;
    seek.setAttribute('aria-pressed', open);
    if (open) {
      const s = area.value.slice(area.selectionStart, area.selectionEnd);
      if (s && !s.includes('\n')) what.value = s;
      hit = 0;
      look_up();
      // On a phone the keyboard would hide the list of parts.
      if (matchMedia('(pointer: fine)').matches) { what.focus(); what.select(); }
    } else { hits = []; draw_hits(); }
  }
  what.oninput = () => { hit = 0; look_up(); if (hits.length) { go(area.value.slice(0, hits[0]).split('\n').length, true); draw_hits(); } };
  what.onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); step(e.shiftKey ? -1 : 1); } };
  by.onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); swap(false); } };
  box.addEventListener('keydown', e => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') { e.preventDefault(); search(true); }
    else if (e.key === 'Escape' && !find.hidden && !area.matches(':focus')) { e.preventDefault(); search(false); area.focus({ preventScroll: true }); }
  });
  function insert() {
    const r = add.getBoundingClientRect(), t = tables()[0];
    const fill = s => s.replace(/TABLE/g, t?.name ?? 'costs').replace(/COLUMN/g, t?.text ?? t?.cols[0] ?? 'item').replace(/NUMBER/g, t?.number ?? 'amount').replace(/OTHER/g, t?.cols.find(c => c !== t.text) ?? 'item');
    pop([r.left, r.top - 420], [...own.map(p => [p.name, SHAPES[p.name].replace('|', '')]), ...PIECES].map(([name, s]) => [name, () => {
      // On a line of its own, below the one with the cursor.
      const { value, selectionStart: a } = area, end = value.indexOf('\n', a) < 0 ? value.length : value.indexOf('\n', a), line = value.slice(value.lastIndexOf('\n', a - 1) + 1, end);
      put(end, end, (line.trim() ? '\n' : '') + fill(s));
      go(area.value.slice(0, area.selectionStart).split('\n').length, true);
    }]));
  }
  grip.onpointerdown = e => { grip.setPointerCapture(e.pointerId); grip.onpointermove = m => moved(m.clientX, m.clientY); };
  grip.onpointerup = grip.onpointercancel = () => { grip.onpointermove = null; moved(); };
  const api = {
    parts(json) { if (json !== api.last) { api.last = json; learn(json); if (area.value === last) { last = null; show(); } } },
    /** Whether the result is shown as pages or as on a phone. */
    shape(phone) { shape.textContent = say(phone ? 'Phone' : 'Page'); shape.title = say(phone ? 'Shown as on a phone. Press for the page' : 'Shown as pages. Press for the phone layout'); },
    flush, go, told: tell, undo: () => back(past, ahead), redo: () => back(ahead, past),
    get focused() { return document.activeElement === area; },
    /** Show the text as it is now, with the cursor at the same words. */
    set(text, mistake) {
      const was = area.value;
      if (text !== was) {
        let a = 0, z = 0;
        const n = Math.min(text.length, was.length);
        while (a < n && text[a] === was[a]) a++;
        while (z < n - a && text[text.length - 1 - z] === was[was.length - 1 - z]) z++;
        const map = p => p <= a ? p : p >= was.length - z ? p + text.length - was.length : Math.min(p, text.length - z), s = map(area.selectionStart), e = map(area.selectionEnd), top = view.scrollTop;
        note();
        since = 0;
        area.value = text;
        area.setSelectionRange(s, e);
        note();
        view.scrollTop = top;
        mark(0);
        if (!find.hidden) look_up();
      }
      tell(mistake);
    },
  };
  return api;
}
