// Documents that Claude and people work on together. This part knows nothing
// of Cloudflare: it gets the engine, a place to keep things and a way to send.
const KEEP = 20;
const HELP = 'Reports, dashboards and small websites, kept online. Each is one Lua script. Open one by name (this also starts a new one), read help once, then write_script or edit_script. Everyone who has the link sees each change at once and can edit too. Expose what others may change, such as brand color, logo and names, as settings: the customize link shows only those. Fix what the check finds, and give the person the edit link.';
const tool = (name, description, properties = {}, required = [], hints = {}) => ({ name, description, inputSchema: { type: 'object', properties, required }, annotations: hints });
const name = { type: 'string', description: 'name of the document' };
const OWN = [
  tool('documents', 'The documents in this space, newest first, and which one is open.', {}, [], { readOnlyHint: true }),
  tool('open', 'Open a document by name. Makes an empty one if there is none with this name, unless existing is true. Everything after this is about it.', { name, existing: { type: 'boolean' } }, ['name']),
  tool('links', 'Addresses of the open document: edit (script and result side by side), customize (only the settings), look, PDF, web page, and the script as a file.', {}, [], { readOnlyHint: true }),
  tool('earlier', `Bring back the open document as it was some changes ago. The last ${KEEP} are kept, and this counts as a change too.`, { back: { type: 'integer', minimum: 1 } }, ['back'], { destructiveHint: true }),
  tool('remove_document', 'Delete a document for good. Ask the person first.', { name }, ['name'], { destructiveHint: true }),
];
const text = (t, isError = false) => ({ content: [{ type: 'text', text: typeof t === 'string' ? t : JSON.stringify(t) }], isError });
const clean = n => String(n ?? '').trim().replace(/[\s/\\]+/g, ' ').slice(0, 80);

export class Space {
  /** store: get(key), put(key, value), delete(key), list(prefix) with strings and bytes. send(name, message). */
  constructor(engine, store, send, address) {
    this.E = engine;
    this.store = store;
    this.send = send;
    this.address = address;
    this.open = null;
    // Everyone who adds elements has numbers of their own. These are Claude's.
    engine.text('@block', '1');
  }

  info(n) { const j = this.store.get('doc:' + n); return j ? JSON.parse(j) : null; }
  /** Put a document into the engine. */
  load(n) {
    if (this.open?.name === n) return this.open;
    const i = this.info(n);
    if (!i) throw new Error(`there is no document "${n}"`);
    this.E.text('@resume', this.store.get(`version:${n}:${i.rev}`));
    return this.open = { name: n, rev: i.rev, text: this.E.text('@save'), done: i.done ?? [] };
  }
  create(n) {
    this.E.text('@load', `page{ title = ${JSON.stringify(n)} }\n\nheading(${JSON.stringify(n)})\n`);
    this.open = { name: n, rev: 0, text: '', done: [] };
    this.keep('new');
  }
  /** Save what the engine holds, if it changed, and tell everyone who looks. */
  keep(by, reply) {
    const o = this.open, now = this.E.text('@save');
    if (now === o.text) return false;
    o.text = now;
    if (reply) o.done = [...o.done, reply].slice(-30);
    o.rev++;
    this.store.put(`version:${o.name}:${o.rev}`, now);
    this.store.put('doc:' + o.name, JSON.stringify({ rev: o.rev, time: Date.now(), done: o.done }));
    this.store.delete(`version:${o.name}:${o.rev - KEEP}`);
    this.send(o.name, { type: 'doc', rev: o.rev, text: now, by, for: reply });
    return true;
  }
  /** What a page gets when it connects. */
  hello(n, may) {
    const o = this.load(n), block = (+this.store.get('blocks') || 1) + 1;
    this.store.put('blocks', '' + block);
    return { type: 'doc', name: n, rev: o.rev, text: o.text, may, block, done: o.done };
  }

  /** Someone changed the document in the page, starting from version `rev`. */
  edit(n, { rev, text: theirs, id }) {
    const o = this.load(n);
    let clashes = [];
    try {
      if (rev === o.rev) this.E.text('@adopt', theirs);
      else {
        const old = this.store.get(`version:${n}:${rev}`);
        // Too long ago to tell what changed. They get the current one and can try again.
        if (!old) return { type: 'doc', rev: o.rev, text: o.text, late: true };
        clashes = this.E.call('@join', { base: old, theirs });
      }
    } catch (e) {
      this.open = null;
      return { type: 'error', message: e.message };
    }
    const now = this.open;
    if (!this.keep('person', id)) return now.text === theirs ? { type: 'same' } : { type: 'doc', rev: now.rev, text: now.text, for: id };
    return clashes.length ? { type: 'clashes', clashes } : null;
  }

