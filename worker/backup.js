// What goes into a copy of the server, how it becomes a file, and how it comes
// back. Where copies stand is the matter of copies.js. The rules are in
// spec/backup.md.
import { unzip, zip } from '../web/zip.js';
import { sum } from './copies.js';

const BIG = 60e6, enc = new TextEncoder(), dec = new TextDecoder();
const bytes = v => typeof v === 'string' ? enc.encode(v) : v;
/** The next three o'clock at night there, at least an hour away. */
export function night(zone = 'UTC', now = Date.now()) {
  const hour = new Intl.DateTimeFormat('en-GB', { timeZone: zone, hour: '2-digit', hourCycle: 'h23' });
  let t = Math.ceil((now + 36e5) / 9e5) * 9e5;
  for (let i = 0; i < 110 && hour.format(t) !== '03'; i++) t += 9e5;
  return t;
}

export class Backup {
  /** space: all documents. copies: { ask(does, o), put(sum, bytes), part(sum) }, on the other side of the wall. */
  constructor(space, copies) { this.space = space; this.copies = copies; }

  /** All that is worth keeping: { list, parts }. parts: path to a function that gives the bytes. */
  async gather() {
    const s = this.space, get = k => s.store.get(k), parts = new Map(), taken = new Set();
    const path = (dir, name, ext) => { const n = String(name).replace(/[\\/:*?"<>|\u0000-\u001f]/g, '_').replace(/^\.+|\.+$/g, '_') || '_'; let p = `${dir}/${n}${ext}`; for (let i = 2; taken.has(p.toLowerCase()); i++) p = `${dir}/${n} (${i})${ext}`; taken.add(p.toLowerCase()); return p; };
    const keep = (p, f) => { parts.set(p, f); return p; }, now = v => () => v;
    // From here to the end of the loop nothing waits, so nobody can write in between.
    const documents = s.all().map(d => {
      const n = d.name, i = s.info(n), w = s.draft(n), named = s.versions(n).filter(v => v.label && v.there).reverse();
      const old = s.originals.names(n).map(c => { const a = s.originals.about(n, c), dir = `originals/${path('', n, '').slice(1)}`; return { name: c, ...a.original ? { pdf: keep(path(dir, c, '.pdf'), () => s.originals.get(n, c, 'pdf')) } : {}, ...a.payload ? { payload: keep(path(dir, c, '.json'), now(s.originals.get(n, c, 'payload'))) } : {} }; }), may = get('may:' + n), po = get('porting:' + n);
      return { name: n, script: keep(path('documents', n, '.lua'), now(get(`version:${n}:${i.rev}`))), changed: i.time, ...i.ask === false ? { ask: false } : {},
        ...named.length ? { named: named.map(v => ({ label: v.label, time: v.time, by: v.by, script: keep(path('versions', `${n} ${v.rev}`, '.lua'), now(s.version(n, v.rev))) })) } : {},
        ...w ? { waiting: { note: w.note, script: keep(path('waiting', n, '.lua'), now(w.text)) } } : {}, ...old.length ? { originals: old } : {}, ...may ? { may: JSON.parse(may) } : {}, ...po ? { porting: keep(path('porting', n, '.json'), now(po)) } : {} };
    });
    const queries = s.queries().map(({ name, sql, documents }) => ({ name, sql, documents }));
    const fonts = s.fonts().map(f => ({ name: f.name, bold: f.bold, italic: f.italic, file: keep(path('fonts', `${f.name}${f.bold ? ' Bold' : ''}${f.italic ? ' Italic' : ''}`, '.ttf'), now(s.fontFile(f.id))) }));
    const tables = [];
    for (const { name, rows } of await s.tables({ does: 'list' }).catch(() => [])) { const csv = await s.tables({ does: 'dump', name }); tables.push({ name, rows, csv: keep(path('tables', name, '.csv'), now(csv)) }); }
    return { list: { lilavati: 'backup', version: 1, made: new Date().toISOString(), documents, tables, queries, fonts, files: {} }, parts };
  }
  /** Sums and sizes of all parts, one after the other, so that few are in memory. `each` gets each of them. */
  async count({ list, parts }, each = async () => {}) {
    for (const [p, f] of parts) { const v = f(); if (v === null) continue; const b = bytes(v), h = await sum(b); list.files[p] = { sum: h, size: b.length }; await each(h, b); }
    return list;
  }
  /** Make one now. */
  async make(by = 'hand') {
    try {
      const all = await this.gather(), got = new Set(), send = async (h, b) => { if (!got.has(h) && (await this.copies.ask('lacks', { sums: [h] })).length) await this.copies.put(h, b); got.add(h); };
      const list = await this.count(all, send), { made: _, ...rest } = list, mark = await sum(enc.encode(JSON.stringify(rest)));
      let r = await this.copies.ask('add', { list, mark, by });
      // Somebody else's copy may have swept away what wasn't on a list yet.
      if (r.lacks) { got.clear(); await this.count(all, send); r = await this.copies.ask('add', { list, mark, by }); }
      if (r.lacks) throw new Error('parts got lost on the way');
      this.space.store.delete('nobackup');
      return r;
    } catch (e) {
      // Also on this side, since the other one may be what doesn't answer.
      this.space.store.put('nobackup', String(e.message).slice(0, 300));
      await this.copies.ask('fail', { why: e.message }).catch(() => {}); throw e; }
  }
  all() { return this.copies.ask('all'); }
  /** Which documents are in one. */
  async names(id) { return { documents: (await this.copies.ask('get', { id })).list.documents.map(d => d.name) }; }

  // ---- as a file

  async pack(list, part) {
    const size = Object.values(list.files).reduce((n, f) => n + f.size, 0), out = [], files = {};
    let left = 0;
    for (const [p, f] of Object.entries(list.files)) {
      if (size > BIG && /^originals\/.*\.pdf$/.test(p)) { left++; continue; }
      files[p] = f; out.push([p, await part(p, f.sum)]);
    }
    const documents = left ? list.documents.map(d => d.originals ? { ...d, originals: d.originals.map(({ pdf, ...o }) => files[pdf] ? { ...o, pdf } : o) } : d) : list.documents;
    return zip([['backup.json', JSON.stringify({ ...list, documents, files, ...left ? { left_out: `${left} PDFs of originals, because the file would be too large` } : {} }, null, 1)], ...out]);
  }
  /** A copy that is there, or the present state. */
  async file(id) {
    if (id) return this.pack((await this.copies.ask('get', { id })).list, (_, s) => this.copies.part(s));
    const all = await this.gather(), list = await this.count(all);
    return this.pack(list, async p => bytes(all.parts.get(p)()));
  }
  /** A file becomes a copy here. */
  async take(file) {
    let all;
    try { all = new Map(await unzip(file)); } catch (e) { throw new Error(`this isn’t a backup: ${e.message}`); }
    let list;
    try { list = JSON.parse(dec.decode(all.get('backup.json'))); } catch { throw new Error('this isn’t a backup of Lilavati'); }
    if (list?.lilavati !== 'backup' || !Array.isArray(list.documents) || typeof list.files !== 'object') throw new Error('this isn’t a backup of Lilavati');
    if (!(list.version <= 1)) throw new Error('this backup was made by a newer Lilavati. Bring the server up to date first');
    for (const k of ['tables', 'queries', 'fonts']) list[k] = Array.isArray(list[k]) ? list[k] : [];
    for (const [p, f] of Object.entries(list.files)) {
      const b = all.get(p);
      if (!b) throw new Error(`${p} is missing in it`);
      if (await sum(b) !== f.sum) throw new Error(`${p} was changed or damaged`);
    }
    for (const [p, f] of Object.entries(list.files)) if ((await this.copies.ask('lacks', { sums: [f.sum] })).length) await this.copies.put(f.sum, all.get(p));
    const { made: _, ...rest } = list, r = await this.copies.ask('add', { list, mark: await sum(enc.encode(JSON.stringify(rest))), by: 'file' });
    if (r.lacks) throw new Error('parts got lost on the way. Try again');
    return r;
  }

  // ---- back

  /** Bring back one document, or all there is. Tells what came back, what was the same, and what couldn't. */
  async back(id, only) {
    const { list, time } = await this.copies.ask('get', { id }), s = this.space, done = { back: [], same: [], failed: [] };
    const part = async p => this.copies.part(list.files[p]?.sum), text = async p => dec.decode(await part(p));
    const each = async (kind, name, f) => { try { done[await f() ? 'back' : 'same'].push({ kind, name }); } catch (e) { s.open = null; done.failed.push({ kind, name, why: e.message }); } };
    const note = `from the copy of ${new Date(time).toISOString().slice(0, 16).replace('T', ' ')} UTC`;
    const docs = list.documents.filter(d => only === undefined || d.name === only);
    if (only !== undefined && !docs.length) throw new Error(`this copy has no document "${only}"`);
    if (only === undefined) for (const f of list.fonts) await each('font', f.name, async () => {
      const b = await part(f.file), had = s.fonts().find(h => h.name === f.name && h.bold === f.bold && h.italic === f.italic);
      if (had && await sum(s.fontFile(had.id)) === list.files[f.file].sum) return false;
      let t = ''; for (let i = 0; i < b.length; i += 8192) t += String.fromCharCode(...b.subarray(i, i + 8192));
      s.addFont(btoa(t), f.name);
      return true;
    });
    if (only === undefined) for (const t of list.tables) await each('table', t.name, async () => {
      const csv = await text(t.csv), had = (await s.tables({ does: 'list' })).some(h => h.name === t.name);
      if (had && await s.tables({ does: 'dump', name: t.name }) === csv) return false;
      await s.table({ does: 'put', name: t.name, csv });
      return true;
    });
    for (const d of docs) await each('document', d.name, async () => {
      const script = await text(d.script), i = s.info(d.name);
      // All parts are read before anything is written, so that a damaged one leaves the document as it is.
      const named = i ? [] : await Promise.all((d.named ?? []).map(async v => ({ ...v, text: await text(v.script) }))), waits = i || !d.waiting ? null : await text(d.waiting.script), po = d.porting && !s.store.get('porting:' + d.name) ? await text(d.porting) : null;
      const olds = []; for (const o of d.originals ?? []) olds.push([o.name, 'pdf', o.pdf && await part(o.pdf)], [o.name, 'payload', o.payload && await text(o.payload)]);
      let new_ = !i;
      if (!i) {
        s.create(d.name);
        for (const v of named) if (this.set(d.name, v.text, note)) s.mark(d.name, s.info(d.name).rev, v.label);
      }
      new_ = this.set(d.name, script, note) || new_;
      if (!i && d.ask === false) s.asks(d.name, false);
      if (waits !== null) s.store.put('draft:' + d.name, JSON.stringify({ text: waits, base: s.info(d.name).rev, time: Date.now(), note: d.waiting.note }));
      for (const [c, what, v] of olds) {
        if (!v) continue;
        const had = s.originals.about(d.name, c) && s.originals.get(d.name, c, what);
        if (had && await sum(bytes(had)) === await sum(bytes(v))) continue;
        s.originals.put(d.name, c, what, v); new_ = true;
      }
      if (po !== null) { JSON.parse(po); s.store.put('porting:' + d.name, po); }
      if (d.may && !i) s.originals.setMay(d.name, d.may);
      return new_;
    });
    if (only === undefined) for (const q of list.queries) await each('query', q.name, async () => {
      const had = s.query(q.name);
      if (had && had.sql === q.sql && JSON.stringify(had.documents) === JSON.stringify(q.documents)) return false;
      await s.ask_as(q.name, q);
      return true;
    });
    return done;
  }
  /** This script as a new version, if it is another one. */
  set(name, script, note) {
    const s = this.space;
    if (s.store.get(`version:${name}:${s.info(name).rev}`) === script) return false;
    s.load(name);
    s.feed(script, name);
    s.E.text('@write', script);
    return s.keep('backup', null, { note });
  }
}
