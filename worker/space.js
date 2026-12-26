// Documents that Claude and people work on together. This part knows nothing
// of Cloudflare: it gets the engine, a place to keep things and a way to send.
import { VIEW } from './view.js';
const KEEP = 20;
const HELP = 'Reports, dashboards and small websites, kept online. Each is one Lua script. Open one by name (this also starts a new one), read help once, then write_script or edit_script. Everyone who has the link sees each change at once and can edit too. Things that repeat go into component(…); a document that says library() shares its components, and others use("its name"). Expose what others may change, such as brand color, logo and names, as settings: the customize link shows only those, with controls you may draw in HTML. Where others should add things themselves, put a slot(…) and components they can search. Data that nobody else may see goes into tables, and a document gets only the answers of queries that it may ask. For a link to one person, which ends or can be cancelled, there is share. Look at the picture after a change, fix what the check finds, then use show, so that the person sees the page and its script in the chat, and give the edit link.';
const tool = (name, description, properties = {}, required = [], hints = {}) => ({ name, title: name[0].toUpperCase() + name.slice(1).replaceAll('_', ' '), description, inputSchema: { type: 'object', properties, required }, annotations: { readOnlyHint: false, ...hints } });
const name = { type: 'string', description: 'name of the document' };
const PANEL = 'ui://lilavati/view';
const OWN = [
  tool('documents', 'The documents in this space, newest first, and which one is open. templates_page is a link for the owner alone: it puts all of them on the list of templates in the page.', {}, [], { readOnlyHint: true }),
  tool('open', 'Open a document by name. Makes an empty one if there is none with this name, unless existing is true. Everything after this is about it. With from, a new document begins as a copy: of another document here, or of an example such as drivers, talent, insights, web, website, invoice, paper, slides or board.', { name, existing: { type: 'boolean' }, from: { type: 'string', description: 'name of a document or an example' } }, ['name']),
  { ...tool('show', 'Show a document to the person right here in the chat: its page, how it looks on a phone and on paper, and its script, which they can change there. Use it when they ask to see a document or its script, and after you finished one. You don\'t see it yourself; picture is for that. Where a chat can\'t show it, give the links instead.', { name: { type: 'string', description: 'name of the document. The open one if left out' }, view: { type: 'string', enum: ['page', 'phone', 'paper', 'script'], description: 'what to begin with' } }, [], { readOnlyHint: true }), _meta: { ui: { resourceUri: PANEL }, 'ui/resourceUri': PANEL } },
  // Only what is shown there may use these.
  { ...tool('panel_read', 'For the view in the chat: a part of a document.', { name, part: { type: 'string', enum: ['page', 'phone', 'paper', 'script'] } }, ['name', 'part'], { readOnlyHint: true }), _meta: { ui: { visibility: ['app'] } } },
  { ...tool('panel_save', 'For the view in the chat: the script that the person changed.', { name, script: { type: 'string' }, rev: { type: 'integer' } }, ['name', 'script', 'rev']), _meta: { ui: { visibility: ['app'] } } },
  tool('links', 'Addresses of the open document: edit (script and result side by side), customize (only the settings), look, PDF, web page, and the script as a file.', {}, [], { readOnlyHint: true }),
  tool('earlier', `Bring back the open document as it was some changes ago. The last ${KEEP} are kept, and this counts as a change too.`, { back: { type: 'integer', minimum: 1 } }, ['back'], { destructiveHint: true }),
  tool('share', 'Links to the open document for other people. Without do: all there are. do = new makes one that can be cancelled alone and may end by itself. do = cancel takes away one by its id, or with all = true every link of this document, also those of the tool links, which are other ones from then on. Ask the person before cancelling.', { do: { type: 'string', enum: ['list', 'new', 'cancel'] }, may: { type: 'string', enum: ['view', 'fill', 'edit'], description: 'fill changes only the settings' }, label: { type: 'string', description: 'for whom' }, days: { type: 'integer', minimum: 0, description: 'until it ends. 0 for no end' }, id: { type: 'string' }, all: { type: 'boolean' } }),
  tool('tables', 'The owner\'s private SQL tables, to look after and to work on. They are kept apart from all documents, which get only the answers of queries. Without do: names, columns and numbers of rows. do = put makes or replaces a whole table from CSV with a heading. do = add puts more rows from CSV at its end, columns found by name. do = change runs one INSERT, UPDATE or DELETE and says how many rows it touched. do = undo brings back the rows from before the last put, add or change. To look at rows, use queries with do = try. Before you delete or overwrite rows that you didn\'t make, say which and how many, and ask.', { do: { type: 'string', enum: ['list', 'put', 'add', 'change', 'undo', 'remove'] }, name: { type: 'string', description: 'letters, digits and _' }, csv: { type: 'string' }, sql: { type: 'string', description: 'for change' } }, [], { destructiveHint: true }),
  tool('queries', 'SQL questions (SQLite, SELECT only) to the owner\'s tables, each with a name. A document asks one with data("sales", { query = "Sales by month" }) and gets the answer as a table, never the SQL or what is behind it. Everyone with a link to the document can get at the whole answer, so add things up and leave out names of people who aren\'t shown. do = try shows the first rows. do = set keeps one for the documents in the list, or the open one. Answers follow the tables.', { do: { type: 'string', enum: ['list', 'try', 'set', 'remove'] }, name: { type: 'string' }, sql: { type: 'string' }, documents: { type: 'array', items: { type: 'string' }, description: 'names of documents that may ask it, or "*" for all' } }, [], { destructiveHint: true }),
  tool('remove_document', 'Delete a document for good. Ask the person first.', { name }, ['name'], { destructiveHint: true }),
];
const text = (t, isError = false) => ({ content: [{ type: 'text', text: typeof t === 'string' ? t : JSON.stringify(t) }], isError });
/** Text that is long and repeats itself, packed for the way. */
const packed = async s => { const b = new Uint8Array(await new Response(new Blob([s]).stream().pipeThrough(new CompressionStream('gzip'))).arrayBuffer()); let t = ''; for (let i = 0; i < b.length; i += 8192) t += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(t); };
/** Names that a script gives to use("…"). */
const uses = t => [...[...String(t).matchAll(/^[ \t]*use\s*\(?\s*(["'])(.*?)\1/gm)].map(m => m[2]), ...[...String(t).matchAll(/(?<![\p{L}\p{N}_.])query\s*=\s*(["'])(.*?)\1/gu)].map(m => QUERY + m[2])];
/** What is before the name of a query among the names of documents. */
const QUERY = 'query:';
/** Tools that only tell something, and those after which a chart may be wrong. */
const LOOKS = new Set(['look', 'check', 'picture']), WRITES = new Set(['write_script', 'edit_script', 'import', 'customize', 'payload']);
const clean = n => String(n ?? '').trim().replace(/[\s/\\]+/g, ' ').slice(0, 80);

export class Space {
  /**
   * store: get(key), put(key, value), delete(key), list(prefix) with strings and bytes. send(name, message).
   * settle(engine): draws the charts that it waits for, and says whether there were any.
   * links: give(name, o), given(name) and cancel(name, id). tables: does one thing to the owner's tables.
   */
  constructor(engine, store, send, address, { settle = () => false, lib = 'https://mariuspaukste.github.io/lilavati/lib/', example = async () => null, links = null, tables = async () => { throw new Error('this server has no tables'); } } = {}) {
    Object.assign(this, { settle, lib, example, links, tables });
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
  library(n, asker) {
    if (n.startsWith(QUERY)) {
      const q = this.query(n.slice(QUERY.length));
      // Whether it exists is nobody's business who may not ask it.
      if (!q || asker !== null && !q.documents.includes('*') && !q.documents.includes(asker)) return { name: n, why: `this document has no answer to "${n.slice(QUERY.length)}". The owner of the server decides which documents may ask a query` };
      return q.error ? { name: n, why: `${n.slice(QUERY.length)}: ${q.error}` } : { name: n, text: this.store.get('answer:' + n.slice(QUERY.length)) };
    }
    const i = this.info(n), text = i && this.store.get(`version:${n}:${i.rev}`);
    if (!i) return { name: n, why: `there is no document "${n}"` };
    return this.E.text('@shares', text) === 'true' ? { name: n, text } : { name: n, why: `"${n}" doesn't share its components. Put library() at its top` };
  }
  /** Give the engine what a text uses, before it runs: components of other documents, and answers as far as document `asker` may have them. Null may have all. */
  feed(text, asker) {
    for (let i = 0; i < 8; i++) {
      const needs = JSON.parse(this.E.text('@needs', text));
      if (!needs.length) break;
      for (const n of needs) { this.held.add(n); this.E.text('@share', JSON.stringify(this.library(n, asker))); }
    }
    // The engine may still hold an answer that another document got.
    for (const l of this.libraries(text, asker)) if (l.name.startsWith(QUERY)) this.E.text('@share', JSON.stringify(l));
  }
  /** All that a text uses, for someone who opens it. */
  libraries(text, asker) {
    const all = new Map(), todo = uses(text);
    while (todo.length && all.size < 40) { const n = todo.pop(); if (all.has(n)) continue; const l = this.library(n, asker); all.set(n, l); if (l.text && !n.startsWith(QUERY)) todo.push(...uses(l.text)); }
    return [...all.values()];
  }
  /** Put a document into the engine. */
  load(n) {
    if (this.open?.name === n) return this.open;
    const i = this.info(n);
    if (!i) throw new Error(`there is no document "${n}"`);
    const text = this.store.get(`version:${n}:${i.rev}`);
    this.feed(text, n);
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
    this.store.put('doc:' + o.name, JSON.stringify({ rev: o.rev, time: Date.now(), done: o.done, times: [...this.info(o.name)?.times ?? [], Date.now()].slice(-KEEP) }));
    this.store.delete(`version:${o.name}:${o.rev - KEEP}`);
    if (news.length) for (const l of this.libraries(now, o.name)) this.send(o.name, { type: 'library', ...l });
    this.send(o.name, { type: 'doc', rev: o.rev, text: now, by, for: reply });
    this.pass(o.name);
    return true;
  }
  /** This document changed. Those that use its components follow. */
  pass(n) {
    const l = this.library(n, null);
    if (this.held.has(n)) this.E.text('@share', JSON.stringify(l));
    for (const k of this.store.list('doc:')) {
      const other = k.slice(4);
      if (other !== n && uses(this.store.get(`version:${other}:${this.info(other).rev}`)).includes(n)) this.send(other, { type: 'library', ...l });
    }
  }
  /** Someone who writes wants to use another document. */
  ask(n, { name }) { return { type: 'library', ...this.library(clean(name), n) }; }
  /** What a page gets when it connects. */
  hello(n, may) {
    const o = this.load(n), block = (+this.store.get('blocks') || 1) + 1;
    this.store.put('blocks', '' + block);
    return { type: 'doc', name: n, rev: o.rev, text: o.text, may, block, done: o.done, library: this.libraries(o.text, n) };
  }

  /** Someone changed the document in the page, starting from version `rev`. */
  edit(n, { rev, text: theirs, id }) {
    const o = this.load(n);
    let clashes = [];
    try {
      this.feed(theirs, n);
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
    if (ext === 'lua') return this.E.text('@save');
    const make = () => ext === 'html' ? this.E.text('@html') : this.E.bytes('@pdf');
    this.settle(this.E);
    let b = make();
    if (this.settle(this.E)) b = make();
    if (ext === 'html') return this.linked(b);
    const head = new DataView(b.buffer, b.byteOffset).getUint32(0, true);
    return b.slice(4 + head);
  }
  /** Where web content uses the library D3, it is fetched from the page's own address. */
  linked(h) { return h.replaceAll('&lt;script src=&quot;d3&quot;', `&lt;script src=&quot;${this.lib}d3.js&quot;`); }
  files(n, ext) {
    const type = { pdf: 'application/pdf', html: 'text/html; charset=utf-8', lua: 'text/x-lua; charset=utf-8' }[ext];
    if (!type) return null;
    this.load(n);
    return [this.made(ext), type];
  }
  /** Names and times, newest first. */
  all() { return this.store.list('doc:').map(k => k.slice(4)).map(name => ({ name, time: this.info(name).time })).sort((a, b) => b.time - a.time).map(d => ({ name: d.name, changed: new Date(d.time).toISOString() })); }
  /** Another script for a document, new or not, if `check` lets it pass. Gives its number of pages. */
  save(name, script, check, by = 'program') {
    const n = clean(name);
    if (!n) throw new Error('a document needs a name');
    this.feed(script, n);
    this.open = null;
    this.E.text('@load', 'return { nodes = {} }');
    this.E.text('@write', script);
    check();
    if (this.info(n)) this.load(n); else this.create(n);
    this.E.text('@write', script);
    this.keep(by);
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
        if (a.script) this.feed(a.script, at);
        for (const e of Array.isArray(a.edits) ? a.edits : []) this.feed(e?.new ?? '', at);
        this.settle(this.E);
        const say = JSON.stringify(m), ask = () => JSON.parse(this.E.text('@mcp', say));
        let r = ask();
        // Only now it is known which charts there are, or how wide they are on a phone.
        if (this.settle(this.E) && LOOKS.has(n)) { r = ask(); if (this.settle(this.E)) r = ask(); }
        else if (WRITES.has(n)) r = this.also(r);
        this.keep('Claude');
        return r;
      } catch (e) {
        this.open = null;
        return answer(text(e.message, true));
      }
    }
    // What `show` shows is a page of its own, which the chat fetches once.
    if (m?.method === 'resources/list') return answer({ resources: [{ uri: PANEL, name: 'Document', description: 'A document and its script', mimeType: 'text/html;profile=mcp-app' }] });
    if (m?.method === 'resources/templates/list') return answer({ resourceTemplates: [] });
    if (m?.method === 'resources/read') {
      if (m.params?.uri !== PANEL) return { jsonrpc: '2.0', id: m.id, error: { code: -32002, message: `there is no ${m.params?.uri}` } };
      const from = new URL(this.lib).origin;
      return answer({ contents: [{ uri: PANEL, mimeType: 'text/html;profile=mcp-app', text: VIEW, _meta: { ui: { csp: { resourceDomains: [from], connectDomains: [] }, prefersBorder: true } } }] });
    }
    const r = this.E.text('@mcp', JSON.stringify(m));
    if (!r) return null;
    const j = JSON.parse(r);
    if (m?.method === 'initialize' && j.result) { j.result.instructions = HELP; j.result.capabilities.resources = {}; }
    if (m?.method === 'tools/list' && j.result) j.result.tools = [...OWN, ...j.result.tools];
    return j;
  }
  /** An answer, and what ECharts had to say about the charts that came with it. */
  also(r) {
    const c = JSON.parse(this.E.text('@mcp', JSON.stringify({ jsonrpc: '2.0', id: 0, method: 'tools/call', params: { name: 'check', arguments: {} } }))).result?.content?.[0]?.text ?? '';
    const all = [...new Set(c.match(/echarts: (?:[^"\\]|\\.)*/g) ?? [])];
    if (all.length && r.result?.content) r.result.content.push({ type: 'text', text: `Charts that can't be drawn: ${all.join('; ')}` });
    return r;
  }
  remove(name) {
    const n = clean(name);
    if (!this.info(n)) throw new Error(`there is no document "${n}"`);
    for (const k of this.kept(n)) this.store.delete(k);
    this.store.delete('doc:' + n);
    this.pass(n);
    if (this.open?.name === n) this.open = null;
    this.send(n, { type: 'gone' });
    // A new document with this name must not open for those who had the old one.
    this.links?.cancel(n);
    for (const q of this.queries()) if (q.documents.includes(n)) this.store.put('query:' + q.name, JSON.stringify({ ...this.query(q.name), documents: q.documents.filter(d => d !== n) }));
    return 'removed';
  }
  /** The versions of this document, and not of one whose name goes on after it, such as "Plan:2". */
  kept(n) { const p = `version:${n}:`; return this.store.list(p).filter(k => /^\d+$/.test(k.slice(p.length))); }
  /** What is kept of it, the newest first. The last of `times` belongs to the last version. */
  versions(n) {
    const i = this.info(n);
    if (!i) throw new Error(`there is no document "${n}"`);
    return this.kept(n).map(k => +k.slice(n.length + 9)).sort((a, b) => b - a).map(rev => ({ rev, time: i.times?.at(rev - i.rev - 1) ?? (rev === i.rev ? i.time : null) }));
  }
  version(n, rev) { const s = this.store.get(`version:${n}:${+rev}`); if (s === null) throw new Error('this version isn’t kept any more'); return s; }
  /** Another name. Links that were given out go along; those that follow from the name are others from then on. */
  async rename(from, to) {
    const n = clean(to), i = this.info(from);
    if (!i) throw new Error(`there is no document "${from}"`);
    if (!n || n.startsWith(QUERY)) throw new Error('a document needs a name');
    if (n === from) return { name: n, links: await this.address(n) };
    if (this.info(n)) throw new Error(`there is already a document "${n}"`);
    for (const k of this.kept(from)) { this.store.put(`version:${n}:${k.slice(from.length + 9)}`, this.store.get(k)); this.store.delete(k); }
    this.store.put('doc:' + n, JSON.stringify(i));
    this.store.delete('doc:' + from);
    for (const q of this.queries()) if (q.documents.includes(from)) this.store.put('query:' + q.name, JSON.stringify({ ...this.query(q.name), documents: q.documents.map(d => d === from ? n : d) }));
    this.open = null;
    this.send(from, { type: 'gone' });
    this.links?.move(from, n);
    this.pass(from); this.pass(n);
    return { name: n, links: await this.address(n) };
  }
  /** The documents for the listing page: GET the list or a script, PUT one, DELETE one. */
  async shelved(method, name, body) {
    if (!name) return Promise.all(this.all().map(async d => ({ ...d, links: await this.address(d.name) })));
    if (method === 'PUT') { this.save(name, body, () => {}); return { name: clean(name), links: await this.address(clean(name)) }; }
    if (method === 'DELETE') return this.remove(name);
    const i = this.info(name);
    if (!i) throw new Error(`there is no document "${name}"`);
    return { name, script: this.store.get(`version:${name}:${i.rev}`), libraries: this.libraries(this.store.get(`version:${name}:${i.rev}`), name) };
  }

  // ---- queries: what documents get of the owner's tables

  query(n) { const q = this.store.get('query:' + n); return q ? JSON.parse(q) : null; }
  queries() { return this.store.list('query:').map(k => ({ name: k.slice(6), ...this.query(k.slice(6)) })).sort((a, b) => a.name.localeCompare(b.name)); }
  /** Ask it now, keep the answer and tell those who use it. */
  async answer(name, q) {
    const { error: _, ...rest } = q;
    let r;
    try { r = await this.tables({ does: 'ask', sql: q.sql }); } catch (e) { r = { error: e.message }; }
    const now = { ...rest, ...r.error ? { error: r.error } : { rows: r.rows }, time: Date.now() };
    this.store.put('query:' + name, JSON.stringify(now));
    if (!r.error) this.store.put('answer:' + name, r.csv); else this.store.delete('answer:' + name);
    for (const d of this.all()) {
      if (!this.libraries(this.store.get(`version:${d.name}:${this.info(d.name).rev}`), null).some(l => l.name === QUERY + name)) continue;
      const l = this.library(QUERY + name, d.name);
      if (this.open?.name === d.name) this.E.text('@share', JSON.stringify(l));
      this.send(d.name, { type: 'library', ...l });
    }
    return { name, ...now };
  }
  async ask_as(name, { sql, documents }) {
    const n = clean(name), was = this.query(n), all = (documents ?? was?.documents ?? []).map(d => clean(d)).filter(Boolean);
    if (!n || /["']/.test(n)) throw new Error('a query needs a name without quotes');
    if (typeof sql !== 'string' && !was) throw new Error('a new query needs its SQL');
    return this.answer(n, { ...was, sql: sql ?? was.sql, documents: [...new Set(all)] });
  }
  forget(n) { if (!this.query(n)) throw new Error(`there is no query "${n}"`); this.store.delete('query:' + n); this.store.delete('answer:' + n); this.open = null; for (const d of this.all()) this.send(d.name, { type: 'library', ...this.library(QUERY + n, d.name) }); return 'removed'; }
  /** Put or remove a table. All answers are asked for again. */
  async table(o) {
    const r = await this.tables(o);
    if (o.does !== 'list') for (const { name, ...q } of this.queries()) await this.answer(name, q);
    return r;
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
          if (text) { this.feed(text, want); this.E.text('@write', text); this.keep('Claude'); }
        }
        const o = this.open;
        this.store.put('last', want);
        if (session) this.store.put('session:' + session, want);
        return { open: want, ...await this.address(want), script_lines: o.text.split('\n').length };
      }
      case 'show': {
        const want = clean(a.name) || at;
        if (!this.info(want)) throw new Error(`there is no document "${want}". There are: ${names().join(', ') || 'none yet'}`);
        this.store.put('last', want);
        if (session) this.store.put('session:' + session, want);
        return { shown: want, view: a.view ?? null, note: 'If the person sees nothing, their app can’t show it: give them the look link', look: (await this.address(want)).look };
      }
      case 'panel_read': {
        const o = this.load(clean(a.name)), { edit, pdf } = await this.address(o.name), about = { name: o.name, rev: o.rev, edit, pdf };
        if (a.part === 'script') return { ...about, gz: await packed(o.text) };
        const make = p => { this.settle(this.E); let s = this.E.text('@layer', p); if (this.settle(this.E)) s = this.E.text('@layer', p); return s; };
        const own = make(a.part), s = own || make('page');
        return { ...about, part: own ? a.part : 'page', title: this.E.call('@state').title, gz: await packed(this.linked(s)) };
      }
      case 'panel_save': {
        const n = clean(a.name), i = this.info(n);
        if (!i) throw new Error(`there is no document "${n}"`);
        if (i.rev !== a.rev) return { late: true };
        try { this.save(n, String(a.script ?? ''), () => { const m = this.E.call('@state').mistake; if (m) throw Object.assign(new Error(m.what), { line: m.line }); }, 'person'); } catch (e) { this.open = null; return { mistake: e.message, line: e.line || null }; }
        return { rev: this.info(n).rev };
      }
      case 'links': if (!this.info(at)) throw new Error('nothing is open yet'); return this.address(at);
      case 'earlier': {
        const o = this.load(at), rev = o.rev - Math.max(1, a.back | 0), old = this.store.get(`version:${at}:${rev}`);
        if (!old) throw new Error('that is further back than what is kept');
        this.E.text('@write', old);
        this.keep('Claude');
        return 'brought back';
      }
      case 'share': {
        if (!this.info(at)) throw new Error('nothing is open yet');
        if (a.do === 'new') return this.links.give(at, { may: a.may, label: a.label, days: a.days });
        if (a.do === 'cancel') { if (!a.id && !a.all) throw new Error('give the id of a link, or all = true for every link of this document'); this.links.cancel(at, a.all ? null : a.id); return { cancelled: a.all ? 'all links of this document' : a.id, links: await this.address(at), given: this.links.given(at) }; }
        return { links: await this.address(at), given: this.links.given(at) };
      }
      case 'tables': return this.table({ does: a.do ?? 'list', name: a.name, csv: a.csv, sql: a.sql });
      case 'queries': {
        if (a.do === 'try') { const r = await this.tables({ does: 'ask', sql: a.sql }); return { rows: r.rows, begins: r.csv.split('\n').slice(0, 21).join('\n') }; }
        if (a.do === 'set') return this.ask_as(a.name, { sql: a.sql, documents: a.documents ?? (this.query(clean(a.name)) || !this.info(at) ? undefined : [at]) });
        if (a.do === 'remove') return this.forget(clean(a.name));
        return this.queries();
      }
      case 'remove_document': return this.remove(a.name);
    }
  }
}
