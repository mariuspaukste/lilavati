// Lilavati for Claude, on Cloudflare: an MCP server and documents that open live
// in the page. Everything is behind a secret in the address.
import { DurableObject } from 'cloudflare:workers';
import module from './lilavati.wasm';
import { fromWasm } from './engine.js';
import { Space, keyring } from './space.js';
import { api, openapi } from './api.js';

const say = (body, status = 200) => new Response(body, { status, headers: { 'content-type': 'text/plain; charset=utf-8' } });

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const what = !env.KEY ? 'has no key yet' : env.KEY.length < 20 ? 'its KEY is shorter than 20 characters' : /^[\w-]+$/.test(env.KEY) ? '' : 'its KEY has a space or a sign in it. Use letters and digits only';
    if (what) return say(`Lilavati runs, but ${what}. In Cloudflare open this Worker, then Settings, Variables and Secrets, and set a Secret named KEY: 20 or more letters and digits that nobody can guess.`, 503);
    if (url.pathname === '/openapi.json') return Response.json(openapi, { headers: { 'access-control-allow-origin': '*' } });
    if (url.pathname.startsWith('/api/')) {
      // Programs give the key in a header, so that it isn't written into logs of addresses.
      if (request.headers.get('authorization') !== `Bearer ${env.KEY}`) return Response.json({ error: 'the header Authorization: Bearer with the KEY of this server is missing or wrong' }, { status: 401, headers: { 'www-authenticate': 'Bearer' } });
      const inner = new Request(`https://space/api${url.pathname.slice(4)}`, request);
      inner.headers.set('x-origin', url.origin);
      return env.SPACE.get(env.SPACE.idFromName('main')).fetch(inner);
    }
    if (url.pathname === '/') return say('Lilavati runs. In Claude, add a custom connector with this address, followed by /your key/mcp');
    const [, key, ...rest] = url.pathname.split('/');
    // The secret itself is for Claude. Other keys fit one document.
    let name = '';
    try { name = decodeURIComponent(rest[0] === 'live' ? rest.slice(1).join('/') : (rest[0] ?? '').replace(/\.\w+$/, '')); } catch { /* no name */ }
    const role = key === env.KEY ? 'claude' : await (await keyring(env.KEY)).role(key, name);
    if (!role) return say('Not found', 404);
    const inner = new Request(`https://space/${role}/${rest.join('/')}`, request);
    inner.headers.set('x-origin', url.origin);
    return env.SPACE.get(env.SPACE.idFromName('main')).fetch(inner);
  },
};

const PART = 1_500_000;
/** Strings and bytes by name. A row holds at most 2 MB, so larger ones take several. */
function shelf(sql) {
  sql.exec('CREATE TABLE IF NOT EXISTS kept (k TEXT, part INTEGER, text INTEGER, v BLOB, PRIMARY KEY (k, part))');
  const enc = new TextEncoder(), dec = new TextDecoder();
  return {
    get(k) {
      const rows = sql.exec('SELECT text, v FROM kept WHERE k = ? ORDER BY part', k).toArray();
      if (!rows.length) return null;
      const all = new Uint8Array(rows.reduce((n, r) => n + r.v.byteLength, 0));
      let at = 0;
      for (const r of rows) { all.set(new Uint8Array(r.v), at); at += r.v.byteLength; }
      return rows[0].text ? dec.decode(all) : all;
    },
    put(k, v) {
      const b = typeof v === 'string' ? enc.encode(v) : v;
      sql.exec('DELETE FROM kept WHERE k = ?', k);
      for (let i = 0; i === 0 || i * PART < b.length; i++) sql.exec('INSERT INTO kept VALUES (?, ?, ?, ?)', k, i, typeof v === 'string' ? 1 : 0, b.slice(i * PART, (i + 1) * PART));
    },
    delete(k) { sql.exec('DELETE FROM kept WHERE k = ?', k); },
    list(prefix) { return sql.exec('SELECT DISTINCT k FROM kept WHERE substr(k, 1, ?) = ?', prefix.length, prefix).toArray().map(r => r.k); },
  };
}

