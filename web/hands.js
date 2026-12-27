// What fingers, a mouse and a wheel do on the canvas, typing right on it, the
// controls of a document that is read, and the toolbar.
import { $, el, icon, ICONS } from './dom.js';
import { FAMILY } from './draw.js';
import { pick } from './file.js';
import { attempt, closePop, pop } from './sheet.js';

export function hands(app) {
  const { E, addPicture, changed, cmd, outline, overlay, repaint, scene, send, showItem, stage, turn, wide } = app;
  let editing = null;
  // ---- typing on the canvas

  function editText() {
    changed();
    const n = app.state.nodes[0];
    if (!n || n.kind !== 'text' || editing) return;
    const t = el('textarea', { id: 'editor', value: n.text, spellcheck: false });
    t.setAttribute('aria-label', 'Text');
    const face = (['sans', 'serif', 'mono'].indexOf(n.font) * 2) + +n.bold;
    Object.assign(t.style, { font: `${n.italic ? 'italic ' : ''}${n.size}px lila${face}, ${FAMILY[face]}`, lineHeight: 1.3, color: n.fill, textAlign: n.align });
    editing = { t, n };
    app.propsOpen = false;
    t.oninput = () => { t.style.height = 0; t.style.height = t.scrollHeight + 'px'; placeEditor(); };
    t.onblur = finishText;
    t.onkeydown = e => { e.stopPropagation(); if (e.key === 'Escape') t.blur(); };
    stage.append(t);
    send(10, n.id);
    placeEditor();
    t.oninput();
    t.focus({ preventScroll: true });
    t.select();
    changed();
  }
  function placeEditor() {
    const { t, n } = editing, v = E.call('@state').view, z = v.zoom / app.dpr;
    t.style.width = n.w + 'px';
    // The box turns about its center, which moves as the text grows.
    const h = t.offsetHeight || n.h, a = (n.rot || 0) * Math.PI / 180, cos = Math.cos(a), sin = Math.sin(a);
    const cx = n.x + n.w / 2, cy = n.y + h / 2;
    const x = cx + (-n.w / 2 * cos + h / 2 * sin), y = cy + (-n.w / 2 * sin - h / 2 * cos);
    t.style.transform = `translate(${v.x / app.dpr + x * z}px,${v.y / app.dpr + y * z}px) scale(${z}) rotate(${n.rot || 0}deg)`;
  }
  function finishText() {
    if (!editing) return;
    const { t, n } = editing;
    editing = null;
    t.onblur = null;
    t.remove();
    send(10, 0);
    if (!t.value.trim()) cmd('delete', { id: n.id });
    else if (t.value !== n.text) cmd('set', { id: n.id, text: t.value });
    changed();
  }

  // ---- pointers on the canvas

  const at = e => { const r = overlay.getBoundingClientRect(); return [(e.clientX - r.left) * app.dpr, (e.clientY - r.top) * app.dpr]; };
  const mods = e => (e.shiftKey ? 1 : 0) | (e.pointerType === 'touch' ? 2 : 0) | (e.altKey ? 4 : 0);
  let glide = 0, trail = [];
  /** Keep scrolling a little after a flick. */
  function coast() {
    const a = trail[0], b = trail.at(-1);
    if (!a || b.t - a.t < 10 || performance.now() - b.t > 60) return;
    let vx = (b.p[0] - a.p[0]) / (b.t - a.t), vy = (b.p[1] - a.p[1]) / (b.t - a.t), last = performance.now();
    const go = now => {
      const dt = Math.min(40, now - last);
      last = now;
      send(4, vx * dt, vy * dt);
      const k = Math.exp(-dt / 325);
      vx *= k;
      vy *= k;
      glide = Math.hypot(vx, vy) > .03 ? requestAnimationFrame(go) : 0;
    };
    glide = requestAnimationFrame(go);
  }
  const fingers = new Map();
  let pinch = null, slider = null, started = null, panning = false;

  overlay.addEventListener('pointerdown', e => {
    closePop();
    cancelAnimationFrame(glide);
    trail = [];
    if (editing) { finishText(); if (e.pointerType === 'touch') return; }
    if (document.activeElement !== overlay) document.activeElement?.blur?.();
    overlay.focus({ preventScroll: true });
    if (e.button === 2) return;
    attempt(() => overlay.setPointerCapture(e.pointerId));
    const p = at(e);
    fingers.set(e.pointerId, p);
    if (fingers.size === 2) {
      // A second finger turns a drag into a pinch.
      send(3);
      slider = started = null;
      const [a, b] = [...fingers.values()];
      pinch = { d: Math.hypot(a[0] - b[0], a[1] - b[1]), m: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2] };
      return;
    }
    if (fingers.size > 2) return;
    started = { p, moved: false };
    if (app.viewing) {
      const h = E.call('@tip', p);
      if (h.input?.control === 'slider') { slider = h; slide(p); return; }
    }
    if (e.button === 1) { send(7, 1); panning = true; }
    send(0, ...p, mods(e));
  });
  overlay.addEventListener('pointermove', e => {
    const p = at(e);
    if (!fingers.has(e.pointerId)) { if (app.viewing && e.pointerType === 'mouse') hover(p); return; }
    fingers.set(e.pointerId, p);
    if (pinch) {
      if (fingers.size < 2) return;
      const [a, b] = [...fingers.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]), m = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
      send(4, m[0] - pinch.m[0], m[1] - pinch.m[1]);
      if (pinch.d > 1 && d > 1) send(5, ...m, d / pinch.d);
      pinch = { d, m };
      return;
    }
    if (!started) return;
    if (Math.hypot(p[0] - started.p[0], p[1] - started.p[1]) > 6 * app.dpr) started.moved = true;
    if (slider) return slide(p);
    if (app.viewing) { trail.push({ p, t: performance.now() }); while (trail.length > 1 && performance.now() - trail[0].t > 90) trail.shift(); $('tip').hidden = true; }
    send(1, ...p, mods(e));
  });
  function lift(e) {
    if (!fingers.delete(e.pointerId)) return;
    if (pinch) { if (!fingers.size) pinch = null; return; }
    if (!started) return;
    const p = at(e), tap = !started.moved;
    started = null;
    if (slider) { slider = null; changed(); return; }
    if (e.type === 'pointercancel') send(3); else send(2, ...p, mods(e));
    if (panning) { panning = false; send(7, 0); }
    if (app.viewing && !tap && e.pointerType === 'touch') coast();
    if (app.viewing && tap && e.type !== 'pointercancel') press(p); else if (!editing) changed();
  }
  overlay.addEventListener('pointerup', lift);
  overlay.addEventListener('pointercancel', lift);
  overlay.addEventListener('pointerleave', () => { $('tip').hidden = true; });
  overlay.addEventListener('contextmenu', e => e.preventDefault());
  overlay.addEventListener('wheel', e => {
    e.preventDefault();
    $('tip').hidden = true;
    const k = e.deltaMode ? 24 : 1;
    if (e.ctrlKey || e.metaKey) send(5, ...at(e), Math.exp(-e.deltaY * k * .008));
    else if (e.shiftKey && !e.deltaX) send(4, -e.deltaY * k * app.dpr, 0);
    else send(4, -e.deltaX * k * app.dpr, -e.deltaY * k * app.dpr);
    if (editing) placeEditor();
  }, { passive: false });

  // ---- view mode: hover values, filters, controls

  function hover(p) {
    const h = E.call('@tip', p);
    overlay.style.cursor = h.input || h.link || h.column ? 'pointer' : '';
    showTip(h.text, p);
  }
  function showTip(text, p) {
    const t = $('tip');
    t.hidden = !text;
    if (!text) return;
    t.textContent = text;
    const x = p[0] / app.dpr, y = p[1] / app.dpr;
    t.style.left = Math.max(4, Math.min(x + 12, stage.clientWidth - t.offsetWidth - 4)) + 'px';
    t.style.top = (y - t.offsetHeight - 12 < 0 ? y + 18 : y - t.offsetHeight - 12) + 'px';
  }
  function slide(p) {
    const { x, w, min, max, size, input: name } = slider.input, v = E.call('@state').view, r = size * .55;
    const k = Math.max(0, Math.min(1, ((p[0] - v.x) / v.zoom - x - r) / (w - 2 * r)));
    const step = max - min >= 5 ? 1 : (max - min) / 100;
    attempt(() => E.call('input', { name, value: +(min + Math.round(k * (max - min) / step) * step).toFixed(4) }));
    repaint(3);
  }
  function press(p) {
    const h = E.call('@tip', p), i = h.input;
    // Beside the script, a tap shows the lines that make what was tapped. Choices still work.
    if (app.mode === 'script') {
      if (h.line) { app.code.go(h.line, true); outline([h.on_id]); } else { app.code.go(0, true); outline([]); }
      if (!i && !h.column) return showTip(h.text, p);
    }
    if (app.mode === 'fill' && !i && !h.link && h.on_id) {
      // An element that someone put in opens in the form.
      const at = app.state.placed?.placed?.find(p => p[0] === h.on_id);
      if (at) { showItem(at[1], at[2] - 1); app.propsOpen = true; app.propsKey = ''; changed(); requestAnimationFrame(() => $('props').querySelector('.item.on')?.scrollIntoView({ block: 'nearest', behavior: 'smooth' })); return; }
    }
    if (app.mode === 'fill' && !i && !h.link) { app.picked = h.component ?? null; if (app.picked && !wide.matches) app.propsOpen = true; }
    if (i) {
      const set = value => { closePop(); cmd('input', { name: i.input, value }); };
      if (i.control === 'toggle') return set(h.value !== true);
      const v = E.call('@state').view, r = overlay.getBoundingClientRect();
      const spot = [r.left + (v.x + i.x * v.zoom) / app.dpr, r.top + (v.y + (i.y + i.h) * v.zoom) / app.dpr];
      if (i.control === 'select') {
        const all = i.column ? ['', ...h.choices] : h.choices;
        return pop(spot, all.map(c => [c === '' ? 'All' : '' + c, () => set(c), c === h.value]));
      }
      const t = el('input', { value: h.value ?? '', onchange: () => set(t.value), onkeydown: e => { if (e.key === 'Enter') t.blur(); } });
      t.setAttribute('aria-label', i.label || i.input);
      pop(spot, [t]);
      return t.focus();
    }
    const act = /^input\.\w+=/.test(h.link ?? '') && h.link.slice(6).split(/&(?=\w+=)/).map(s => [s.slice(0, s.indexOf('=')), s.slice(s.indexOf('=') + 1)]);
    if (act) { for (const [name, v] of act) cmd('input', { name, value: v === 'true' ? true : v === 'false' ? false : v !== '' && !isNaN(v) ? +v : v }); return; }
    const at = /^#(\d+)(?::(\d+))?$/.exec(h.link ?? '');
    if (at) { turn(at[1] - 1); if (at[2] && app.viewing) { send(14, +at[2], 0, 0); changed(); } return; }
    if (h.link) return void el('a', { href: h.link, target: '_blank', rel: 'noopener noreferrer' }).click();
    if (h.column) cmd('filter', h.on ? { column: h.column } : { column: h.column, value: h.value });
    changed();
    showTip(h.text, p);
    if (h.text) { clearTimeout(press.t); press.t = setTimeout(() => { $('tip').hidden = true; }, 2500); }
  }

  // ---- the toolbar: tap to add, or drag onto the page

  const TOOLS = [['select', 'Select', 0], ['hand', 'Pan', 1], ['text', 'Text'], ['chart', 'Chart'], ['table', 'Table'], ['input', 'Input'], ['image', 'Picture'], ['rect', 'Box', 2], ['ellipse', 'Ellipse', 3], ['line', 'Line', 4], ['pen', 'Draw', 5], ['custom', 'Lua'], ['html', 'HTML'], ['video', 'Video']];
  const SIZE = { text: [240, 31], chart: [360, 240], table: [480, 300], input: [180, 52], rect: [160, 100], ellipse: [120, 120], custom: [240, 140], html: [360, 200], video: [480, 270], line: [160, 0] };

  function place(kind, p) {
    if (kind === 'image') { place.at = p; return pick('image/png,image/jpeg', f => addPicture(f, p)); }
    const v = E.call('@state').view, [w, h] = SIZE[kind];
    const x = Math.round((p[0] - v.x) / v.zoom - w / 2), y = Math.round((p[1] - v.y) / v.zoom - h / 2);
    // Adding something ends whatever drawing tool was on.
    send(7, 0);
    const id = cmd('add', { kind, x, y, w, h });
    if (id == null) return;
    cmd('select', { id });
    if (kind === 'text') editText();
  }
  /** Where to put a tapped element: the free spot nearest the middle of the view, or the middle. */
  function freeSpot(kind) {
    const mid = [scene.width / 2, scene.height / 2];
    if (kind === 'image' || app.state.total > 3000) return mid;
    const v = E.call('@state').view, p = app.state.page, [w, h] = SIZE[kind], gap = 12, step = 16;
    const taken = E.call('list').nodes.map(n => [n.x - gap, n.y - gap, n.x + n.w + gap, n.y + n.h + gap]);
    const c = [(mid[0] - v.x) / v.zoom, (mid[1] - v.y) / v.zoom], half = [mid[0] / v.zoom, mid[1] / v.zoom];
    const i = Math.max(0, Math.min(p.count - 1, Math.floor(c[1] / (p.h + 40)))), top = i * (p.h + 40);
    let best = null, far = Infinity;
    for (let y = top + 24; y + h <= top + p.h - 24; y += step) for (let x = 24; x + w <= p.w - 24; x += step) {
      const dx = Math.abs(x + w / 2 - c[0]), dy = Math.abs(y + h / 2 - c[1]);
      if (dx + w / 2 > half[0] || dy + h / 2 > half[1] || dx + dy >= far) continue;
      if (taken.some(t => x < t[2] && x + w > t[0] && y < t[3] && y + h > t[1])) continue;
      far = dx + dy;
      best = [x + w / 2, y + h / 2];
    }
    return best ? [best[0] * v.zoom + v.x, best[1] * v.zoom + v.y] : mid;
  }
  for (const [kind, label, tool] of TOOLS) {
    const b = el('button', {}, icon(ICONS[kind]), label);
    if (tool != null) b.dataset.tool = tool;
    let drag = null;
    b.addEventListener('pointerdown', e => {
      if (tool === 0 || tool === 1 || tool === 5) return;
      drag = { x: e.clientX, y: e.clientY, ghost: null };
      // Mice drag any way; fingers scroll the bar sideways and drag upwards.
      if (e.pointerType === 'mouse') e.preventDefault();
      attempt(() => b.setPointerCapture(e.pointerId));
    });
    b.addEventListener('pointermove', e => {
      if (!drag) return;
      if (!drag.ghost && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 10) { drag.ghost = el('div', { id: 'ghost' }, icon(ICONS[kind])); document.body.append(drag.ghost); }
      if (drag.ghost) Object.assign(drag.ghost.style, { left: e.clientX + 'px', top: e.clientY + 'px' });
    });
    const end = e => {
      const d = drag;
      drag = null;
      if (!d?.ghost) return;
      d.ghost.remove();
      b.dragged = true;
      setTimeout(() => { b.dragged = false; }, 50);
      const r = overlay.getBoundingClientRect();
      if (e.type === 'pointerup' && e.clientX > r.left && e.clientX < r.right && e.clientY > r.top && e.clientY < r.bottom) place(kind, at(e));
    };
    b.addEventListener('pointerup', end);
    b.addEventListener('pointercancel', end);
    b.addEventListener('click', () => {
      if (b.dragged) return;
      if (tool != null) { send(7, tool); return changed(); }
      finishText();
      place(kind, freeSpot(kind));
    });
    $('tools').append(b);
  }

  return { at, editText, placeEditor, finishText, get editing() { return editing; } };
}
