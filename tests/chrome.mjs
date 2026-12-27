// Drives Chrome through its DevTools protocol. No packages: Node has a
// WebSocket of its own. CHROME gives the program if it has an unusual name.
import { spawn, spawnSync } from 'node:child_process';
import { createReadStream, existsSync, mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { extname, join, normalize } from 'node:path';

const TYPES = { '.svg': 'image/svg+xml', '.png': 'image/png', '.webmanifest': 'application/manifest+json', '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.wasm': 'application/wasm', '.lua': 'text/plain' };

/** Serves a folder. Gives its address and a way to stop. An address is taken as it is. */
export async function site(at) {
  if (/^https?:/.test(at)) return { url: at, stop() {} };
  const server = createServer((q, r) => {
    const path = join(at, normalize(decodeURIComponent(new URL(q.url, 'http://x').pathname)).replace(/^\/$/, '/index.html'));
    if (!existsSync(path)) return r.writeHead(404, { 'content-type': 'text/html' }).end('<!DOCTYPE html>nothing here');
    r.writeHead(200, { 'content-type': TYPES[extname(path)] ?? 'application/octet-stream' });
    createReadStream(path).pipe(r);
  });
  await new Promise(done => server.listen(0, '127.0.0.1', done));
  return { url: `http://127.0.0.1:${server.address().port}/`, stop: () => server.close() };
}

const program = () => [process.env.CHROME, 'google-chrome', 'google-chrome-stable', 'chromium', 'chromium-browser', '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome']
  .find(c => c && spawnSync(c, ['--version']).status === 0) ?? (() => { throw new Error('no Chrome found: set CHROME to its path'); })();

export async function chrome() {
  const dir = mkdtempSync(join(tmpdir(), 'lilavati-'));
  const p = spawn(program(), ['--headless=new', '--no-sandbox', '--disable-gpu', ...(process.env.BARS ? [] : ['--hide-scrollbars']), '--force-color-profile=srgb', '--no-first-run', '--disable-background-networking', '--disable-component-update', '--disable-sync', '--lang=en-US', '--remote-debugging-port=0', `--user-data-dir=${dir}`, 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
  const url = await new Promise((done, fail) => {
    let said = '';
    p.stderr.on('data', d => { const m = /ws:\/\/\S+/.exec(said += d); if (m) done(m[0]); });
    p.on('exit', () => fail(new Error(`Chrome didn't start: ${said.slice(-500)}`)));
    setTimeout(() => fail(new Error(`Chrome says nothing: ${said.slice(-500)}`)), 30000).unref();
  });
  const ws = new WebSocket(url);
  await new Promise((done, fail) => { ws.onopen = done; ws.onerror = fail; });
  const waits = new Map(), pages = new Map();
  let last = 0;
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    if (m.id) { const w = waits.get(m.id); waits.delete(m.id); m.error ? w[1](new Error(m.error.message)) : w[0](m.result); } else pages.get(m.sessionId)?.(m.method, m.params);
  };
  const send = (method, params = {}, sessionId) => new Promise((...w) => { waits.set(++last, w); ws.send(JSON.stringify({ id: last, method, params, sessionId })); });

  /** A new page. `errors` collects what went wrong inside. */
  async function open(url, size) {
    const { browserContextId } = await send('Target.createBrowserContext');
    const { targetId } = await send('Target.createTarget', { url: 'about:blank', browserContextId });
    const page = await hold(targetId, browserContextId, size);
    await page.go(url);
    return page;
  }
  const known = new Set();
  /** The window that a page opens next. */
  async function next() {
    for (let i = 0; i < 200; i++) { const n = (await send('Target.getTargets')).targetInfos.find(t => t.type === 'page' && t.openerId && !known.has(t.targetId)); if (n) return hold(n.targetId, n.browserContextId); await sleep(50); }
    throw new Error('no window was opened');
  }
  async function hold(targetId, browserContextId, { width = 1280, height = 800, phone = false } = {}) {
    known.add(targetId);
    const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
    const to = (method, params) => send(method, params, sessionId);
    const errors = [];
    let loaded;
    pages.set(sessionId, (method, x) => {
      if (method === 'Runtime.exceptionThrown') errors.push(x.exceptionDetails.exception?.description ?? x.exceptionDetails.text);
      if (method === 'Runtime.consoleAPICalled' && x.type === 'error') errors.push(x.args.map(a => a.value ?? a.description).join(' '));
      if (method === 'Page.loadEventFired') loaded?.();
      if (method === 'Page.javascriptDialogOpening') to('Page.handleJavaScriptDialog', { accept: true });
    });
    await Promise.all(['Page.enable', 'Runtime.enable'].map(m => to(m)));
    await to('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: phone });
    if (phone) await to('Emulation.setTouchEmulationEnabled', { enabled: true });
    const page = {
      errors, to,
      async go(url) { const done = new Promise(d => { loaded = d; }); await to('Page.navigate', { url }); await done; },
      /** Runs a function in the page with these arguments, which must be plain data. */
      async run(f, ...args) {
        const r = await to('Runtime.evaluate', { expression: `(${f})(...${JSON.stringify(args)})`, awaitPromise: true, returnByValue: true, userGesture: true });
        if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
        return r.result.value;
      },
      /** Until the function gives something. */
      async until(f, ...args) {
        for (let i = 0; i < 100; i++) { const v = await page.run(f, ...args); if (v) return v; await sleep(50); }
        throw new Error(`waited too long for ${String(f).slice(0, 200)} ${JSON.stringify(args)}`);
      },
      /** Clicks like a hand does, so what lies on top gets it. */
      async click(at, { count = 1, button = 'left' } = {}) {
        const [x, y] = Array.isArray(at) ? at : await page.until(s => { const e = document.querySelector(s); if (!e) return; e.scrollIntoView({ block: 'nearest' }); const r = e.getBoundingClientRect(); return r.width && [r.x + r.width / 2, r.y + r.height / 2]; }, at);
        await to('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
        for (let c = 1; c <= count; c++) for (const type of ['mousePressed', 'mouseReleased']) await to('Input.dispatchMouseEvent', { type, x, y, button, buttons: 1, clickCount: c });
      },
      move: (x, y) => to('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y }),
      /** A finger touches here for a moment. */
      async touch(at) {
        const [x, y] = Array.isArray(at) ? at : await page.until(s => { const e = document.querySelector(s); if (!e) return; e.scrollIntoView({ block: 'nearest', inline: 'nearest' }); const r = e.getBoundingClientRect(); return r.width && [r.x + r.width / 2, r.y + r.height / 2]; }, at);
        await to('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
        await sleep(40);
        await to('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      },
      async drag([x, y], [a, b]) {
        await to('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
        for (let i = 1; i <= 5; i++) await to('Input.dispatchMouseEvent', { type: 'mouseMoved', x: x + (a - x) * i / 5, y: y + (b - y) * i / 5, button: 'left', buttons: 1 });
        await to('Input.dispatchMouseEvent', { type: 'mouseReleased', x: a, y: b, button: 'left', buttons: 0, clickCount: 1 });
      },
      type: text => to('Input.insertText', { text }),
      /** "Enter", "Control+z", "Control+Shift+z"… */
      async key(name) {
        const all = name.split('+'), key = all.pop() || '+';
        const modifiers = all.reduce((m, k) => m | { Alt: 1, Control: 2, Meta: 4, Shift: 8 }[k], 0);
        const codes = { Enter: 13, Tab: 9, Escape: 27, Backspace: 8, Delete: 46, ArrowDown: 40, ArrowUp: 38, ArrowLeft: 37, ArrowRight: 39, Home: 36, End: 35, F1: 112, F2: 113, F8: 119, F12: 123, PageDown: 34, PageUp: 33 };
        const code = codes[key] ?? key.toUpperCase().charCodeAt(0);
        const text = key === 'Enter' ? '\r' : key.length === 1 && !(modifiers & 7) ? key : undefined;
        const what = { key, code: { '[': 'BracketLeft', ']': 'BracketRight' }[key] ?? (key.length === 1 ? 'Key' + key.toUpperCase() : key), windowsVirtualKeyCode: code, modifiers };
        await to('Input.dispatchKeyEvent', { type: text ? 'keyDown' : 'rawKeyDown', ...what, text });
        await to('Input.dispatchKeyEvent', { type: 'keyUp', ...what });
      },
      async picture() { return Buffer.from((await to('Page.captureScreenshot', { format: 'png' })).data, 'base64'); },
      close: () => send('Target.disposeBrowserContext', { browserContextId }),
    };
    return page;
  }
  return { open, next, async stop() { p.removeAllListeners('exit'); const over = new Promise(d => p.on('exit', d)); ws.close(); p.kill(); await over; try { rmSync(dir, { recursive: true, force: true, maxRetries: 9, retryDelay: 200 }); } catch { /* The system clears it later. */ } } };
}
export const sleep = ms => new Promise(d => setTimeout(d, ms));

/** Runs named checks one after another and leaves with 1 if any fails. */
export async function suite(title, checks, only) {
  let bad = 0, n = 0;
  for (const [name, f] of Object.entries(checks)) {
    if (only?.length && !only.some(o => name.includes(o))) continue;
    n++;
    try { await f(); console.log('  ok   ', name); } catch (e) { bad++; console.log('  WRONG', name, '\n        ' + String(e.stack ?? e).split('\n').slice(0, 9).join('\n        ')); }
  }
  console.log(`${title}: ${n - bad} of ${n} right`);
  process.exitCode ||= bad ? 1 : 0;
}
