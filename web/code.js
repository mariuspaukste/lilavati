// The script of the document, beside what it makes.
import { t as say } from './i18n.js';
import { OURS, WORDS, depth, paint, parts, safe } from './paint.js';
import { names } from './names.js';
import { OPTIONS, SHAPES, entry, pane } from './guide.js';
import { HEAD, again, behind, each, fold, inward, outward, token, tuck, tucked, unfold } from './fold.js';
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
    SHAPES[p.name] = `${p.name}{ ${outline_of(p)} }`;
  }
}
const lit = v => typeof v === 'string' ? JSON.stringify(v) : Array.isArray(v) || (v && typeof v === 'object') ? '{ }' : '' + v;
const outline_of = p => p.props.filter(o => o.required || ['text', 'number', 'choice'].includes(o.type)).slice(0, 4).map((o, i) => `${o.name} = ${typeof o.value === 'string' && !i ? `"|${o.value}"` : lit(o.value ?? '')}`).join(', ');
/** The lines of the statement that a line belongs to: brackets and blocks that are open go on. */
export function statement(lines, n) {
  const bare = l => l.replace(/"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`|--.*$/g, '');
  const open = l => (bare(l).match(/[({[]/g)?.length ?? 0) - (bare(l).match(/[)}\]]/g)?.length ?? 0);
  let end = n, depth = open(lines[n - 1] ?? '');
  while (depth > 0 && end < lines.length) depth += open(lines[end++]);
  return [n, end];
}

/** Whether the text stops inside brackets, a loop, a function or a long string. */
function inside(src) {
  const { out, open } = parts(src), last = out.at(-1);
  if (open.length || last?.kind === 'text' && last.s.startsWith('[') && !/\]=*\]$/.test(last.s)) return true;
  return depth(out).n > 0;
}

/** Each line of the painted script by itself, with its colors begun and ended in it. */
function lined(html) {
  const open = [], out = [''];
  for (const [s] of html.replace(/\n$/, '').matchAll(/<[^>]*>|\n|[^<\n]+/g)) {
    if (s === '\n') { out[out.length - 1] += open.map(o => `</${o.slice(1, 2)}>`).reverse().join(''); out.push(open.join('')); continue; }
    if (s[0] === '<') { if (s[1] === '/') open.pop(); else open.push(s); }
    out[out.length - 1] += s;
  }
  return out.map(l => l.replace(/<[^>]*>/g, '') ? l : l + '<br>');
}