export class SpaceObject extends DurableObject {
  async space(origin) {
    if (!this.ready) {
      const ring = await keyring(this.env.KEY), store = shelf(this.ctx.storage.sql);
      // Asleep and awake again, a socket still needs to know where this is.
      if (origin) store.put('origin', origin);
      const send = (n, m) => {
        const s = JSON.stringify(m);
        for (const ws of this.ctx.getWebSockets()) if (ws.deserializeAttachment()?.name === n) try { ws.send(s); } catch { /* it left */ }
      };
      this.ready = new Space(await fromWasm(module), store, send, n => n === null ? ring.shelf(origin ?? store.get('origin'), this.env.PAGE) : ring.links(origin ?? store.get('origin'), this.env.PAGE, n), async n => { const r = await fetch(`${this.env.PAGE}examples/${n}.lua`); return r.ok ? r.text() : null; });
    }
    const d = new Date().toLocaleDateString('sv', { timeZone: this.env.TIMEZONE || 'UTC' });
    if (d !== this.day) this.ready.E.text('@today', this.day = d);
    return this.ready;
  }
  async fetch(request) {
    const url = new URL(request.url), [, role, what, ...more] = url.pathname.split('/');
    const space = await this.space(request.headers.get('x-origin'));
    if (role === 'api') return api(space, request, [what, ...more]);
    if (role === 'claude' && what === 'mcp') {
      if (request.method !== 'POST') return say('This address is for Claude. Add it as a custom connector.', request.method === 'DELETE' ? 200 : 405);
      // Pages of others may not use it through somebody's browser.
      const from = request.headers.get('origin'), host = from && URL.canParse(from) ? new URL(from).hostname : '';
      if (from && !/(^|\.)(claude\.ai|claude\.com|anthropic\.com)$|^(localhost|127\.0\.0\.1)$/.test(host) && from !== new URL(this.env.PAGE ?? 'https://mariuspaukste.github.io').origin) return say('Not from this page', 403);
      const version = request.headers.get('mcp-protocol-version');
      if (version && !/^(2024-11-05|2025-(03-26|06-18|11-25))$/.test(version)) return say(`This server doesn't speak version ${version}`, 400);
      let m;
      try { m = await request.json(); } catch { return Response.json({ jsonrpc: '2.0', id: null, error: { code: -32700, message: 'this is not JSON' } }, { status: 400 }); }
      const session = request.headers.get('mcp-session-id') ?? (m.method === 'initialize' ? crypto.randomUUID() : null);
      const r = await space.mcp(m, session);
      return r ? Response.json(r, { headers: session ? { 'mcp-session-id': session } : {} }) : new Response(null, { status: 202 });
    }
    if (role === 'claude') return say('Not found', 404);
    if (role === 'shelf') {
      const open = { 'access-control-allow-origin': '*', 'access-control-allow-methods': 'GET, PUT, DELETE', 'access-control-allow-headers': 'content-type', 'cache-control': 'no-store' };
      if (request.method === 'OPTIONS') return new Response(null, { status: 204, headers: open });
      try { return Response.json(await space.shelved(request.method, decodeURIComponent(more.join('/')), request.method === 'PUT' ? await request.text() : ''), { headers: open }); } catch (e) { space.open = null; return Response.json({ error: e.message }, { status: 422, headers: open }); }
    }
    try {
      if (what === 'live') {
        if (request.headers.get('upgrade') !== 'websocket') return say('Open this address in the Lilavati page.', 426);
        const name = decodeURIComponent(more.join('/')), hello = space.hello(name, role);
        const { 0: client, 1: server } = new WebSocketPair();
        this.ctx.acceptWebSocket(server);
        server.serializeAttachment({ name, role });
        server.send(JSON.stringify(hello));
        return new Response(null, { status: 101, webSocket: client });
      }
      const [, n, ext] = decodeURIComponent(what).match(/^(.*)\.(\w+)$/) ?? [];
      const f = n && space.files(n, ext);
      if (f) return new Response(f[0], { headers: { 'content-type': f[1], 'cache-control': 'no-store', 'x-content-type-options': 'nosniff', 'content-security-policy': 'sandbox allow-scripts allow-popups' } });
    } catch (e) { return say(e.message, 404); }
    return say('Not found', 404);
  }
  async webSocketMessage(ws, data) {
    const { name, role } = ws.deserializeAttachment();
    let m;
    try { m = JSON.parse(data); } catch { return; }
    const able = { edit: ['edit', 'customize', 'ask'], fill: ['customize'] }[role] ?? [];
    if (!able.includes(m.type)) return;
    const r = (await this.space())[m.type](name, m);
    if (r) ws.send(JSON.stringify(r));
  }
  webSocketClose(ws) { try { ws.close(); } catch { /* it has closed */ } }
}
