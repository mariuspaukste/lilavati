// The tools for Claude that are about the server: what each is for, and what it
// does. A new one is an entry in both lists; tests/mcp.mjs asks for the rest.
import { called, rows, told } from '../web/diff.js';
import { KEEP, clean, coded } from './common.js';

const tool = (name, description, properties = {}, required = [], hints = {}) => ({ name, title: name[0].toUpperCase() + name.slice(1).replaceAll('_', ' '), description, inputSchema: { type: 'object', properties, required }, annotations: { readOnlyHint: false, ...hints } });
const name = { type: 'string', description: 'name of the document' };
export const PANEL = 'ui://lilavati/view';
export const OWN = [
  tool('documents', 'The documents in this space, newest first, and which one is open. stops tells of one that doesn\'t work any more: the line and the reason. templates_page is a link for the owner alone: it puts all of them on the list of templates in the page.', {}, [], { readOnlyHint: true }),
  tool('open', 'Open a document by name. Makes an empty one if there is none with this name, unless existing is true. Everything after this is about it. With from, a new document begins as a copy: of another document here, or of an example such as drivers, talent, insights, web, website, invoice, paper, slides or board.', { name, existing: { type: 'boolean' }, from: { type: 'string', description: 'name of a document or an example' } }, ['name']),
  { ...tool('show', 'Show a document to the person right here in the chat: its page, how it looks on a phone and on paper, and its script, which they can change there. Use it when they ask to see a document or its script, and after you finished one. You don\'t see it yourself; picture is for that. Where a chat can\'t show it, give the links instead.', { name: { type: 'string', description: 'name of the document. The open one if left out' }, view: { type: 'string', enum: ['changes', 'page', 'phone', 'paper', 'styles', 'script'], description: 'what to begin with. changes if some are waiting, styles to let them choose a look by tapping' } }, [], { readOnlyHint: true }), _meta: { ui: { resourceUri: PANEL }, 'ui/resourceUri': PANEL } },
  // Only what is shown there may use these.
  { ...tool('panel_read', 'For the view in the chat: a part of a document.', { name, part: { type: 'string', enum: ['changes', 'page', 'phone', 'paper', 'script'] } }, ['name', 'part'], { readOnlyHint: true }), _meta: { ui: { visibility: ['app'] } } },
  { ...tool('panel_save', 'For the view in the chat: the script that the person changed.', { name, script: { type: 'string' }, style: { type: 'string' }, rev: { type: 'integer' } }, ['name', 'rev']), _meta: { ui: { visibility: ['app'] } } },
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
  tool('backups', 'Copies of the whole server: documents, tables, queries, fonts. One is made every night. Without do: all there are, and why the last one failed if it did. do = make makes one now, which is wise before a large change. Only the person can bring one back, in the page: the button Server on the list, then Backups.', { do: { type: 'string', enum: ['list', 'make'] } }),
  tool('remove_document', 'Delete a document for good. Ask the person first.', { name }, ['name'], { destructiveHint: true }),
];
/** Text that is long and repeats itself, packed for the way. */
const packed = async s => { const b = new Uint8Array(await new Response(new Blob([s]).stream().pipeThrough(new CompressionStream('gzip'))).arrayBuffer()); let t = ''; for (let i = 0; i < b.length; i += 8192) t += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(t); };

