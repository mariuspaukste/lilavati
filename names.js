// What the editor knows about the names in a script: where each is used, what it
// holds, what is most likely misspelled, and which words fit where the cursor is.
import { t as say } from './i18n.js';
import { OURS, WORDS, parts } from './paint.js';
import { OPTIONS, SHAPES, entry } from './guide.js';
import { behind, inward, outward, unfold } from './fold.js';

const NAME = /^[A-Za-z_]\w*$/;
/** Functions of Lua itself, by the table they are in. */
const LIBRARY = {
  string: 'byte char find format gmatch gsub len lower match rep reverse sub upper', table: 'concat insert remove sort unpack', utf8: 'char codepoint len offset',
  math: 'abs ceil exp floor huge log max min pi random sqrt tointeger type',
};
/** How well a word fits what was typed. 0 is not at all. Beginnings come first, then beginnings of its parts, then letters in this order. */
export function fits(q, word) {
  if (word.startsWith(q)) return 100 - word.length / 100;
  const a = q.toLowerCase(), b = word.toLowerCase();
  if (b.startsWith(a)) return 90 - word.length / 100;
  if (a.length < 2) return 0;
  const at = b.indexOf(a);
  if (at > 0 && /[_\W]/.test(b[at - 1])) return 70 - word.length / 100;
  if (at > 0) return a.length > 2 ? 50 - at / 10 : 0;
  if (a.length < 3 || a[0] !== b[0]) return 0;
  let k = 0;
  for (const c of b) if (c === a[k]) k++;
  return k === a.length ? 20 - word.length / 100 : 0;
}
/** The code that the cursor is in, if it is inside a text with values: `… {here}`, {{ here }}. */
export function around(t, at) {
  const all = parts(t.slice(0, at)), last = all.out.at(-1);
  if (last?.kind !== 'text' || last.to !== at) return all;
  const s = last.s, plain = s[0] === '`';
  if (/^(["'])[^]*\1$/.test(s) && s.length > 1 || /^\[(=*)\[[^]*\]\1\]$/.test(s) || plain && s.length > 1 && /[^\\]`$/.test(s)) return all;
  const from = plain ? s.lastIndexOf('{') : Math.max(s.lastIndexOf('{{'), s.lastIndexOf('{%'));
  if (from < (plain ? 1 : 0) || s.indexOf(plain ? '}' : s[from + 1] === '%' ? '%}' : '}}', from) >= 0 || plain && s[from - 1] === '\\') return all;
  const k = last.at + from + (plain ? 1 : 2);
  return parts(t.slice(k, at), k);
}

export function names({ area, el, ask, value, reveal, spot, span, high, wide, put, go, strip, field, own, tables }) {
  let known = { names: [], tips: [], pairs: [] }, starts = [], text = '';
  const layer = el('div', { className: 'hits tips' }), card = el('div', { className: 'card-tip', hidden: true });
  // ---- places: the engine counts in the whole script, the editor in what is shown
  const place = ([l, c]) => { const n = inward(text, l + 1) - 1; return n < starts.length && !behind(text.slice(starts[n], starts[n + 1] - 1)) ? starts[n] + c : -1; };
  const outside = p => { const n = text.slice(0, p).split('\n').length; return { line: outward(text, n) - 1, col: p - starts[n - 1] }; };
  const row = p => { let a = 0, z = starts.length; while (a < z) { const m = a + z >> 1; if (starts[m] <= p) a = m + 1; else z = m; } return a; };
  function learn() {
    text = area.value;
    starts = [0];
    for (let i = text.indexOf('\n'); i >= 0; i = text.indexOf('\n', i + 1)) starts.push(i + 1);
    const j = text.length < 300000 ? ask() : {};
    known = {
      // `far`: every place in the whole script, also where lines are folded away.
      names: (j.names ?? []).map(n => ({ ...n, home: n.at, span: [n.from, n.to], at: place(n.at), from: place(n.from), to: place(n.to), uses: n.uses.map(place), writes: n.writes.map(place), far: [...new Map([n.at, ...n.writes, ...n.uses].map(p => [p.join(), p])).values()].sort((a, b) => a[0] - b[0] || a[1] - b[1]) })),
      pairs: (j.pairs ?? []).map(([a, n, z, m]) => [place(a), n, place(z), m]),
      tips: (j.tips ?? []).map(t => {
        const at = place(t.at), to = place(t.to), fix = t.fix && { ...t.fix, at: place(t.fix.at), to: place(t.fix.to) };
        if (at >= 0) return { ...t, at, to, fix: fix && fix.at >= 0 && fix.to >= 0 ? fix : null };
        // In a fold: its line is marked, and opens.
        const n = inward(text, t.at[0] + 1) - 1, from = starts[n] ?? 0, line = text.slice(from).split('\n')[0], s = line.length - line.trimStart().length;
        return { ...t, at: from + s, to: from + Math.max(s + 1, line.lastIndexOf(' ·')), fix: null, inside: t.at[0] + 1 };
      }),
    };
    kept.clear();
    draw();
  }
  // sum += 1 both asks for it and sets it.
  const all = n => [...new Set([n.at, ...n.writes, ...n.uses])].filter(p => p >= 0).sort((a, b) => a - b);
  const fresh = () => text === area.value;
  /** The name at the cursor, if the script made it. */
  function at(p = area.selectionStart) {
    if (!fresh()) return null;
    const a = p - /\w*$/.exec(text.slice(0, p))[0].length, w = /^\w*/.exec(text.slice(a))[0];
    return w ? known.names.find(n => n.name === w && all(n).includes(a)) ?? null : null;
  }
  const later = (a, b) => a[0] > b[0] || a[0] === b[0] && a[1] > b[1];
  // ---- marks in the text
  const box = (p, n, kind) => {
    const h = high(), one = css => { const b = el('b', { className: kind }); b.style.cssText = `${css};height:${h}px`; return b; };
    // In long lines a word may stand in the next row, or in two.
    if (wide()) return span(p, n).map(r => one(`top:${10 + r.y}px;left:${8 + r.x}px;width:${r.w}px`));
    const { x, y } = spot(p);
    return [one(`top:${10 + y}px;left:calc(10px + ${x});width:${n}ch`)];
  };
  function draw() {
    if (!fresh()) return;
    const out = [], here = document.activeElement === area && area.selectionStart === area.selectionEnd ? area.selectionStart : -1;
    for (const t of known.tips.slice(0, 60)) if (t.level) out.push(...box(t.at, Math.max(1, Math.min(t.to, (text.indexOf('\n', t.at) + 1 || text.length + 1) - 1) - t.at), t.level > 1 ? 'bad' : 'odd'));
    const n = here >= 0 && at(here);
    if (n && all(n).length > 1) for (const p of all(n).slice(0, 200)) out.push(...box(p, n.name.length, 'use'));
    const pair = here >= 0 && (known.pairs.find(([a, n, z, m]) => here === z + m || here === a) ?? known.pairs.find(([a, n, z, m]) => here > a && here <= a + n || here >= z && here < z + m));
    if (pair && !n) { out.push(...box(pair[0], pair[1], 'pair'), ...box(pair[2], pair[3], 'pair')); }
    layer.replaceChildren(...out);
  }
  // ---- what stands in a name while the script runs
  const kept = new Map();
  /** The name and the way to a field of it: payload.customer.name. */
  function chain(p) {
    const a = p - /(?:[A-Za-z_]\w*\s*\.\s*)*\w*$/.exec(text.slice(Math.max(0, p - 300), p))[0].length, z = p + /^\w*/.exec(text.slice(p))[0].length, [root, ...path] = text.slice(a, z).split(/\s*\.\s*/);
    return NAME.test(root) && !WORDS.has(root) ? { root, path, at: a } : null;
  }
  function holds({ root, path, at }, script) {
    const o = outside(at), k = JSON.stringify([root, path, o, script?.length]);
    if (!kept.has(k)) { let v = null; try { v = value({ name: root, path, ...o, ...script && { script } }); } catch { /* nothing to show */ } kept.set(k, v); }
    return kept.get(k);
  }
  const several = v => { const out = []; for (const x of v.values) { const l = out.at(-1); if (l?.[0] === x.text) l[1]++; else out.push([x.text, 1]); } const s = out.slice(0, 5).map(([t, n]) => n > 1 ? `${t} (${n}×)` : t).join(', '); return v.count > v.values.length || out.length > 5 ? `${s}, … (${v.count}×)` : s; };
  /** A name in one line, such as total = 42. */
  function said(p) {
    if (!fresh()) return null;
    const c = chain(p);
    if (!c || !c.path.length && (OURS.has(c.root) && !at(p)) || c.path.length && LIBRARY[c.root]) return null;
    const v = holds(c);
    if (!v || v.values.every(x => x.text === 'function')) return null;
    return { name: [c.root, ...c.path].join('.'), text: several(v), fields: v.values[0].fields ?? v.values[0].rows ?? [] };
  }
  // ---- buttons for the row below
  const chip = (words, small, onclick, kind = '') => el('button', { className: kind, onpointerdown: e => e.preventDefault(), onclick }, words, small ? el('small', {}, small) : null);
  const mend = t => { const f = t.fix; put(f.at, f.to, f.put, f.put.length); };
  const titled = t => t.fix ? t.fix.title.startsWith('Put ') ? say('Put {0}').replace('{0}', t.fix.title.slice(4)) : say(t.fix.title) : say('Look');
  /** Mistakes and slips of these lines, each with its mending. */
  const tips = (a, z) => fresh() ? known.tips.filter(t => row(t.at) >= a && row(t.at) <= z).slice(0, 4).map(t => t.fix ? chip(titled(t), t.what, () => mend(t), 'first tip') : chip('', t.what, () => visit(t), 'tip')) : [];
  /** To a hint, which may stand in a fold. */
  function visit(t) { if (t.inside) { reveal(t.inside); t = known.tips.find(x => x.what === t.what && !x.inside) ?? t; } go(row(t.at), true, t.at, 0); }
  function rename(n) {
    // Places that are folded away have to be changed too.
    if (n.far.some(p => place(p) < 0)) { for (const p of n.far) if (place(p) < 0) reveal(p[0] + 1); n = known.names.find(x => x.home.join() === n.home.join()) ?? n; }
    const f = el('input', { value: n.name, ariaLabel: say('New name'), autocapitalize: 'off', autocomplete: 'off', spellcheck: false, size: Math.max(8, n.name.length + 4) }), note = el('small', {}, `${all(n).length} ×`);
    const wrong = s => !NAME.test(s) || WORDS.has(s) ? say('Letters, digits and _ only') : s !== n.name && known.names.some(o => o.name === s && !later(o.span[0], n.span[1]) && !later(n.span[0], o.span[1])) ? say('This name is taken') : '';
    const done = () => {
      const s = f.value.trim();
      if (s === n.name) return leave();
      if (wrong(s)) { note.textContent = wrong(s); f.focus(); return; }
      if (!fresh() || all(n).some(p => text.slice(p, p + n.name.length) !== n.name)) return leave();
      let out = '', from = 0;
      const p = area.selectionStart, before = all(n).filter(q => q < p).length;
      for (const q of all(n)) { out += text.slice(from, q) + s; from = q + n.name.length; }
      put(0, text.length, out + text.slice(from), Math.max(0, p + before * (s.length - n.name.length)));
      leave();
    }, leave = () => { strip(null); area.focus({ preventScroll: true }); };
    f.oninput = () => { note.textContent = wrong(f.value.trim()) || `${all(n).length} ×`; };
    f.onkeydown = e => { if (e.isComposing) return; if (e.key === 'Enter') { e.preventDefault(); done(); } else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); leave(); } };
    strip([el('label', { className: 'first' }, say('New name'), f, note), chip(say('Rename'), '', done, 'first')]);
    field(true);
    f.focus({ preventScroll: true }); f.select();
  }
  /** Where the name got its value, and then each place where it is used. */
  function follow(p = area.selectionStart, on = false) {
    const n = at(p);
    if (!n) return false;
    const o = outside(p), k = n.far.findLastIndex(q => q[0] < o.line || q[0] === o.line && q[1] <= o.col), next = on ? n.far[(k + 1) % n.far.length] : n.far.find(q => q.join() === n.home.join());
    if (place(next) < 0) reveal(next[0] + 1);
    const to = place(next);
    go(row(to), true, to, n.name.length);
    return true;
  }
  /** The name at the cursor: what it holds, where it is from, another name for it. */
  function about(p = area.selectionStart) {
    const n = at(p), v = said(p), out = [];
    if (v) out.push(chip(v.name, `= ${v.text.length > 90 ? v.text.slice(0, 90) + '…' : v.text}`, () => { if (n) follow(p); }, 'holds'));
    if (n && n.far.length > 1) out.push(chip(`${n.far.length} ×`, say('Next'), () => { follow(area.selectionStart, true); }));
    if (n) out.push(chip(say('Rename'), '', () => rename(n)));
    return out;
  }
  // ---- words that fit where the cursor is
  const shaped = kind => ({ text: '"|"', color: '"#|"', list: '{ | }', column: '"|"', table: '"|"', font: '"|"' }[kind] ?? (Array.isArray(kind) ? '"|"' : kind === 'flag' ? 'true' : '|'));
  /** Fields after a dot. The line is half written, so the script is asked without it. */
  function fields(t, at) {
    const m = /((?:[A-Za-z_]\w*\s*\.\s*)+)(\w*)$/.exec(t.slice(Math.max(0, at - 300), at));
    if (!m) return null;
    const [root, ...path] = m[1].split(/\s*\.\s*/).slice(0, -1), from = at - m[2].length, first = at - m[0].length;
    if (LIBRARY[root] && !path.length) return { typed: m[2], from, list: LIBRARY[root].split(' ').map(n => [n, '']) };
    const table = !path.length && tables().find(x => x.name === root);
    const start = t.lastIndexOf('\n', at - 1) + 1, end = (t.indexOf('\n', at) + 1 || t.length + 1) - 1;
    let v = null;
    for (const s of [t.slice(0, first) + 'nil' + t.slice(at), t.slice(0, start) + t.slice(end)]) {
      const n = t.slice(0, first).split('\n').length, k = JSON.stringify([root, path, n, first - start]);
      if (kept.has(k)) { v = kept.get(k); break; }
      try { v = value({ name: root, path, line: outward(t, n) - 1, col: first - start, script: unfold(s) }); } catch { v = null; }
      if (v?.values?.some(x => x.fields?.length)) { kept.set(k, v); break; }
    }
    const list = v?.values?.find(x => x.fields?.length)?.fields ?? (table ? table.cols.map(c => [c, '']) : []);
    return { typed: m[2], from, list: list.filter(f => NAME.test(f[0])) };
  }
  /** { label, small, from, put } of each, the best first. */
  function offers() {
    const at = area.selectionStart, t = area.value;
    if (at !== area.selectionEnd || t.length > 300000) return [];
    const { out, open } = around(t, at), last = out.at(-1), fn = open.at(-1)?.fn, before = out.at(-2), all = tables(), found = [];
    if (!last || last.to !== at) { if (last?.s !== '=') return []; }
    const take = (label, from, put, small = '', score = 50) => { const had = found.find(o => o.label === label); if (!had) found.push({ label, from, put, small, score }); else if (score > had.score) Object.assign(had, { from, put, small, score }); };
    const kind = k => OPTIONS[fn]?.[k];
    const choose = (k, from, typed, quote) => {
      const list = Array.isArray(kind(k)) ? kind(k) : kind(k) === 'column' ? [...new Set(all.flatMap(t => t.cols))] : kind(k) === 'table' ? all.map(t => t.name) : [];
      for (const c of list) if (c !== typed) { const s = typed ? fits(typed, c) : 50; if (s) take(c, from, quote + c + '"', '', s); }
    };
    if (last.kind === 'word' && before?.s === '.' || last.s === '.') {
      const f = fields(t, at);
      for (const [n, v] of f?.list ?? []) { const s = f.typed ? fits(f.typed, n) : 50; if (s && n !== f.typed) take(n, f.from, n, v, s); }
    } else if (last.kind === 'word') {
      const w = last.s;
      // A new name is wanted here, not one of those that are there.
      if (['local', 'function', 'for'].includes(before?.s) && out.length > 1) return w.length > 1 && before.s === 'local' && 'function'.startsWith(w) && w !== 'function' ? [{ label: 'function', from: last.at, put: 'function ', small: '' }] : [];
      if (open.length && fn && OPTIONS[fn] && ['{', ','].includes(before?.s)) for (const k of Object.keys(OPTIONS[fn])) { const s = k !== w && fits(w, k); if (s) take(k, last.at, k + ' = ' + shaped(kind(k)), entry(fn)?.options.concat(entry(fn).shared).find(o => o.name === k)?.text.replace(/`/g, '').split(/(?<=[.:]) /)[0] ?? 'option', s + 5); }
      if (w.length > 1) {
        for (const k of Object.keys(SHAPES)) if (!k.includes('_')) { const s = k !== w && fits(w, k); if (s) take(k, last.at, SHAPES[k], (entry(k)?.words[0] ?? '').replace(/`/g, '').split(/(?<=[.:]) /)[0] || (own().some(p => p.name === k) ? 'Component' : ''), s); }
        for (const x of all) { const s = x.name !== w && NAME.test(x.name) && fits(w, x.name); if (s) take(x.name, last.at, x.name, 'data', s + 2); }
        const line = row(at), near = known.names.filter(n => n.from >= 0 && row(n.from) <= line && row(n.to) >= line).map(n => [n.name, { local: 'yours', value: 'a value of this function', loop: 'of this loop', function: 'function', everywhere: 'yours' }[n.kind] ?? 'yours']);
        for (const [, x] of t.matchAll(/\blocal\s+(?:function\s+)?([A-Za-z_]\w*)/g)) near.push([x, 'yours']);
        for (const [x, what] of near) { const s = x !== w && fits(w, x); if (s) take(x, last.at, x, what, s + 3); }
        for (const x of ['return', 'local', 'function', 'elseif', 'else', 'continue', 'break', 'payload', 'false', 'true', 'while', 'repeat', 'until']) { const s = x !== w && w.length > 2 && x.startsWith(w); if (s) take(x, last.at, x, '', 60); }
      }
    } else if (last.kind === 'text' && !/^".*"$/s.test(last.s) && last.s[0] === '"') {
      const typed = last.s.slice(1);
      if (before?.s === '=') choose(out.at(-3)?.s, last.at, typed, '"');
      else if (['chart', 'table', 'heatmap', 'grid', 'spread', 'treemap', 'facts'].includes(fn)) for (const x of all) { const s = typed ? fits(typed, x.name) : 50; if (s) take(x.name, last.at, `"${x.name}"`, 'data', s); }
    } else if (last.s === '=' && before?.kind === 'word') choose(before.s, at, '', (t[at - 1] === ' ' ? '' : ' ') + '"');
    return found.sort((a, b) => b.score - a.score);
  }
  // ---- with a mouse: what is under it
  function hover(p, x, y) {
    const t = fresh() && p >= 0 ? known.tips.find(t => p >= t.at && p < t.to && t.level) : null, w = p < 0 ? '' : /\w*$/.exec(text.slice(0, p))[0] + /^\w*/.exec(text.slice(p))[0];
    const v = w && !WORDS.has(w) && !/^\d/.test(w) && parts(text.slice(0, p + 1)).out.at(-1)?.kind === 'word' ? said(p) : null, e = !v && w ? entry(w) : null;
    if (!t && !v && !e) { card.hidden = true; return; }
    card.replaceChildren(...[
      t && el('p', { className: 'bad' }, t.what), t?.fix && el('button', { onclick: () => { card.hidden = true; mend(t); } }, titled(t)),
      v && el('p', {}, el('b', {}, v.name), ' = ', v.text), ...(v?.fields ?? []).slice(0, 8).map(([k, s]) => el('small', {}, `${k} = ${s}`)),
      e && el('p', {}, el('b', {}, e.title), ' ', (e.words[0] ?? '').replace(/`/g, '').split(/(?<=[.:]) /)[0]),
    ].filter(Boolean));
    card.hidden = false;
    card.style.left = `${Math.max(4, x)}px`; card.style.top = `${y}px`;
  }
  return {
    layer, card, learn, draw, tips, about, offers, follow, hover, at, chain,
    rename: () => { const n = at(); if (n) rename(n); return !!n; },
    /** Lines on which something begins that ends further down: [first, last]. */
    get blocks() { return known.pairs.filter(([a, , z]) => a >= 0 && z >= 0).map(([a, , z]) => [row(a), row(z)]); },
    get count() { return known.tips.filter(t => t.level).length; },
    /** The next thing to look at after the cursor. */
    next() { const l = known.tips.filter(t => t.level).sort((a, b) => a.at - b.at), t = l.find(t => t.at > area.selectionStart) ?? l[0]; if (t) visit(t); },
    /** What is wrong on this line, if there is a better word for it than what stopped the script. */
    wrong: n => known.tips.find(t => t.level > 1 && row(t.at) === n)?.what,
  };
}
