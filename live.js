// Live versions of elements, above the canvas. The engine always has a still
// version to draw; this only takes over while something is really running, so
// a page that can't run frames still shows every document whole.
import { el } from './dom.js';
import * as charts from './charts.js';

/** D3 comes from here, for scripts that begin with <script src="d3">. Frames can't fetch it themselves everywhere. */
let d3 = null;
const wanted = html => /<script[^>]*\ssrc=["']?d3["'\s>]/.test(html) ? d3 ??= fetch('lib/d3.js').then(r => r.text()) : null;

/** Player address for a video page, or null for a plain file. */
export function player(url) {
  const u = new URL(url), host = u.hostname.replace(/^(www|m)\./, '');
  const id = host === 'youtu.be' ? u.pathname.slice(1) : host === 'youtube.com' || host === 'youtube-nocookie.com' ? u.searchParams.get('v') ?? /^\/(?:embed|shorts|live)\/([^/]+)/.exec(u.pathname)?.[1] : null;
  if (id && /^[\w-]{6,20}$/.test(id)) return `https://www.youtube-nocookie.com/embed/${id}?autoplay=1&rel=0`;
  const v = host === 'vimeo.com' || host === 'player.vimeo.com' ? /(\d{5,})/.exec(u.pathname)?.[1] : null;
  return v ? `https://player.vimeo.com/video/${v}?autoplay=1&dnt=1` : null;
}

/**
 * box: the element that holds the frames. call: the engine. set(name, value):
 * change an input. pan(dx, dy): scroll the document. say(text): tell the reader.
 */
export function live(box, { E, set, pan, say, repaint, tall }) {
  const on = new Map();
  let last = '', sent = '', viewing = false, playing = '';

  const running = () => {
    const ids = JSON.stringify([...on].filter(([, x]) => x.ready).map(([id]) => id));
    if (ids !== playing) { playing = ids; E.text('@playing', ids); repaint(1); }
  };
  const drop = id => { on.get(id)?.chart?.gone(); on.get(id)?.box.remove(); on.delete(id); };
  /** One library for all charts, right in this page: an option is data and can't do anything here. */
  function chart(x, n) {
    x.spec = n.chart;
    if (!x.chart) { x.box.className = 'chart'; x.chart = charts.mount(x.box, { pick: set, pan }); }
    if (x.wide !== n.w + ' ' + n.h) { x.wide = n.w + ' ' + n.h; x.chart.resize(); }
    x.chart.show(n.chart);
    x.ready = true;
  }

  function frame(x, n) {
    const f = el('iframe', { title: 'Web content', src: 'frame.html' });
    // No allow-same-origin: whatever runs here can't reach this page or its storage.
    f.setAttribute('sandbox', 'allow-scripts allow-popups allow-popups-to-escape-sandbox allow-forms');
    f.setAttribute('allow', 'fullscreen; autoplay; encrypted-media');
    f.style.visibility = 'hidden';
    x.html = n.html;
    x.next?.remove();
    x.next = f;
    f.go = async () => f.contentWindow.postMessage({ html: n.html, fit: n.fit, d3: await wanted(n.html), color: n.color, inputs: JSON.parse(sent || '{}') }, '*');
    // The old one stays until its successor is ready, so nothing flickers.
    f.done = () => { if (x.next !== f) return; x.next = null; x.frame?.remove(); x.frame = f; f.style.visibility = ''; x.ready = true; running(); };
    x.box.append(f);
  }
  function film(x, n) {
    x.video = n.video;
    x.ready = false;
    const b = el('button', { className: 'play' });
    b.setAttribute('aria-label', 'Play ' + (n.title || 'video'));
    b.onclick = () => {
      const p = player(n.video);
      const v = p ? el('iframe', { src: p, title: n.title || 'Video', allowFullscreen: true }) : el('video', { src: n.video, controls: true, autoplay: true, playsInline: true });
      if (p) {
        v.setAttribute('sandbox', 'allow-scripts allow-same-origin allow-presentation allow-popups');
        v.setAttribute('allow', 'autoplay; encrypted-media; picture-in-picture; fullscreen');
        v.referrerPolicy = 'strict-origin-when-cross-origin';
      } else v.onerror = () => { film(x, n); running(); say('This video can’t play here.'); };
      x.box.replaceChildren(v);
      x.ready = true;
      running();
      if (!p) v.focus();
    };
    x.box.replaceChildren(b);
  }

  addEventListener('message', e => {
    const d = e.data;
    if (!d || d.lilavati !== 1) return;
    for (const [id, x] of on) for (const f of [x.next, x.frame]) {
      if (!f || e.source !== f.contentWindow) continue;
      if (d.hello) f.go();
      else if (d.ready) f.done();
      else if (d.still && x.wait) x.wait(d.src, d.svg);
      else if (Number.isFinite(d.tall)) tall(id, d.tall);
      else if (!viewing) return;
      else if (Array.isArray(d.set) && /^[A-Za-z_]\w{0,60}$/.test(d.set[0]) && ['string', 'number', 'boolean'].includes(typeof d.set[1])) set(...d.set);
      else if (Array.isArray(d.pan) && d.pan.every(Number.isFinite)) pan(...d.pan);
      return;
    }
  });
  // Some hosts don't let pages show others inside them. Then the still stays.
  document.addEventListener('securitypolicyviolation', e => {
    if (!/^(frame|child|media)-src/.test(e.effectiveDirective)) return;
    for (const [id, x] of on) if (x.video && x.ready) { const v = x.video; drop(id); last = ''; say('Videos can’t play inside this page.'); window.open(v, '_blank', 'noopener'); }
    running();
  });

  /** Follow the document. Call when it or the mode may have changed. */
  function sync(view) {
    viewing = view;
    const s = E.text('@live');
    if (s + view === last) return;
    last = s + view;
    const { list, inputs } = JSON.parse(s), now = JSON.stringify(inputs);
    const keep = new Set();
    for (const n of list) {
      if ((n.video || n.chart) && !view) continue;
      if (n.chart && !charts.ready()) { charts.load().then(() => { last = ''; repaint(1); }, () => {}); continue; }
      keep.add(n.id);
      let x = on.get(n.id);
      if (x && (!!x.video !== !!n.video || !!x.spec !== !!n.chart)) { drop(n.id); x = null; }
      if (!x) { x = { box: el('div') }; on.set(n.id, x); box.append(x.box); }
      x.n = n;
      Object.assign(x.box.style, { left: n.x + 'px', top: n.y + 'px', width: n.w + 'px', height: n.h + 'px', transform: n.rot ? `rotate(${n.rot}deg)` : '', opacity: n.opacity });
      if (n.chart) { if (x.spec !== n.chart || x.wide !== n.w + ' ' + n.h) try { chart(x, n); } catch { drop(n.id); } continue; }
      if (n.video) { if (x.video !== n.video) film(x, n); continue; }
      if (x.html === n.html) continue;
      // Typing and sliders change things many times a second.
      clearTimeout(x.t);
      if (!x.frame && !x.next) frame(x, n); else x.t = setTimeout(() => frame(x, x.n), 250);
    }
    for (const id of [...on.keys()]) if (!keep.has(id)) drop(id);
    if (now !== sent) { sent = now; for (const x of on.values()) x.frame?.contentWindow?.postMessage({ inputs }, '*'); }
    box.classList.toggle('on', view);
    running();
    place();
  }
  /** Follow scrolling and zooming. */
  function place() {
    if (!on.size) return;
    const [x, y, z] = E.text('@view').split(' ').map(Number), d = Math.min(devicePixelRatio || 1, 3);
    box.style.transform = `translate(${x / d}px, ${y / d}px) scale(${z / d})`;
  }
  /** After each repaint. Things follow the pointer while they are dragged. */
  const follow = () => { if (on.size && !viewing) sync(false); else place(); };
  /** Ask everything that runs for a picture, for the PDF that comes next. */
  async function shoot() {
    const all = await Promise.all([...on].filter(([, x]) => x.ready && x.frame && !x.video).map(([id, x]) => new Promise(ok => {
      const t = setTimeout(() => ok(null), 5000);
      x.wait = (src, svg) => { clearTimeout(t); x.wait = null; ok(/^data:image\/(png|jpeg);base64,/.test(src ?? '') ? [id, [src, svg ?? '']] : null); };
      x.frame.contentWindow.postMessage({ still: 1, back: x.n.back }, '*');
    })));
    E.text('@shots', JSON.stringify(Object.fromEntries(all.filter(Boolean))));
  }
  /** Learn how tall things are on a phone, for a web page that is saved next. */
  async function measure() {
    const list = JSON.parse(E.text('@phone')), room = el('div');
    room.style.cssText = 'position:fixed;left:-9999px;top:0;visibility:hidden';
    document.body.append(room);
    const got = await Promise.all(list.map(n => new Promise(ok => {
      const f = el('iframe', { src: 'frame.html' }), end = h => { clearTimeout(t); removeEventListener('message', hear); ok(h && [n.id, n.w, h, n.html]); };
      const t = setTimeout(end, 4000);
      const hear = e => { if (e.source !== f.contentWindow || e.data?.lilavati !== 1) return; if (e.data.hello) wanted(n.html).then(d3 => f.contentWindow.postMessage({ d3, fit: true, html: n.html, color: n.color, inputs: JSON.parse(sent || '{}') }, '*')); else if (e.data.tall) end(e.data.tall); };
      addEventListener('message', hear);
      f.setAttribute('sandbox', 'allow-scripts');
      f.style.cssText = `border:0;width:${n.w}px;height:100px`;
      room.append(f);
    })));
    room.remove();
    E.text('@heights', JSON.stringify(got.filter(Boolean)));
  }
  return { sync, follow, shoot, measure };
}