/** What each does. space: all documents, a: what was given, at: the open document, session: this chat. */
export const RUN = {
  async backups(space, a) { return a.do === 'make' ? space.backup.make('Claude') : space.backup.all(); },
  async documents(space, a, { at }) { space.look(); return { open: space.info(at) ? at : null, documents: space.all(), templates_page: await space.address(null) }; },
  async open(space, a, { at, session, names }) {
    const want = clean(a.name);
    if (!want) throw new Error('open needs a name');
    if (space.info(want)) space.load(want);
    else if (a.existing) throw new Error(`there is no document "${want}". There are: ${names().join(', ') || 'none yet'}`);
    else {
      const from = clean(a.from), text = from && (space.info(from) ? space.store.get(`version:${from}:${space.info(from).rev}`) : /^[\w-]+$/.test(from) ? await space.example(from) : null);
      if (from && !text) throw new Error(`there is no document or example "${from}"`);
      space.create(want, session);
      if (text) { space.feed(text, want); space.E.text('@write', text); space.keep('Claude', null, { note: `a copy of ${from}` }); }
    }
    const o = space.open;
    space.store.put('last', want);
    if (session) space.store.put('session:' + session, want);
    const w = space.waiting(want);
    return { open: want, ...await space.address(want), script_lines: o.text.split('\n').length, ...w ? { waiting: `${w.added} lines added and ${w.removed} removed wait for the person's yes. See changes` } : {}, ...space.waits(want, session) ? { note: 'This document was there before. What you change waits until the person agrees' } : {} };
  },
  async compare(space, a, { at, session, names }) {
    if (!space.info(at)) throw new Error('open a document first');
    const o = space.originals, draft = !!space.draft(at), c = String(a.name ?? '').trim();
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
  },
  async show(space, a, { at, session, names }) {
    const want = clean(a.name) || at;
    if (!space.info(want)) throw new Error(`there is no document "${want}". There are: ${names().join(', ') || 'none yet'}`);
    space.store.put('last', want);
    if (session) space.store.put('session:' + session, want);
    return { shown: want, view: a.view ?? (space.draft(want) ? 'changes' : null), note: 'If the person sees nothing, their app can’t show it: give them the look link', look: (await space.address(want)).look };
  },
  async panel_read(space, a, { at, session, names }) {
    const waiting = space.waiting(clean(a.name)), o = space.loadDraft(clean(a.name)), { edit, pdf } = await space.address(o.name), about = { name: o.name, rev: o.rev, edit, pdf, waiting: waiting && { time: waiting.time, note: waiting.note, added: waiting.added, removed: waiting.removed } };
    if (a.part === 'changes') return { ...about, part: 'changes', gz: await packed(JSON.stringify(waiting && { note: waiting.note, places: waiting.places.map(p => ({ name: called(waiting.text, p), line: (p.find(l => l.k === '+') ?? p.find(l => l.k !== ' ') ?? p[0]).n, rows: rows(p) })) })) };
    if (a.part === 'styles') {
      const E = space.E, src = E.text('@save'), now = /^\s*style\s*[({]?\s*["'](\w+)["']/m.exec(src)?.[1] ?? 'clean', high = Math.min(1.3 * E.call('@state').page.w, E.call('@state').page.h);
      const all = JSON.parse(E.text('@styles')).map(s => ({ ...s, now: s.name === now, png: coded(E.bytes('@shot', JSON.stringify({ script: E.text('@restyled', JSON.stringify({ script: src, style: s.name })), page: 0, w: 300, high })).slice()) }));
      return { ...about, part: 'styles', gz: await packed(JSON.stringify(all)) };
    }
    if (a.part === 'script') return { ...about, gz: await packed(waiting ? space.draft(o.name).text : o.text) };
    const make = p => { space.settle(space.E); let s = space.E.text('@layer', p); if (space.settle(space.E)) s = space.E.text('@layer', p); return s; };
    const own = make(a.part), s = own || make('page');
    return { ...about, part: own ? a.part : 'page', title: space.E.call('@state').title, gz: await packed(space.linked(s)) };
  },
  async panel_save(space, a, { at, session, names }) {
    const n = clean(a.name), i = space.info(n);
    if (!i) throw new Error(`there is no document "${n}"`);
    if (i.rev !== a.rev) return { late: true };
    if (space.draft(n)) return { mistake: 'Changes by Claude are waiting here. Keep or drop them first' };
    let script = String(a.script ?? '');
    if (a.style) { space.load(n); script = space.E.text('@restyle', String(a.style)); }
    try { space.save(n, script, () => { const m = space.E.call('@state').mistake; if (m) throw Object.assign(new Error(m.what), { line: m.line }); }, 'person'); } catch (e) { space.open = null; return { mistake: e.message, line: e.line || null }; }
    return { rev: space.info(n).rev };
  },
  async panel_answer(space, a, { at }) { return space.answerDraft(clean(a.name), { keep: !!a.keep, time: a.time, only: a.only }); },
  async history(space, a, { at, session, names }) {
    if (!space.info(at)) throw new Error('nothing is open yet');
    if (a.do === 'keep') { if (!a.label) throw new Error('give the version a label'); return space.mark(at, a.rev ?? space.info(at).rev, a.label); }
    if (a.rev || a.from || a.to) { const c = space.compare(at, a.from, a.rev ?? a.to); return `Version ${c.from} to ${c.to}: ${c.added} lines added, ${c.removed} removed\n${told(c)}`; }
    return { document: at, versions: space.versions(at).slice(0, 50).map(({ time, there, ...e }) => ({ ...e, time: time && new Date(time).toISOString(), ...there ? {} : { text: 'not kept any more' } })) };
  },
  async changes(space, a, { at }) { { const w = space.waiting(at); return w ? `${w.added} lines added, ${w.removed} removed${w.note ? `. ${w.note}` : ''}\n${told(w)}` : 'Nothing is waiting.'; } },
  async keep_changes(space, a, { at }) { if (!String(a.said ?? '').trim()) throw new Error('ask the person first, and say what they answered'); return space.answerDraft(at, { keep: true }); },
  async drop_changes(space, a, { at }) { return space.answerDraft(at, { keep: false }); },
  async links(space, a, { at }) { if (!space.info(at)) throw new Error('nothing is open yet'); return space.address(at); },
  async earlier(space, a, { at, session, names }) {
    const o = space.load(at), rev = a.rev ? +a.rev : o.rev - Math.max(1, a.back | 0), old = space.store.get(`version:${at}:${rev}`);
    if (!old) throw new Error('that is further back than what is kept. history tells which there are');
    space.feed(old, at);
    space.E.text('@write', old);
    const w = space.settled(at, session, `as in version ${rev}`);
    return w?.places ? `It waits for the person's yes: ${w.added} lines added, ${w.removed} removed\n${told(w, 60)}` : 'brought back';
  },
  async share(space, a, { at, session, names }) {
    if (!space.info(at)) throw new Error('nothing is open yet');
    if (a.do === 'new') return space.links.give(at, { may: a.may, label: a.label, days: a.days });
    if (a.do === 'cancel') { if (!a.id && !a.all) throw new Error('give the id of a link, or all = true for every link of this document'); space.links.cancel(at, a.all ? null : a.id); return { cancelled: a.all ? 'all links of this document' : a.id, links: await space.address(at), given: space.links.given(at) }; }
    return { links: await space.address(at), given: space.links.given(at) };
  },
  async tables(space, a, { at }) { return space.table({ does: a.do ?? 'list', name: a.name, csv: a.csv, sql: a.sql }); },
  async queries(space, a, { at, session, names }) {
    if (a.do === 'try') { const r = await space.tables({ does: 'ask', sql: a.sql }); return { rows: r.rows, begins: r.csv.split('\n').slice(0, 21).join('\n') }; }
    if (a.do === 'set') return space.ask_as(a.name, { sql: a.sql, documents: a.documents ?? (space.query(clean(a.name)) || !space.info(at) ? undefined : [at]) });
    if (a.do === 'remove') return space.forget(clean(a.name));
    return space.queries();
  },
  async fonts(space, a, { at, session, names }) {
    if (a.do === 'remove') return space.dropFont(a.name);
    if (a.do !== 'add') return { fonts: space.fonts(), wanted: space.E.call('@fonts').filter(f => !f.files.length).map(f => f.name) };
    if (!/^https:\/\//.test(a.url ?? '')) throw new Error('give the https address of a .ttf or .woff file');
    const r = await fetch(a.url).catch(() => null), b = r?.ok && new Uint8Array(await r.arrayBuffer());
    if (!b) throw new Error(`this address gives no file${r ? `: ${r.status}` : ''}`);
    let s = ''; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192));
    return space.addFont(btoa(s), a.name);
  },
  async remove_document(space, a, { at }) { return space.remove(a.name); },
};