export function editor(box, { el, write, moved, tables, look, tongue, library, at: shown_at, picture, ask, value, tidy }) {
  const area = el('textarea', { spellcheck: false, autocapitalize: 'off', autocomplete: 'off', autocorrect: 'off' }), under = el('pre', {}), nums = el('pre', { className: 'nums' });
  area.setAttribute('aria-label', 'Script');
  under.setAttribute('aria-hidden', 'true');
  nums.setAttribute('aria-hidden', 'true');
  const said = el('button', { className: 'said', onclick: () => { if (wrong) go(folded(wrong) ? reveal(wrong_at) : wrong); else if (wise.count) wise.next(); } }), book = el('button', { onclick: () => read(guide.box.hidden), title: 'Every word of the script, with examples to put in (F1)' }, 'Guide'), seek = el('button', { onclick: () => search(box.querySelector('.find').hidden), title: 'Find, replace, and jump (Ctrl+F)' }, 'Find');
  const band = el('div', { className: 'band', hidden: true }), page = el('div', { className: 'sheet' }, band, nums, under, area), view = el('div', { className: 'scroll' }, page), grip = el('div', { className: 'grip' });
  const shape = el('button', { onclick: () => look() }), speech = el('button', { hidden: true, title: 'Language in which the document is shown', onclick: () => tongue(speech) });
  const strip = el('div', { className: 'strip', hidden: true });
  const what = el('input', { type: 'search', placeholder: 'Find', ariaLabel: 'Find', autocapitalize: 'off', autocomplete: 'off', spellcheck: false }), by = el('input', { placeholder: 'Replace with', ariaLabel: 'Replace with', autocapitalize: 'off', autocomplete: 'off', spellcheck: false });
  const count = el('small', { ariaLive: 'polite' }), parts_ = el('div', { className: 'jump' }), marks = el('div', { className: 'hits' });
  const find = el('div', { className: 'find', hidden: true },
    el('div', {}, what, count, el('button', { onclick: () => step(-1), ariaLabel: 'Previous' }, '↑'), el('button', { onclick: () => step(1), ariaLabel: 'Next' }, '↓'), el('button', { onclick: () => search(false), ariaLabel: 'Close' }, '✕')),
    el('div', {}, by, el('button', { onclick: () => swap(false) }, 'Replace'), el('button', { onclick: () => swap(true) }, 'All')), parts_);
  const guide = pane({ el, sketch: picture, insert, tables: () => tables().map(t => t.name), close: () => read(false) });
  page.prepend(marks);
  // Above the keyboard of a phone: signs that are far away there, and moving by one letter.
  const KEYS = [['⇥', 'Take the suggestion, or two spaces', () => offer ? offer() : type('  ')], ['↶', 'Undo', () => back(past, ahead)], ['"', '', () => pair('"')], ['( )', 'Round brackets', () => pair('(')], ['{ }', 'Curly brackets', () => pair('{')], ['=', '', () => type(area.value[area.selectionStart - 1] === ' ' ? '= ' : ' = ')], [',', '', () => type(', ')], ['←', 'Back by one letter', () => by_one(-1)], ['→', 'On by one letter', () => by_one(1)]];
  let timer = 0, wrong_at = 0, wrong = 0, marked = 0, last = null;
  const hold = e => e.preventDefault(), light = el('b', { className: 'light' }), keys = el('div', { className: 'keys' }, ...KEYS.map(([k, name, f]) => { const b = el('button', { onclick: f }, k); b.onpointerdown = b.onmousedown = hold; if (name) b.setAttribute('aria-label', say(name)); return b; }));
  // On a phone the keyboard takes half of the screen, so it comes only to who wants to type. A tap on a line chooses
  // it and shows what can be changed there. A tap on the chosen line, or the button at the end of the row, is for typing.
  const word = el('span', {}), turn = el('button', { className: 'main', onclick: () => typing() ? rest() : open_keys() }, light, word), foot = el('div', { className: 'foot' }, el('button', { className: 'shut', ariaLabel: say('Close'), onclick: () => { mark(0); area.blur(); pose(); } }, '✕'), el('div', { className: 'roll' }, strip, keys), turn);
  turn.onpointerdown = turn.onmousedown = hold;
  const coarse = matchMedia('(pointer: coarse)');
  let touch = false;
  const field = () => box.contains(document.activeElement) && document.activeElement.matches('.strip :is(input, textarea):not([type])'), typing = () => field() || document.activeElement === area && area.inputMode !== 'none';
  const pose = () => { box.classList.toggle('picked', touch && (marked > 0 || document.activeElement === area || field())); word.textContent = say(typing() ? 'Done' : 'Type'); };
  const line_at = p => area.value.slice(0, p).split('\n').length;
  function open_keys() {
    const n = marked, lines = area.value.split('\n');
    if (n) { const [a, z] = statement(lines, n), l = line_at(area.selectionStart); if (l < a || l > z) { const p = lines.slice(0, n).join('\n').length; area.setSelectionRange(p, p); } }
    area.inputMode = 'text';
    // Safari looks at the kind of keyboard only when a field is entered.
    api.turning = true; area.blur(); api.turning = false;
    area.focus({ preventScroll: true });
    band.hidden = true; marked = 0; show(); help(); pose();
  }
  /** The keyboard goes, and the line stays chosen. */
  function rest() {
    if (field()) return document.activeElement.blur();
    const n = line_at(area.selectionStart);
    area.blur();
    if (area.value.split('\n')[n - 1].trim()) mark(n);
    pose();
  }
  // A tap on a fold opens it.
  area.addEventListener('click', e => { if (area.selectionStart === area.selectionEnd && !e.ctrlKey && !e.metaKey && folded(line_at(area.selectionStart))) { e.stopImmediatePropagation(); open_up(line_at(area.selectionStart)); if (touch) mark(line_at(area.selectionStart)); } });
  let before = null;
  area.addEventListener('pointerdown', () => { before = marked ? statement(area.value.split('\n'), marked) : null; });
  area.addEventListener('click', e => {
    if (!touch || area.inputMode !== 'none' || area.selectionStart !== area.selectionEnd) return;
    const row = Math.floor((e.clientY - under.getBoundingClientRect().top - 10) / high()), n = tops().findLastIndex(t => t <= row) + 1;
    if (before && n >= before[0] && n <= before[1]) open_keys();
  });
  area.addEventListener('focus', () => pose());
  area.addEventListener('blur', () => { if (!api.turning) { if (touch) area.inputMode = 'none'; pose(); } });
  strip.addEventListener('focusin', () => pose());
  strip.addEventListener('focusout', () => setTimeout(pose));
  const feel = () => { touch = coarse.matches; box.classList.toggle('touch', touch); area.inputMode = touch ? 'none' : 'text'; };
  /** Whether what begins in these lines ends in them, so that they can stand elsewhere. */
  const alone = lines => { const { n, low } = depth(parts(lines.join('\n')).out); return !n && !low; };
  /** Put the statement elsewhere, twice, or away. */
  function arrange(n, how) {
    const lines = area.value.split('\n'), [a, z] = statement(lines, n), part = lines.slice(a - 1, z);
    let to = a;
    if (how === 'copy') { lines.splice(z, 0, ...part); to = z + 1; }
    else if (how === 'away') { lines.splice(a - 1, part.length); to = Math.min(a, lines.length); }
    else if (how === 'up' && a > 1) { [to] = statement(lines, a - 1); lines.splice(a - 1, part.length); lines.splice(to - 1, 0, ...part); }
    else if (how === 'down' && z < lines.length) { const [, y] = statement(lines, z + 1); lines.splice(y, 0, ...part); lines.splice(a - 1, part.length); to = a + y - z; }
    else return;
    const top = view.scrollTop;
    put(0, area.value.length, lines.join('\n'), 0);
    view.scrollTop = top;
    mark(lines[to - 1]?.trim() ? to : 0);
    at(to, lines);
    const y = tops()[to - 1] * high();
    if (y < view.scrollTop || y + 40 > view.scrollTop + view.clientHeight) view.scrollTop = Math.max(0, y - view.clientHeight / 3);
    pose();
  }
  box.append(grip, view, guide.box, foot, find, el('div', { className: 'bar' }, book, seek, said, speech, shape));
  // Outside, lines are counted in the whole script.
  const at = (n, lines) => { const t = lines.join('\n'); shown_at(outward(t, n), unfold(t).split('\n')); };

  let drawn = [];
  /** Only lines that look otherwise than before are drawn again, so that typing stays quick on a phone. */
  function patch(now) {
    if (!drawn.length) under.replaceChildren();
    let a = 0, z = 0;
    const n = Math.min(now.length, drawn.length);
    while (a < n && now[a] === drawn[a]) a++;
    while (z < n - a && now[now.length - 1 - z] === drawn[drawn.length - 1 - z]) z++;
    const old = [...under.children].slice(a, drawn.length - z), next = under.children[drawn.length - z] ?? null, bag = document.createDocumentFragment();
    for (const h of now.slice(a, now.length - z)) { const d = document.createElement('div'); d.innerHTML = h; bag.append(d); }
    old.forEach(d => d.remove());
    under.insertBefore(bag, next);
    drawn = now;
  }
  function show() {
    const t = area.value;
    if (t !== last) {
      last = t;
      // Very long files stay quick without colors.
      const html = t.length < 300000 ? paint(t).replace(/▸ ([^\n]*) ·[^\n]*/g, m => m.replace(/<[^>]*>/g, '')).replace(/▸ ([^\n<]*) ·\w+/g, (m, s) => `<i class="fold">${m.slice(0, 2 + s.length)}</i><i class="fold no">${m.slice(2 + s.length)}</i>`) : safe(t) + '\n';
      if (wide) patch(lined(html)); else { under.innerHTML = html; drawn = []; }
    }
    const at = tops(), n = at.length - 1;
    let whole = 0;
    const count = t.split('\n').map(l => { const n = whole + 1; whole += behind(l)?.n ?? 1; return n; });
    const beside = Array.from({ length: n }, (_, i) => (i + 1 === wrong ? `<b>${count[i]}</b>` : i + 1 === marked ? `<u>${count[i]}</u>` : count[i]) + (touch ? '' : blocks.has(i + 1) ? `<s data-n="${i + 1}">⌄</s>` : '<s></s>') + '\n'.repeat(at[i + 1] - at[i])).join('');
    if (beside !== nums.said) nums.innerHTML = nums.said = beside;
  }
  /** Where fingers are used, and on narrow screens, long lines go on below. Alt+Z says otherwise. Then the rows
   * are those that the browser makes, so that words stay whole and letters of any width are counted right. */
  let wide = 0, counted = ['', 0, []], wraps = null;
  try { wraps = JSON.parse(localStorage.getItem('lilavati.wrap')); } catch { /* storage is off */ }
  const measure = () => {
    const w = box.clientWidth, on = w > 0 && (wraps ?? (w < 600 || matchMedia('(pointer: coarse)').matches));
    box.classList.toggle('wraps', on);
    return on ? area.clientWidth : 0;
  };
  const high = () => parseFloat(getComputedStyle(area).lineHeight);
  /** The row in which each line begins, and one more. */
  function tops() {
    if (counted[0] === area.value && counted[1] === wide) return counted[2];
    let out;
    if (wide && under.firstElementChild) {
      const h = high(), all = [...under.children], from = all[0].offsetTop, last = all.at(-1);
      out = all.map(d => Math.round((d.offsetTop - from) / h));
      out.push(out.at(-1) + Math.max(1, Math.round(last.offsetHeight / h)));
    } else out = area.value.split('\n').concat('').map((_, i) => i);
    counted = [area.value, wide, out];
    return out;
  }
  const refit = () => { if (!view.offsetParent) return; const w = measure(); if (w !== wide) { wide = w; if (last !== null) { last = null; show(); if (marked) mark(marked); if (!find.hidden) draw_hits(); wise.draw(); } } };
  new ResizeObserver(refit).observe(area);
  /** Where a letter stands, from the first one of the script. */
  const spot = p => {
    const t = area.value, start = t.lastIndexOf('\n', p - 1) + 1, n = t.slice(0, p).split('\n').length;
    if (!wide) return { x: `${p - start}ch`, y: (n - 1) * high() };
    const line = under.children[n - 1], r = document.createRange(), walk = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
    let left = p - start, node = null, at;
    while (walk.nextNode()) { node = walk.currentNode; if (left <= node.data.length) break; left -= node.data.length; }
    if (node) { r.setStart(node, Math.min(left, node.data.length)); at = r.getClientRects()[0]; }
    const from = under.getBoundingClientRect(), h = high();
    return at ? { x: `${at.left - from.left - 8}px`, y: Math.floor((at.top + at.height / 2 - from.top - 10) / h) * h } : { x: '0px', y: tops()[n - 1] * h };
  };
  /** The rows that some letters take, in long lines that go on below. */
  const span = (p, n) => {
    const t = area.value, start = t.lastIndexOf('\n', p - 1) + 1, line = under.children[t.slice(0, p).split('\n').length - 1], r = document.createRange(), h = high(), from = under.getBoundingClientRect();
    if (!line) return [];
    const walk = document.createTreeWalker(line, NodeFilter.SHOW_TEXT), out = [];
    let at = start;
    while (walk.nextNode() && at < p + n) {
      const d = walk.currentNode, a = Math.max(0, p - at), z = Math.min(d.data.length, p + n - at);
      if (z > a) { r.setStart(d, a); r.setEnd(d, z); for (const b of r.getClientRects()) if (b.width) { const y = Math.floor((b.top + b.height / 2 - from.top - 10) / h) * h, l = out.at(-1), x = b.left - from.left - 8; if (l?.y === y && Math.abs(l.x + l.w - x) < 2) l.w = x + b.width - l.x; else out.push({ x, y, w: b.width }); } }
      at += d.data.length;
    }
    return out;
  };
  /** The cursor stays where it can be seen, also when a keyboard comes up. */
  const seen = () => { if (document.activeElement !== area) return; const h = high(), y = 10 + spot(area.selectionEnd).y; if (y < view.scrollTop + 4) view.scrollTop = Math.max(0, y - h); else if (y + 2 * h > view.scrollTop + view.clientHeight) view.scrollTop = y + 2 * h - view.clientHeight; };
  // Undo that also knows changes made without typing, and by others.
  let past = [], ahead = [], now = { text: '', at: 0 }, since = 0;
  const wise = names({ area, el, ask, value, reveal: n => reveal(n), spot, span, high, wide: () => wide, put: (...a) => { put(...a); refresh(); }, go: (n, only, p, len) => { if (p === undefined) return go(n); go(n, true); if (!touch) area.focus({ preventScroll: true }); area.setSelectionRange(p, p + (touch ? 0 : len)); if (touch) mark(n); wise.draw(); at(n, area.value.split('\n')); }, strip: chips => { if (!chips) return refresh(); offer = null; strip.classList.remove('offers'); strip.replaceChildren(...chips); strip.hidden = false; }, field: () => pose(), own: () => own, tables });
  page.append(wise.layer, wise.card);
  const refresh = () => { const n = marked || line_at(area.selectionStart); if (area.value.split('\n')[n - 1]?.trim()) values(n); else strip.hidden = true; };
  // ---- blocks folded away. The script itself stays as it is, so nothing is written and nothing can be undone.
  let blocks = new Map();
  /** What can be folded, by the line it begins on: from pairs that the engine found. */
  function foldable() {
    blocks = new Map();
    const lines = area.value.split('\n');
    for (const [a, z] of wise.blocks) if (z - a > 2 && !HEAD.test(lines[a - 1]) && !(blocks.get(a) >= z)) blocks.set(a, z);
  }
  function shown(text, p) {
    const top = view.scrollTop;
    area.value = text;
    p = Math.min(p, text.length);
    area.setSelectionRange(p, p);
    now = { text, at: p };
    band.hidden = true; marked = 0;
    wise.learn(); foldable(); show(); wise.draw(); pose();
    if (!find.hidden) look_up();
    view.scrollTop = top;
  }
  const start_of = (t, n) => t.split('\n').slice(0, n - 1).join('\n').length + (n > 1 ? 1 : 0);
  /** Fold the block that begins on line `n`, or every outer one. */
  function tuck_in(n) {
    const t = area.value, whole = unfold(t), out = k => outward(t, k), spans = tucked(t).filter(s => n && !(s[0] > out(n) && s[1] < out(blocks.get(n))));
    let end = 0;
    for (const [a, z] of n ? [[n, blocks.get(n)]] : [...blocks].sort((x, y) => x[0] - y[0])) if (a >= end) { spans.push([out(a) + 1, out(z) - 1]); end = z; }
    const next = tuck(whole, spans, t);
    shown(next, start_of(next, inward(next, out(n || line_at(area.selectionStart)))) + (n ? t.split('\n')[n - 1].length : 0));
  }
  /** Open the fold on line `n` of what is shown, or all. */
  function open_up(n) {
    const t = area.value, first = n ? outward(t, n) : outward(t, line_at(area.selectionStart)), whole = unfold(t), next = tuck(whole, n ? tucked(t).filter(s => s[0] !== first) : [], t);
    shown(next, start_of(next, inward(next, first)) + (/^\s*/.exec(next.split('\n')[inward(next, first) - 1] ?? '')[0].length));
  }
  const folded = n => behind(area.value.split('\n')[n - 1])?.block;
  /** Line `n` of the whole script, opened if it stands in a fold. Gives where it is shown now. */
  function reveal(n) { for (let k = inward(area.value, n); folded(k); k = inward(area.value, n)) open_up(k); return inward(area.value, n); }
  nums.addEventListener('mousedown', e => e.preventDefault());
  nums.addEventListener('click', e => { const n = +e.target.closest?.('[data-n]')?.dataset.n; if (n) tuck_in(n); });
  // With a mouse the words that fit stand at the cursor. The row below keeps its place for values.
  const list = el('div', { className: 'asks', hidden: true });
  page.append(list);
  let picked = -1;
  function pick(d) {
    const b = [...list.children];
    picked = (picked + d + b.length) % b.length;
    b.forEach((x, i) => x.classList.toggle('on', i === picked));
    b[picked]?.scrollIntoView({ block: 'nearest' });
  }
  const unlist = () => { list.hidden = true; picked = -1; };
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
    tell(write(api.whole = unfold(area.value)));
  }
  function tell(m) {
    wrong_at = m?.line ?? 0;
    wrong = wrong_at ? inward(area.value, wrong_at) : 0;
    wise.learn(); foldable();
    said.textContent = m ? (m.line ? `Line ${m.line}: ` : '') + (wise.wrong(wrong) ?? m.what) : wise.count ? `${say('Works')} · ${say(wise.count > 1 ? '{0} hints' : '1 hint').replace('{0}', wise.count)}` : say('Works');
    said.classList.toggle('bad', !!m);
    light.classList.toggle('bad', !!m);
    light.title = said.textContent;
    // While somebody types there is always something unfinished. After a pause it is told above the keyboard too.
    clearTimeout(tell.late);
    if (!m) box.classList.remove('stuck'); else tell.late = setTimeout(() => { box.classList.add('stuck'); seen(); }, 1500);
    show();
    // Somebody is at this line: what is wrong on it can be mended right there.
    if (!offer && document.activeElement === area && area.selectionStart === area.selectionEnd && !strip.querySelector(':focus')) { const n = line_at(area.selectionStart), t = wise.tips(n, n); if (t.length) { strip.classList.remove('offers'); strip.replaceChildren(...t); strip.hidden = false; } }
  }
  const changed = () => { if (!find.hidden) queueMicrotask(look_up); note(); mark(0); show(); help(); seen(); clearTimeout(timer); timer = setTimeout(flush, 180); };
  area.oninput = e => {
    // What was pasted has its long tables folded at once.
    if (e.inputType === 'insertFromPaste') { const short = fold(area.value); if (short !== area.value) { const left = area.value.length - area.selectionStart; area.value = short; const p = Math.max(0, short.length - left); area.setSelectionRange(p, p); } }
    changed();
  };
  // Elsewhere nobody knows what a folded line stands for.
  for (const k of ['copy', 'cut']) area.addEventListener(k, e => {
    const { selectionStart: a, selectionEnd: z } = area, s = area.value.slice(a, z), whole = unfold(s);
    if (whole === s) return;
    e.preventDefault();
    e.clipboardData.setData('text/plain', whole);
    if (k === 'cut') { put(a, z, ''); help(); }
  });
  const type = s => { put(area.selectionStart, area.selectionEnd, s); help(); seen(); };
  const by_one = d => { const p = Math.max(0, Math.min(area.value.length, (d < 0 ? area.selectionStart : area.selectionEnd) + d)); area.setSelectionRange(p, p); seen(); };
  const PAIRS = { '(': ')', '{': '}', '[': ']', '"': '"' };
  /** Two signs that belong together, around what is chosen, with the cursor between them. */
  function pair(c) {
    const { selectionStart: a, selectionEnd: z, value: t } = area;
    if (a === z && t[a] === c && c === '"') return area.setSelectionRange(a + 1, a + 1);
    const inner = t.slice(a, z), gap = c === '{' && !inner ? ' ' : '';
    put(a, z, c + gap + inner + gap + PAIRS[c], inner ? undefined : 1 + gap.length);
    help(); seen();
  }
  // What closes something can be typed over if it was put there by itself.
  let closing = [];
  area.addEventListener('beforeinput', e => {
    const { selectionStart: a, selectionEnd: z, value: t } = area;
    if (e.isComposing) return;
    // The line of a fold can go as a whole, but not in parts.
    const from = t.lastIndexOf('\n', a - 1) + 1, to = (t.indexOf('\n', z) + 1 || t.length + 1) - 1;
    if (behind(t.slice(from, to)) && !(a === from && z >= to && a !== z)) { e.preventDefault(); return help(); }
    if (e.inputType === 'deleteContentBackward' && a === z && PAIRS[t[a - 1]] === t[a] && closing.at(-1) === t.length - a) { e.preventDefault(); closing.pop(); put(a - 1, a + 1, ''); help(); return; }
    if (e.inputType !== 'insertText' || !e.data || e.data.length > 2) return;
    // A phone makes nice quotes and dashes of plain ones. A script needs the plain ones.
    const plain = { '\u201c': '"', '\u201d': '"', '\u2018': "'", '\u2019': "'", '\u2014': '--' }[e.data], words = parts(t.slice(0, a)).out.at(-1), inside = words?.kind === 'text' && words.to === a && !/^(["']).*\1$/s.test(words.s);
    const c = plain && !(inside && (/\u201e|\u201c/.test(words.s) || e.data !== '\u201d' && e.data !== '\u201c')) ? plain : e.data;
    if (a === z && closing.length && closing.at(-1) === t.length - a && t[a] === c) { e.preventDefault(); closing.pop(); area.setSelectionRange(a + 1, a + 1); help(); return; }
    if (c === '--' && t[a - 1] === '-') { e.preventDefault(); return type('-'); }
    if (PAIRS[c] && !inside && (a !== z || /^$|[\s)}\],]/.test(t[a] ?? ''))) {
      e.preventDefault();
      if (a !== z) return pair(c);
      put(a, a, c + PAIRS[c], 1);
      closing.push(t.length - a + 1);
      help(); seen();
    } else if (c !== e.data) { e.preventDefault(); type(c); }
  });
  area.addEventListener('blur', () => { closing = []; });
  area.onkeydown = e => {
    const { selectionStart: a, selectionEnd: b, value: t } = area, start = t.lastIndexOf('\n', a - 1) + 1;
    wise.card.hidden = true;
    if (!list.hidden && !e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); return pick(e.key === 'ArrowDown' ? 1 : picked < 0 ? 0 : -1); }
      if ((e.key === 'Enter' || e.key === 'Tab') && picked >= 0) { e.preventDefault(); return list.children[picked].click(); }
    }
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && /^Bracket(Left|Right)$/.test(e.code)) {
      e.preventDefault();
      const n = line_at(a);
      if (e.code === 'BracketRight') { const k = folded(n) ? n : folded(n + 1) ? n + 1 : 0; return k ? open_up(k) : undefined; }
      // The nearest block around the cursor.
      const k = blocks.has(n) ? n : [...blocks].filter(([x, z]) => x < n && z >= n).sort((x, y) => y[0] - x[0])[0]?.[0];
      return k ? tuck_in(k) : undefined;
    }
    if (folded(line_at(a)) && a === b && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); return open_up(line_at(a)); }
    if (e.key === 'F2') { e.preventDefault(); return wise.rename(); }
    if (e.key === 'F12') { e.preventDefault(); return wise.follow(a, e.shiftKey); }
    if (e.key === 'F8') { e.preventDefault(); return wise.next(); }
    if ((e.ctrlKey || e.metaKey) && e.key === ' ') { e.preventDefault(); return help(); }
    if ((e.ctrlKey || e.metaKey) && e.key === '.') { e.preventDefault(); return strip.querySelector('.tip.first')?.click(); }
    if (e.altKey && e.shiftKey && e.code === 'KeyF') { e.preventDefault(); return order(); }
    if (e.key === 'F1') { e.preventDefault(); return read(true); }
    if ((e.ctrlKey || e.metaKey) && /^[zy]$/i.test(e.key)) { e.preventDefault(); return e.shiftKey || e.key.toLowerCase() === 'y' ? api.redo() : api.undo(); }
    if (e.key === 'Tab' && !e.ctrlKey && !e.altKey) {
      e.preventDefault();
      if (offer && !e.shiftKey && a === b) return offer();
      if (a === b && !e.shiftKey) return type('  ');
      const end = t.indexOf('\n', b - (b > a ? 1 : 0)) < 0 ? t.length : t.indexOf('\n', b - (b > a ? 1 : 0)), part = t.slice(start, end);
      const next = each(part, l => e.shiftKey ? l.replace(/^ {1,2}/, '') : l && '  ' + l);
      put(start, end, next); area.setSelectionRange(start, start + next.length);
    } else if (e.key === 'Enter' && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      const before = t.slice(start, a), pad = before.match(/^\s*/)[0], opens = /(\bdo|\bthen|\belse|\brepeat|\{|\(|\[|\bfunction\b.*\))\s*$/.test(before), rest = t.slice(b, (t.indexOf('\n', b) + 1 || t.length + 1) - 1);
      // What was opened here gets its end, unless it has one below.
      const below = t.slice(b + rest.length).split('\n').find(l => l.trim()) ?? '', far = /^\s*/.exec(below)[0].length, block = /(\bdo|\bthen|\bfunction\b[^()]*\([^()]*\))\s*$/.test(before) && /^\s*[)}\],;]*\s*$/.test(rest) && !/^\s*elseif\b/.test(before);
      const needs = block && depth(parts(before).out).n > 0 && !(far > pad.length || far === pad.length && /^\s*(end|else|elseif|until)\b/.test(below)), shuts = /[{([]\s*$/.test(before) && /^\s*[})\]]/.test(rest);
      if (needs || shuts) { const inner = '\n' + pad + '  '; put(a, b, inner + '\n' + pad + (needs ? 'end' : ''), inner.length); closing = []; help(); seen(); return; }
      type('\n' + pad + (opens ? '  ' : ''));
    } else if (e.key === '/' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      const end = t.indexOf('\n', b) < 0 ? t.length : t.indexOf('\n', b), part = t.slice(start, end), off = unfold(part).split('\n').every(l => /^\s*(--|$)/.test(l));
      put(start, end, each(part, l => off ? l.replace(/^(\s*)-- ?/, '$1') : l.trim() ? '-- ' + l : l, true));
      // Several lines stay chosen, to take it back at once.
      if (a !== b) area.setSelectionRange(start, start + area.value.length - t.length + end - start);
    } else if (e.altKey && !e.ctrlKey && !e.metaKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
      // The lines go up or down, or with Shift a copy of them.
      e.preventDefault();
      const end = t.indexOf('\n', b) < 0 ? t.length : t.indexOf('\n', b), part = t.slice(start, end), up = e.key === 'ArrowUp';
      if (e.shiftKey) { put(start, end, part + '\n' + part); const d = up ? 0 : part.length + 1; area.setSelectionRange(a + d, b + d); }
      else if (up && start) { const p = t.lastIndexOf('\n', start - 2) + 1, d = p - start; put(p, end, part + '\n' + t.slice(p, start - 1)); area.setSelectionRange(a + d, b + d); }
      else if (!up && end < t.length) { const z = t.indexOf('\n', end + 1) < 0 ? t.length : t.indexOf('\n', end + 1), d = z - end; put(start, z, t.slice(end + 1, z) + '\n' + part); area.setSelectionRange(a + d, b + d); }
      seen();
    } else if (e.altKey && e.code === 'KeyZ') {
      e.preventDefault();
      wraps = !wide;
      try { localStorage.setItem('lilavati.wrap', wraps); } catch { /* storage is off */ }
      refit(); seen();
    } else if (e.key === 'Escape') { if (offer) { offer = null; strip.hidden = true; unlist(); } else area.blur(); }
  };
  /** Show a line, such as the one that made what was tapped. */
  function go(n, only) {
    const t = area.value.split('\n'), at = t.slice(0, n - 1).join('\n').length + (n > 1 ? 1 : 0);
    if (only) { mark(n); if (!n) return show(); } else { area.focus({ preventScroll: true }); area.setSelectionRange(at, at + (t[n - 1] ?? '').length); }
    const h = high();
    view.scrollTo({ top: Math.max(0, (tops()[n - 1] ?? 0) * h - view.clientHeight / 2 + h), behavior: 'auto' });
  }
  /** Color the lines of a statement. */
  function mark(n) {
    marked = n;
    band.hidden = !n;
    pose();
    if (!n) { strip.hidden = true; return; }
    const [a, z] = statement(area.value.split('\n'), n), h = high(), y = tops();
    band.style.marginTop = 10 + y[a - 1] * h + 'px';
    band.style.height = (y[Math.min(z, y.length - 1)] - y[a - 1]) * h + 'px';
    show();
    values(n);
  }
  /** A table of texts is easier to change as a table than between commas. */
  function table_of(at) {
    const t = area.value.slice(0, at), all = [...t.matchAll(/^[ \t]*(?:local\s+\w+\s*=\s*)?(?:texts\s*\(\s*"([^"]+)"\s*,\s*|words\s*\(?\s*|(data)\s*\(\s*"[^"]*"\s*,\s*)\[(=*)\[/gm)], m = all.at(-1);
    if (!m || t.slice(m.index).includes(`]${m[3]}]`)) return null;
    const chip = (words, onclick, small) => el('button', { className: 'first', onpointerdown: e => e.preventDefault(), onclick }, words, small ? el('small', {}, small) : null), v = area.value, a = m.index + m[0].length + 1, z = v.indexOf(`\n]${m[3]}]`, a - 1), body = v.slice(a, z), there = behind(body);
    const swap = s => { put(a, z, s, 0); mark(0); help(); };
    return [m[2] ? null : chip('Open as a table', () => library(m[1] ?? 'words'), m[1] ?? 'words'),
      z < a || there?.block ? null : there ? chip('Show it here', () => swap(there.body)) : body.split('\n').length > 8 ? chip('Fold away', () => swap(token(body))) : null].filter(Boolean);
  }
  /** What fits where the cursor is. Tab takes the first. */
  let offer = null;
  function help() {
    offer = null;
    unlist();
    if (area.selectionStart !== area.selectionEnd) return;
    const table = table_of(area.selectionStart);
    strip.classList.remove('offers');
    if (table) { strip.replaceChildren(...table); strip.hidden = false; return; }
    const all = wise.offers();
    if (!all.length) return values(0);
    const chips = all.slice(0, touch ? 14 : 40).map(o => {
      const take = () => { const c = o.put.indexOf('|'), z = area.selectionStart; unlist(); put(o.from, o.put.endsWith('"') && area.value[z] === '"' ? z + 1 : z, o.put.replace('|', ''), c < 0 ? undefined : c); area.focus({ preventScroll: true }); help(); };
      offer ??= take;
      return el('button', { className: take === offer ? 'first' : '', onpointerdown: e => e.preventDefault(), onclick: take }, el('b', {}, o.label), o.small ? el('small', {}, o.small) : null);
    });
    if (touch) {
      strip.classList.add('offers');
      strip.replaceChildren(...chips, ...meaning());
      strip.hidden = false;
      strip.scrollLeft = 0;
      return;
    }
    strip.replaceChildren(...meaning()); strip.hidden = !strip.children.length;
    list.replaceChildren(...chips);
    list.hidden = false;
    const { x, y } = spot(all[0].from), h = high();
    list.style.left = `calc(${nums.offsetWidth}px + ${x})`;
    // Above the line if there is more room.
    const room = view.scrollTop + view.clientHeight - (y + 10 + h), tall = Math.min(chips.length, 8) * 28 + 10, over = room < tall && y + 10 - view.scrollTop > room;
    list.style.top = over ? 'auto' : `${y + 12 + h}px`; list.style.bottom = over ? `${page.offsetHeight - y - 8}px` : 'auto';
    list.style.marginLeft = '0'; const r = list.getBoundingClientRect(), v = view.getBoundingClientRect();
    if (r.right > v.right - 6) list.style.marginLeft = `${v.right - 6 - r.right}px`;
  }
  /** The values of a statement, to change without typing. */
  function values(n) {
    offer = null;
    unlist();
    strip.classList.remove('offers');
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
const plain = v => JSON.stringify(v).replace(/\\u[\da-f]{4}/g, '');
        const f = el(touch ? 'textarea' : 'input', { value: text, onchange: () => { clearTimeout(f.t); set(p, plain(f.value)); }, onkeydown: e => { if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); f.blur(); } } });
        if (touch) f.rows = 1; else f.size = Math.max(6, Math.min(26, text.length));
        // The result follows while the words are typed.
        f.oninput = () => { clearTimeout(f.t); f.t = setTimeout(() => { const s = plain(f.value); put(p.at, p.to, s); p.to = p.at + s.length; band.hidden = false; }, 200); };
        chips.push(el('label', {}, key || 'words', f));
      } else if (p.kind === 'word' && !met.has(p.s) && out[i + 1]?.s !== '=') {
        // A setting that is used here is set somewhere else.
        const at = lines.findIndex(l => new RegExp(`^\\s*local\\s+${p.s}\\s*=\\s*setting\\b`).test(l));
        if (at >= 0 && (at + 1 < a || at + 1 > z)) { met.add(p.s); chips.push(el('button', { onclick: () => go(at + 1, true) }, lines[at].match(/label\s*=\s*"([^"]*)"/)?.[1] ?? p.s, el('small', {}, `setting, line ${at + 1}`))); }
      }
    });
    for (const p of own) if (out.some((o, i) => o.kind === 'word' && o.s === p.name && out[i + 1]?.s !== '=') && (p.from || p.line < a || p.line > z)) chips.push(el('button', { onclick: () => go(p.line, true) }, p.name, el('small', {}, p.from ? `component from ${p.from}` : `component, line ${p.line}`)));
    if (/^(card|row|column|text|heading|kpi|image|box|chart|draw|web|html)\b/.test(lines[a - 1])) chips.push(el('button', { onclick: () => reuse(a, z) }, 'Make reusable'));
    if (document.activeElement === area) { if (touch) chips.push(...meaning()); else chips.unshift(...meaning()); }
    if (area.selectionStart === area.selectionEnd && area.selectionStart >= from && area.selectionStart <= from + src.length) chips.unshift(...wise.about());
    chips.unshift(...wise.tips(a, z));
    const table = table_of(document.activeElement === area ? area.selectionStart : from + (lines[a - 1].match(/^.*?\[=*\[/)?.[0].length ?? 0));
    if (table) chips.unshift(...table);
    if (blocks.has(n)) chips.push(el('button', { onclick: () => { tuck_in(n); if (touch) mark(n); } }, 'Fold away'));
    if (touch && !typing() && alone(lines.slice(a - 1, z))) {
      const beside = i => { if (i < 1 || i > lines.length) return false; const [x, y] = statement(lines, i); return (i < a ? y === i : x === i) && alone(lines.slice(x - 1, y)); }, row = (sign, name, how) => chips.push(el('button', { ariaLabel: say(name), title: say(name), onclick: () => arrange(n, how) }, sign));
      if (beside(a - 1)) row('↑', 'Move up', 'up');
      if (beside(z + 1)) row('↓', 'Move down', 'down');
      row('Copy', 'Copy', 'copy');
      row('Delete', 'Delete', 'away');
    }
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
  let where = 0, spotted = -1;
  document.addEventListener('selectionchange', () => {
    if (document.activeElement !== area) return;
    const p = area.selectionStart, n = line_at(p);
    if (p === spotted) return;
    spotted = p;
    const far = n !== where;
    where = n;
    clearTimeout(document.at);
    if (!list.hidden && !timer) unlist();
    document.at = setTimeout(() => {
      const l = area.value.split('\n');
      wise.draw();
      if (far) at(n, l);
      if (touch && !typing()) mark(l[n - 1]?.trim() ? n : 0); else if (!offer) { if (l[n - 1]?.trim()) values(n); else strip.hidden = true; }
    }, 140);
  });
  // ---- find, replace, and the parts of the script to jump to
  let hits = [], hit = 0;
  const times = (s, q) => { if (q === q.toLowerCase()) s = s.toLowerCase(); let n = 0; for (let i = s.indexOf(q); i >= 0; i = s.indexOf(q, i + q.length)) n++; return n; };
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
    // What is folded away is looked through as well.
    const lines = t.split('\n'), tucked = !q ? [] : lines.flatMap((l, i) => { const n = behind(l) ? times(behind(l).body, q) : 0; return n ? [[i + 1, n, behind(l).block ? lines[i - 1].trim().slice(0, 30) : /^[^"[]*"([^"]+)"/.exec(lines[i - 1])?.[1] ?? 'words', behind(l).block || /^\s*(?:local\s+\w+\s*=\s*)?data\b/.test(lines[i - 1])]] : []; });
    parts_.hidden = !!q && !tucked.length;
    if (!q) outline(); else parts_.replaceChildren(...tucked.map(([n, many, name, rows]) => el('button', { onclick: () => { if (folded(n)) { const near = area.value.split('\n').slice(0, n - 1).join('\n').length; open_up(n); hit = Math.max(0, hits.findIndex(p => p > near)); return step(0); } if (!rows) return library(name, q); const a = lines.slice(0, n - 1).join('\n').length + 1, b = behind(lines[n - 1]).body; put(a, a + lines[n - 1].length, b, 0); hit = 0; look_up(); step(0); } }, name, el('small', {}, `${many} ×`))));
  }
  function draw_hits() {
    const h = high();
    marks.replaceChildren(...find.hidden ? [] : hits.slice(0, 400).map((p, i) => {
      const { x, y } = spot(p), z = wide ? spot(p + what.value.length) : null, one = z && z.y === y && parseFloat(z.x) > parseFloat(x);
      const b = el('b', { className: i === hit ? 'on' : '' });
      b.style.cssText = `top:${10 + y}px;left:calc(${wide ? 8 : 10}px + ${x});width:${one ? parseFloat(z.x) - parseFloat(x) + 'px' : `min(${Math.min(what.value.length, 200)}ch, calc(100% - ${wide ? 8 : 0}px - ${x}))`};height:${h}px`;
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
    const q = what.value.length, t = area.value;
    if (all && q) {
      let n = hits.length;
      let out = '', from = 0;
      for (const p of hits) { out += t.slice(from, p) + by.value; from = p + q; }
      const inner = new RegExp(what.value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), what.value === what.value.toLowerCase() ? 'gi' : 'g');
      out = (out + t.slice(from)).split('\n').map(l => { const b = behind(l)?.body, k = b ? times(b, what.value) : 0; n += k; return k ? token(b.replace(inner, () => by.value), behind(l).block) : l; }).join('\n');
      if (!n) return;
      put(0, t.length, out, 0);
      look_up();
      count.textContent = say(`${n} replaced`);
    } else if (hits.length) {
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
    unfold(area.value).split('\n').forEach((l, i) => {
      const m = /^\s*(?:local\s+\w+\s*=\s*)?(heading|data|sample|setting|newpage|page)\s*[({]?\s*"?([^"]*)/.exec(l), f = /^\s*(?:local\s+)?function\s+([\w.:]+)/.exec(l), c = /^-- +(.{2,40}?)\.?$/.exec(l);
      const h = !m && /\bheading\s*\(\s*"([^"]+)"/.exec(l);
      const w = /^\s*(?:texts\s*\(\s*"([^"]+)"|words\s*[({[])/.exec(l);
      if (w) seen.push([w[1] ?? 'words', 'texts', i + 1]);
      else if (h) seen.push([h[1], 'heading', i + 1]);
      else if (f) seen.push([f[1] + '()', 'function', i + 1]);
      else if (m && m[1] === 'newpage') seen.push(['New page', '', i + 1]);
      else if (m && m[1] === 'page') seen.push(['Page', 'size', i + 1]);
      else if (m && m[1] === 'sample') seen.push(['Payload', 'example', i + 1]);
      else if (m && (m[1] !== 'heading' || /heading\s*[({]?\s*"/.test(l))) seen.push([m[1] === 'setting' ? /label\s*=\s*"([^"]*)"/.exec(l)?.[1] ?? m[2] : m[2], m[1], i + 1]);
      else if (c && i > 1) seen.push([c[1], '', i + 1]);
    });
    parts_.replaceChildren(el('button', { className: 'main', title: 'Shift+Alt+F', onclick: () => order() }, 'Tidy up'), ...tucked(area.value).length ? [el('button', { className: 'main', onclick: () => open_up(0) }, 'Open all')] : blocks.size ? [el('button', { className: 'main', onclick: () => tuck_in(0) }, 'Fold all')] : [], ...seen.slice(0, 200).map(([name, kind, n]) => el('button', { onclick: () => { if (box.clientWidth < 460) search(false); const k = reveal(n); go(k, true); at(k, area.value.split('\n')); } }, name.slice(0, 40) || '…', el('small', {}, `${kind} ${n}`.trim()))));
  }
  function search(open) {
    if (!open && find.contains(document.activeElement)) document.activeElement.blur();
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
  /** Lines as far in as what they stand in. */
  function order() {
    const t = area.value, whole = unfold(t);
    let s;
    try { s = tidy(whole); } catch { return go(wrong || 1); }
    if (s === whole) return;
    const n = line_at(area.selectionStart), short = tuck(s, tucked(t), t), top = view.scrollTop;
    put(0, t.length, short, 0);
    const p = short.split('\n').slice(0, n).join('\n').length;
    area.setSelectionRange(p, p); view.scrollTop = top;
  }
  // ---- a mouse that rests on a word
  const letter = (x, y) => {
    for (const e of [area, under]) e.style.pointerEvents = e === area ? 'none' : 'auto';
    const c = document.caretPositionFromPoint?.(x, y) ?? (r => r && { offsetNode: r.startContainer, offset: r.startOffset })(document.caretRangeFromPoint?.(x, y));
    for (const e of [area, under]) e.style.pointerEvents = '';
    if (!c || !under.contains(c.offsetNode) || c.offsetNode.nodeType !== 3) return -1;
    const r = document.createRange(), line = wide ? [...under.children].findIndex(d => d.contains(c.offsetNode)) : 0, from = wide ? under.children[line] : under;
    r.setStart(from, 0); r.setEnd(c.offsetNode, c.offset);
    const w = document.createRange(); w.setStart(c.offsetNode, Math.max(0, c.offset - 1)); w.setEnd(c.offsetNode, Math.min(c.offsetNode.data.length, c.offset + 1));
    const b = w.getBoundingClientRect();
    if (x > b.right + 3 || x < b.left - 3 || y > b.bottom || y < b.top) return -1;
    return r.toString().length + (wide ? area.value.split('\n').slice(0, line).join('\n').length + (line ? 1 : 0) : 0);
  };
  let rests = 0;
  area.addEventListener('pointermove', e => {
    if (e.pointerType !== 'mouse') return;
    area.style.cursor = e.ctrlKey || e.metaKey ? 'pointer' : '';
    clearTimeout(rests);
    if (e.buttons || !list.hidden) { wise.card.hidden = true; return; }
    rests = setTimeout(() => { const p = letter(e.clientX, e.clientY), o = page.getBoundingClientRect(); wise.hover(p, Math.min(e.clientX - o.left, view.scrollLeft + view.clientWidth - 330), Math.floor((e.clientY - o.top - 10) / high() + 1) * high() + 12); }, wise.card.hidden ? 380 : 120);
  });
  view.addEventListener('pointerleave', () => { clearTimeout(rests); wise.card.hidden = true; });
  view.addEventListener('scroll', () => { wise.card.hidden = true; }, { passive: true });
  area.addEventListener('blur', () => { setTimeout(() => { if (document.activeElement !== area) unlist(); }, 150); });
  area.addEventListener('click', e => { if ((e.ctrlKey || e.metaKey) && !touch) wise.follow(area.selectionStart); });
  what.oninput = () => { hit = 0; look_up(); if (hits.length) { go(area.value.slice(0, hits[0]).split('\n').length, true); draw_hits(); } };
  what.onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); step(e.shiftKey ? -1 : 1); } };
  by.onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); swap(false); } };
  box.addEventListener('keydown', e => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') { e.preventDefault(); search(true); }
    else if (e.key === 'Escape' && !find.hidden && !area.matches(':focus')) { e.preventDefault(); search(false); area.focus({ preventScroll: true }); }
  });
  /** Put an example on lines of its own, below the statement with the cursor. */
  function insert(s) {
    const t = area.value, lines = t.split('\n'), n = t.slice(0, area.selectionStart).split('\n').length;
    let end = n;
    while (end < lines.length && inside(lines.slice(0, end).join('\n'))) end++;
    const at = lines.slice(0, end).join('\n').length;
    put(at, at, (lines[end - 1].trim() ? '\n' : '') + s);
    if (box.clientHeight < 500) read(false);
    go(area.value.slice(0, at + 1).split('\n').length, true);
  }
  // ---- the guide, which follows the cursor while it is open
  /** The word that the cursor is on or in, and the option. */
  function here() {
    const t = area.value, a = area.selectionStart;
    if (t.length > 300000) return [];
    const word = /\w*$/.exec(t.slice(0, a))[0] + /^\w*/.exec(t.slice(a))[0], { out, open } = parts(t.slice(0, a)), fn = open.at(-1)?.fn;
    if (word in (OPTIONS[fn] ?? {})) return [fn, word];
    if (OPTIONS[word]) return [word];
    // The option before the cursor, within these brackets only.
    const from = out.findLastIndex(p => p.depth === open.length && p.s === ',' || p.depth === open.length - 1 && '({['.includes(p.s));
    return OPTIONS[fn] ? [fn, out.slice(from + 1).find((p, i, l) => p.kind === 'word' && l[i + 1]?.s === '=')?.s] : [];
  }
  function read(open) {
    if (!open && guide.box.contains(document.activeElement)) document.activeElement.blur();
    guide.box.hidden = !open;
    book.setAttribute('aria-pressed', open);
    if (open && !guide.show(...here())) guide.list();
  }
  /** What the word at the cursor means, in a line. A tap opens the guide there. */
  function meaning() {
    // A name of the script's own means what the script says.
    if (wise.at()) return [];
    const [id, name] = here(), e = entry(id);
    if (!guide.box.hidden) { if (id) guide.show(id, name); return []; }
    if (!e) return [];
    const o = [...e.options, ...e.shared].find(o => o.name === name), s = o?.text ?? e.words[0] ?? '';
    return [el('button', { className: 'about', onpointerdown: e => e.preventDefault(), onclick: () => { read(true); guide.show(id, name); } }, name ?? id, el('small', {}, s.replace(/`/g, '').split(/(?<=[.:]) /)[0]))];
  }
  grip.onpointerdown = e => { grip.setPointerCapture(e.pointerId); grip.onpointermove = m => moved(m.clientX, m.clientY); };
  grip.onpointerup = grip.onpointercancel = () => { grip.onpointermove = null; moved(); };
  const api = {
    parts(json) { if (json !== api.last) { api.last = json; learn(json); guide.learn(own); if (area.value === last) { last = null; show(); } } },
    /** Whether the result is shown as pages or as on a phone. */
    /** The language on show, or nothing if there is no choice. */
    speech(code) { speech.hidden = !code; speech.textContent = `${code.toUpperCase()} ▾`; },
    shape(phone) { shape.textContent = say(phone ? 'Phone' : 'Page'); shape.title = say(phone ? 'Shown as on a phone. Press for the page' : 'Shown as pages. Press for the phone layout'); },
    flush, seen, told: tell,
    go: (n, only) => go(n && reveal(n), only), undo: () => back(past, ahead), redo: () => back(ahead, past),
    /** What the keyboard is up for: the script, words of a line, or a search. */
    get focused() { return document.activeElement === area ? 'script' : field() ? 'words' : box.contains(document.activeElement) ? 'search' : ''; },
    /** The keyboard was put away without leaving the field, as on Android. */
    rested() { if (touch && document.activeElement === area && area.inputMode !== 'none') rest(); },
    /** Show the text as it is now, with the cursor at the same words. */
    set(text, mistake) {
      const was = area.value;
      if (text !== api.whole || !was) { api.whole = text; text = text === unfold(was) ? was : again(text, was); } else text = was;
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
  feel();
  coarse.addEventListener('change', feel);
  pose();
  return api;
}
