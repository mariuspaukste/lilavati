// The narrative library of a document: every text by score, a try-out with any
// facts, what is missing, and the way to translators and back.
import { el, icon, ICONS } from './dom.js';
import { t } from './i18n.js';

const nice = n => n === 0 ? '1' : n < 6 ? Math.round(10 ** n).toLocaleString() : `${(10 ** (n % 1)).toFixed(1)} × 10^${Math.floor(n)}`;

/** E: the engine. sheet, done, toast, pick, download, changed: from the page. */
export function texts({ E, sheet, done, toast, pick, download, changed, limited, fill }) {
  const ask = (what, a = {}) => JSON.parse(E.text('@texts', JSON.stringify({ do: what, name, ...a })));
  let name = '', lang = '', view = 'bands', find = '', facts = {}, box, only = 'all', many = 40;
  const DOUBT = { names: m => `${t('Only one of the two has')} ${m}`, numbers: m => `${t('Different numbers')}: ${m}`, ending: () => 'The sentence ends in another way', markup: () => 'Bold words, links or tags differ', same: () => 'The same as the original', length: m => `${t('An unusual length')}: ${m}`, twice: m => `${t('Said in another way elsewhere')}: ${m}` };
  const doubt = d => DOUBT[d.kind](d.more), order = b => (b.match(/-?\d+(\.\d+)?/) ?? [0])[0];
  const change = a => { try { const r = ask(a.do, a); changed(); draw(); return r; } catch (e) { toast(e.message); } };

  function open(which) {
    const all = E.call('@state').texts;
    if (!all.length) return sheet('Texts', 'This document has no library of texts yet. In a script, texts("name", [==[ … ]==]) holds sentences with the scores they are for, and say(…) takes the one that fits. The guide has an example.', el('div', { className: 'row' }, el('button', { onclick: done }, 'Close'), limited() ? null : el('button', { className: 'main', onclick: () => pick('.json,.xml,.csv,.xlsx', bring, true) }, 'Bring texts over')));
    name = all.some(x => x.name === which) ? which : all.some(x => x.name === name) ? name : (all.find(x => !/^words( \d+)?$/.test(x.name)) ?? all[0]).name;
    many = 40;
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
    const facts_ = el('p', { className: 'hint' }, `${r.rows.length} ${t('texts')}, ${langs.join(', ')}.${r.when.length ? ` ${t('Different reports that can come of them')}: ${nice(r.reports)}.` : ''}`);
    // The same stretch of a scale is told of once, with how often it is empty.
    const holes = new Map();
    for (const e of r.empty) { const p = e.split(', '), k = p.pop(); holes.set(k, [...(holes.get(k) ?? []), p.join(', ')]); }
    const warn = [...[...holes].map(([k, w]) => `${t('Nothing is said for')} ${k}${w[0] ? `: ${w.slice(0, 3).join('; ')}${w.length > 3 ? `, ${t('and')} ${w.length - 3} ${t('more')}` : ''}` : ''}`), ...missing.map(([c, n]) => `${c}: ${n} ${t('not translated')}`), ...r.doubts.map(d => `${d.lang}, ${r.rows[d.row].id}: ${t(doubt(d))}`)];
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
    if (view === 'side' && langs.length < 2) view = r.when.length ? 'bands' : 'rows';
    if (view === 'side' && lang === langs[0]) lang = langs[1];
    const scale = r.scales[0];
    if (view === 'side') table = side(r, langs, shown);
    else if (view === 'bands' && scale) {
      // A row for each other fact, a column for each stretch of the scale.
      const limits = b => { const o = r.bands[scale.name] ?? {}, k = Object.keys(o).find(k => k.toLowerCase() === b.toLowerCase()); return k ? '' + o[k] : b; };
      const c = col(scale.name), others = r.when.filter(w => w !== scale.name), groups = new Map();
      const bands = [...new Set(r.rows.map(x => x.cells[c].trim()))].sort((a, b) => (b === '' ? -1 : a === '' ? 1 : order(limits(a)) - order(limits(b))));
      for (const i of shown) { const k = JSON.stringify(others.map(o => r.rows[i].cells[col(o)])); groups.set(k, [...(groups.get(k) ?? []), i]); }
      let above = null;
      table = el('table', {}, el('thead', {}, el('tr', {}, ...others.map(o => el('th', {}, o)), ...bands.map(b => el('th', {}, b === '' ? 'Any' : `${scale.name} ${b}${limits(b) !== b ? ` (${limits(b)})` : ''}`)))),
        el('tbody', {}, ...[...groups].map(([k, rows]) => { const o = JSON.parse(k), same = o[0] === above; above = o[0]; return el('tr', { className: same ? '' : 'new' }, ...o.map((v, n) => el('th', {}, n === 0 && same ? '' : v || '–')), ...bands.map(b => el('td', {}, ...rows.filter(i => r.rows[i].cells[c].trim() === b).map(cell)))); })));
    } else {
      table = el('table', {}, el('thead', {}, el('tr', {}, ...r.cols.map(c => el('th', {}, c)))), el('tbody', {}, ...shown.map(i => { const tr = el('tr', {}, ...r.rows[i].cells.map(c => el('td', {}, c)), ); tr.dataset.row = i; tr.onclick = () => edit(r, i); return tr; })));
    }
    const search = key(el('input', { type: 'search', placeholder: 'Search', value: find, oninput: () => { find = search.value; const at = search.selectionStart; draw(); box.querySelector('input[type=search]').setSelectionRange(at, at); } }), 'find');
    search.setAttribute('aria-label', 'Search texts');
    const file = ext => `${name}${ext}`;
    box.replaceChildren(
      el('div', { className: 'tools' }, ...(all.length > 1 ? [choose('Library', all.map(a => [a.name, a.name]), name, v => { name = v; facts = {}; })] : []), choose('Language', [...(view === 'side' ? langs.slice(1) : langs).map(l => [l, l]), ...(limited() || r.from ? [] : [['+', 'Add a language …']])], lang, v => { if (v === '+') return another(); lang = v; }), choose('Show', [...(scale ? [['bands', 'By score']] : []), ['rows', 'As a list'], ...(langs.length > 1 ? [['side', 'Translate']] : [])], view === 'bands' && !scale ? 'rows' : view, v => { view = v; many = 40; }), el('label', {}, 'Find', search)),
      facts_, warn.length ? notes : '', view !== 'side' && r.when.length ? el('fieldset', {}, el('legend', {}, 'Try it'), el('div', { className: 'tools' }, ...tries), answer) : '',
      view === 'side' ? table : el('div', { className: 'scroll' }, table),
      el('div', { className: 'row' }, ...(limited() || r.from ? [] : [el('button', { onclick: () => edit(r, r.rows.length) }, 'Add a text')]),
        r.when.length && view !== 'side' ? el('button', { onclick: tryout }, 'Try with made-up people') : null,
        el('button', { onclick: () => translate(r, langs) }, 'For translators'), el('button', { onclick: () => download(ask('csv'), file('.csv'), 'text/csv') }, 'Export CSV'),
        ...(limited() || r.from ? [] : [el('button', { onclick: () => pick('.xlf,.xliff,.csv,.xml,.json,.xlsx', async fs => { if (fs.length > 1 || /\.(json|xlsx)$/i.test(fs[0].name)) return bring(fs); const text = await fs[0].text(), x = change({ do: 'take', file: text }); if (x) told(x); }, true) }, 'Import')])),
      r.from ? el('p', { className: 'hint' }, `${t('These texts are in the document')} “${r.from}”. ${t('Change them there')}.`) : '');
    said();
    if (focus?.startsWith('texts-')) box.querySelector(`[data-key="${CSS.escape(focus)}"]`)?.focus({ preventScroll: true });
  }
  /** Original and translation next to each other, and what a second reader would ask. */
  function side(r, langs, shown) {
    const a = r.cols.indexOf(langs[0]), l = r.cols.indexOf(lang), shut = limited() || r.from, conds = [...r.when, ...r.cols.filter(c => /^(note|notes|comment)$/i.test(c))];
    const has = (x, c) => x.cells[c].trim() !== '', todo = (r, i) => has(r.rows[i], a) && !has(r.rows[i], l), odd = (r, i) => r.doubts.some(d => d.row === i && d.lang === lang);
    const count = r => { const all = r.rows.map((x, i) => i).filter(i => has(r.rows[i], a) || has(r.rows[i], l)); return { all: all.length, todo: all.filter(i => todo(r, i)).length, odd: all.filter(i => odd(r, i)).length }; };
    const mine = shown.filter(i => (has(r.rows[i], a) || has(r.rows[i], l)) && (only === 'all' || only === 'todo' && todo(r, i) || only === 'odd' && odd(r, i)));
    const top = el('div', { className: 'ahead' }), cards = [];
    const head = r => { const n = count(r), bar = el('progress', { max: n.all, value: n.all - n.todo }); bar.setAttribute('aria-label', t('Translated'));
      top.replaceChildren(el('div', { className: 'pick', role: 'group' }, ...[['all', 'All', n.all], ['todo', 'To do', n.todo], ['odd', 'To look at', n.odd]].map(([k, w, n]) => { const b = el('button', { type: 'button', onclick: () => { only = k; many = 40; draw(); } }, `${t(w)} ${n}`); b.setAttribute('aria-pressed', only === k); return b; })), bar, el('output', {}, `${Math.floor((n.all - n.todo) / Math.max(n.all, 1) * 100)} %`)); };
    const save = (i, v) => { if (v.trim() === r.rows[i].cells[l].trim()) return; try { ask('set', { row: i, col: l, value: v.trim() }); } catch (e) { return toast(e.message); } changed(); r = ask('report'); head(r); cards.forEach(c => c.foot()); };
    for (const i of mine.slice(0, many)) {
      const x = r.rows[i], was = x.cells[a], text = el('textarea', { rows: 2, value: x.cells[l], readOnly: !!shut, lang, placeholder: t('Translation') }), foot = el('div', { className: 'foot' });
      text.setAttribute('aria-label', `${lang}: ${was.slice(0, 80)}`);
      const fit = () => { text.style.height = 'auto'; text.style.height = text.scrollHeight + 2 + 'px'; };
      const put = v => { text.value = v; fit(); save(i, v); };
      const card = () => {
        const now = r.rows[i], other = r.rows.find((o, n) => n !== i && o.cells[a].trim() === was.trim() && has(o, l)), names = [...new Set(was.match(/\{[\w.]+\}/g) ?? [])].filter(n => !text.value.includes(n));
        foot.replaceChildren(...r.doubts.filter(d => d.row === i && d.lang === lang).map(d => el('p', { className: 'bad' }, doubt(d))),
          ...(shut ? [] : [...names.map(n => el('button', { type: 'button', title: 'Put it in', onmousedown: e => e.preventDefault(), onclick: () => { const at = document.activeElement === text ? text.selectionStart : text.value.length, v = text.value; const gap = at && !/\s$/.test(v.slice(0, at)) ? ' ' : ''; text.value = v.slice(0, at) + gap + n + (/^[\p{L}\d]/u.test(v.slice(at)) ? ' ' : '') + v.slice(at); text.focus(); text.selectionStart = text.selectionEnd = at + gap.length + n.length; fit(); card(); } }, n)),
            other && !has(now, l) ? el('button', { type: 'button', onclick: () => put(other.cells[l]) }, `${t('As elsewhere')}: ${other.cells[l].slice(0, 60)}`) : null].filter(Boolean)));
      };
      text.oninput = () => { fit(); };
      text.onchange = () => save(i, text.value);
      // The next one that is empty, without the mouse.
      text.onkeydown = e => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); save(i, text.value); const n = cards.findIndex(c => c.i === i), next = cards.slice(n + 1).find(c => !c.text.value.trim()) ?? cards[n + 1]; next?.text.focus(); } };
      const about = conds.map(c => [c, x.cells[r.cols.indexOf(c)]]).filter(c => c[1].trim()).map(([c, v]) => `${c} ${v}`).join(' · ') || x.id;
      const e = el('section', { className: 'pair' }, el('small', {}, about), el('p', { lang: langs[0] }, was || '–'), el('div', {}, text, foot));
      cards.push({ i, text, foot: card, fit, e }); card();
    }
    head(r);
    requestAnimationFrame(() => cards.forEach(c => c.fit()));
    return el('div', { className: 'side' }, top, ...cards.map(c => c.e), mine.length ? '' : el('p', { className: 'hint' }, only === 'todo' ? 'Everything is translated.' : 'There is nothing here.'),
      mine.length > many ? el('button', { onclick: () => { many += 100; draw(); } }, `${t('Show more')} (${mine.length - many})`) : '');
  }
  function another() {
    const code = el('input', { placeholder: 'de', autocapitalize: 'off', spellcheck: false });
    sheet('Add a language', 'Its code, such as de, fr or pt-BR. Every text gets an empty place for it, and until it is filled in, readers see the original.', el('div', { className: 'fields' }, el('label', {}, 'Code', code)),
      el('div', { className: 'row' }, el('button', { onclick: () => open(name) }, 'Cancel'), el('button', { className: 'main', onclick: () => { const c = code.value.trim(); if (!c) return code.focus(); try { const x = ask('language', { to: c }); changed(); lang = c; view = 'side'; only = 'todo'; open(name); if (!x.offered) toast('To offer it to readers, add it to langs = { … } in page{ } as well.'); } catch (e) { toast(e.message); } } }, 'Add')));
    code.focus();
  }
  /** Few people who together get every text: what is never said, and what breaks. */
  async function tryout() {
    const out = el('div', {}), bar = el('progress', { max: 1, value: 0 }), pairs = el('input', { type: 'checkbox' }), go = el('button', { className: 'main', onclick: () => run() }, 'Try');
    let live = true;
    const run1 = a => JSON.parse(E.text('@tryout', JSON.stringify(a)));
    const look = n => { const p = run1({ run: n }); live = false; if (fill(p)) { done(); toast('This is one of the made-up people. Undo brings the old payload back.'); } };
    const seen = (n, w) => el('button', { type: 'button', className: 'link', onclick: () => look(n) }, w);
    async function run() {
      go.disabled = true; out.replaceChildren(bar);
      try {
        let r = run1({ count: 1, pairs: pairs.checked });
        while (r.left && live && out.isConnected) { bar.max = r.runs + r.left; bar.value = r.runs; await new Promise(f => setTimeout(f)); r = run1({ more: true, count: 2 }); }
        if (!live || !out.isConnected) return;
        out.replaceChildren(el('p', {}, el('b', {}, `${r.said} ${t('of')} ${r.texts} ${t('texts were said')}.`), ` ${r.people} ${t('people')}, ${r.runs} ${t('reports')}.`),
          r.added.length ? el('p', { className: 'hint' }, `${t('The example lacks these, so they were added')}: ${r.added.join(', ')}`) : '',
          el('ul', {}, ...r.pages.map(p => el('li', {}, `${p.lang ? p.lang + ': ' : ''}${p.fewest === p.most ? p.most : `${p.fewest}–${p.most}`} ${t('pages')}. `, seen(p.shortest, 'The shortest'), ' ', seen(p.longest, 'The longest')))),
          ...(r.never.length ? [el('h3', {}, 'Never said'), el('ul', {}, ...r.never.slice(0, 50).map(n => el('li', {}, `${n.library}: ${n.id}`)))] : []),
          ...(r.found.length ? [el('h3', {}, 'To look at'), el('ul', {}, ...r.found.slice(0, 50).map(f => el('li', {}, `${t(f.what)}: ${f.text.slice(0, 120)} (${f.times}×) `, seen(f.run, 'Look'))))] : [el('p', {}, 'Nothing overlaps, is cut off or lacks a translation.')]));
      } catch (e) { out.replaceChildren(el('p', { className: 'bad' }, e.message)); }
      go.disabled = false;
    }
    sheet('Try with made-up people', 'Nobody can look at every report that may come of these texts. But a few people whose scores go through all bands get every text to see, in each language.', el('label', { className: 'check' }, pairs, ' ', el('span', {}, 'Also let each two scores meet in all their bands. Takes longer.')), out,
      el('div', { className: 'row' }, el('button', { onclick: () => { live = false; open(name); } }, 'Back to the texts'), go));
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
