// The documentation beside the script. All of it comes from guide.md, which
// Claude's help and the suggestions while writing read as well.
import { loadFor } from './charts.js';
import { t as say } from './i18n.js';
import { OURS, paint, safe } from './paint.js';

/** For each word its options: a list of choices, or a kind such as 'color'. */
export const OPTIONS = {};
/** What is put in for a word. | is where the cursor goes. */
export const SHAPES = { for: 'for i, r in ipairs(rows(|)) do\n  \nend', if: 'if | then\n  \nend', function: 'local function |()\n  \nend' };
let all = [];
export const entry = id => all.find(e => e.id === id);

/** Read guide.md: # chapters, ## words, > what to put in, - options, + shared ones, and examples. */
export function read(text) {
  let chapter = '';
  all = [];
  for (const part of text.split(/^(?=##? )/m)) {
    const [head, ...lines] = part.trim().split('\n'), name = head.replace(/^##? /, '');
    if (!head.startsWith('## ')) { chapter = name; continue; }
    const [, title, id = title] = /^(.*?)(?: \{(\w+)\})?$/.exec(name), e = { id, title, chapter, options: [], more: [], examples: [], words: [] };
    const [prose, ...code] = lines.join('\n').split('```lua\n');
    e.examples = code.map(c => c.split('\n```')[0]);
    for (const l of prose.split('\n')) {
      const o = /^- `(\w+)` \((.*?)\) (.*)$/.exec(l);
      if (o) e.options.push({ name: o[1], kind: o[2].startsWith('"') ? [...o[2].matchAll(/"(.*?)"/g)].map(m => m[1]) : o[2], text: o[3] });
      else if (l.startsWith('> ')) e.shape = l.slice(2).replace(/\\n/g, '\n');
      else if (l.startsWith('+ ')) e.more = l.slice(2).split(', ');
      else if (l.trim()) e.words.push(l);
    }
    all.push(e);
  }
  for (const e of all) {
    e.shared = e.more.flatMap(m => entry(m)?.options.map(o => ({ ...o, from: m })) ?? []);
    if (e.title !== e.id) continue;
    OPTIONS[e.id] = Object.fromEntries([...e.options, ...e.shared].map(o => [o.name, o.kind]));
    if (e.shape) SHAPES[e.id] = e.shape;
    OURS.add(e.id);
  }
}

/** Small marks in the words of the guide. Names of entries become links. */
const words = s => safe(s).replace(/`([^`]+)`/g, (_, c) => entry(c.replace(/&lt;/g, '<')) ? `<a data-to="${c}"><code>${c}</code></a>` : `<code>${c}</code>`);
const kind = k => Array.isArray(k) ? k.map(c => `"${c}"`).join(' | ') : say(k);

/** An example with the tables that it needs and that the document doesn't have. */
function complete(code, tables) {
  const needs = d => { const n = /^data\("(\w+)"/.exec(d)?.[1]; return n && new RegExp(`\\b${n}\\b`).test(code) && !tables.includes(n); };
  return entry('samples').examples[0].split(/^(?=data\()/m).filter(needs).map(d => d.trim() + '\n').join('') + code;
}

const KEYS = [['Tab', 'Take the suggestion, or move the chosen lines in'], ['↑ ↓', 'Choose among the suggestions, Enter takes one'], ['Ctrl+.', 'Mend what is underlined'], ['F8', 'To the next hint'], ['F2', 'Give a name another name, everywhere'], ['F12', 'Where a name is from, with Shift where it is used next'], ['Shift+Alt+F', 'Put lines in order'], ['Ctrl+Shift+[ ]', 'Fold a block away, and open it'], ['Shift+Tab', 'Move the lines out'], ['Ctrl+/', 'Make a comment of the lines, and back'], ['Alt+↑ ↓', 'Move the lines'], ['Shift+Alt+↑ ↓', 'Copy the lines'], ['Alt+Z', 'Long lines go on below, or not'], ['Ctrl+F', 'Find, replace, and jump'], ['Ctrl+Z, Ctrl+Y', 'Undo, redo'], ['F1', 'What the word at the cursor means']];
/** The panel: a search, the list of all words, and one of them in full. */
export function pane({ el, sketch, insert, tables, close }) {
  const find = el('input', { type: 'search', placeholder: 'Search the guide', ariaLabel: 'Search the guide', autocapitalize: 'off', autocomplete: 'off', spellcheck: false });
  const body = el('div', { className: 'body' }), home = el('button', { ariaLabel: 'All words', onclick: () => { find.value = ''; list(); } }, '☰');
  const box = el('section', { className: 'guide', hidden: true, ariaLabel: 'Guide' }, el('header', {}, home, find, el('button', { ariaLabel: 'Close', onclick: () => close() }, '✕')), body);
  let now = '', own = [];
  // Pictures are made when they come into view, and kept.
  const made = new Map(), seen = new IntersectionObserver(es => { for (const e of es) if (e.isIntersecting) { seen.unobserve(e.target); draw(e.target); } }, { root: body, rootMargin: '200px' });
  async function draw(img) {
    const code = img.dataset.code;
    await loadFor(code);
    if (!made.has(code)) { try { made.set(code, URL.createObjectURL(new Blob([sketch(code)], { type: 'image/png' }))); } catch { made.set(code, ''); } }
    if (made.get(code)) img.src = made.get(code); else img.remove();
  }
  const picture = code => { const i = el('img', { alt: '' }); i.dataset.code = code; seen.observe(i); return i; };
  const example = code => {
    const p = el('pre', {});
    p.innerHTML = paint(code);
    return el('figure', {}, picture(code), p, el('button', { onclick: () => insert(complete(code, tables())) }, 'Put into the script'));
  };
  const option = o => { const d = el('div', { className: 'option' }); d.innerHTML = `<b>${o.name}</b> <i>${safe(kind(o.kind))}</i><p>${words(o.text)}</p>`; d.dataset.name = o.name; return d; };
  const link = e => el('button', { onclick: () => show(e.id) }, el('b', {}, e.title), el('small', {}, (e.words[0] ?? '').replace(/`/g, '').split(/(?<=[.:]) /)[0]));
  function list() {
    now = '';
    const q = find.value.trim().toLowerCase();
    const hit = e => [e.title, ...e.words, ...e.options.map(o => o.name + ' ' + o.text)].join(' ').toLowerCase().includes(q), rank = e => e.id.toLowerCase().startsWith(q) ? 0 : e.title.toLowerCase().includes(q) ? 1 : 2;
    const mine = own.map(p => ({ id: p.name, title: p.name, own: p, words: [say('Component')], options: [] })).filter(hit);
    const found = all.filter(e => e.id !== 'samples' && hit(e));
    if (q) body.replaceChildren(...mine.map(link), ...found.sort((a, b) => rank(a) - rank(b)).map(link), ...(mine.length + found.length ? [] : [el('p', {}, 'Nothing found')]));
    else body.replaceChildren(...(mine.length ? [el('h3', {}, 'Parts of this document'), ...mine.map(link)] : []), ...found.flatMap((e, i) => [...(e.chapter !== found[i - 1]?.chapter ? [el('h3', {}, e.chapter)] : []), link(e)]));
    if (!q && matchMedia('(pointer: fine)').matches) body.append(el('h3', {}, 'Keys'), ...KEYS.map(([k, what]) => el('div', { className: 'option' }, el('b', {}, k), ' ', el('i', {}, what))));
    body.scrollTop = 0;
  }
  function show(id, name) {
    const e = entry(id), p = own.find(p => p.name === id);
    if (!e && !p) return false;
    if (now !== id) {
      now = id;
      if (p) body.replaceChildren(el('h2', {}, id), ...p.props.map(o => option({ name: o.name, kind: o.options ?? o.type ?? '', text: o.value != null && typeof o.value !== 'object' ? `\`${o.value}\`` : '' })), el('button', { className: 'main', onclick: () => insert(SHAPES[id].replace('|', '')) }, 'Put into the script'));
      else {
        const para = e.words.map(w => { const p = el('p', {}); p.innerHTML = words(w); return p; }), rest = Map.groupBy ? Map.groupBy(e.shared, o => o.from) : new Map([['', e.shared]]);
        body.replaceChildren(el('small', {}, e.chapter), el('h2', {}, e.title), ...para, ...e.examples.slice(0, 1).map(example),
          ...(e.options.length ? [el('h3', {}, 'Options'), ...e.options.map(option)] : []),
          ...[...rest].map(([k, os]) => el('details', {}, el('summary', {}, entry(k)?.title ?? 'More options'), ...os.map(option))),
          ...e.examples.slice(1).map(example),
          ...(!e.examples.length && e.shape && e.title === e.id ? [el('button', { className: 'main', onclick: () => insert(e.shape.replace('|', '')) }, 'Put into the script')] : []));
      }
      body.scrollTop = 0;
    }
    body.querySelectorAll('.option.on').forEach(o => o.classList.remove('on'));
    const o = name && body.querySelector(`.option[data-name="${name}"]`);
    if (o) { o.classList.add('on'); const d = o.closest('details'); if (d) d.open = true; body.scrollTop = o.offsetTop - body.offsetTop - 60; }
    return true;
  }
  body.onclick = e => { const a = e.target.closest('[data-to]'); if (a) show(a.dataset.to); };
  find.oninput = list;
  return { box, list, show, get now() { return now; }, learn(p) { own = p; if (!now && !box.hidden) list(); } };
}
