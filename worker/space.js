// Documents that Claude and people work on together. This part knows nothing
// of Cloudflare: it gets the engine, a place to keep things and a way to send.
import { VIEW } from './view.js';
import { called, diff, only, rows, told } from '../web/diff.js';
import { Originals } from './originals.js';
/** So many versions are kept of each document, and those that somebody wants to keep. The list of what happened goes back further. */
const KEEP = 100, LOG = 500;
const HELP = 'Reports, dashboards and small websites, kept online. Each is one Lua script. Open one by name (this also starts a new one), read help once, then write_script or edit_script. Everyone who has the link sees each change at once and can edit too. Things that repeat go into component(…); a document that says library() shares its components, and others use("its name"). Expose what others may change, such as brand color, logo and names, as settings: the customize link shows only those, with controls you may draw in HTML. Where others should add things themselves, put a slot(…) and components they can search. Data that nobody else may see goes into tables, and a document gets only the answers of queries that it may ask. For a link to one person, which ends or can be cancelled, there is share. Look at the picture after a change, fix what the check finds, then use show, so that the person sees the page and its script in the chat, and give the edit link. Your changes to a document that was there before this chat wait until the person agrees: tell them in a few words what changes, and use keep_changes only after their yes.';
const tool = (name, description, properties = {}, required = [], hints = {}) => ({ name, title: name[0].toUpperCase() + name.slice(1).replaceAll('_', ' '), description, inputSchema: { type: 'object', properties, required }, annotations: { readOnlyHint: false, ...hints } });
const name = { type: 'string', description: 'name of the document' };
const PANEL = 'ui://lilavati/view';
const OWN = [
  tool('documents', 'The documents in this space, newest first, and which one is open. templates_page is a link for the owner alone: it puts all of them on the list of templates in the page.', {}, [], { readOnlyHint: true }),
  tool('open', 'Open a document by name. Makes an empty one if there is none with this name, unless existing is true. Everything after this is about it. With from, a new document begins as a copy: of another document here, or of an example such as drivers, talent, insights, web, website, invoice, paper, slides or board.', { name, existing: { type: 'boolean' }, from: { type: 'string', description: 'name of a document or an example' } }, ['name']),
  { ...tool('show', 'Show a document to the person right here in the chat: its page, how it looks on a phone and on paper, and its script, which they can change there. Use it when they ask to see a document or its script, and after you finished one. You don\'t see it yourself; picture is for that. Where a chat can\'t show it, give the links instead.', { name: { type: 'string', description: 'name of the document. The open one if left out' }, view: { type: 'string', enum: ['changes', 'page', 'phone', 'paper', 'script'], description: 'what to begin with. changes if some are waiting' } }, [], { readOnlyHint: true }), _meta: { ui: { resourceUri: PANEL }, 'ui/resourceUri': PANEL } },
  // Only what is shown there may use these.
  { ...tool('panel_read', 'For the view in the chat: a part of a document.', { name, part: { type: 'string', enum: ['changes', 'page', 'phone', 'paper', 'script'] } }, ['name', 'part'], { readOnlyHint: true }), _meta: { ui: { visibility: ['app'] } } },
  { ...tool('panel_save', 'For the view in the chat: the script that the person changed.', { name, script: { type: 'string' }, rev: { type: 'integer' } }, ['name', 'script', 'rev']), _meta: { ui: { visibility: ['app'] } } },
  { ...tool('panel_answer', 'For the view in the chat: the person keeps or drops the waiting changes.', { name, keep: { type: 'boolean' }, time: { type: 'integer' }, only: { type: 'array', items: { type: 'integer' }, description: 'numbers of the places to keep, if not all' } }, ['name', 'keep', 'time']), _meta: { ui: { visibility: ['app'] } } },
  tool('links', 'Addresses of the open document: edit (script and result side by side), customize (only the settings), look, PDF, web page, and the script as a file.', {}, [], { readOnlyHint: true }),
  tool('history', 'What happened to the open document: each version with its time, who made it, how much changed and the note that was left. With rev, or from and to: what changed there, line by line. do = keep marks a version, so that it is never thrown away. Give it a label then.', { rev: { type: 'integer' }, from: { type: 'integer' }, to: { type: 'integer' }, do: { type: 'string', enum: ['keep'] }, label: { type: 'string' } }, []),
  tool('earlier', `Bring back the open document as it was some changes ago, or in version rev. The last ${KEEP} are kept. This is a change like any other.`, { back: { type: 'integer', minimum: 1 }, rev: { type: 'integer', minimum: 1 } }, [], { destructiveHint: true }),
  tool('changes', 'What you changed in the open document and the person hasn\'t agreed to yet, line by line. Changes to a document that was there before this chat wait like that: the person sees them in the page and here, and everyone else still sees the old one. look, picture and check show the new one.', {}, [], { readOnlyHint: true }),
  tool('keep_changes', 'Put the waiting changes into the open document. Only after the person has seen what changes and said yes to it in the chat. They can also press Keep in the page or in the view that show brings.', { said: { type: 'string', description: 'what they said, in their words' } }, ['said'], { destructiveHint: true }),
  tool('drop_changes', 'Throw the waiting changes away. The document stays as it was.', {}, [], { destructiveHint: true }),
  tool('share', 'Links to the open document for other people. Without do: all there are. do = new makes one that can be cancelled alone and may end by itself. do = cancel takes away one by its id, or with all = true every link of this document, also those of the tool links, which are other ones from then on. Ask the person before cancelling.', { do: { type: 'string', enum: ['list', 'new', 'cancel'] }, may: { type: 'string', enum: ['view', 'fill', 'edit'], description: 'fill changes only the settings' }, label: { type: 'string', description: 'for whom' }, days: { type: 'integer', minimum: 0, description: 'until it ends. 0 for no end' }, id: { type: 'string' }, all: { type: 'boolean' } }),
  tool('tables', 'The owner\'s private SQL tables, to look after and to work on. They are kept apart from all documents, which get only the answers of queries. Without do: names, columns and numbers of rows. do = put makes or replaces a whole table from CSV with a heading. do = add puts more rows from CSV at its end, columns found by name. do = change runs one INSERT, UPDATE or DELETE and says how many rows it touched. do = undo brings back the rows from before the last put, add or change. To look at rows, use queries with do = try. Before you delete or overwrite rows that you didn\'t make, say which and how many, and ask.', { do: { type: 'string', enum: ['list', 'put', 'add', 'change', 'undo', 'remove'] }, name: { type: 'string', description: 'letters, digits and _' }, csv: { type: 'string' }, sql: { type: 'string', description: 'for change' } }, [], { destructiveHint: true }),
  tool('queries', 'SQL questions (SQLite, SELECT only) to the owner\'s tables, each with a name. A document asks one with data("sales", { query = "Sales by month" }) and gets the answer as a table, never the SQL or what is behind it. Everyone with a link to the document can get at the whole answer, so add things up and leave out names of people who aren\'t shown. do = try shows the first rows. do = set keeps one for the documents in the list, or the open one. Answers follow the tables.', { do: { type: 'string', enum: ['list', 'try', 'set', 'remove'] }, name: { type: 'string' }, sql: { type: 'string' }, documents: { type: 'array', items: { type: 'string' }, description: 'names of documents that may ask it, or "*" for all' } }, [], { destructiveHint: true }),
  tool('fonts', 'Fonts beside sans, serif and mono, for all documents. do = add brings one in from the https address of a .ttf or .woff, such as https://raw.githubusercontent.com/google/fonts/main/ofl/lato/Lato-Regular.ttf, one file for each style. Then page{ font = "Lato" } or font-family in HTML. do = remove takes a family away.', { do: { type: 'string', enum: ['list', 'add', 'remove'] }, url: { type: 'string' }, name: { type: 'string', description: 'the family it will be known by, if not its own name' } }),
  tool('compare', 'The open document against PDFs that another system made, for moving reports over exactly. Each original is one person: their payload and the old PDF. The person puts them there in the page (Menu > Compare with originals), or a program over HTTP. Without name: how each one stands, compared anew where the script changed, with your changes that still wait. With name: what differs in that one, in words, with places to look for in the script. With page: a picture of that page of the original, to see how it should look. do = payload gives a person\'s data, to look at or to set it. do = may sets what may differ in all: words as patterns (* is anything, # a digit) in ignore, areas as [page or 0, left, top, width, height] in points, and tolerance in points, 2 as usual.', { do: { type: 'string', enum: ['compare', 'payload', 'may'] }, name: { type: 'string', description: 'of the person' }, page: { type: 'integer', minimum: 1 }, payload: { type: ['object', 'array', 'string'], description: 'with do = payload: the data to set, as JSON or as its text' }, ignore: { type: 'array', items: { type: 'string' } }, areas: { type: 'array', items: { type: 'array', items: { type: 'number' } } }, tolerance: { type: 'number' } }),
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
/** With these, a word for the history can be left. */
const NOTE = { type: 'string', description: 'for the history: what you change and why, in a few words the person understands' };
const LOOKS = new Set(['look', 'check', 'picture']), WRITES = new Set(['write_script', 'edit_script', 'import', 'customize', 'payload', 'narrative']);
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
    this.originals = new Originals(this);
    this.send = send;
    this.address = address;
    this.open = null;
    /** Documents that others use, as the engine has them. */
    this.held = new Set();
    // Everyone who adds elements has numbers of their own. These are Claude's.
    engine.text('@block', '1');
    for (const k of store.list('font:')) try { this.learn(store.get(k), JSON.parse(store.get('about:' + k)).name); } catch { /* it is damaged */ }
  }

  // ---- fonts, for all documents

  learn(data, name) { return JSON.parse(this.E.text('@addfont', JSON.stringify({ data, name }))); }
  fonts() { return this.store.list('about:font:').map(k => JSON.parse(this.store.get(k))); }
  /** A file, as base64. The same style of the same family is replaced. */
  addFont(data, name) {
    if (data.length > 1.9e6) throw new Error('a font may have 1.4 MB at most. Take one with fewer letters');
    if (this.fonts().length >= 40) throw new Error('there are 40 font files already. Remove some first');
    const a = this.learn(data, name), id = [...data].reduce((h, c) => (Math.imul(h, 31) + c.charCodeAt(0)) >>> 0, 7).toString(36) + data.length.toString(36), key = `font:${a.name}|${a.bold ? 'b' : ''}${a.italic ? 'i' : ''}`, about = { ...a, id };
    this.store.put(key, data); this.store.put('about:' + key, JSON.stringify(about));
    this.open = null;
    for (const d of this.all()) { const f = this.fontsOf(d.name); if (f.some(f => f.id === id)) this.send(d.name, { type: 'fonts', fonts: f }); }
    return about;
  }
  dropFont(name) { const all = this.fonts().filter(f => f.name.toLowerCase() === String(name).toLowerCase()); if (!all.length) throw new Error(`there is no font ${name}`); for (const f of all) { const key = `font:${f.name}|${f.bold ? 'b' : ''}${f.italic ? 'i' : ''}`; this.store.delete(key); this.store.delete('about:' + key); } this.E.text('@dropfont', all[0].name); this.open = null; return { removed: all[0].name }; }
  fontFile(id) { const f = this.fonts().find(f => f.id === id); return f ? Uint8Array.from(atob(this.store.get(`font:${f.name}|${f.bold ? 'b' : ''}${f.italic ? 'i' : ''}`)), c => c.charCodeAt(0)) : null; }
  /** Those that a document speaks of, or something that it uses. */
  fontsOf(n) { const i = this.info(n); if (!i) return []; const text = this.store.get(`version:${n}:${i.rev}`), all = (text + (this.draft(n)?.text ?? '') + this.libraries(text, n).map(l => l.text ?? '').join('')).toLowerCase(); return this.fonts().filter(f => all.includes(f.name.toLowerCase())); }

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
    if (this.open?.name === n && !this.open.draft) return this.open;
    const i = this.info(n);
    if (!i) throw new Error(`there is no document "${n}"`);
    const text = this.store.get(`version:${n}:${i.rev}`);
    this.feed(text, n);
    this.E.text('@resume', text);
    return this.open = { name: n, rev: i.rev, text: this.E.text('@save'), done: i.done ?? [] };
  }
  // ---- changes that wait for a yes

  draft(n) { const d = this.store.get('draft:' + n); return d ? JSON.parse(d) : null; }
  /** Whether what Claude changes has to wait. Not in what it made in this very chat, until a person changes something there. */
  waits(n, session) { const i = this.info(n); return !!i && i.ask !== false && !(i.own !== undefined && i.own === (session || '')); }
  /** Put a document into the engine, with the changes that wait. */
  loadDraft(n) {
    const o = this.load(n), d = this.draft(n);
    if (!d) return o;
    this.feed(d.text, n);
    this.E.text('@write', d.text);
    return this.open = { ...o, draft: true };
  }
  /** What Claude did to what is in the engine: kept at once, or put aside until somebody agrees. Says which. */
  settled(n, session, note) {
    const now = this.E.text('@save'), was = this.draft(n), i = this.info(n);
    if (!was && !this.waits(n, session)) { if (this.open) this.keep('Claude', null, { note, session }); return null; }
    if (now === (was?.text ?? this.open?.text)) return null;
    this.open = null;
    if (now === this.store.get(`version:${n}:${was?.base ?? i.rev}`)) { this.drop(n); return { waiting: false }; }
    const d = { text: now, base: was?.base ?? i.rev, time: Date.now(), note: [was?.note, note].filter(Boolean).join('. ') || undefined };
    this.store.put('draft:' + n, JSON.stringify(d));
    this.send(n, { type: 'waiting', waiting: this.waiting(n) });
    return this.waiting(n);
  }
  /** What waits, for those who decide. */
  waiting(n) {
    const d = this.draft(n);
    if (!d) return null;
    const c = diff(this.store.get(`version:${n}:${d.base}`) ?? '', d.text);
    return { time: d.time, note: d.note, base: d.base, added: c.added, removed: c.removed, places: c.places, text: d.text };
  }
  /** What a part of some changes would lack without the others: a mistake, or a name that nobody makes any more. */
  tried(n, text, whole) {
    const look = t => { this.load(n); this.feed(t, n); this.E.text('@write', t); return { m: this.E.call('@state').mistake, tips: (this.E.call('@names').tips ?? []).filter(x => x.level).map(x => x.what) }; };
    const all = look(whole), some = look(text), new_ = some.tips.find(x => !all.tips.includes(x));
    this.open = null;
    return some.m && !all.m ? `${some.m.line ? `line ${some.m.line}: ` : ''}${some.m.what}` : new_?.replace(/ Did you mean.*$/, '') ?? '';
  }
  drop(n) { this.store.delete('draft:' + n); if (this.open?.name === n) this.open = null; this.send(n, { type: 'waiting', waiting: null }); }
  /** Somebody agreed, or didn't. `time` is that of the changes they saw, `only` the numbers of the places they want, if not all. Gives what clashed with changes made since. */
  answerDraft(n, { keep, time, only: picks, by = 'Claude, agreed' }) {
    const d = this.draft(n);
    if (!d) throw new Error('nothing is waiting');
    if (time !== undefined && time !== d.time) throw new Error('the changes are others by now. Look at them again');
    if (!keep) { this.drop(n); return { dropped: true }; }
    let text = d.text;
    if (Array.isArray(picks)) {
      const { places } = diff(this.store.get(`version:${n}:${d.base}`) ?? '', d.text), some = picks.filter(i => Number.isInteger(i) && i >= 0 && i < places.length);
      if (!some.length) { this.drop(n); return { dropped: true }; }
      text = only(d.text, places, some);
      // Part of a change may not work without the rest. Then nothing is kept, and all of it goes on waiting.
      const m = this.tried(n, text, d.text);
      if (m) throw new Error(`these don't work without the others: ${m}`);
    }
    const r = this.edit(n, { rev: d.base, text }, by, d.note);
    if (r?.type === 'error') throw new Error(r.message);
    if (r?.late) throw new Error('the document has changed too much since then. Drop the changes and make them again');
    this.drop(n);
    return { kept: true, rev: this.info(n).rev, ...Array.isArray(picks) ? { some: true } : {}, ...r?.clashes ? { clashes: r.clashes } : {} };
  }
  /** The same for someone in the page, and what happened to the document. */
  decide(n, { keep, time, only }) { try { return { type: 'decided', ...this.answerDraft(n, { keep: !!keep, time, only }) }; } catch (e) { return { type: 'decided', error: e.message }; } }
  history(n, { id, from, to, rev, label, versions }) {
    try {
      const is = versions ? this.versions(n) : label !== undefined ? this.mark(n, rev, label) : to ? this.compare(n, from, to) : { script: this.version(n, rev) };
      return { type: 'history', id, is };
    } catch (e) { return { type: 'history', id, error: e.message }; }
  }
  /** Whether changes by Claude wait in this document. */
  asks(n, ask) { const i = this.info(n); if (!i) throw new Error(`there is no document "${n}"`); this.store.put('doc:' + n, JSON.stringify({ ...i, ask: !!ask })); return { ask: !!ask }; }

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
  all() { return this.store.list('doc:').map(k => k.slice(4)).map(name => ({ name, time: this.info(name).time })).sort((a, b) => b.time - a.time).map(d => ({ name: d.name, changed: new Date(d.time).toISOString(), ...this.draft(d.name) ? { waiting: true } : {} })); }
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

  /** One message of the Model Context Protocol. `session` tells chats apart. */
  async mcp(m, session) {
    if (Array.isArray(m) && m.length) { const all = []; for (const x of m) { const r = await this.mcp(x, session); if (r) all.push(r); } return all.length ? all : null; }
    const answer = result => ({ jsonrpc: '2.0', id: m.id, result });
    if (m?.method === 'tools/call') {
      const { name: n, arguments: given } = m.params ?? {}, a = given && typeof given === 'object' && !Array.isArray(given) ? given : {};
      if (!OWN.some(t => t.name === n) && !this.names().includes(n)) return { jsonrpc: '2.0', id: m.id, error: { code: -32602, message: `there is no tool ${n}` } };
      try {
        if (OWN.some(t => t.name === n)) { const r = await this.own(n, a, session); return answer(Array.isArray(r?.content) ? r : text(r)); }
        const at = this.current(session);
        if (this.info(at)) this.loadDraft(at); else this.create(at, session);
        if (a.script) this.feed(a.script, at);
        for (const e of Array.isArray(a.edits) ? a.edits : []) this.feed(e?.new ?? '', at);
        this.settle(this.E);
        const say = JSON.stringify(m), ask = () => JSON.parse(this.E.text('@mcp', say));
        let r = ask();
        // Only now it is known which charts there are, or how wide they are on a phone.
        if (this.settle(this.E) && LOOKS.has(n)) { r = ask(); if (this.settle(this.E)) r = ask(); }
        else if (WRITES.has(n)) r = this.also(r);
        const w = this.settled(at, session, a.note);
        if (w && r.result?.content) r.result.content.push({ type: 'text', text: w.waiting === false ? 'The document is as it was, so nothing waits any more.' : `Not in the document yet. It waits for the person's yes: ${w.added} lines added, ${w.removed} removed in all.\n${told(w, 60)}\nWhen you are done, tell the person what changes and ask them. After their yes use keep_changes. In the page they see it too, with Keep and Discard.` });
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
    if (m?.method === 'tools/list' && j.result) j.result.tools = [...OWN, ...j.result.tools.map(t => WRITES.has(t.name) && t.name !== 'payload' ? { ...t, inputSchema: { ...t.inputSchema, properties: { ...t.inputSchema.properties, note: NOTE } } } : t)];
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
    for (const k of ['doc:', 'log:', 'draft:']) this.store.delete(k + n);
    this.pass(n);
    if (this.open?.name === n) this.open = null;
    this.send(n, { type: 'gone' });
    // A new document with this name must not open for those who had the old one.
    this.links?.cancel(n);
    this.originals.move(n, null);
    for (const q of this.queries()) if (q.documents.includes(n)) this.store.put('query:' + q.name, JSON.stringify({ ...this.query(q.name), documents: q.documents.filter(d => d !== n) }));
    return 'removed';
  }
  /** The versions of this document, and not of one whose name goes on after it, such as "Plan:2". */
  kept(n) { const p = `version:${n}:`; return this.store.list(p).filter(k => /^\d+$/.test(k.slice(p.length))); }
  /** What happened, the oldest first. Before there was such a list, only times were kept. */
  log(n) {
    const l = this.store.get('log:' + n), i = this.info(n);
    if (l) return JSON.parse(l);
    return i ? this.kept(n).map(k => +k.slice(n.length + 9)).sort((a, b) => a - b).map(rev => ({ rev, time: i.times?.at(rev - i.rev - 1) ?? (rev === i.rev ? i.time : null), by: '', added: 0, removed: 0 })) : [];
  }
  /** The newest first, with whether its text is still there. */
  versions(n) {
    if (!this.info(n)) throw new Error(`there is no document "${n}"`);
    const has = new Set(this.kept(n).map(k => +k.slice(n.length + 9)));
    return this.log(n).reverse().map(e => ({ ...e, there: has.has(e.rev) }));
  }
  /** Mark a version, so that it stays. Without a label it is one like all others again. */
  mark(n, rev, label) {
    const all = this.log(n), e = all.find(e => e.rev === +rev);
    this.version(n, rev);
    if (!e) throw new Error('there is no such version on the list');
    if (label) e.label = String(label).slice(0, 80); else delete e.label;
    this.store.put('log:' + n, JSON.stringify(all));
    return e;
  }
  /** What changed from one version to another. Without `from`, from the one before it on the list. */
  compare(n, from, to) {
    const i = this.info(n);
    to = +to || i.rev;
    const before = this.log(n).filter(e => e.rev < to).at(-1)?.rev;
    from = +from || before || to;
    return { from, to, ...diff(this.version(n, from), this.version(n, to)) };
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
    for (const k of ['doc:', 'log:', 'draft:']) { const v = this.store.get(k + from); if (v !== null) this.store.put(k + n, v); this.store.delete(k + from); }
    for (const q of this.queries()) if (q.documents.includes(from)) this.store.put('query:' + q.name, JSON.stringify({ ...this.query(q.name), documents: q.documents.map(d => d === from ? n : d) }));
    this.open = null;
    this.send(from, { type: 'gone' });
    this.links?.move(from, n);
    this.originals.move(from, n);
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
          this.create(want, session);
          if (text) { this.feed(text, want); this.E.text('@write', text); this.keep('Claude', null, { note: `a copy of ${from}` }); }
        }
        const o = this.open;
        this.store.put('last', want);
        if (session) this.store.put('session:' + session, want);
        const w = this.waiting(want);
        return { open: want, ...await this.address(want), script_lines: o.text.split('\n').length, ...w ? { waiting: `${w.added} lines added and ${w.removed} removed wait for the person's yes. See changes` } : {}, ...this.waits(want, session) ? { note: 'This document was there before. What you change waits until the person agrees' } : {} };
      }
      case 'compare': {
        if (!this.info(at)) throw new Error('open a document first');
        const o = this.originals, draft = !!this.draft(at), c = String(a.name ?? '').trim();
        if (a.do === 'may') return o.setMay(at, { ...o.may(at), ...['ignore', 'areas', 'tolerance'].reduce((m, k) => a[k] === undefined ? m : { ...m, [k]: a[k] }, {}) });
        if (a.do === 'payload') {
          if (!c) throw new Error('say whose with name');
          if (a.payload !== undefined) return o.put(at, c, 'payload', typeof a.payload === 'string' ? a.payload : JSON.stringify(a.payload));
          return o.get(at, c, 'payload') ?? 'There is no payload for this one, so the sample in the script is used.';
        }
        if (!c) {
          if (!o.names(at).length) return 'There are no originals yet. Ask the person to open this document in the page and drop the old PDFs, with their payloads as .json files of the same names, under Menu > Compare with originals.';
          const { originals, left } = o.judgeAll(at, { draft });
          return { originals: originals.map(({ rev, ...x }) => x), ...left ? { left: `${left} aren't compared yet, call again` } : {}, ...draft ? { note: 'compared with your changes that still wait' } : {} };
        }
        if (a.page) {
          const b = o.get(at, c, `page/${a.page}`);
          if (!b) return o.about(at, c) ? `There is no picture of page ${a.page}. Pictures are made when a PDF is added in the page: ${o.about(at, c).pictures ?? 0} are there.` : `There is no original "${c}". There are: ${o.names(at).slice(0, 40).join(', ')}`;
          let s = ''; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192));
          return { content: [{ type: 'image', data: btoa(s), mimeType: 'image/jpeg' }] };
        }
        const r = o.judge(at, c, draft);
        return r.error ? `failed: ${r.error}` : r.told;
      }
      case 'show': {
        const want = clean(a.name) || at;
        if (!this.info(want)) throw new Error(`there is no document "${want}". There are: ${names().join(', ') || 'none yet'}`);
        this.store.put('last', want);
        if (session) this.store.put('session:' + session, want);
        return { shown: want, view: a.view ?? (this.draft(want) ? 'changes' : null), note: 'If the person sees nothing, their app can’t show it: give them the look link', look: (await this.address(want)).look };
      }
      case 'panel_read': {
        const waiting = this.waiting(clean(a.name)), o = this.loadDraft(clean(a.name)), { edit, pdf } = await this.address(o.name), about = { name: o.name, rev: o.rev, edit, pdf, waiting: waiting && { time: waiting.time, note: waiting.note, added: waiting.added, removed: waiting.removed } };
        if (a.part === 'changes') return { ...about, part: 'changes', gz: await packed(JSON.stringify(waiting && { note: waiting.note, places: waiting.places.map(p => ({ name: called(waiting.text, p), line: (p.find(l => l.k === '+') ?? p.find(l => l.k !== ' ') ?? p[0]).n, rows: rows(p) })) })) };
        if (a.part === 'script') return { ...about, gz: await packed(waiting ? this.draft(o.name).text : o.text) };
        const make = p => { this.settle(this.E); let s = this.E.text('@layer', p); if (this.settle(this.E)) s = this.E.text('@layer', p); return s; };
        const own = make(a.part), s = own || make('page');
        return { ...about, part: own ? a.part : 'page', title: this.E.call('@state').title, gz: await packed(this.linked(s)) };
      }
      case 'panel_save': {
        const n = clean(a.name), i = this.info(n);
        if (!i) throw new Error(`there is no document "${n}"`);
        if (i.rev !== a.rev) return { late: true };
        if (this.draft(n)) return { mistake: 'Changes by Claude are waiting here. Keep or drop them first' };
        try { this.save(n, String(a.script ?? ''), () => { const m = this.E.call('@state').mistake; if (m) throw Object.assign(new Error(m.what), { line: m.line }); }, 'person'); } catch (e) { this.open = null; return { mistake: e.message, line: e.line || null }; }
        return { rev: this.info(n).rev };
      }
      case 'panel_answer': return this.answerDraft(clean(a.name), { keep: !!a.keep, time: a.time, only: a.only });
      case 'history': {
        if (!this.info(at)) throw new Error('nothing is open yet');
        if (a.do === 'keep') { if (!a.label) throw new Error('give the version a label'); return this.mark(at, a.rev ?? this.info(at).rev, a.label); }
        if (a.rev || a.from || a.to) { const c = this.compare(at, a.from, a.rev ?? a.to); return `Version ${c.from} to ${c.to}: ${c.added} lines added, ${c.removed} removed\n${told(c)}`; }
        return { document: at, versions: this.versions(at).slice(0, 50).map(({ time, there, ...e }) => ({ ...e, time: time && new Date(time).toISOString(), ...there ? {} : { text: 'not kept any more' } })) };
      }
      case 'changes': { const w = this.waiting(at); return w ? `${w.added} lines added, ${w.removed} removed${w.note ? `. ${w.note}` : ''}\n${told(w)}` : 'Nothing is waiting.'; }
      case 'keep_changes': if (!String(a.said ?? '').trim()) throw new Error('ask the person first, and say what they answered'); return this.answerDraft(at, { keep: true });
      case 'drop_changes': return this.answerDraft(at, { keep: false });
      case 'links': if (!this.info(at)) throw new Error('nothing is open yet'); return this.address(at);
      case 'earlier': {
        const o = this.load(at), rev = a.rev ? +a.rev : o.rev - Math.max(1, a.back | 0), old = this.store.get(`version:${at}:${rev}`);
        if (!old) throw new Error('that is further back than what is kept. history tells which there are');
        this.feed(old, at);
        this.E.text('@write', old);
        const w = this.settled(at, session, `as in version ${rev}`);
        return w?.places ? `It waits for the person's yes: ${w.added} lines added, ${w.removed} removed\n${told(w, 60)}` : 'brought back';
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
      case 'fonts': {
        if (a.do === 'remove') return this.dropFont(a.name);
        if (a.do !== 'add') return { fonts: this.fonts(), wanted: this.E.call('@fonts').filter(f => !f.files.length).map(f => f.name) };
        if (!/^https:\/\//.test(a.url ?? '')) throw new Error('give the https address of a .ttf or .woff file');
        const r = await fetch(a.url).catch(() => null), b = r?.ok && new Uint8Array(await r.arrayBuffer());
        if (!b) throw new Error(`this address gives no file${r ? `: ${r.status}` : ''}`);
        let s = ''; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192));
        return this.addFont(btoa(s), a.name);
      }
      case 'remove_document': return this.remove(a.name);
    }
  }
}
