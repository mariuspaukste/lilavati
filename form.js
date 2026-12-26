// The form for people who change a document without its script: settings, with
// controls that the author may draw in HTML, and elements that they look up,
// put in, fill in, move and save for later.
import { el, icon, ICONS } from './dom.js';

const spaced = n => n.replace(/_/g, ' ').replace(/([a-z])([A-Z])/g, '$1 $2');
const cap = s => s && s[0].toUpperCase() + s.slice(1);
/** Put these children in this order. Those that stay aren't touched, so a frame keeps running and a field keeps its cursor. */
function arrange(box, nodes) {
  const want = new Set(nodes);
  for (const c of [...box.childNodes]) if (!want.has(c)) c.remove();
  let at = box.firstChild;
  for (const n of nodes) if (n === at) at = at.nextSibling; else box.insertBefore(n, at);
}

/**
 * E: the engine. pick, picture: choose a file and read it as a picture.
 * sheet, done: a dialog. toast: tell something. say(name, value): change a setting.
 */
export function forms({ E, pick, picture, sheet, done, toast, say }) {
  // ---- one control

  const COLORS = ['--ink', '--soft', '--panel', '--edge', '--accent', '--on-accent', '--hover'];
  const look = () => { const c = getComputedStyle(document.documentElement); return COLORS.map(n => `${n}:${c.getPropertyValue(n)}`).join(';'); };
  /** The author's HTML in a frame of its own. Whatever runs in it can only set what it was given. */
  function frame(html, label, values, set, own) {
    const f = el('iframe', { title: label, src: 'frame.html', className: 'own' });
    f.setAttribute('sandbox', 'allow-scripts');
    let now = values, up = false;
    const tell = m => f.contentWindow?.postMessage(m, '*');
    addEventListener('message', function hear(e) {
      if (!f.isConnected) { if (up) removeEventListener('message', hear); return; }
      if (e.source !== f.contentWindow || e.data?.lilavati !== 1) return;
      const d = e.data;
      if (d.hello) { up = true; tell({ html, form: { values: now, own, look: look() } }); }
      else if (Number.isFinite(d.tall)) f.style.height = Math.min(1200, Math.max(20, d.tall)) + 'px';
      else if (Array.isArray(d.set) && Object.hasOwn(now, d.set[0]) && ['string', 'number', 'boolean'].includes(typeof d.set[1])) set(...d.set);
    });
    f.update = v => { now = v; if (up) tell({ values: v, look: look() }); };
    return f;
  }
  /** A control for a setting, or for one value of an element. `update` shows another value in it. */
  function control(s, value, set) {
    const id = 'set-' + s.name, own = c => { c.dataset.key = id; return c; }, busy = c => document.activeElement === c;
    const label = cap(spaced(s.label || s.name)), wrap = (cls, ...k) => el('label', { className: cls }, ...k);
    const help = s.help ? el('small', { className: 'hint' }, s.help) : null;
    let node, update;
    if (s.html) {
      const f = frame(s.html, label, { [s.name]: value }, (n, v) => set(v), s.name);
      [node, update] = [el('div', { className: 'full' }, f, help), v => f.update({ [s.name]: v })];
    } else if (['buttons', 'swatches'].includes(s.as)) {
      const all = s.type === 'toggle' ? [[true, 'Yes'], [false, 'No']] : (s.options ?? []).map(o => [o, o]);
      const bs = all.map(([v, l]) => { const b = el('button', { type: 'button', onclick: () => set(v) }, s.as === 'swatches' ? '' : l); if (s.as === 'swatches') { b.style.background = v; b.setAttribute('aria-label', l); } return b; });
      const g = el('div', { className: s.as }, ...bs);
      g.setAttribute('role', 'group');
      g.setAttribute('aria-label', label);
      // Another color than the ones that are offered.
      const more = s.as === 'swatches' && s.type === 'color' && s.any ? own(el('input', { type: 'color', onchange: () => set(more.value) })) : null;
      if (more) g.append(more);
      node = el('div', { className: 'full' }, el('span', { className: 'name' }, label), g, help);
      update = v => bs.forEach((b, i) => b.setAttribute('aria-pressed', '' + all[i][0] === '' + v));
    } else if (s.type === 'toggle') {
      const c = own(el('input', { type: 'checkbox', className: s.as === 'switch' ? 'switch' : '', onchange: () => set(c.checked) }));
      [node, update] = [wrap('check full', c, label, help), v => { c.checked = v === true; }];
    } else if (s.type === 'choice') {
      const c = own(el('select', { onchange: () => set(c.value) }, ...(s.options ?? []).map(o => el('option', {}, o))));
      [node, update] = [wrap('full', label, c, help), v => { c.value = '' + v; }];
    } else if (s.type === 'long') {
      const c = own(el('textarea', { rows: 4, onchange: () => set(c.value) }));
      [node, update] = [wrap('full', label, c, help), v => { if (!busy(c)) c.value = v ?? ''; }];
    } else if (s.type === 'image') {
      const b = el('div', { className: 'color' });
      node = el('div', { className: 'full' }, el('span', { className: 'name' }, label), b, help);
      update = v => b.replaceChildren(...[/^data:image\//.test(v) && el('img', { src: v, alt: '' }), el('button', { type: 'button', onclick: () => pick('image/png,image/jpeg', async f => { const p = await picture(f); if (p) set(p.src); }) }, v ? 'Change' : 'Choose picture'), v && el('button', { type: 'button', onclick: () => set('') }, 'Remove')].filter(Boolean));
    } else if (s.type === 'number' && (s.as === 'slider' || s.as !== 'box' && s.min != null && s.max != null)) {
      const r = own(el('input', { type: 'range', min: s.min ?? 0, max: s.max ?? 100, step: s.step ?? 1, oninput: () => { out.value = r.value; }, onchange: () => set(+r.value) })), out = el('output');
      [node, update] = [wrap('full slide', el('span', {}, label, out), r, help), v => { if (!busy(r)) r.value = v; out.value = v; }];
    } else {
      const type = { color: 'color', number: 'number' }[s.type] ?? 'text';
      const c = own(el('input', { type, onchange: () => { if (type !== 'number') set(c.value); else if (c.value !== '') set(+c.value); } }));
      if (type === 'number') { c.step = s.step ?? 'any'; if (s.min != null) c.min = s.min; if (s.max != null) c.max = s.max; }
      [node, update] = [type === 'color' ? wrap('color-row full', c, label, help) : wrap('full', label, c, help), v => { if (!busy(c) || type === 'color') c.value = type === 'color' ? ('' + v).slice(0, 7) : v ?? ''; }];
    }
    update(value);
    node.update = update;
    return node;
  }

  // ---- elements that people put in

  let parts = [], partsText = '', drawn = new Map(), drawnFor = null;
  const known = () => { const t = E.text('@parts'); if (t !== partsText) { partsText = t; parts = JSON.parse(t); } return parts; };
  const nameOf = p => p.title || cap(spaced(p.name).toLowerCase());
  const first = (it, p) => { const all = p?.props.filter(s => s.type === 'text' || s.type === 'long') ?? [], v = [...all.filter(s => /^(title|name|what|text|label|heading)$/.test(s.name)), ...all].map(s => it[s.name] ?? s.value).find(v => typeof v === 'string' && v.trim()); return v ? v.trim().slice(0, 60) : ''; };
  /** A picture of an element, made when it comes into view. */
  function preview(name, props) {
    if (drawnFor !== partsText) { drawn.forEach(u => u && URL.revokeObjectURL(u)); drawn = new Map(); drawnFor = partsText; }
    const key = JSON.stringify([name, props]), i = el('img', { alt: '' });
    const draw = () => { if (!drawn.has(key)) try { drawn.set(key, URL.createObjectURL(new Blob([E.bytes('@part', JSON.stringify({ name, props })).slice()], { type: 'image/png' }))); } catch { drawn.set(key, null); } if (drawn.get(key)) i.src = drawn.get(key); else i.remove(); };
    new IntersectionObserver((e, o) => { if (e.some(x => x.isIntersecting)) { o.disconnect(); requestAnimationFrame(draw); } }).observe(i);
    return i;
  }
  /** Look for an element, among those that fit here. add(item) puts it in. */
  function gallery(accept, saved, add, forget) {
    const all = [
      ...saved.map((s, i) => ({ saved: i, name: s.title, about: 'Saved', words: 'saved ' + s.title, item: s.item })).filter(s => accept.includes(s.item?.['1'])),
      ...accept.map(n => known().find(p => p.name === n)).filter(Boolean).map(p => ({ name: nameOf(p), about: p.about ?? '', group: p.group, words: [p.name, p.about, p.group, ...(Array.isArray(p.tags) ? p.tags : [])].join(' '), item: { 1: p.name, ...p.sample } })),
    ];
    for (const a of all) a.words = (a.name + ' ' + a.words).toLowerCase();
    const list = el('div', { className: 'gallery' }), find = el('input', { type: 'search', placeholder: 'Search elements', oninput: () => show() });
    find.setAttribute('aria-label', 'Search elements');
    const cards = all.map(a => {
      const c = el('button', { type: 'button', className: 'part', onclick: () => { done(); add(structuredClone(a.item)); } }, preview(a.item['1'], Object.fromEntries(Object.entries(a.item).filter(([k]) => k !== '1'))), el('b', {}, a.name), el('small', { className: 'hint' }, a.about));
      const d = el('div', {}, c, a.saved != null ? el('button', { type: 'button', className: 'bad', onclick: () => { forget(a.saved); done(); } }, 'Forget') : null);
      return d;
    });
    const none = el('p', { className: 'hint' }, 'Nothing fits these words.');
    const show = () => {
      const q = find.value.toLowerCase().split(/\s+/).filter(Boolean);
      // Words in the name count for more than words that tell about it.
      const at = all.map((a, i) => [q.every(w => a.words.includes(w)) ? q.filter(w => a.name.toLowerCase().includes(w)).length : -1, i]).filter(x => x[0] >= 0).sort((a, b) => b[0] - a[0] || a[1] - b[1]);
      list.replaceChildren(...at.length ? at.map(x => cards[x[1]]) : [none]);
    };
    show();
    sheet.kind = 'wide';
    sheet('Add an element', '', el('label', {}, find), list, el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel')));
    if (matchMedia('(pointer: fine)').matches) find.focus();
  }

  let open = '';
  /** Which element of a slot is being filled in. */
  const show = (slot, i) => { open = slot + ':' + i; };
  function slotBox(s0) {
    const box = el('div', { className: 'full slot' });
    let s = s0, fields = new Map();
    const save = items => say(s.name, items);
    const button = (i, label, act, off) => { const b = el('button', { type: 'button', className: 'icon', disabled: !!off, onclick: act }, icon(ICONS[i])); b.setAttribute('aria-label', label); b.title = label; return b; };
    function items() {
      const list = s.items ?? [], here = [];
      const seen = new Set();
      list.forEach((it, i) => {
        const p = known().find(p => p.name === it['1']), key = s.name + ':' + i, on = open === key;
        const head = el('button', { type: 'button', className: 'head', onclick: () => { open = on ? '' : key; box.redo(); } }, el('b', {}, p ? nameOf(p) : it['1']), el('small', { className: 'hint' }, first(it, p)));
        head.setAttribute('aria-expanded', on);
        head.dataset.key = 'item-' + key;
        const card = el('div', { className: on ? 'item on' : 'item' }, head);
        if (on && p) {
          const id = i + it['1'], put = (n, v) => { const now = structuredClone(s.items); now[i][n] = v; save(now); };
          seen.add(id);
          let f = fields.get(id);
          const values = Object.fromEntries(p.props.map(q => [q.name, it[q.name] ?? q.value]));
          if (!f) {
            f = p.html ? [Object.assign(frame(p.html, nameOf(p), values, put), { all: true })] : p.props.filter(q => q.type !== 'list').map(q => Object.assign(control(q, values[q.name], v => put(q.name, v)), { prop: q.name }));
            fields.set(id, f);
          } else for (const c of f) c.update(c.all ? values : values[c.prop]);
          const move = d => { const now = structuredClone(s.items), [x] = now.splice(i, 1); now.splice(i + d, 0, x); open = s.name + ':' + (i + d); fields = new Map(); save(now); };
          card.append(el('div', { className: 'fields' }, ...f), el('div', { className: 'row' }, button('up', 'Move up', () => move(-1), i === 0), button('down', 'Move down', () => move(1), i === list.length - 1),
            button('copy', 'Copy', () => { const now = structuredClone(s.items); now.splice(i + 1, 0, structuredClone(it)); open = s.name + ':' + (i + 1); fields = new Map(); save(now); }, s.most && list.length >= s.most),
            el('button', { type: 'button', onclick: () => keep(it, p) }, 'Save for later'), button('trash', 'Remove', () => { const now = structuredClone(s.items); now.splice(i, 1); open = ''; fields = new Map(); save(now); })));
        }
        here.push(card);
      });
      for (const k of fields.keys()) if (!seen.has(k)) fields.delete(k);
      return here;
    }
    let was = '';
    box.redo = () => {
      const now = JSON.stringify([s, open.startsWith(s.name + ':') && open, partsText]);
      if (now === was) return;
      const old = was && JSON.parse(was);
      was = now;
      const shape = o => JSON.stringify([o[0].items?.map(i => i['1']), o[1], o[2]]);
      // While someone writes in a field, only what stands in the other ones changes.
      if (old && shape(old) === shape(JSON.parse(now)) && fields.size) {
        const i = +open.split(':')[1], it = s.items[i], p = known().find(p => p.name === it['1']);
        const values = Object.fromEntries(p.props.map(q => [q.name, it[q.name] ?? q.value]));
        for (const f of fields.values()) for (const c of f) c.update(c.all ? values : values[c.prop]);
        box.querySelectorAll('.head small').forEach((h, k) => { h.textContent = first(s.items[k], known().find(p => p.name === s.items[k]['1'])); });
        return;
      }
      const full = s.most && (s.items ?? []).length >= s.most, add = el('button', { type: 'button', className: 'add', disabled: !!full, onclick: () => gallery(s.accept ?? [], saved, it => { open = s.name + ':' + (s.items ?? []).length; save([...(s.items ?? []), it]); }, i => say('saved', saved.filter((_, k) => k !== i))) }, full ? `No more than ${s.most}` : 'Add an element');
      add.dataset.key = 'add-' + s.name;
      const key = document.activeElement?.dataset?.key;
      arrange(box, [box.firstChild ?? el('span', { className: 'name' }, s.label), ...(s.help ? [el('small', { className: 'hint' }, s.help)] : []), ...items(), add]);
      if (key) box.querySelector(`[data-key="${CSS.escape(key)}"]`)?.focus({ preventScroll: true });
    };
    box.update = (_, now) => { s = now; box.redo(); };
    box.redo();
    return box;
  }
  let saved = [];
  function keep(it, p) {
    const t = el('input', { value: first(it, p) || nameOf(p) });
    const go = () => { if (!t.value.trim()) return t.focus(); say('saved', [...saved, { title: t.value.trim(), item: it }]); done(); toast('Saved. You find it when you add an element.'); };
    sheet('Save for later', 'It keeps what is written in it now, and can be added again and again.', el('label', { className: 'full' }, 'Name', t), el('div', { className: 'row' }, el('button', { onclick: done }, 'Cancel'), el('button', { className: 'main', onclick: go }, 'Save')));
    t.select();
  }

  // ---- all of them

  const held = new Map();
  /** The whole form, in `box`. It is brought up to date rather than made anew. */
  function fill(box, settings, placed) {
    saved = Array.isArray(placed?.saved) ? placed.saved.filter(s => s?.item?.['1']) : [];
    known();
    const values = Object.fromEntries(settings.filter(s => s.type !== 'panel' && s.type !== 'slot').map(s => [s.name, s.value]));
    const nodes = [], met = new Set();
    let group;
    // A panel with an input for a setting is its control, so it needs no other.
    const drawn = new Set(settings.filter(s => s.type === 'panel').flatMap(p => [...p.html.matchAll(/\b(?:name|data-set)=["']?(\w+)/g)].map(m => m[1])));
    const groups = new Map();
    for (const s of settings) { if (s.type !== 'panel' && s.type !== 'slot' && drawn.has(s.name)) continue; const g = s.group || ''; groups.set(g, [...(groups.get(g) ?? []), s]); }
    const get = (key, make) => { met.add(key); if (!held.has(key)) held.set(key, make()); return held.get(key); };
    for (const [g, list] of groups) {
      if (g || groups.size > 1) nodes.push(get('group:' + g, () => el('h3', {}, g || 'Settings')));
      const f = get('fields:' + g, () => el('div', { className: 'fields' }));
      arrange(f, list.map(s => {
        const { value, items, ...shape } = s, n = get('set:' + JSON.stringify(shape), () => s.type === 'panel' ? el('div', { className: 'full' }, frame(s.html, g || 'Settings', values, say)) : s.type === 'slot' ? slotBox(s) : control(s, value, v => say(s.name, v)));
        if (s.type === 'panel') n.firstChild.update(values); else n.update(value, s);
        return n;
      }));
      nodes.push(f);
    }
    for (const k of held.keys()) if (!met.has(k)) held.delete(k);
    arrange(box, nodes);
    return nodes.length > 0;
  }
  return { control, fill, show, gallery };
}
