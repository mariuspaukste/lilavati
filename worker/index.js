// Lilavati for Claude, on Cloudflare: an MCP server and documents that open live
// in the page. Everything is behind a secret in the address.
import { DurableObject } from 'cloudflare:workers';
import module from './lilavati.wasm';
import { fromWasm } from './engine.js';
import { load, settle } from './charts.js';
import { Space } from './space.js';
import { api, openapi } from './api.js';
import { keyring, PARTS } from './links.js';
import { Tables } from './tables.js';
import { Owner } from './owner.js';
import { shelf } from './shelf.js';
import { serve } from './originals.js';
import { kept } from './store.js';
import { Copies } from './copies.js';
import { night } from './backup.js';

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
    // The secret itself is for Claude. Other keys are for one document, or for the owner's page.
    const inner = new Request(`https://space/${key === env.KEY ? 'claude' : 'link/' + encodeURIComponent(key ?? '')}/${rest.join('/')}${url.search}`, request);
    inner.headers.set('x-origin', url.origin);
    return env.SPACE.get(env.SPACE.idFromName('main')).fetch(inner);
  },
};

export class SpaceObject extends DurableObject {
  async space(origin) {
    if (!this.ready) {
      const store = kept(this.ctx.storage.sql), ring = await keyring(this.env.KEY, store), page = this.env.PAGE;
      // Asleep and awake again, a socket still needs to know where this is.
      if (origin) store.put('origin', origin);
      const here = () => origin ?? store.get('origin');
      const send = (n, m) => {
        const s = JSON.stringify(m);
        for (const ws of this.ctx.getWebSockets()) { const a = ws.deserializeAttachment(); if (a?.name === n && !(a.until && a.until < Date.now())) try { ws.send(s); } catch { /* it left */ } }
      };
      const links = { give: (n, o) => ring.give(here(), page, n, o), given: n => ring.given(here(), page, n), cancel: (n, id) => { ring.cancel(n, id); this.ctx.waitUntil(this.part(n)); }, move: (a, b) => { ring.move(a, b); this.ctx.waitUntil(this.part(a)); } };
      // The tables are in an object of their own, whose database holds nothing else.
      const tables = async o => { const r = await (await this.env.SPACE.get(this.env.SPACE.idFromName('data')).fetch(new Request('https://space/data', { method: 'POST', body: JSON.stringify(o) }))).json(); if (r.error) throw new Error(r.error); return r.is; };
      // Copies stand in another one, which documents and tables can't reach. Nothing there can be deleted from here.
      const wall = (path, o) => this.env.SPACE.get(this.env.SPACE.idFromName('copies')).fetch(new Request('https://space/copies/' + path, { method: 'POST', ...o })), told = async r => { const j = await r.json(); if (j.error) throw new Error(j.error); return j.is; };
      const copies = { ask: async (does, o = {}) => told(await wall(does, { body: JSON.stringify(o) })), put: async (sum, b) => told(await wall('put/' + sum, { body: b })), part: async sum => { const r = await wall('part/' + sum, {}); if (!r.ok) throw new Error((await r.json()).error); return new Uint8Array(await r.arrayBuffer()); } };
      this.ring = ring;
      this.owner = new Owner(store, ring.mark);
      // Without charts everything else still works.
      await load().catch(e => console.error(e));
      this.ready = new Space(await fromWasm(module), store, send, n => n === null ? ring.shelf(here(), page) : ring.links(here(), page, n), { settle, lib: new URL('lib/', page ?? 'https://mariuspaukste.github.io/lilavati/').href, links, tables, copies, engine: this.env.VERSION?.id ?? 'here', example: async n => { const r = await fetch(`${page}examples/${n}.lua`); return r.ok ? r.text() : null; } });
    }
    // The nightly round, set again whenever there is none.
    if (!this.clock) { this.clock = true; if (await this.ctx.storage.getAlarm() === null) await this.ctx.storage.setAlarm(night(this.env.TIMEZONE)); }
    const d = new Date().toLocaleDateString('sv', { timeZone: this.env.TIMEZONE || 'UTC' });
    if (d !== this.day) this.ready.E.text('@today', this.day = d);
    return this.ready;
  }
  /** At night: a copy of everything, and a look at all documents. */
  async alarm() {
    await this.ctx.storage.setAlarm(night(this.env.TIMEZONE));
    const space = await this.space();
    // What goes wrong is on the list of copies, and is no reason to be called again at once.
    await space.backup.make('night').catch(() => {});
    for (let i = 0; i < 40 && space.look({ ms: 5000 }).left; i++) await new Promise(ok => setTimeout(ok));
  }
  /** Those whose link was cancelled have to go. */
  async part(n) {
    for (const ws of this.ctx.getWebSockets()) {
      const a = ws.deserializeAttachment();
      if (a?.name === n && !await this.ring.role(a.key, n)) try { ws.send(JSON.stringify({ type: 'over' })); ws.close(4001, 'cancelled'); } catch { /* it left */ }
    }
  }
  async fetch(request) {
    const url = new URL(request.url);
    if (url.pathname === '/data') {
      this.tables ??= new Tables(this.ctx.storage.sql, f => this.ctx.storage.transactionSync(f));
      try { return Response.json({ is: this.tables.serve(await request.json()) }); } catch (e) { return Response.json({ error: e.message }); }
    }
    if (url.pathname.startsWith('/copies/')) {
      const c = this.copies ??= new Copies(kept(this.ctx.storage.sql), f => this.ctx.storage.transactionSync(f)), [, , does, sum] = url.pathname.split('/');
      try {
        if (does === 'part') return new Response(await c.part(sum));
        return Response.json({ is: await (does === 'put' ? c.put(sum, new Uint8Array(await request.arrayBuffer())) : c.serve(does, await request.json())) ?? null });
      } catch (e) { return Response.json({ error: e.message }, { status: does === 'part' ? 422 : 200 }); }
    }
    const space = await this.space(request.headers.get('x-origin'));
    let [, role, ...rest] = url.pathname.split('/'), key = '';
    if (role === 'link') {
      key = decodeURIComponent(rest.shift());
      let name = '';
      try { name = decodeURIComponent(rest[0] === 'font' ? rest[1] : rest[0] === 'live' ? rest.slice(1).join('/') : rest[0] === 'originals' ? rest[1] : (rest[0] ?? '').replace(/\.\w+$/, '')); } catch { /* no name */ }
      // Everyone knows this address of the owner's part, so it opens only with a passkey.
      role = key === 'me' && PARTS.includes(rest[0]) ? 'me' : await this.ring.role(key, name);
      if (rest[0] === 'originals' && request.method === 'OPTIONS') return new Response(null, { status: 204, headers: { 'access-control-allow-origin': '*', 'access-control-allow-methods': 'GET, POST, PUT, DELETE', 'access-control-allow-headers': 'content-type' } });
      if (!role) return say('Not found', 404);
    }
    const [what, ...more] = rest;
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
    // Old PDFs of a document, for those who may change it.
    if (what === 'originals' && role === 'edit') {
      try { return await serve(space, request, ...more.slice(0, 2).map(decodeURIComponent), more.slice(2).join('/')) ?? say('Not found', 404); }
      catch (e) { space.open = null; return Response.json({ error: e.message }, { status: e.status ?? 422, headers: { 'access-control-allow-origin': '*' } }); }
    }
    if (role === 'shelf' || role === 'me') return shelf(space, this.owner, request, what, more, new URL(this.env.PAGE).origin, role === 'shelf');
    try {
      if (what === 'live') {
        if (request.headers.get('upgrade') !== 'websocket') return say('Open this address in the Lilavati page.', 426);
        const name = decodeURIComponent(more.join('/')), hello = space.hello(name, role);
        const { 0: client, 1: server } = new WebSocketPair();
        this.ctx.acceptWebSocket(server);
        server.serializeAttachment({ name, role, key });
        server.send(JSON.stringify(hello));
        return new Response(null, { status: 101, webSocket: client });
      }
      if (what === 'font') { const f = space.fontsOf(decodeURIComponent(more[0])).some(f => f.id === more[1]) && space.fontFile(more[1]); return f ? new Response(f, { headers: { 'content-type': 'font/ttf', 'access-control-allow-origin': '*', 'cache-control': 'max-age=31536000, immutable' } }) : say('Not found', 404); }
      const [, n, ext] = decodeURIComponent(what).match(/^(.*)\.(\w+)$/) ?? [];
      const f = n && space.files(n, ext);
      if (f) return new Response(f[0], { headers: { 'content-type': f[1], 'cache-control': 'no-store', 'x-content-type-options': 'nosniff', 'content-security-policy': 'sandbox allow-scripts allow-popups' } });
    } catch (e) { return say(e.message, 404); }
    return say('Not found', 404);
  }
  async webSocketMessage(ws, data) {
    const { name, key } = ws.deserializeAttachment(), space = await this.space(), role = await this.ring.role(key, name);
    if (!role) return this.part(name);
    let m;
    try { m = JSON.parse(data); } catch { return; }
    const able = { edit: ['edit', 'customize', 'ask', 'decide', 'history'], fill: ['customize'] }[role] ?? [];
    if (!able.includes(m.type)) return;
    const r = space[m.type](name, m);
    if (r) ws.send(JSON.stringify(r));
  }
  webSocketClose(ws) { try { ws.close(); } catch { /* it has closed */ } }
}
