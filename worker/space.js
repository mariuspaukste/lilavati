// Documents that Claude and people work on together. This part knows nothing
// of Cloudflare: it gets the engine, a place to keep things and a way to send.
// It is the one door to all parts below, so none of them has to know another.
import { diff } from '../web/diff.js';
import { KEEP, LOG, QUERY, clean, uses } from './common.js';
import { Backup } from './backup.js';
import { Drafts } from './drafts.js';
import { Fonts } from './fonts.js';
import { Health } from './health.js';
import { Library } from './library.js';
import { Mcp } from './mcp.js';
import { Originals } from './originals.js';
import { Porting } from './porting.js';
import { Queries } from './queries.js';
import { Versions } from './versions.js';

/** Which part answers to which name. */
const PARTS = [
  [Fonts, 'learn fonts addFont dropFont fontFile fontsOf'],
  [Health, 'health noted unsure look'],
  [Library, 'library feed libraries pass ask'],
  [Drafts, 'draft waits loadDraft settled waiting drop answerDraft tried decide asks'],
  [Versions, 'kept log versions mark compare version history'],
  [Queries, 'query queries answer ask_as forget table'],
  [Mcp, 'mcp also names current own'],
];

export class Space {
  /**
   * store: get(key), put(key, value), delete(key), list(prefix) with strings and bytes. send(name, message).
   * settle(engine): draws the charts that it waits for, and says whether there were any.
   * copies: where backups stand, with ask(does, o), put(sum, bytes) and part(sum). engine: a name for this build.
   * links: give(name, o), given(name) and cancel(name, id). tables: does one thing to the owner's tables.
   */
  constructor(engine, store, send, address, { settle = () => false, lib = 'https://mariuspaukste.github.io/lilavati/lib/', example = async () => null, links = null, copies = null, engine: made = 'here', tables = async () => { throw new Error('this server has no tables'); } } = {}) {
    Object.assign(this, { settle, lib, example, links, tables });
    /** Which build of the server this is. What was found out with another one has to be found out again. */
    this.engine = made;
    this.backup = new Backup(this, copies);
    this.E = engine;
    this.store = store;
    this.originals = new Originals(this);
    this.porting = new Porting(this);
    for (const [Part, names] of PARTS) { const p = new Part(this); for (const n of names.split(' ')) this[n] = p[n].bind(p); }
    this.send = send;
    this.address = address;
    this.open = null;
    /** Documents that others use, as the engine has them. */
    this.held = new Set();
    // Everyone who adds elements has numbers of their own. These are Claude's.
    engine.text('@block', '1');
    for (const k of store.list('font:')) try { this.learn(store.get(k), JSON.parse(store.get('about:' + k)).name); } catch { /* it is damaged */ }
  }
  info(n) { const j = this.store.get('doc:' + n); return j ? JSON.parse(j) : null; }
  /** Put a document into the engine. */
  load(n) {
    if (this.open?.name === n && !this.open.draft) return this.open;
    const i = this.info(n);
    if (!i) throw new Error(`there is no document "${n}"`);
    const text = this.store.get(`version:${n}:${i.rev}`);
    this.feed(text, n);
    this.E.text('@resume', text);
    return this.open = { name: n, rev: i.rev, text: this.E.text('@save'), done: i.done ?? [] };
  }
  create(n, session) {
    this.E.text('@load', `page{ title = ${JSON.stringify(n)} }\n\nheading(${JSON.stringify(n)})\n`);
    this.open = { name: n, rev: 0, text: '', done: [] };
    this.keep('new');
    if (session !== undefined) this.store.put('doc:' + n, JSON.stringify({ ...this.info(n), own: session || '' }));
  }
  /** Save what the engine holds, if it changed, and tell everyone who looks. */
  keep(by, reply, { note } = {}) {
    const o = this.open, now = this.E.text('@save');
    if (now === o.text) return false;
    const was = o.text, had = new Set(uses(was)), news = uses(now).filter(n => !had.has(n));
    o.text = now;
    if (reply) o.done = [...o.done, reply].slice(-30);
    o.rev++;
    this.store.put(`version:${o.name}:${o.rev}`, now);
    const { times: _, ...i } = this.info(o.name) ?? {}, c = o.rev > 1 ? diff(was, now) : { added: 0, removed: 0 }, all = this.log(o.name);
    // Once a person has changed something in it, Claude's changes wait there too.
    if (!/^(Claude|new)/.test(by)) delete i.own;
    this.store.put('doc:' + o.name, JSON.stringify({ ...i, rev: o.rev, time: Date.now(), done: o.done }));
    // While somebody types, a version is made each moment. In the list they are one.
    const last = all.at(-1), more = last && last.by === by && by === 'person' && !last.label && Date.now() - last.time < 10 * 60e3;
    if (more) Object.assign(last, { rev: o.rev, time: Date.now(), added: last.added + c.added, removed: last.removed + c.removed });
    else all.push({ rev: o.rev, time: Date.now(), by, added: c.added, removed: c.removed, ...note ? { note: String(note).slice(0, 300) } : {} });
    this.store.put('log:' + o.name, JSON.stringify(all.slice(-LOG)));
    const old = o.rev - KEEP;
    if (old > 0 && !all.some(e => e.label && e.rev === old)) this.store.delete(`version:${o.name}:${old}`);
    if (news.length) for (const l of this.libraries(now, o.name)) this.send(o.name, { type: 'library', ...l });
    this.send(o.name, { type: 'doc', rev: o.rev, text: now, by, for: reply });
    this.noted(o.name);
    this.pass(o.name);
    return true;
  }
  /** What a page gets when it connects. */
  hello(n, may) {
    const o = this.load(n), block = (+this.store.get('blocks') || 1) + 1;
    this.store.put('blocks', '' + block);
    return { type: 'doc', name: n, rev: o.rev, text: o.text, may, block, done: o.done, library: this.libraries(o.text, n), waiting: may === 'edit' ? this.waiting(n) : null, fonts: this.fontsOf(n) };
  }
  /** Someone changed the document in the page, starting from version `rev`. */
  edit(n, { rev, text: theirs, id }, by = 'person', note) {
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
    if (!this.keep(by, id, { note })) return now.text === theirs ? { type: 'same' } : { type: 'doc', rev: now.rev, text: now.text, for: id };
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
  all() { return this.store.list('doc:').map(k => k.slice(4)).map(name => ({ name, time: this.info(name).time })).sort((a, b) => b.time - a.time).map(d => ({ name: d.name, changed: new Date(d.time).toISOString(), ...this.draft(d.name) ? { waiting: true } : {}, ...(h => h ? h.stops ? { stops: h.stops } : {} : { unknown: true })(this.health(d.name)) })); }
  /** Another script for a document, new or not, if `check` lets it pass. Gives its number of pages. */
  save(name, script, check, by = 'program', note) {
    const n = clean(name);
    if (!n) throw new Error('a document needs a name');
    this.feed(script, n);
    this.open = null;
    this.E.text('@load', 'return { nodes = {} }');
    this.E.text('@write', script);
    check();
    if (this.info(n)) this.load(n); else this.create(n);
    this.E.text('@write', script);
    this.keep(by, null, { note });
    return this.E.call('@state').page.count;
  }
  remove(name) {
    const n = clean(name);
    if (!this.info(n)) throw new Error(`there is no document "${n}"`);
    for (const k of this.kept(n)) this.store.delete(k);
    for (const k of ['doc:', 'log:', 'draft:', 'health:']) this.store.delete(k + n);
    this.pass(n);
    if (this.open?.name === n) this.open = null;
    this.send(n, { type: 'gone' });
    // A new document with this name must not open for those who had the old one.
    this.links?.cancel(n);
    this.originals.move(n, null);
    this.porting.move(n, null);
    for (const q of this.queries()) if (q.documents.includes(n)) this.store.put('query:' + q.name, JSON.stringify({ ...this.query(q.name), documents: q.documents.filter(d => d !== n) }));
    return 'removed';
  }
  /** Another name. Links that were given out go along; those that follow from the name are others from then on. */
  async rename(from, to) {
    const n = clean(to), i = this.info(from);
    if (!i) throw new Error(`there is no document "${from}"`);
    if (!n || n.startsWith(QUERY)) throw new Error('a document needs a name');
    if (n === from) return { name: n, links: await this.address(n) };
    if (this.info(n)) throw new Error(`there is already a document "${n}"`);
    for (const k of this.kept(from)) { this.store.put(`version:${n}:${k.slice(from.length + 9)}`, this.store.get(k)); this.store.delete(k); }
    for (const k of ['doc:', 'log:', 'draft:']) { const v = this.store.get(k + from); if (v !== null) this.store.put(k + n, v); this.store.delete(k + from); }
    for (const q of this.queries()) if (q.documents.includes(from)) this.store.put('query:' + q.name, JSON.stringify({ ...this.query(q.name), documents: q.documents.map(d => d === from ? n : d) }));
    this.open = null;
    this.send(from, { type: 'gone' });
    this.links?.move(from, n);
    this.originals.move(from, n);
    this.porting.move(from, n);
    this.unsure(from);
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
}
