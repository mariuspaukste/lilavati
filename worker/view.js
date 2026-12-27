// What Claude shows in a chat: a document and its script. This is a page of its
// own that runs inside the chat, by the rules of MCP Apps. It gets everything
// through the chat, and fetches nothing itself but the library D3.
export const VIEW = String.raw`<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="color-scheme" content="light dark"><title>Document</title>
<style>
:root { --ink: var(--color-text-primary, light-dark(#141413, #faf9f5)); --soft: var(--color-text-secondary, light-dark(#3d3d3a, #c2c0b6)); --back: var(--color-background-primary, light-dark(#fff, #30302e)); --desk: var(--color-background-secondary, light-dark(#f5f4ed, #262624)); --edge: var(--color-border-tertiary, light-dark(#1f1e1d26, #dedcd126)); --bad: var(--color-text-danger, light-dark(#7f2c28, #ee8884)); }
* { box-sizing: border-box; }
html, body { margin: 0; }
body { font: 14px/1.4 var(--font-sans, system-ui, sans-serif); color: var(--ink); background: var(--back); display: flex; flex-direction: column; }
header { display: flex; flex-wrap: wrap; gap: 4px; align-items: center; padding: 6px; border-bottom: 1px solid var(--edge); }
button { font: inherit; color: var(--soft); background: none; border: 0; border-radius: 8px; min-height: 44px; padding: 0 12px; cursor: pointer; }
button:hover { background: var(--desk); }
button[aria-selected=true] { background: var(--desk); color: var(--ink); font-weight: 600; }
button.main { background: var(--color-background-inverse, light-dark(#141413, #faf9f5)); color: var(--color-text-inverse, light-dark(#fff, #141413)); font-weight: 600; }
button:disabled { opacity: .5; }
:focus-visible { outline: 2px solid var(--color-ring-info, #3266ad); outline-offset: 1px; }
#tabs { display: flex; flex: 1; } @media (max-width: 480px) { header button { padding: 0 8px; } }
#box { position: relative; background: var(--desk); min-height: 160px; height: 460px; overflow: hidden; }
#box.more::after { content: ''; position: absolute; inset: auto 0 0; height: 60px; background: linear-gradient(transparent, var(--desk)); pointer-events: none; }
body.full { height: 100vh; height: 100dvh; } body.full #box { flex: 1; height: auto; min-height: 0; overflow: auto; } body.full #box::after { display: none; }
body.full header { padding-top: calc(6px + var(--top, 0px)); }
#say { padding: 0 12px; color: var(--soft); display: flex; gap: 8px; align-items: center; min-height: 44px; }
body.full #say { padding-bottom: var(--low, 0px); }
#say .bad { color: var(--bad); } #say span { flex: 1; }
.looks { display: grid; grid-template-columns: repeat(auto-fill, minmax(130px, 1fr)); gap: 10px; padding: 12px; } .looks button { padding: 6px; min-height: 0; } .looks img { display: block; width: 100%; border-radius: 3px; box-shadow: 0 1px 4px #0003; margin-bottom: 4px; } .looks b { text-transform: capitalize; } .looks [aria-pressed=true] { background: var(--back); color: var(--ink); outline: 2px solid var(--color-ring-info, #3266ad); }
textarea { display: block; width: 100%; height: 100%; min-height: 100%; border: 0; padding: 12px; resize: none; outline: none; background: var(--back); color: var(--ink); font: 13px/1.5 var(--font-mono, ui-monospace, monospace); white-space: pre; tab-size: 2; }
.diff { height: 100%; overflow: auto; background: var(--back); } .diff p { margin: 10px 12px; } .diff > div + div { border-top: 1px dashed var(--edge); }
.diff > div > div { display: flex; font: 12.5px/1.5 var(--font-mono, ui-monospace, monospace); } .diff > div > div::before { content: attr(data-n); flex: none; width: 52px; padding-right: 8px; text-align: right; white-space: pre; color: var(--soft); }
.diff code { flex: 1; min-width: 0; font: inherit; white-space: pre-wrap; overflow-wrap: anywhere; padding-right: 8px; }
.diff > div > div::before { width: 44px; } .diff .plus { background: light-dark(#e3f5e9, #17382a); } .diff .minus { background: light-dark(#fce8e6, #46211f); } .diff .both { background: light-dark(#fbf8ea, #2f2d22); } .diff :is(ins, del) { color: inherit; border-radius: 2px; text-decoration: none; } .diff .both ins { background: light-dark(#a9e2bd, #2c6b49); } .diff .both del { background: light-dark(#f5b9b3, #84352f); text-decoration: line-through; } .diff label { display: flex; gap: 10px; align-items: center; min-height: 44px; padding: 0 12px; font-weight: 600; } .diff label input { width: 20px; height: 20px; } .diff .off > div { opacity: .4; }
.wait { height: 100%; margin: 14px; border-radius: 8px; background: var(--back); opacity: .6; }
</style></head>
<body>
<header><div id="tabs" role="tablist"></div><button id="large" hidden>Larger</button></header>
<div id="box" role="tabpanel"><div class="wait"></div></div>
<div id="say"><span role="status"></span><button id="drop" hidden>Discard</button><button id="keep" class="main" hidden>Keep</button><button id="run" class="main" hidden>Run</button><button id="open" hidden>Open editor</button></div>
<script>
(function () {
  var $ = function (id) { return document.getElementById(id); }, box = $('box'), told = $('say').firstChild;
  var last = 0, waits = {}, host = {}, name = '', part = '', kept = {}, about = {}, draft = null, began = false;
  function post(m) { m.jsonrpc = '2.0'; parent.postMessage(m, '*'); }
  function ask(method, params) { return new Promise(function (ok, no) { waits[++last] = [ok, no]; post({ id: last, method: method, params: params }); }); }
  function tool(n, args) {
    return ask('tools/call', { name: n, arguments: args }).then(function (r) {
      var t = (r.content || []).map(function (c) { return c.text || ''; }).join('');
      if (r.isError) throw new Error(t);
      return JSON.parse(t);
    });
  }
  function say(t, bad) { told.textContent = t; told.className = bad ? 'bad' : ''; }
  function open_(url) { ask('ui/open-link', { url: url }).catch(function () { say('This link can’t be opened from here.', true); }); }
  function unpack(gz) {
    var s = atob(gz), b = new Uint8Array(s.length);
    for (var i = 0; i < s.length; i++) b[i] = s.charCodeAt(i);
    return new Response(new Blob([b]).stream().pipeThrough(new DecompressionStream('gzip'))).text();
  }
  var NAMES = [['changes', 'Changes'], ['page', 'Page'], ['phone', 'Phone'], ['paper', 'Paper'], ['styles', 'Styles'], ['script', 'Script']];
  NAMES.forEach(function (n) {
    var b = document.createElement('button');
    b.textContent = n[1]; b.setAttribute('role', 'tab'); b.dataset.part = n[0];
    b.onclick = function () { look(n[0]); };
    b.hidden = n[0] === 'changes';
    $('tabs').append(b);
  });
  var left = {}, places = 0;
  function picked() { var o = []; for (var i = 0; i < places; i++) if (!left[i]) o.push(i); return o; }
  function full() { return document.body.classList.contains('full'); }
  function draw(p, s) {
    box.replaceChildren();
    box.scrollTop = 0;
    if (p === 'changes') {
      var w = JSON.parse(s), l = document.createElement('div');
      l.className = 'diff';
      if (w && w.note) { var h = document.createElement('p'); h.textContent = w.note; l.append(h); }
      var at = 0; places = w ? w.places.length : 0;
      (w ? w.places : []).forEach(function (g) {
        var b = document.createElement('div'), t = document.createElement('label'), many = w.places.length > 1, s = document.createElement('span');
        s.textContent = g.name ? g.name + ' · line ' + g.line : 'Line ' + g.line;
        // Each place can be left out.
        if (many) { var i = document.createElement('input'); i.type = 'checkbox'; i.checked = !left[at]; i.onchange = (function (k, b) { return function () { left[k] = !this.checked; b.classList.toggle('off', left[k]); offer(); }; })(at, b); t.append(i); b.classList.toggle('off', !!left[at]); }
        t.append(s); b.append(t); at++;
        g.rows.forEach(function (x) {
          var d = document.createElement('div'), c = document.createElement('code');
          d.dataset.n = (x.k === '~' ? ' ' : x.k) + ' ' + x.n; d.className = { '+': 'plus', '-': 'minus', '~': 'both', ' ': '' }[x.k];
          x.bits.forEach(function (q) { if (q[1] === ' ') c.append(q[0].length > 90 ? q[0].slice(0, 36) + ' … ' + q[0].slice(-36) : q[0]); else { var m = document.createElement(q[1] === '+' ? 'ins' : 'del'); m.textContent = q[0]; c.append(m); } });
          d.append(c); b.append(d);
        });
        l.append(b);
      });
      box.append(l);
    } else if (p === 'styles') {
      var g = document.createElement('div'); g.className = 'looks';
      JSON.parse(s).forEach(function (x) {
        var b = document.createElement('button'), i = document.createElement('img'), n = document.createElement('b');
        i.src = 'data:image/png;base64,' + x.png; i.alt = ''; n.textContent = x.name; b.title = x.about; b.setAttribute('aria-pressed', !!x.now);
        b.onclick = function () { choose(x.name); };
        b.append(i, n); g.append(b);
      });
      box.append(g);
    } else if (p === 'script') {
      var a = document.createElement('textarea');
      a.value = draft === null ? s : draft; a.spellcheck = false; a.setAttribute('aria-label', 'Script'); a.autocapitalize = 'off';
      a.oninput = function () { draft = a.value; $('run').hidden = false; };
      a.onkeydown = function (e) { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) run(); };
      box.append(a);
    } else {
      // Styles of the document and of this page don't mix.
      var d = document.createElement('div'), root = d.attachShadow({ mode: 'open' });
      root.innerHTML = '<style>:host { display: block; padding: ' + (p === 'paper' ? '12px' : '0') + ' } main { display: block; margin: 0 auto; max-width: ' + (p === 'phone' ? '390px' : 'none') + ' } svg { display: block; width: 100%; height: auto } section + section { margin-top: 12px } section { background: #fff; color: #000; ' + (p === 'paper' ? 'max-width: 860px; margin-inline: auto; box-shadow: 0 1px 4px #0004' : '') + ' } text { white-space: pre; font-kerning: none } a { cursor: pointer }</style>' + s;
      root.addEventListener('click', function (e) {
        var a = e.target.closest('a');
        if (!a) return;
        e.preventDefault();
        var to = a.getAttribute('href') || '';
        if (to[0] === '#') { var t = root.getElementById(to.slice(1)); if (t) t.scrollIntoView({ block: 'start' }); } else if (/^(https?|mailto):/.test(to)) open_(to);
      });
      box.append(d);
    }
    // Short ones take only the room they need.
    box.style.height = full() || p === 'script' || p === 'changes' ? '' : Math.max(160, Math.min(460, box.firstChild.offsetHeight)) + 'px';
    requestAnimationFrame(function () { box.classList.toggle('more', p === 'script' || p === 'changes' || box.scrollHeight > box.clientHeight + 4); });
  }
  function look(p) {
    part = p;
    Array.prototype.forEach.call($('tabs').children, function (b) { b.setAttribute('aria-selected', b.dataset.part === p); });
    $('run').hidden = p !== 'script' || draft === null;
    offer();
    if (kept[p]) return draw(p, kept[p]);
    var w = document.createElement('div'); w.className = 'wait'; box.replaceChildren(w);
    var of = name;
    return tool('panel_read', { name: name, part: p }).then(function (r) {
      return unpack(r.gz).then(function (s) {
        if (of !== name) return;
        about = r; offer(); $('open').hidden = !r.edit; kept[p] = s;
        if (p === part) { draw(p, s); if (!told.className) say(r.name); }
      });
    }).catch(function (e) { if (p === part) { box.replaceChildren(); say(e.message, true); } });
  }
  /** Changes by Claude that wait: the person keeps or drops them, wherever they look. */
  function offer() {
    var w = about.waiting;
    $('tabs').firstChild.hidden = !w;
    $('keep').hidden = $('drop').hidden = !w;
    $('keep').textContent = places && picked().length < places ? 'Keep ' + picked().length + ' of ' + places : 'Keep'; $('keep').disabled = !!places && !picked().length;
    if (w && !told.className) say(part === 'changes' ? w.added + ' lines added, ' + w.removed + ' removed' : 'With the changes');
  }
  function answer(keep) {
    var w = about.waiting;
    if (!w) return;
    $('keep').disabled = $('drop').disabled = true;
    tool('panel_answer', keep && places && picked().length < places ? { name: name, keep: keep, time: w.time, only: picked() } : { name: name, keep: keep, time: w.time }).then(function () {
      var some = keep && places && picked().length < places ? picked().length + ' of ' + places + ' of ' : '';
      left = {}; places = 0; about.waiting = null; kept = {}; offer();
      say(keep ? 'The changes are in the document.' : 'The document stays as it was.');
      ask('ui/update-model-context', { content: [{ type: 'text', text: 'The person ' + (keep ? 'kept ' + some : 'dropped ') + 'the waiting changes of "' + name + '" in the view.' }] }).catch(function () {});
      look(innerWidth < 600 ? 'phone' : 'page');
    }).catch(function (e) { say(e.message, true); }).then(function () { $('keep').disabled = $('drop').disabled = false; });
  }
  /** Another style for the whole document. */
  function choose(s) {
    say('Changing the style…');
    tool('panel_save', { name: name, style: s, rev: about.rev }).then(function (r) {
      if (r.late) return say('Somebody changed this document in the meantime. Ask Claude to show it again.', true);
      if (r.mistake) return say(r.mistake, true);
      about.rev = r.rev; draft = null; kept = {};
      ask('ui/update-model-context', { content: [{ type: 'text', text: 'The person chose the style "' + s + '" for "' + name + '" in the view.' }] }).catch(function () {});
      look(innerWidth < 600 ? 'phone' : 'page').then(function () { say('Style: ' + s); });
    }).catch(function (e) { say(e.message, true); });
  }
  function run() {
    var s = draft;
    if (s === null) return;
    $('run').disabled = true;
    say('Running…');
    tool('panel_save', { name: name, script: s, rev: about.rev }).then(function (r) {
      if (r.late) return say('Somebody changed this document in the meantime. Copy your lines, then ask Claude to show it again.', true);
      if (r.mistake) return say((r.line ? 'Line ' + r.line + ': ' : '') + r.mistake, true);
      about.rev = r.rev; draft = null; kept = { script: s };
      say('Saved.');
      ask('ui/update-model-context', { content: [{ type: 'text', text: 'The person changed the script of "' + name + '" in the view. Read it again before you edit it.' }] }).catch(function () {});
      look(innerWidth < 600 ? 'phone' : 'page');
    }).catch(function (e) { say(e.message, true); }).then(function () { $('run').disabled = false; });
  }
  function begin(n, p) {
    if (!n || began && n === name) return;
    began = true; name = n; kept = {}; draft = null;
    look(p || (innerWidth < 600 ? 'phone' : 'page'));
  }
  function context(c) {
    Object.keys(c || {}).forEach(function (k) { host[k] = c[k]; });
    var root = document.documentElement, v = c && c.styles && c.styles.variables || {}, safe = host.safeAreaInsets || {};
    if (host.theme) root.style.colorScheme = host.theme;
    Object.keys(v).forEach(function (k) { if (v[k]) root.style.setProperty(k, v[k]); });
    root.style.setProperty('--top', (safe.top || 0) + 'px'); root.style.setProperty('--low', (safe.bottom || 0) + 'px');
    var was = full();
    document.body.classList.toggle('full', host.displayMode === 'fullscreen');
    var can = (host.availableDisplayModes || []).indexOf('fullscreen') >= 0;
    $('large').hidden = !can; $('large').textContent = full() ? 'Smaller' : 'Larger';
    if (was !== full() && kept[part]) draw(part, kept[part]);
  }
  $('run').onclick = run;
  $('keep').onclick = function () { answer(true); };
  $('drop').onclick = function () { answer(false); };
  $('open').onclick = function () { if (about.edit) open_(about.edit); };
  $('large').onclick = function () { ask('ui/request-display-mode', { mode: full() ? 'inline' : 'fullscreen' }).then(function (r) { if (r && r.mode) context({ displayMode: r.mode }); }).catch(function () {}); };
  addEventListener('message', function (e) {
    var m = e.data;
    if (e.source !== parent || !m || m.jsonrpc !== '2.0') return;
    if (m.id !== undefined && !m.method) { var w = waits[m.id]; delete waits[m.id]; if (w) m.error ? w[1](new Error(m.error.message || 'That didn’t work')) : w[0](m.result); return; }
    if (m.method === 'ui/notifications/tool-result') {
      try { var r = JSON.parse(m.params.content[0].text); begin(r.shown, r.view); } catch (x) { say(m.params && m.params.content && m.params.content[0] && m.params.content[0].text || 'Nothing to show', true); box.replaceChildren(); }
    } else if (m.method === 'ui/notifications/host-context-changed') context(m.params);
    else if (m.method === 'ui/resource-teardown' || m.method === 'ping') post({ id: m.id, result: {} });
  });
  ask('ui/initialize', { protocolVersion: '2026-01-26', appInfo: { name: 'Lilavati', version: '1.0.0' }, clientInfo: { name: 'Lilavati', version: '1.0.0' }, appCapabilities: { availableDisplayModes: ['inline', 'fullscreen'] } }).then(function (r) {
    context(r && r.hostContext);
    post({ method: 'ui/notifications/initialized', params: {} });
    var tall = 0;
    new ResizeObserver(function () { var h = Math.ceil(document.body.getBoundingClientRect().height); if (!full() && h !== tall) { tall = h; post({ method: 'ui/notifications/size-changed', params: { width: innerWidth, height: h } }); } }).observe(document.body);
  });
})();
</script>
</body></html>`;
