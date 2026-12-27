// The same server without Cloudflare, for trying things out:
//   KEY=a-long-secret node worker/local.mjs [path to lilavati.wasm]
// It plays the few parts of Cloudflare that index.js asks for.
import { createServer } from 'node:http';
import { createHash } from 'node:crypto';
import { register } from 'node:module';
import { DatabaseSync } from 'node:sqlite';
import { existsSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

// Without a build of the engine for the web, `native` takes the one for this computer.
const own = process.argv[2] === 'native', wasm = own ? '/none' : [process.argv[2], new URL('./lilavati.wasm', import.meta.url).pathname, 'dist/lilavati.wasm'].find(f => f && existsSync(f));
register('data:text/javascript,' + encodeURIComponent(`
  const wasm = ${JSON.stringify(pathToFileURL(wasm).href)}, engine = ${JSON.stringify(own ? new URL('../tests/native.mjs', import.meta.url).href : new URL(existsSync(new URL('./engine.js', import.meta.url)) ? './engine.js' : '../web/engine.js', import.meta.url).href)};
  export async function resolve(s, c, next) {
    if (s === 'cloudflare:workers') return { url: 'data:text/javascript,export class DurableObject { constructor(ctx, env) { this.ctx = ctx; this.env = env; } }', shortCircuit: true };
    if (s.endsWith('.wasm') && wasm === 'file:///none') return { url: 'data:text/javascript,export default null', shortCircuit: true };
    if (s.endsWith('.wasm')) return { url: 'data:text/javascript,' + encodeURIComponent('import { readFileSync } from "node:fs"; export default new WebAssembly.Module(readFileSync(new URL("' + wasm + '")));'), shortCircuit: true };
    if (s === './charts.js') return { url: engine.replace(/[^/]+$/, '').replace(/tests\\/$/, 'web/') + 'charts.js', shortCircuit: true };
    if (s === './engine.js') return { url: engine, shortCircuit: true };
    return next(s, c);
  }`));
const Plain = Response;
globalThis.Response = class extends Plain {
  constructor(body, o = {}) { super(body, o.status === 101 ? { ...o, status: 200 } : o); if (o.status === 101) this.webSocket = o.webSocket; }
  static json(v, o = {}) { return new Response(JSON.stringify(v), { ...o, headers: { 'content-type': 'application/json', ...o.headers } }); }
};
class End { early = []; send(s) { if (this.out) this.out(s); else this.early.push(s); } close() { this.shut?.(); } serializeAttachment(a) { this.kept = structuredClone(a); } deserializeAttachment() { return this.kept; } }
globalThis.WebSocketPair = class { constructor() { this[0] = new End(); this[1] = new End(); this[0].other = this[1]; } };

const { default: worker, SpaceObject } = await import('./index.js');
const env = { KEY: process.env.KEY, PAGE: process.env.PAGE ?? 'https://mariuspaukste.github.io/lilavati/', TIMEZONE: process.env.TZ };
/** One object with a database and sockets of its own. */
function place(file) {
  const db = new DatabaseSync(file), sockets = new Set();
  const exec = (q, ...a) => { const s = db.prepare(q), names = s.columns().map(c => c.name), rows = names.length ? s.all(...a) : (s.run(...a), []); return { toArray: () => rows, columnNames: names, raw: () => rows.map(r => names.map(n => r[n]))[Symbol.iterator]() }; };
  const whole = f => { db.exec('BEGIN'); try { const r = f(); db.exec('COMMIT'); return r; } catch (e) { db.exec('ROLLBACK'); throw e; } };
  let alarm = null;
  const ctx = { waitUntil: p => p, storage: { sql: { exec }, transactionSync: whole, getAlarm: async () => alarm, setAlarm: async t => { alarm = t; } }, acceptWebSocket: w => sockets.add(w), getWebSockets: () => [...sockets] };
  const p = { sockets, wake() { p.object = new SpaceObject(ctx, env); } };
  p.wake();
  return p;
}
const places = new Map(), named = n => { if (!places.has(n)) places.set(n, place(process.env.DB ? process.env.DB + (n === 'main' ? '' : '.' + n) : ':memory:')); return places.get(n); };
env.SPACE = { idFromName: n => n, get: n => ({ fetch: r => named(n).object.fetch(r) }) };
const { sockets } = named('main');
/** Cloudflare puts objects to sleep; what matters must survive that. */
export const sleep = () => { for (const p of places.values()) p.wake(); };
process.on('SIGUSR2', sleep);
/** The nightly round, whatever time it is. */
process.on('SIGUSR1', () => named('main').object.alarm());

const ask = (req, body) => worker.fetch(new Request(`http://${req.headers.host}${req.url}`, { method: req.method, headers: Object.fromEntries(Object.entries(req.headers).filter(([k]) => !['connection', 'upgrade', 'transfer-encoding', 'keep-alive'].includes(k))), body: body?.length ? body : undefined }), env);
const server = createServer(async (req, res) => {
  const parts = [];
  for await (const c of req) parts.push(c);
  const r = await ask(req, Buffer.concat(parts));
  res.writeHead(r.status, Object.fromEntries(r.headers));
  res.end(Buffer.from(await r.arrayBuffer()));
});
server.on('upgrade', async (req, s) => {
  const inner = new Request(`http://${req.headers.host}${req.url}`);
  // Node hides this header in requests of its own.
  const get = inner.headers.get.bind(inner.headers);
  const RealRequest = Request;
  globalThis.Request = class extends RealRequest { constructor(u, o) { super(u, o); const g = this.headers.get.bind(this.headers); this.headers.get = k => k === 'upgrade' ? 'websocket' : g(k); } };
  const r = await worker.fetch(inner, env).finally(() => { globalThis.Request = RealRequest; });
  if (!r.webSocket) return s.end(`HTTP/1.1 ${r.status} No\r\n\r\n`);
  s.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${createHash('sha1').update(req.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64')}\r\n\r\n`);
  const end = r.webSocket.other;
  const frame = (b, op) => { const h = b.length < 126 ? Buffer.from([128 | op, b.length]) : b.length < 65536 ? Buffer.from([128 | op, 126, b.length >> 8, b.length & 255]) : (() => { const x = Buffer.alloc(10); x[0] = 128 | op; x[1] = 127; x.writeBigUInt64BE(BigInt(b.length), 2); return x; })(); s.write(Buffer.concat([h, b])); };
  end.out = m => frame(Buffer.from(m), 1);
  end.shut = () => { frame(Buffer.alloc(0), 8); s.end(); };
  for (const m of end.early) end.out(m);
  let buf = Buffer.alloc(0), whole = [];
  s.on('data', d => {
    buf = Buffer.concat([buf, d]);
    for (;;) {
      if (buf.length < 2) return;
      let n = buf[1] & 127, at = 2;
      if (n === 126) { if (buf.length < 4) return; n = buf.readUInt16BE(2); at = 4; } else if (n === 127) { if (buf.length < 10) return; n = Number(buf.readBigUInt64BE(2)); at = 10; }
      if (buf.length < at + 4 + n) return;
      const mask = buf.subarray(at, at + 4), b = Buffer.from(buf.subarray(at + 4, at + 4 + n)), op = buf[0] & 15, fin = buf[0] >> 7;
      for (let i = 0; i < n; i++) b[i] ^= mask[i & 3];
      buf = buf.subarray(at + 4 + n);
      if (op === 8) { sockets.delete(end); s.end(); return; }
      if (op === 9) { frame(b, 10); continue; }
      if (op > 2) continue;
      whole.push(b);
      if (fin) { const m = Buffer.concat(whole).toString(); whole = []; named('main').object.webSocketMessage(end, m); }
    }
  });
  const left = () => sockets.delete(end);
  s.on('close', left); s.on('error', left);
});
server.listen(+(process.env.PORT ?? 8787), '127.0.0.1', () => console.log(`http://127.0.0.1:${server.address().port}`));