  /** Someone with the limited view changed a setting. */
  customize(n, { name, value }) {
    this.load(n);
    try { this.E.text('@customize', JSON.stringify({ name, value })); } catch (e) { return { type: 'error', message: e.message }; }
    this.keep('person');
    return null;
  }

  files(n, ext) {
    this.load(n);
    if (ext === 'pdf') {
      const b = this.E.bytes('@pdf'), head = new DataView(b.buffer, b.byteOffset).getUint32(0, true);
      return [b.slice(4 + head), 'application/pdf'];
    }
    if (ext === 'html') return [this.E.text('@html'), 'text/html; charset=utf-8'];
    if (ext === 'lua') return [this.E.text('@save'), 'text/x-lua; charset=utf-8'];
    return null;
  }

  /** One message of the Model Context Protocol. `session` tells chats apart. */
  async mcp(m, session) {
    if (Array.isArray(m)) { const all = []; for (const x of m) { const r = await this.mcp(x, session); if (r) all.push(r); } return all.length ? all : null; }
    const answer = result => ({ jsonrpc: '2.0', id: m.id, result });
    if (m?.method === 'tools/call') {
      const { name: n, arguments: a = {} } = m.params ?? {};
      try {
        if (OWN.some(t => t.name === n)) return answer(text(await this.own(n, a, session)));
        const at = this.current(session);
        if (this.info(at)) this.load(at); else this.create(at);
        const r = JSON.parse(this.E.text('@mcp', JSON.stringify(m)));
        this.keep('Claude');
        return r;
      } catch (e) {
        this.open = null;
        return answer(text(e.message, true));
      }
    }
    const r = this.E.text('@mcp', JSON.stringify(m));
    if (!r) return null;
    const j = JSON.parse(r);
    if (m.method === 'initialize' && j.result) j.result.instructions = HELP;
    if (m.method === 'tools/list') j.result.tools = [...OWN, ...j.result.tools];
    return j;
  }
  current(session) { return (session && this.store.get('session:' + session)) || this.store.get('last') || 'Untitled'; }
  async own(n, a, session) {
    const names = () => this.store.list('doc:').map(k => k.slice(4));
    const at = this.current(session);
    switch (n) {
      case 'documents': return { open: this.info(at) ? at : null, documents: names().map(name => ({ name, time: this.info(name).time })).sort((a, b) => b.time - a.time).map(d => ({ name: d.name, changed: new Date(d.time).toISOString() })) };
      case 'open': {
        const want = clean(a.name);
        if (!want) throw new Error('open needs a name');
        if (this.info(want)) this.load(want);
        else if (a.existing) throw new Error(`there is no document "${want}". There are: ${names().join(', ') || 'none yet'}`);
        else this.create(want);
        const o = this.open;
        this.store.put('last', want);
        if (session) this.store.put('session:' + session, want);
        return { open: want, ...await this.address(want), script_lines: o.text.split('\n').length };
      }
      case 'links': if (!this.info(at)) throw new Error('nothing is open yet'); return this.address(at);
      case 'earlier': {
        const o = this.load(at), rev = o.rev - Math.max(1, a.back | 0), old = this.store.get(`version:${at}:${rev}`);
        if (!old) throw new Error('that is further back than what is kept');
        this.E.text('@write', old);
        this.keep('Claude');
        return 'brought back';
      }
      case 'remove_document': {
        const n = clean(a.name), i = this.info(n);
        if (!i) throw new Error(`there is no document "${n}"`);
        for (const k of this.store.list(`version:${n}:`)) this.store.delete(k);
        this.store.delete('doc:' + n);
        if (this.open?.name === n) this.open = null;
        this.send(n, { type: 'gone' });
        return 'removed';
      }
    }
  }
}

const KINDS = ['edit', 'fill', 'view'];
/** Keys made from the one secret. Each opens one document in one way, and says nothing about the others. */
export async function keyring(secret) {
  const enc = new TextEncoder(), k = await crypto.subtle.importKey('raw', enc.encode(secret), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  const of = async (kind, name) => [...new Uint8Array(await crypto.subtle.sign('HMAC', k, enc.encode(`${kind}\n${name}`)))].map(b => b.toString(16).padStart(2, '0')).join('').slice(0, 40);
  return {
    /** What this key may do with this document, or null. */
    async role(key, name) { for (const kind of KINDS) if (key === await of(kind, name)) return kind; return null; },
    /** Addresses to pass on. The page reads its part after the #, which browsers don't send to its server. */
    async links(origin, page, name) {
      const n = encodeURIComponent(name), to = async kind => `${page}#live=${encodeURIComponent(`${origin}/${await of(kind, name)}/live/${n}`)}`, view = await of('view', name);
      return { edit: await to('edit'), customize: await to('fill'), look: await to('view'), ...Object.fromEntries(['pdf', 'html', 'lua'].map(x => [x, `${origin}/${view}/${n}.${x}`])) };
    },
  };
}
