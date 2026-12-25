// Documents that Claude and people work on together. This part knows nothing
// of Cloudflare: it gets the engine, a place to keep things and a way to send.
const KEEP = 20;
const HELP = 'Reports, dashboards and small websites, kept online. Each is one Lua script. Open one by name (this also starts a new one), read help once, then write_script or edit_script. Everyone who has the link sees each change at once and can edit too. Things that repeat go into component(…); a document that says library() shares its components, and others use("its name"). Expose what others may change, such as brand color, logo and names, as settings: the customize link shows only those, with controls you may draw in HTML. Where others should add things themselves, put a slot(…) and components they can search. Look at the picture after a change, fix what the check finds, and give the person the edit link.';
const tool = (name, description, properties = {}, required = [], hints = {}) => ({ name, title: name[0].toUpperCase() + name.slice(1).replaceAll('_', ' '), description, inputSchema: { type: 'object', properties, required }, annotations: { readOnlyHint: false, ...hints } });
const name = { type: 'string', description: 'name of the document' };
const OWN = [
  tool('documents', 'The documents in this space, newest first, and which one is open. templates_page is a link for the owner alone: it puts all of them on the list of templates in the page.', {}, [], { readOnlyHint: true }),
  tool('open', 'Open a document by name. Makes an empty one if there is none with this name, unless existing is true. Everything after this is about it. With from, a new document begins as a copy: of another document here, or of an example such as drivers, talent, insights, web, website, invoice, paper, slides or board.', { name, existing: { type: 'boolean' }, from: { type: 'string', description: 'name of a document or an example' } }, ['name']),
  tool('links', 'Addresses of the open document: edit (script and result side by side), customize (only the settings), look, PDF, web page, and the script as a file.', {}, [], { readOnlyHint: true }),
  tool('earlier', `Bring back the open document as it was some changes ago. The last ${KEEP} are kept, and this counts as a change too.`, { back: { type: 'integer', minimum: 1 } }, ['back'], { destructiveHint: true }),
  tool('remove_document', 'Delete a document for good. Ask the person first.', { name }, ['name'], { destructiveHint: true }),
];
const text = (t, isError = false) => ({ content: [{ type: 'text', text: typeof t === 'string' ? t : JSON.stringify(t) }], isError });
/** Names that a script gives to use("…"). */
const uses = t => [...String(t).matchAll(/^[ \t]*use\s*\(?\s*(["'])(.*?)\1/gm)].map(m => m[2]);
const clean = n => String(n ?? '').trim().replace(/[\s/\\]+/g, ' ').slice(0, 80);

export class Space {
  /** store: get(key), put(key, value), delete(key), list(prefix) with strings and bytes. send(name, message). */
  constructor(engine, store, send, address, example = async () => null) {
    this.example = example;
    this.E = engine;
    this.store = store;
    this.send = send;
    this.address = address;
    this.open = null;
    /** Documents that others use, as the engine has them. */
    this.held = new Set();
    // Everyone who adds elements has numbers of their own. These are Claude's.
    engine.text('@block', '1');
  }

  info(n) { const j = this.store.get('doc:' + n); return j ? JSON.parse(j) : null; }
  /** What another document gets of this one: its text, if it says that it shares. */
  library(n) {
    const i = this.info(n), text = i && this.store.get(`version:${n}:${i.rev}`);
    if (!i) return { name: n, why: `there is no document "${n}"` };
    return this.E.text('@shares', text) === 'true' ? { name: n, text } : { name: n, why: `"${n}" doesn't share its components. Put library() at its top` };
  }
  /** Give the engine the documents whose components a text uses, before it runs. */
  feed(text) {
    for (let i = 0; i < 8; i++) {
      const needs = JSON.parse(this.E.text('@needs', text));
      if (!needs.length) return;
      for (const n of needs) { this.held.add(n); this.E.text('@share', JSON.stringify(this.library(n))); }
    }
  }
  /** All that a text uses, for someone who opens it. */
  libraries(text) {
    const all = new Map(), todo = uses(text);
    while (todo.length && all.size < 40) { const n = todo.pop(); if (all.has(n)) continue; const l = this.library(n); all.set(n, l); if (l.text) todo.push(...uses(l.text)); }
    return [...all.values()];
  }
  /** Put a document into the engine. */
  load(n) {
    if (this.open?.name === n) return this.open;
    const i = this.info(n);
    if (!i) throw new Error(`there is no document "${n}"`);
    const text = this.store.get(`version:${n}:${i.rev}`);
    this.feed(text);
    this.E.text('@resume', text);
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
    const had = new Set(uses(o.text)), news = uses(now).filter(n => !had.has(n));
    o.text = now;
    if (reply) o.done = [...o.done, reply].slice(-30);
    o.rev++;
    this.store.put(`version:${o.name}:${o.rev}`, now);
    this.store.put('doc:' + o.name, JSON.stringify({ rev: o.rev, time: Date.now(), done: o.done }));
    this.store.delete(`version:${o.name}:${o.rev - KEEP}`);
    if (news.length) for (const l of this.libraries(now)) this.send(o.name, { type: 'library', ...l });
    this.send(o.name, { type: 'doc', rev: o.rev, text: now, by, for: reply });
    this.pass(o.name);
    return true;
  }
  /** This document changed. Those that use its components follow. */
  pass(n) {
    const l = this.library(n);
    if (this.held.has(n)) this.E.text('@share', JSON.stringify(l));
    for (const k of this.store.list('doc:')) {
      const other = k.slice(4);
      if (other !== n && uses(this.store.get(`version:${other}:${this.info(other).rev}`)).includes(n)) this.send(other, { type: 'library', ...l });
    }
  }
  /** Someone who writes wants to use another document. */
  ask(n, { name }) { return { type: 'library', ...this.library(clean(name)) }; }
  /** What a page gets when it connects. */
  hello(n, may) {
    const o = this.load(n), block = (+this.store.get('blocks') || 1) + 1;
    this.store.put('blocks', '' + block);
    return { type: 'doc', name: n, rev: o.rev, text: o.text, may, block, done: o.done, library: this.libraries(o.text) };
  }

  /** Someone changed the document in the page, starting from version `rev`. */
  edit(n, { rev, text: theirs, id }) {
    const o = this.load(n);
    let clashes = [];
    try {
      this.feed(theirs);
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

  /** What is open, in one of its forms. */
  made(ext) {
    if (ext === 'html') return this.E.text('@html');
    if (ext === 'lua') return this.E.text('@save');
    const b = this.E.bytes('@pdf'), head = new DataView(b.buffer, b.byteOffset).getUint32(0, true);
    return b.slice(4 + head);
  }
  files(n, ext) {
    const type = { pdf: 'application/pdf', html: 'text/html; charset=utf-8', lua: 'text/x-lua; charset=utf-8' }[ext];
    if (!type) return null;
    this.load(n);
    return [this.made(ext), type];
  }
  /** Names and times, newest first. */
  all() { return this.store.list('doc:').map(k => k.slice(4)).map(name => ({ name, time: this.info(name).time })).sort((a, b) => b.time - a.time).map(d => ({ name: d.name, changed: new Date(d.time).toISOString() })); }
  /** Another script for a document, new or not, if `check` lets it pass. Gives its number of pages. */
  save(name, script, check) {
    const n = clean(name);
    if (!n) throw new Error('a document needs a name');
    this.feed(script);
    this.open = null;
    this.E.text('@load', 'return { nodes = {} }');
    this.E.text('@write', script);
    check();
    if (this.info(n)) this.load(n); else this.create(n);
    this.E.text('@write', script);
    this.keep('program');
    return this.E.call('@state').page.count;
  }

  /** One message of the Model Context Protocol. `session` tells chats apart. */
  async mcp(m, session) {
    if (Array.isArray(m) && m.length) { const all = []; for (const x of m) { const r = await this.mcp(x, session); if (r) all.push(r); } return all.length ? all : null; }
    const answer = result => ({ jsonrpc: '2.0', id: m.id, result });
    if (m?.method === 'tools/call') {
      const { name: n, arguments: given } = m.params ?? {}, a = given && typeof given === 'object' && !Array.isArray(given) ? given : {};
      if (!OWN.some(t => t.name === n) && !this.names().includes(n)) return { jsonrpc: '2.0', id: m.id, error: { code: -32602, message: `there is no tool ${n}` } };
      try {
        if (OWN.some(t => t.name === n)) return answer(text(await this.own(n, a, session)));
        const at = this.current(session);
        if (this.info(at)) this.load(at); else this.create(at);
        if (a.script) this.feed(a.script);
        for (const e of Array.isArray(a.edits) ? a.edits : []) this.feed(e?.new ?? '');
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
    if (m?.method === 'initialize' && j.result) j.result.instructions = HELP;
    if (m?.method === 'tools/list' && j.result) j.result.tools = [...OWN, ...j.result.tools];
    return j;
  }
  remove(name) {
    const n = clean(name);
    if (!this.info(n)) throw new Error(`there is no document "${n}"`);
    for (const k of this.store.list(`version:${n}:`)) this.store.delete(k);
    this.store.delete('doc:' + n);
    this.pass(n);
    if (this.open?.name === n) this.open = null;
    this.send(n, { type: 'gone' });
    return 'removed';
  }
  /** The documents for the listing page: GET the list or a script, PUT one, DELETE one. */
  async shelved(method, name, body) {
    if (!name) return Promise.all(this.all().map(async d => ({ ...d, links: await this.address(d.name) })));
    if (method === 'PUT') { this.save(name, body, () => {}); return { name: clean(name), links: await this.address(clean(name)) }; }
    if (method === 'DELETE') return this.remove(name);
    const i = this.info(name);
    if (!i) throw new Error(`there is no document "${name}"`);
    return { name, script: this.store.get(`version:${name}:${i.rev}`), libraries: this.libraries(this.store.get(`version:${name}:${i.rev}`)) };
  }

  /** The tools that the engine has. */
  names() { return this.known ??= JSON.parse(this.E.text('@mcp', JSON.stringify({ jsonrpc: '2.0', id: 0, method: 'tools/list' }))).result.tools.map(t => t.name); }
  current(session) { return (session && this.store.get('session:' + session)) || this.store.get('last') || 'Untitled'; }
  async own(n, a, session) {
    const names = () => this.store.list('doc:').map(k => k.slice(4));
    const at = this.current(session);
    switch (n) {
      case 'documents': return { open: this.info(at) ? at : null, documents: this.all(), templates_page: await this.address(null) };
      case 'open': {
        const want = clean(a.name);
        if (!want) throw new Error('open needs a name');
        if (this.info(want)) this.load(want);
        else if (a.existing) throw new Error(`there is no document "${want}". There are: ${names().join(', ') || 'none yet'}`);
        else {
          const from = clean(a.from), text = from && (this.info(from) ? this.store.get(`version:${from}:${this.info(from).rev}`) : /^[\w-]+$/.test(from) ? await this.example(from) : null);
          if (from && !text) throw new Error(`there is no document or example "${from}"`);
          this.create(want);
          if (text) { this.feed(text); this.E.text('@write', text); this.keep('Claude'); }
        }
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
      case 'remove_document': return this.remove(a.name);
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
    async role(key, name) { if (name === 'shelf' && key === await of('shelf', '')) return 'shelf'; for (const kind of KINDS) if (key === await of(kind, name)) return kind; return null; },
    /** The page with the documents of this server on its list, to open, change and delete all of them. */
    async shelf(origin, page) { return `${page}#shelf=${encodeURIComponent(`${origin}/${await of('shelf', '')}/shelf`)}`; },
    /** Addresses to pass on. The page reads its part after the #, which browsers don't send to its server. */
    async links(origin, page, name) {
      const n = encodeURIComponent(name), to = async kind => `${page}#live=${encodeURIComponent(`${origin}/${await of(kind, name)}/live/${n}`)}`, view = await of('view', name);
      return { edit: await to('edit'), customize: await to('fill'), look: await to('view'), ...Object.fromEntries(['pdf', 'html', 'lua'].map(x => [x, `${origin}/${view}/${n}.${x}`])) };
    },
  };
}
