// The panel beside the canvas: what is selected, the layers, the settings that
// an author exposes, and the form for those who only fill them in.
import { $, el, icon, ICONS } from './dom.js';
import { forms } from './form.js';
import { pick as pickFile, picture, slug } from './file.js';
import { attempt, done, pop, sheet, toast } from './sheet.js';

export function panel(app) {
  const { E, changed, cmd, exportPdf, letters, save, scene, setMode } = app;
  const table = n => app.state.tables.find(t => t.name === n);
  const NAMES = { rect: 'Rectangle', ellipse: 'Ellipse', line: 'Line', path: 'Drawing', text: 'Text', image: 'Picture', chart: 'Chart', table: 'Table', custom: 'Lua widget', html: 'Web content', video: 'Video', input: 'Input', component: 'Component' };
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
  const opened = new Set(), closed = new Set();

  /** Fill the side panel: what is selected, the layers, the settings, or the customize form. */
  function showPanel(n) {
    if (app.mode === 'fill') return showForm();
    const box = $('props');
    if (app.tab === 'style' && n) return showProps(n);
    const key = JSON.stringify([app.tab, app.state.ids, app.state.rev]);
    if (key === app.propsKey && box.children.length) return;
    app.propsKey = key;
    const top = box.scrollTop;
    box.replaceChildren(tabs(), app.tab === 'layers' ? layers() : app.tab === 'settings' ? settingsList() : el('p', { className: 'hint' }, 'Select something to change it, or add an element from the toolbar.'));
    box.scrollTop = top;
  }
  function tabs() {
    const t = el('div', { className: 'title' }, ...[['style', 'Element'], ['layers', 'Layers'], ['settings', 'Settings']].map(([k, l]) => {
      const b = el('button', { onclick: () => { app.tab = k; app.propsKey = ''; changed(); } }, l);
      b.setAttribute('aria-pressed', app.tab === k);
      return b;
    }));
    const shut = el('button', { className: 'icon shut', onclick: () => { app.propsOpen = false; app.tab = 'style'; changed(); } }, icon(ICONS.close));
    shut.setAttribute('aria-label', 'Close panel');
    t.append(shut);
    return t;
  }
  const label = n => n.name || (n.kind === 'text' ? n.text.replace(/\s+/g, ' ').slice(0, 40) : n.kind === 'component' ? n.use : n.title || NAMES[n.kind]);
  function layers() {
    const all = E.call('list').nodes.slice(-400).reverse(), on = new Set(app.state.ids);
    return el('div', { className: 'layers' }, ...all.map(n => {
      const b = el('button', { onclick: e => cmd('select', { ids: e.shiftKey || e.ctrlKey ? (on.has(n.id) ? app.state.ids.filter(i => i !== n.id) : [...app.state.ids, n.id]) : [n.id] }), ondblclick: () => { app.tab = 'style'; app.propsKey = ''; changed(); } }, icon(ICONS[n.kind === 'path' ? 'pen' : n.kind]), el('span', {}, label(n)));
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
  const { control, fill, show: showItem } = forms({ E, pick: pickFile, picture, sheet, done: () => done(), toast: m => toast(m), say: (name, value) => cmd('setting', { name, value }) });
  let form = null;
  /** Customize: only what the author exposed. */
  function showForm() {
    const box = $('props'), n = app.picked && attempt(() => E.call('get', { id: app.picked })), comp = n && app.state.components.find(c => c.name === n.use);
    const key = JSON.stringify(['fill', app.state.settings, app.state.placed, n]);
    if (key === app.propsKey && box.children.length) return;
    app.propsKey = key;
    if (!form?.isConnected) {
      form = el('div', {});
      form.copy = el('div', {});
      form.none = el('p', { className: 'hint' }, 'The author has not exposed any settings yet. In the editor, press the link next to a property to make it one.');
      const shut = el('button', { className: 'icon shut', onclick: () => { app.propsOpen = false; changed(); } }, icon(ICONS.close));
      shut.setAttribute('aria-label', 'Close form');
      box.replaceChildren(el('div', { className: 'title' }, el('h2', {}, 'Customize'), shut), form.copy, form, form.none, el('div', { className: 'row' }, el('button', { onclick: () => exportPdf() }, 'Export PDF'), el('button', { onclick: save }, 'Save')));
    }
    form.copy.replaceChildren(...comp?.settings.length ? [el('h3', {}, 'This ' + comp.name.toLowerCase()), el('div', { className: 'fields' }, ...comp.settings.map(s => control(s, n.props?.[s.name] ?? s.value, v => cmd('set', { id: n.id, props: { [s.name]: v } }))))] : app.state.components.some(c => c.settings.length) ? [el('p', { className: 'hint' }, 'Tap a block in the document to change it on its own.')] : []);
    form.none.hidden = fill(form, app.state.settings, app.state.placed) || form.copy.children.length > 0;
  }
  function settingsList() {
    const box = el('div', {}, el('p', { className: 'hint' }, 'What people can change in Customize, without this editor. Link a property to a setting with the chain next to it.'));
    for (const [g, list] of byGroup(app.state.settings.filter(s => s.type !== 'panel' && s.type !== 'slot'), 'Settings')) box.append(el('h3', {}, g), el('div', { className: 'fields' }, ...list.map(s => el('div', { className: 'setrow full' }, control(s, s.value, v => cmd('setting', { name: s.name, value: v })), el('button', { onclick: () => settingSheet(s) }, 'Edit')))));
    box.append(el('div', { className: 'row' }, el('button', { onclick: () => settingSheet() }, 'Add setting'), el('button', { onclick: () => setMode('fill') }, 'Try Customize')));
    box.append(el('h3', {}, 'Components'), app.state.components.length ? el('div', { className: 'tables' }, ...app.state.components.map(c => el('div', {}, el('span', {}, el('b', {}, c.name), el('p', { className: 'hint' }, c.settings.length ? 'Each copy sets: ' + c.settings.map(s => s.label).join(', ') : 'Same in every copy')),
      el('span', { className: 'row' }, el('button', { onclick: () => { const v = app.state.view, id = cmd('add', { kind: 'component', use: c.name, x: Math.round((scene.width / 2 - v.x) / v.zoom - c.w / 2), y: Math.round((scene.height / 2 - v.y) / v.zoom - c.h / 2) }); if (id != null) cmd('select', { id }); } }, 'Add'), el('button', { className: 'bad', onclick: () => cmd('component', { name: c.name, remove: true }) }, 'Delete')))))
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
        if (!old && app.state.settings.some(x => x.name === name.value)) return toast(`There is already a setting named ${name.value}.`);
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
    const now = n.bind?.[k], ids = app.state.ids, fits = app.state.settings.filter(s => s.type === type || (type === 'text' && ['choice', 'long'].includes(s.type)) || (type === 'choice' && s.type === 'text'));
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
    for (const t of app.state.tables.filter(t => ident(t.name) && t.cols.length)) {
      group(t.name, [
        ['How many rows', `{{ #${dot(t.name, t.cols[0])} }}`],
        ...t.cols.map(c => t.numbers?.includes(c) ? ['Total of ' + c, `{{ sum(${dot(t.name, c)}) }}`] : ['First ' + c, `{{ ${dot(t.name, c)}[1] }}`]),
        ['A line for every row', `{% for _, r in ipairs(rows(${t.name})) do %}\n${t.cols.slice(0, 3).map(c => `{{ ${dot('r', c)} }}`).join(', ')}\n{% end %}`],
      ]);
    }
    // [path, what it holds, first keys of its rows]
    group('Payload', (app.state.payload ?? []).flatMap(([p, is, keys]) => {
      if (is !== 'list') return [[p, `{{ ${p} }}`]];
      const line = keys.length ? keys.slice(0, 3).map(k => `{{ ${dot('r', k)} }}`).join(', ') : '{{ r }}', out = [['Every one of ' + p, `{% for _, r in ipairs(${p}) do %}\n${line}\n{% end %}`]];
      const by = keys.find(k => /score|value|amount|total|percent|rating|points/i.test(k));
      if (by) for (const [say, f, n] of [['Top 3 of ', 'top', 3], ['Lowest 5 of ', 'bottom', 5]]) out.push([say + p, `{% for _, r in ipairs(${f}(${p}, ${n}, ${JSON.stringify(by)})) do %}\n${line}\n{% end %}`]);
      return out;
    }));
    group('Settings', app.state.settings.filter(x => ident(x.name)).map(x => [x.label || x.name, `{{ setting.${x.name} }}`]));
    group('Page', [['Page number', '{page}'], ['Number of pages', '{pages}'], ['Today', "{{ datefmt(today()) }}"]]);
    s.setAttribute('aria-label', 'Insert a live value');
    return s;
  }
  /** Turn the selection into a card that is drawn once for every row of a table. */
  function repeatSheet(first) {
    const good = app.state.tables.filter(t => ident(t.name) && t.cols.length);
    if (!good.length) return toast('Add a table first, with Data in the menu.');
    const parts = app.state.ids.map(id => E.call('get', { id })), texts = parts.filter(n => n.kind === 'text');
    const w = Math.max(...parts.map(n => n.x + n.w)) - Math.min(...parts.map(n => n.x)), left = Math.min(...parts.map(n => n.x));
    const fits = Math.max(1, Math.floor((app.state.page.w - 2 * Math.min(left, app.state.page.w / 4) + 16) / (w + 16)));
    const from = el('select', { onchange: () => map() }, ...good.map(t => el('option', { selected: t.name === first }, t.name)));
    const cols = el('input', { type: 'number', min: 1, max: 50, value: fits }), name = el('input', { value: 'Card' }), list = el('div', { className: 'fields' });
    for (let i = 2; app.state.components.some(c => c.name === name.value); i++) name.value = 'Card ' + i;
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
        if (app.state.components.some(c => c.name === t)) return toast(`There is already a component named ${t}.`);
        const ok = attempt(() => E.text('@lua', [...picks.filter(p => p[1].value).map(([n, s]) => `doc.set(${n.id}, { text = ${q(`{{ ${dot('prop', s.value)} }}`)} })`),
          `local id = doc.component{ name = ${q(t)}, ids = { ${app.state.ids.join()} } }`, `doc.set(id, { each = ${q(`rows(${from.value})`)}, columns = ${k}, gap = 16, w = ${w * k + 16 * (k - 1)} })`].join('\n')));
        changed();
        if (ok != null) done();
      } }, 'Repeat')));
  }
  function componentSheet() {
    const name = el('input', { placeholder: 'Price card' }), used = JSON.stringify(app.state.ids.map(id => E.call('get', { id })));
    const own = app.state.settings.filter(s => new RegExp(`setting\\.${s.name}\\b`).test(used)).map(s => [s.name, el('input', { type: 'checkbox' }), s.label]);
    sheet('Make a component', 'The selection becomes a block you can add again and again. Give it the name of an existing component to replace that one everywhere.', el('label', {}, 'Name', name),
      own.length ? el('p', { className: 'hint' }, 'Settings used here. Tick the ones each copy should have for itself; the rest stay shared, like branding.') : el('p', { className: 'hint' }, 'Tip: link properties to settings first, and each copy can have its own values.'),
      ...own.map(([, c, l]) => el('label', { className: 'check' }, c, l)),
      el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel'), el('button', { className: 'main', onclick: () => { if (!name.value.trim()) return name.focus(); if (cmd('component', { name: name.value, own: own.filter(o => o[1].checked).map(o => o[0]) }) != null) done(); } }, 'Create')));
    name.focus();
  }

  function showProps(n) {
    const box = $('props');
    const key = JSON.stringify([n, app.state.count, app.state.settings, app.state.tables.map(t => [t.name, t.cols])]);
    // Leave the panel alone while its values are current, so focus isn't lost.
    if (key === app.propsKey && box.children.length) return;
    app.propsKey = key;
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
        const opts = type === 'table' ? app.state.tables.map(t => t.name) : type === 'col' ? table(n.data)?.cols ?? [] : type === 'mycol' ? ['', ...(table(n.data)?.cols ?? [])] : ['', ...new Set(app.state.tables.flatMap(t => t.cols))];
        if (!opts.includes(v)) opts.unshift(v);
        const s = el('select', { onchange: () => set(k, s.value) }, ...opts.map(o => el('option', { value: o, selected: o === v }, o || 'None')));
        s.dataset.key = k;
        return el('label', {}, label, s);
      }
      if (type === 'each') {
        // A plain table is a choice; anything cleverer stays editable as Lua.
        const names = app.state.tables.map(t => t.name), now = /^rows\((\w+)\)$/.exec(v)?.[1], own = v && !names.includes(now);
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
      if (type === 'image') return el('div', { className: 'full' }, el('button', { onclick: () => pickFile('image/png,image/jpeg', async f => { const p = await picture(f); if (p) set('src', p.src); }) }, 'Replace picture'));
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
    const many = app.state.count > 1;
    const align = el('div', { className: 'row full' }, ...['left', 'center', 'right', 'top', 'middle', 'bottom'].map(to => el('button', { onclick: () => cmd('align', { to }) }, to[0].toUpperCase() + to.slice(1))));
    const alignBox = [el('p', { className: 'hint full' }, many ? 'Align with each other' : 'Align on the page'), align];
    const list = !many ? [] : [['fill', 'Fill', 'paint'], ['stroke', 'Border', 'paint'], ['opacity', 'Opacity, 0 to 1', 'number']].map(field)
    const comp = !many && n.kind === 'component' ? app.state.components.find(c => c.name === n.use) : null;
    const own = comp?.settings.length ? comp.settings.map(s => control(s, n.props?.[s.name] ?? s.value, v => cmd('set', { props: { [s.name]: v } }))) : [];
    const section = (name, items, open = true) => { const d = el('details', { open: closed.has(name) ? false : opened.has(name) || open, ontoggle: () => { (d.open ? opened : closed).add(name); (d.open ? closed : opened).delete(name); } }, el('summary', {}, name), el('div', { className: 'fields' }, ...items)); return items.length ? d : ''; };
    const pick = (...ks) => COMMON.filter(f => ks.includes(f[0]) && !(n.kind === 'text' && f[0] === 'h')).map(field);
    box.replaceChildren(tabs(), el('h2', {}, many ? `${app.state.count} items` : comp ? n.use : label(n)),
      !many && n.shown === false ? el('p', { className: 'hint' }, 'Hidden right now by its condition.') : '',
      ...(many ? [el('div', { className: 'fields' }, ...list, ...alignBox)] : [
        section(comp ? 'This copy' : 'Element', [...own, ...FIELDS[n.kind].map(field)]),
        section('Position', [...pick('x', 'y', 'w', 'h', 'rot'), ...alignBox]),
        section('Look', pick('opacity', ...(['rect', 'ellipse', 'image', 'component'].includes(n.kind) ? ['shadow'] : []), ...(['rect', 'ellipse', 'line', 'path'].includes(n.kind) ? ['dash'] : []))),
        section('Behaviour', pick('name', 'on', 'show', 'link', 'every', 'repeat', 'locked'), false)]));
    box.scrollTop = top;
    if (focus) box.querySelector(`[data-key="${CSS.escape(focus)}"]`)?.focus({ preventScroll: true });
  }

  return { show: showPanel, NAMES, repeatSheet, componentSheet, showItem };
}
