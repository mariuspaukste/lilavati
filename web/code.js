// The script of the document, beside what it makes.
const WORDS = new Set('and break do else elseif end false for function goto if in local nil not or repeat return then true until while'.split(' '));
const OURS = new Set('page title theme setting customized data sample text heading note html image video draw line box chart table input row column card kpi space newpage footer header sum avg min max count unique groupby sortby top bottom without where pivot rows fmt money datefmt today days adddays addmonths plural tr payload filter'.split(' '));
const TOKEN = /(--\[(=*)\[[\s\S]*?(?:\]\2\]|$)|--[^\n]*)|("(?:\\[\s\S]|[^"\\\n])*"?|'(?:\\[\s\S]|[^'\\\n])*'?|\[(=*)\[[\s\S]*?(?:\]\4\]|$))|(\b0x[\da-fA-F]+|\b\d+\.?\d*(?:[eE][-+]?\d+)?)|([A-Za-z_]\w*)|([^\w"'[-]+|[[-])/g;
const safe = s => s.replace(/[&<]/g, c => c === '&' ? '&amp;' : '&lt;');
/** Colors for the words. */
export function paint(src) {
  let out = '';
  for (const [all, note, , str, , num, word] of src.matchAll(TOKEN)) {
    const k = note ? 'c' : str ? 's' : num ? 'n' : word ? WORDS.has(word) ? 'k' : OURS.has(word) ? 'o' : '' : '';
    out += k ? `<i class="${k}">${safe(all)}</i>` : safe(all);
  }
  return out + '\n';
}
const PIECES = [
  ['Heading', 'heading("New part")'], ['Text', 'text("Some **words**.")'], ['Row of cards', 'row{\n  kpi("First", "12"),\n  kpi("Second", "34"),\n}'],
  ['Card', 'card{\n  text("**In a box**"),\n  text("With words below"),\n}'], ['Chart', 'chart{ "TABLE", x = "COLUMN", y = "NUMBER", type = "bar" }'], ['Table', 'table{ "TABLE", total = true }'],
  ['Data', 'data("costs", [[\nitem,amount\nRent,900\nFood,450\n]])'], ['Setting for others', 'local color = setting("color", "#1d7a66", { label = "Brand color", group = "Branding" })'],
  ['Choice for readers', 'input{ name = "region", label = "Region", options = { "All", "North", "South" } }'], ['Repeat for every row', 'for i, r in ipairs(rows(TABLE)) do\n  text(i .. ". " .. r.COLUMN)\nend'],
  ['HTML', 'html([[\n<p>Any <b>HTML</b> with <span style="color:#c5352b">styles</span></p>\n]])'], ['New page', 'newpage()'], ['Page number', 'footer("Page {page} of {pages}")'],
];

