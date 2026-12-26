// The narrative library of a document: every text by score, a try-out with any
// facts, what is missing, and the way to translators and back.
import { el, icon, ICONS } from './dom.js';
import { t } from './i18n.js';

const nice = n => n === 0 ? '1' : n < 6 ? Math.round(10 ** n).toLocaleString() : `${(10 ** (n % 1)).toFixed(1)} × 10^${Math.floor(n)}`;

/** E: the engine. sheet, done, toast, pick, download, changed: from the page. */
export function texts({ E, sheet, done, toast, pick, download, changed, limited }) {
  const ask = (what, a = {}) => JSON.parse(E.text('@texts', JSON.stringify({ do: what, name, ...a })));
  let name = '', lang = '', view = 'bands', find = '', facts = {}, box;
  const change = a => { try { const r = ask(a.do, a); changed(); draw(); return r; } catch (e) { toast(e.message); } };

  function open(which) {
    const all = E.call('@state').texts;
    if (!all.length) return sheet('Texts', 'This document has no library of texts yet. In a script, texts("name", [==[ … ]==]) holds sentences with the scores they are for, and say(…) takes the one that fits. The guide has an example.', el('div', { className: 'row' }, el('button', { onclick: done }, 'Close'), limited() ? null : el('button', { className: 'main', onclick: () => pick('.json,.xml,.csv,.xlsx', bring, true) }, 'Bring texts over')));
    name = all.some(x => x.name === which) ? which : all.some(x => x.name === name) ? name : all[0].name;
    box = el('div', { className: 'texts' });
    sheet.kind = 'full';
    sheet('Texts', '', box, el('div', { className: 'row' }, el('button', { className: 'main', onclick: done }, 'Close')));
    draw();
  }
  function draw() {
    const r = ask('report'), langs = r.languages.map(l => l.code), col = n => r.cols.indexOf(n);
    if (!langs.includes(lang)) lang = langs[0];
    for (const k of Object.keys(facts)) if (!r.when.includes(k)) delete facts[k];
    const all = E.call('@state').texts, focus = document.activeElement?.dataset?.key;
    const key = (e, k) => { e.dataset.key = 'texts-' + k; return e; };
    const choose = (label, values, value, set) => { const s = key(el('select', { onchange: () => { set(s.value); draw(); } }, ...values.map(([v, l]) => el('option', { value: v }, l))), label); s.value = value; return el('label', {}, label, s); };
    const missing = r.languages.map(l => [l.code, l.missing.length]).filter(x => x[1]);
    // Numbers first, then what needs a hand.
    const facts_ = el('p', { className: 'hint' }, `${r.rows.length} ${t('texts')}, ${langs.join(', ')}. ${t('Different reports that can come of them')}: ${nice(r.reports)}.`);
    // The same stretch of a scale is told of once, with how often it is empty.
    const holes = new Map();
    for (const e of r.empty) { const p = e.split(', '), k = p.pop(); holes.set(k, [...(holes.get(k) ?? []), p.join(', ')]); }
    const warn = [...[...holes].map(([k, w]) => `${t('Nothing is said for')} ${k}${w[0] ? `: ${w.slice(0, 3).join('; ')}${w.length > 3 ? `, ${t('and')} ${w.length - 3} ${t('more')}` : ''}` : ''}`), ...missing.map(([c, n]) => `${c}: ${n} ${t('not translated')}`), ...r.odd];
    const notes = el('details', { className: 'warn', open: warn.length < 4 }, el('summary', {}, `${warn.length} ${t('to look at')}`), el('ul', {}, ...warn.slice(0, 200).map(w => el('li', {}, w))));

    // Any facts, and what would be said.
    const tries = r.when.map(w => {
      const s = r.scales.find(s => s.name === w), c = r.choices.find(c => c.name === w);
      if (s) {
        const lo = Math.ceil(s.edges[0]), hi = Math.floor(s.edges.at(-1)), i = key(el('input', { type: 'range', min: lo - (lo === hi ? 1 : 0), max: hi, step: 1, value: facts[w] ?? lo, oninput: () => { facts[w] = +i.value; out.value = i.value; said(); } }), 'try-' + w), out = el('output', {}, '' + (facts[w] ?? '–'));
        return el('label', { className: 'slide' }, el('span', {}, w, out), i);
      }
      return choose(w, [['', 'Any'], ...(c?.values ?? []).map(v => [v, v])], facts[w] ?? '', v => { if (v) facts[w] = v; else delete facts[w]; });
    });
    const answer = el('div', { className: 'said' });
    let hits = new Set();
    const said = () => {
      const any = Object.keys(facts).length;
      const f = any ? ask('find', { facts, language: lang }) : [];
      hits = new Set(f.map(x => x.row));
      answer.replaceChildren(...!any ? [el('p', { className: 'hint' }, 'Choose above to see what would be said, the best match first.')] : f.length ? f.slice(0, 12).map(x => el('p', { className: x.best ? 'first' : '' }, x.text, x.best ? null : el('small', {}, ' ' + t('in general')))) : [el('p', { className: 'bad' }, 'Nothing is said for this.')]);
      box.querySelectorAll('[data-row]').forEach(c => c.classList.toggle('hit', hits.has(+c.dataset.row)));
    };

    const words = i => r.rows[i].cells[col(lang)], q = find.toLowerCase();
    const cell = i => { const w = words(i), b = el('button', { type: 'button', className: w ? 'text' : 'text missing', onclick: () => edit(r, i) }, w || r.rows[i].cells[col(langs.find(l => r.rows[i].cells[col(l)]) ?? lang)] || '…'); b.dataset.row = i; return b; };
    const shown = r.rows.map((x, i) => i).filter(i => !q || r.rows[i].cells.some(c => c.toLowerCase().includes(q)));
    let table;
    const scale = r.scales[0];
    if (view === 'bands' && scale) {
      // A row for each other fact, a column for each stretch of the scale.
      const c = col(scale.name), others = r.when.filter(w => w !== scale.name), groups = new Map();
      const bands = [...new Set(r.rows.map(x => x.cells[c].trim()))].sort((a, b) => (b === '' ? -1 : a === '' ? 1 : (parseFloat(a.replace(/^[<>=≤≥!]+/, '')) - parseFloat(b.replace(/^[<>=≤≥!]+/, '')))));
      for (const i of shown) { const k = JSON.stringify(others.map(o => r.rows[i].cells[col(o)])); groups.set(k, [...(groups.get(k) ?? []), i]); }
      let above = null;
      table = el('table', {}, el('thead', {}, el('tr', {}, ...others.map(o => el('th', {}, o)), ...bands.map(b => el('th', {}, b === '' ? 'Any' : `${scale.name} ${b}`)))),
        el('tbody', {}, ...[...groups].map(([k, rows]) => { const o = JSON.parse(k), same = o[0] === above; above = o[0]; return el('tr', { className: same ? '' : 'new' }, ...o.map((v, n) => el('th', {}, n === 0 && same ? '' : v || '–')), ...bands.map(b => el('td', {}, ...rows.filter(i => r.rows[i].cells[c].trim() === b).map(cell)))); })));
    } else {
      table = el('table', {}, el('thead', {}, el('tr', {}, ...r.cols.map(c => el('th', {}, c)))), el('tbody', {}, ...shown.map(i => { const tr = el('tr', {}, ...r.rows[i].cells.map(c => el('td', {}, c)), ); tr.dataset.row = i; tr.onclick = () => edit(r, i); return tr; })));
    }
    const search = key(el('input', { type: 'search', placeholder: 'Search', value: find, oninput: () => { find = search.value; const at = search.selectionStart; draw(); box.querySelector('input[type=search]').setSelectionRange(at, at); } }), 'find');
    search.setAttribute('aria-label', 'Search texts');
    const file = ext => `${name}${ext}`;
    box.replaceChildren(
      el('div', { className: 'tools' }, ...(all.length > 1 ? [choose('Library', all.map(a => [a.name, a.name]), name, v => { name = v; facts = {}; })] : []), choose('Language', langs.map(l => [l, l]), lang, v => { lang = v; }), ...(scale ? [choose('Show', [['bands', 'By score'], ['rows', 'As a list']], view, v => { view = v; })] : []), el('label', {}, 'Find', search)),
      facts_, warn.length ? notes : '', el('fieldset', {}, el('legend', {}, 'Try it'), el('div', { className: 'tools' }, ...tries), answer),
      el('div', { className: 'scroll' }, table),
      el('div', { className: 'row' }, ...(limited() || r.from ? [] : [el('button', { onclick: () => edit(r, r.rows.length) }, 'Add a text')]),
        el('button', { onclick: () => translate(r, langs) }, 'For translators'), el('button', { onclick: () => download(ask('csv'), file('.csv'), 'text/csv') }, 'Export CSV'),
        ...(limited() || r.from ? [] : [el('button', { onclick: () => pick('.xlf,.xliff,.csv,.xml,.json,.xlsx', async fs => { if (fs.length > 1 || /\.(json|xlsx)$/i.test(fs[0].name)) return bring(fs); const text = await fs[0].text(), x = change({ do: 'take', file: text }); if (x) told(x); }, true) }, 'Import')])),
      r.from ? el('p', { className: 'hint' }, `${t('These texts are in the document')} “${r.from}”. ${t('Change them there')}.`) : '');
    said();
    if (focus?.startsWith('texts-')) box.querySelector(`[data-key="${CSS.escape(focus)}"]`)?.focus({ preventScroll: true });
  }
  /** Texts that another system keeps: what was found by the rules, which can be put right. */
  async function bring(list) {
    const files = {};
    for (const f of list) if (/\.xlsx$/i.test(f.name)) { const b = new Uint8Array(await f.arrayBuffer()); let s = ''; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); files[f.name] = btoa(s); } else files[f.name] = await f.text();
    const rules = el('textarea', { rows: 7, spellcheck: false, autocapitalize: 'off', ariaLabel: t('Rules') }), called = el('input', { value: name || 'library', autocapitalize: 'off' }), found = el('div', {});
    const all = put => JSON.parse(E.text('@narrative', JSON.stringify({ files, rules: rules.value.trim() || undefined, library: called.value.trim() || 'library', do: put ? 'put' : 'look' })));
    const look = () => {
      let r;
      try { r = all(false); } catch (e) { return found.replaceChildren(el('p', { className: 'bad' }, e.message)); }
      if (!rules.value.trim()) rules.value = JSON.stringify(r.rules, null, 1);
      found.replaceChildren(el('p', {}, `${r.rows} ${t('texts')}: ${r.languages.join(', ')}`), el('ul', { className: 'warn' }, ...r.notes.slice(0, 30).map(n => el('li', {}, n))), el('pre', { className: 'scroll' }, r.csv.slice(0, 1200)));
    };
    rules.onchange = look;
    sheet('Bring texts over', 'The rules say where the texts are and what the way to them means. These were guessed. Change them if a column is wrong, and look again.', el('div', { className: 'fields' }, el('label', { className: 'full' }, 'Rules', rules), el('label', {}, 'Name of the library', called)), found,
      el('div', { className: 'row' }, el('button', { onclick: () => done() }, 'Cancel'), el('button', { onclick: look }, 'Look again'), el('button', { className: 'main', onclick: () => { try { all(true); name = called.value.trim() || 'library'; changed(); open(name); } catch (e) { toast(e.message); } } }, 'Take them over')));
    look();
  }
  function told(x) {
    toast(`${x.changed} ${t('texts changed')}.`);
    if (x.notes.length) { sheet('Look at these', `${x.changed} ${t('texts changed')}.`, el('ul', {}, ...x.notes.map(n => el('li', {}, n))), el('div', { className: 'row' }, el('button', { className: 'main', onclick: () => open(name) }, 'Back to the texts'))); }
  }
  function translate(r, langs) {
    const from = el('select', {}, ...langs.map(l => el('option', {}, l))), to = el('input', { placeholder: 'lt', value: langs.find(l => l !== langs[0]) ?? '', autocapitalize: 'off', spellcheck: false });
    const go = () => { if (!/^[a-z]{2,3}(-\w+)?$/i.test(to.value.trim())) return to.focus(); try { download(ask('xliff', { from: from.value, to: to.value.trim() }), `${name}.${to.value.trim()}.xlf`, 'application/xliff+xml'); open(name); } catch (e) { toast(e.message); } };
    sheet('For translators', 'XLIFF opens in every program that translators use. It has the originals, what is translated already, and when each text is used. Import brings it back.', el('div', { className: 'fields' }, el('label', {}, 'From', from), el('label', {}, 'Into, as a code', to)), el('div', { className: 'row' }, el('button', { onclick: () => open(name) }, 'Cancel'), el('button', { className: 'main', onclick: go }, 'Save the file')));
  }
  /** One text in all languages, with when it is used. */
  function edit(r, i) {
    if (limited() || r.from) return;
    const old = r.rows[i]?.cells ?? r.cols.map(() => ''), langs = new Set(r.languages.map(l => l.code));
    const ins = r.cols.map((c, n) => langs.has(c) ? el('textarea', { rows: 3, value: old[n] }) : el('input', { value: i < r.rows.length || !(c in facts) ? old[n] : '' + facts[c], autocapitalize: 'off' }));
    const save = () => { let row = i; for (const [n, x] of ins.entries()) if (x.value !== old[n]) { try { ask('set', { row, col: n, value: x.value }); } catch (e) { return toast(e.message); } } changed(); open(name); };
    sheet(i < r.rows.length ? 'Change a text' : 'A new text', 'Leave a condition empty if it doesn’t matter. Scores can be 7-10, <4 or >=8.', el('div', { className: 'fields' }, ...r.cols.map((c, n) => el('label', { className: langs.has(c) ? 'full' : '' }, c, ins[n]))),
      el('div', { className: 'row' }, i < r.rows.length ? el('button', { className: 'bad', onclick: () => { ask('set', { row: i, remove: true }); changed(); open(name); } }, 'Delete') : null, el('button', { onclick: () => open(name) }, 'Cancel'), el('button', { className: 'main', onclick: save }, 'Save')));
  }
  return { open };
}
