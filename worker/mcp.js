// What Claude talks to: the Model Context Protocol, and the tools that are about
// the server. Those about one document are the engine's own.
import { VIEW } from './view.js';
import { told } from '../web/diff.js';
import { OWN, PANEL, RUN } from './tools.js';

const HELP = 'Reports, dashboards and small websites, kept online. Each is one Lua script. Open one by name (this also starts a new one), read help once, then write_script or edit_script. For a report from data: put the data in first and see with look what each column holds, then write what matters, with every number worked out by the script and none typed by hand, look at picture with view = all, and offer two or three fitting styles. Everyone who has the link sees each change at once and can edit too. Things that repeat go into component(…); a document that says library() shares its components, and others use("its name"). Expose what others may change, such as brand color, logo and names, as settings: the customize link shows only those, with controls you may draw in HTML. Where others should add things themselves, put a slot(…) and components they can search. Data that nobody else may see goes into tables, and a document gets only the answers of queries that it may ask. For a link to one person, which ends or can be cancelled, there is share. Look at the picture after a change, fix what the check finds, then use show, so that the person sees the page and its script in the chat, and give the edit link. Your changes to a document that was there before this chat wait until the person agrees: tell them in a few words what changes, and use keep_changes only after their yes.';
const text = (t, isError = false) => ({ content: [{ type: 'text', text: typeof t === 'string' ? t : JSON.stringify(t) }], isError });
/** With these, a word for the history can be left. */
const NOTE = { type: 'string', description: 'for the history: what you change and why, in a few words the person understands' };
/** Tools that only tell something, and those after which a chart may be wrong. */
const LOOKS = new Set(['look', 'check', 'picture']), WRITES = new Set(['write_script', 'edit_script', 'import', 'customize', 'payload', 'narrative', 'port', 'styles']);
/** What is different about `port` when a server has the files. */
const HERE = ' Here the old PDFs and payloads are the originals beside the open document (tool compare), so files is for narratives, fonts and more people. All is kept from call to call.';

export class Mcp {
  constructor(space) { this.space = space; }
  /** One message of the Model Context Protocol. `session` tells chats apart. */
  async mcp(m, session) {
    if (Array.isArray(m) && m.length) { const all = []; for (const x of m) { const r = await this.space.mcp(x, session); if (r) all.push(r); } return all.length ? all : null; }
    const answer = result => ({ jsonrpc: '2.0', id: m.id, result });
    if (m?.method === 'tools/call') {
      const { name: n, arguments: given } = m.params ?? {}, a = given && typeof given === 'object' && !Array.isArray(given) ? given : {};
      if (!OWN.some(t => t.name === n) && !this.space.names().includes(n)) return { jsonrpc: '2.0', id: m.id, error: { code: -32602, message: `there is no tool ${n}` } };
      try {
        if (OWN.some(t => t.name === n)) { const r = await this.space.own(n, a, session); return answer(Array.isArray(r?.content) ? r : text(r)); }
        const at = this.space.current(session);
        if (this.space.info(at)) this.space.loadDraft(at); else this.space.create(at, session);
        if (a.script) this.space.feed(a.script, at);
        for (const e of Array.isArray(a.edits) ? a.edits : []) this.space.feed(e?.new ?? '', at);
        this.space.settle(this.space.E);
        const say = JSON.stringify(n === 'port' ? { ...m, params: { ...m.params, arguments: this.space.porting.ready(at, a) } } : m), ask = () => JSON.parse(this.space.E.text('@mcp', say));
        let r = ask();
        // Only now it is known which charts there are, or how wide they are on a phone.
        if (this.space.settle(this.space.E) && LOOKS.has(n)) { r = ask(); if (this.space.settle(this.space.E)) r = ask(); }
        else if (WRITES.has(n)) r = this.space.also(r);
        const w = this.space.settled(at, session, a.note), more = n === 'port' && !r.result?.isError ? this.space.porting.after(at) : '';
        if (more) r.result.content.push({ type: 'text', text: more });
        if (w && r.result?.content) r.result.content.push({ type: 'text', text: w.waiting === false ? 'The document is as it was, so nothing waits any more.' : `Not in the document yet. It waits for the person's yes: ${w.added} lines added, ${w.removed} removed in all.\n${told(w, 60)}\nWhen you are done, tell the person what changes and ask them. After their yes use keep_changes. In the page they see it too, with Keep and Discard.` });
        return r;
      } catch (e) {
        this.space.open = null;
        return answer(text(e.message, true));
      }
    }
    // What `show` shows is a page of its own, which the chat fetches once.
    if (m?.method === 'resources/list') return answer({ resources: [{ uri: PANEL, name: 'Document', description: 'A document and its script', mimeType: 'text/html;profile=mcp-app' }] });
    if (m?.method === 'resources/templates/list') return answer({ resourceTemplates: [] });
    if (m?.method === 'resources/read') {
      if (m.params?.uri !== PANEL) return { jsonrpc: '2.0', id: m.id, error: { code: -32002, message: `there is no ${m.params?.uri}` } };
      const from = new URL(this.space.lib).origin;
      return answer({ contents: [{ uri: PANEL, mimeType: 'text/html;profile=mcp-app', text: VIEW, _meta: { ui: { csp: { resourceDomains: [from], connectDomains: [] }, prefersBorder: true } } }] });
    }
    const r = this.space.E.text('@mcp', JSON.stringify(m));
    if (!r) return null;
    const j = JSON.parse(r);
    if (m?.method === 'initialize' && j.result) { j.result.instructions = HELP; j.result.capabilities.resources = {}; }
    if (m?.method === 'tools/list' && j.result) j.result.tools = [...OWN, ...j.result.tools.map(t => t.name === 'port' ? { ...t, description: t.description + HERE, inputSchema: { ...t.inputSchema, properties: Object.fromEntries(Object.entries(t.inputSchema.properties).filter(([k]) => k !== 'folder')) } } : t).map(t => WRITES.has(t.name) && t.name !== 'payload' ? { ...t, inputSchema: { ...t.inputSchema, properties: { ...t.inputSchema.properties, note: NOTE } } } : t)];
    return j;
  }
  /** An answer, and what ECharts had to say about the charts that came with it. */
  also(r) {
    const c = JSON.parse(this.space.E.text('@mcp', JSON.stringify({ jsonrpc: '2.0', id: 0, method: 'tools/call', params: { name: 'check', arguments: {} } }))).result?.content?.[0]?.text ?? '';
    const all = [...new Set(c.match(/echarts: (?:[^"\\]|\\.)*/g) ?? [])];
    if (all.length && r.result?.content) r.result.content.push({ type: 'text', text: `Charts that can't be drawn: ${all.join('; ')}` });
    return r;
  }
  /** The tools that the engine has. */
  names() { return this.space.known ??= JSON.parse(this.space.E.text('@mcp', JSON.stringify({ jsonrpc: '2.0', id: 0, method: 'tools/list' }))).result.tools.map(t => t.name); }
  current(session) { return (session && this.space.store.get('session:' + session)) || this.space.store.get('last') || 'Untitled'; }
  /** One of the server's own tools. */
  async own(n, a, session) { return RUN[n](this.space, a, { at: this.space.current(session), session, names: () => this.space.store.list('doc:').map(k => k.slice(4)) }); }
}