export function editor(box, { el, pop, write, moved, tables, look }) {
  const area = el('textarea', { spellcheck: false, autocapitalize: 'off', autocomplete: 'off' }), back = el('pre', {}), nums = el('pre', { className: 'nums' });
  area.setAttribute('aria-label', 'Script');
  back.setAttribute('aria-hidden', 'true');
  nums.setAttribute('aria-hidden', 'true');
  const said = el('button', { className: 'said', onclick: () => { if (wrong) go(wrong); } }), add = el('button', { onclick: () => insert() }, '+ Insert');
  const page = el('div', { className: 'sheet' }, nums, back, area), view = el('div', { className: 'scroll' }, page), grip = el('div', { className: 'grip' });
  const shape = el('button', { onclick: () => look() });
  box.append(grip, view, el('div', { className: 'bar' }, add, said, shape));
  let timer = 0, wrong = 0, marked = 0, last = null;

  function show() {
    const t = area.value;
    if (t !== last) {
      last = t;
      // Very long files stay quick without colors.
      if (t.length < 300000) back.innerHTML = paint(t); else back.textContent = t + '\n';
    }
    const n = t.split('\n').length;
    nums.innerHTML = Array.from({ length: n }, (_, i) => i + 1 === wrong ? `<b>${i + 1}</b>` : i + 1 === marked ? `<u>${i + 1}</u>` : i + 1).join('\n');
  }
  function flush() {
    if (!timer) return;
    clearTimeout(timer);
    timer = 0;
    tell(write(area.value));
  }
  function tell(m) {
    wrong = m?.line ?? 0;
    said.textContent = m ? (m.line ? `Line ${m.line}: ` : '') + m.what : 'Works';
    said.classList.toggle('bad', !!m);
    show();
  }
  const changed = () => { marked = 0; show(); clearTimeout(timer); timer = setTimeout(flush, 180); };
  area.oninput = changed;
  /** Type for the person, in a way that undo knows. */
  const type = s => { area.focus({ preventScroll: true }); if (!document.execCommand('insertText', false, s)) { area.setRangeText(s, area.selectionStart, area.selectionEnd, 'end'); changed(); } };
  area.onkeydown = e => {
    const { selectionStart: a, selectionEnd: b, value: t } = area, start = t.lastIndexOf('\n', a - 1) + 1;
    if (e.key === 'Tab' && !e.ctrlKey && !e.altKey) {
      e.preventDefault();
      if (a === b && !e.shiftKey) return type('  ');
      const end = t.indexOf('\n', b - (b > a ? 1 : 0)) < 0 ? t.length : t.indexOf('\n', b - (b > a ? 1 : 0)), part = t.slice(start, end);
      const next = part.split('\n').map(l => e.shiftKey ? l.replace(/^ {1,2}/, '') : '  ' + l).join('\n');
      area.setSelectionRange(start, end); type(next); area.setSelectionRange(start, start + next.length);
    } else if (e.key === 'Enter' && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      const before = t.slice(start, a), pad = before.match(/^\s*/)[0], opens = /(\bdo|\bthen|\belse|\{|\(|\bfunction\b.*\))\s*$/.test(before);
      type('\n' + pad + (opens ? '  ' : ''));
    } else if (e.key === '/' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      const end = t.indexOf('\n', b) < 0 ? t.length : t.indexOf('\n', b), part = t.slice(start, end), off = part.split('\n').every(l => /^\s*(--|$)/.test(l));
      area.setSelectionRange(start, end); type(part.split('\n').map(l => off ? l.replace(/^(\s*)-- ?/, '$1') : l.trim() ? '-- ' + l : l).join('\n'));
    } else if (e.key === 'Escape') area.blur();
  };
  /** Show a line, such as the one that made what was tapped. */
  function go(n, mark) {
    const t = area.value.split('\n'), at = t.slice(0, n - 1).join('\n').length + (n > 1 ? 1 : 0);
    if (mark) { marked = n; show(); } else { area.focus({ preventScroll: true }); area.setSelectionRange(at, at + (t[n - 1] ?? '').length); }
    const h = parseFloat(getComputedStyle(area).lineHeight);
    view.scrollTo({ top: Math.max(0, (n - 1) * h - view.clientHeight / 2 + h), behavior: 'auto' });
  }
  function insert() {
    const r = add.getBoundingClientRect(), t = tables()[0];
    const fill = s => s.replace(/TABLE/g, t?.name ?? 'costs').replace(/COLUMN/g, t?.text ?? t?.cols[0] ?? 'item').replace(/NUMBER/g, t?.number ?? 'amount');
    pop([r.left, r.top - 420], PIECES.map(([name, s]) => [name, () => {
      // On a line of its own, below the one with the cursor.
      const { value, selectionStart: a } = area, end = value.indexOf('\n', a) < 0 ? value.length : value.indexOf('\n', a), line = value.slice(value.lastIndexOf('\n', a - 1) + 1, end);
      area.focus({ preventScroll: true }); area.setSelectionRange(end, end);
      type((line.trim() ? '\n' : '') + fill(s));
    }]));
  }
  grip.onpointerdown = e => { grip.setPointerCapture(e.pointerId); grip.onpointermove = m => moved(m.clientX, m.clientY); };
  grip.onpointerup = grip.onpointercancel = () => { grip.onpointermove = null; moved(); };
  return {
    /** Whether the result is shown as pages or as on a phone. */
    shape(phone) { shape.textContent = phone ? 'Phone' : 'Page'; shape.title = phone ? 'Shown as on a phone. Press for the page' : 'Shown as pages. Press for the phone layout'; },
    flush, go, undo: () => { area.focus({ preventScroll: true }); document.execCommand('undo'); }, redo: () => { area.focus({ preventScroll: true }); document.execCommand('redo'); },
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
        area.value = text;
        area.setSelectionRange(s, e);
        view.scrollTop = top;
        marked = 0;
      }
      tell(mistake);
    },
  };
}
