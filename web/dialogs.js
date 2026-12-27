// Dialogs about the whole document: data, pages, language, a command script,
// what a reader could stumble over, and sharing.
import { el } from './dom.js';
import { pick, tableName } from './file.js';
import { forgetPictures } from './draw.js';
import { attempt, done, sheet, toast } from './sheet.js';

export function dialogs(app) {
  const { E, added, changed, cmd, exportPdf, fit, save, send, sendPayload, setMode, takeFile, watchData } = app;
  /** The first page in every style. A tap takes one, and the dialog stays, so that another can be tried. */
  function styleSheet() {
    if (!app.state.script) return toast('Styles are for documents with a script.');
    const list = JSON.parse(E.text('@styles')), box = el('div', { className: 'cards looks' }), page = app.state.page, high = Math.min(page.h, page.w * 1.45);
    const now = () => /^\s*style\s*[({]?\s*["'](\w+)["']/m.exec(E.text('@save'))?.[1] ?? 'clean', mark = () => { for (const b of box.children) b.setAttribute('aria-pressed', b.dataset.name === now()); };
    const was = E.text('@save');
    for (const s of list) {
      const img = el('img', { alt: '', onload: () => { img.style.aspectRatio = ''; } }), b = el('button', { onclick: () => attempt(() => { E.text('@write', E.text('@restyle', s.name)); forgetPictures(); changed(); app.code.flush?.(); mark(); }) }, img, el('b', {}, s.name), el('small', {}, s.about));
      b.dataset.name = s.name; img.style.aspectRatio = `${page.w} / ${high}`; box.append(b);
    }
    mark();
    const d = sheet('Style', 'Your report in each style. Tap one to use it. Words, data and your brand color stay.', box, el('div', { className: 'row' }, el('button', { onclick: () => { attempt(() => { E.text('@write', was); forgetPictures(); changed(); }); done(); } }, 'As it was'), el('button', { className: 'main', onclick: done }, 'Done')));
    // One after the other, so that the dialog is there at once.
    const from = E.text('@save'); let i = 0;
    const next = () => { if (!d.open || !box.isConnected || i >= list.length) return; const s = list[i], b = box.children[i++]; try { b.querySelector('img').src = URL.createObjectURL(new Blob([E.bytes('@shot', JSON.stringify({ script: E.text('@restyled', JSON.stringify({ script: from, style: s.name })), page: 0, w: 420, high })).slice()], { type: 'image/png' })); } catch (e) { b.querySelector('small').textContent = e.message; } setTimeout(next); };
    setTimeout(next, 30);
  }
  function dataSheet() {
    const csv = el('textarea', { className: 'code', rows: 8, placeholder: 'month,amount\nJan,120\nFeb,90' });
    csv.setAttribute('aria-label', 'CSV data');
    const name = el('input', { placeholder: 'sales', autocapitalize: 'off', autocomplete: 'off' });
    const HINTS = { csv: ['Paste CSV, or cells copied from a spreadsheet', 'month,amount\nJan,120\nFeb,90'], lua: ['Lua that returns rows, made from other tables', "return pivot(sales, 'region', 'month', 'amount')"], url: ['Address of a CSV or JSON file', 'https://example.com/data.csv'], payload: ['JSON of any shape, read as payload.customer.name', '{ "customer": { "name": "Rasa" }, "items": [ { "name": "Lamp", "score": 8 } ] }'] };
    const every = el('input', { type: 'number', min: 0, value: 60 }), often = el('label', { hidden: true }, 'Reload every … seconds (0 = once)', every), what = el('span');
    const kind = el('select', { onchange: () => { [what.textContent, csv.placeholder] = HINTS[kind.value]; often.hidden = kind.value !== 'url'; name.disabled = kind.value === 'payload'; if (kind.value === 'payload' && !csv.value.trim() && app.state.payload) csv.value = JSON.stringify(E.call('payload', {}), null, 1); } }, el('option', { value: 'csv' }, 'Paste data'), el('option', { value: 'url' }, 'Load from an address'), el('option', { value: 'lua' }, 'Compute in Lua'), el('option', { value: 'payload' }, 'One JSON payload'));
    kind.onchange();
    const list = el('div', { className: 'tables' }, ...app.state.tables.map(t => el('div', {}, el('span', {}, el('b', {}, t.name), el('p', { className: 'hint' }, t.error || `${t.rows} rows: ${t.cols.join(', ')}${t.lua ? '. Computed in Lua' : t.url ? `. Loads from ${t.url}` : ''}`)),
      t.lua ? el('button', { onclick: () => { kind.value = 'lua'; name.value = t.name; csv.value = t.lua; kind.onchange(); } }, 'Edit') : null,
      el('button', { className: 'bad', onclick: () => { cmd('data', { name: t.name, remove: true }); dataSheet(); } }, 'Remove'))));
    if (app.state.payload) list.prepend(el('div', {}, el('span', {}, el('b', {}, 'payload'), el('p', { className: 'hint' }, app.state.payload.map(p => p[0]).slice(0, 12).join(', '))), el('button', { onclick: () => { csv.value = ''; kind.value = 'payload'; kind.onchange(); } }, 'Edit'), el('button', { className: 'bad', onclick: () => { cmd('payload', { remove: true }); dataSheet(); } }, 'Remove')));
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
    if (app.viewing) setMode('edit');
    const p = app.state.page, w = el('input', { type: 'number', value: p.w }), h = el('input', { type: 'number', value: p.h }), n = el('input', { type: 'number', min: 1, value: p.count });
    const c = el('input', { type: 'color', value: p.color === 'none' ? '#ffffff' : p.color.slice(0, 7) });
    const one = el('input', { type: 'checkbox', checked: p.single }), fixed = el('input', { type: 'checkbox', checked: p.fixed });
    // A document can also look its language up, such as in payload.language.
    const own = p.lang && !app.state.langs.some(l => l[0] === p.lang), lang = el('select', {}, ...app.state.langs.map(([v, t]) => el('option', { value: v, selected: v === (p.lang || 'en') }, t)), ...(own ? [el('option', { value: p.lang, selected: true }, p.lang)] : []), el('option', { value: 'payload.language or en' }, 'From the payload: payload.language'), el('option', { value: 'input.language or en' }, 'From an input named language'));
    const flow = el('select', {}, ...[['off', 'Everything stays in place'], ['pages', 'Move the rest down, on to new pages'], ['taller', 'Move the rest down, make the page taller']].map(([v, t]) => el('option', { value: v, selected: v === p.flow }, t)));
    const s = el('select', { onchange: () => { if (PAPER[s.value]) [w.value, h.value] = PAPER[s.value]; } }, el('option', {}, 'Custom'), ...Object.entries(PAPER).map(([k, [a, b]]) => el('option', { selected: a === p.w && b === p.h }, k)));
    const edit = el('button', { onclick: () => languageSheet(app.state.langs.some(l => l[0] === lang.value) ? lang.value : 'en') }, 'Change how it is written');
    sheet('Pages', 'All pages share one size, in pixels. 96 px is one inch.', el('div', { className: 'fields' }, el('label', { className: 'full' }, 'Size', s), el('label', {}, 'Width', w), el('label', {}, 'Height', h), el('label', {}, 'Pages', n), el('label', {}, 'Color', c), el('label', { className: 'full' }, 'When text, tables or repeated blocks grow (seen in View and exports)', flow), el('label', { className: 'full' }, 'Language of numbers, dates and sorting', lang), el('div', { className: 'full' }, edit), el('label', { className: 'check full' }, one, 'Show one page at a time, like a website'), el('label', { className: 'check full' }, fixed, 'On phones keep the layout, don\'t rearrange it')),
      el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel'), el('button', { className: 'main', onclick: () => { done(); cmd('page', { w: +w.value, h: +h.value, count: +n.value, color: c.value, single: one.checked, fixed: fixed.checked, flow: flow.value, lang: lang.value }); fit(); } }, 'Apply')));
  }
  const PROBLEMS = { overlap: 'Words overlap', covered: 'Hidden behind something', 'cut off': 'Runs off the page', tiny: 'Too small to read', faint: 'Hard to tell from its background', 'missing letter': 'The PDF font lacks a letter', 'not understood': 'Kept in the file, but not used', 'not in the payload': 'The payload has no such field', 'not translated': 'No translation for this language', error: 'Error' };
  /** What a reader would stumble over, on the page, on a phone and on paper. */
  function checkSheet() {
    const found = cmd('check') ?? [];
    const show = p => {
      done();
      if (app.state.script) { setMode('script'); const l = app.state.lines.find(l => l[0] === p.id)?.[1]; if (l) app.code.go(l); return; }
      setMode('edit');
      requestAnimationFrame(() => {
        // Copies on a phone or on later sheets go by numbers of their own.
        const own = p.id && attempt(() => E.call('get', { id: p.id }));
        if (!own) return;
        cmd('select', { ids: [p.id] });
        send(9, Math.max(0, Math.floor(own.y / (app.state.page.h + 40))), 10 * app.dpr, 1);
        changed();
      });
    };
    sheet('Check layout', found.length ? 'What a reader could stumble over. Tap one to go there.' : 'All good: no words overlap, are cut off, hidden or too small, on the page, on a phone or in the PDF.',
      el('div', { className: 'cards' }, ...found.map(p => el('button', { onclick: () => show(p) },
        el('b', {}, PROBLEMS[p.problem] ?? p.problem), el('small', {}, `${p.in === 'phone' ? 'On a phone' : (p.in === 'paper' ? 'PDF page ' : 'Page ') + p.page}: ${p.text.slice(0, 120)}`)))));
  }
  function eachSheet() {
    const cols = [...new Set(app.state.tables.filter(t => !t.lua).flatMap(t => t.cols))];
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

  return { styleSheet, dataSheet, luaSheet, pageSheet, checkSheet, eachSheet, shareSheet };
}
