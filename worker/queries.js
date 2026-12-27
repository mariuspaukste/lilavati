// What documents get of the owner's tables: answers of queries that the owner
// wrote, never the tables themselves.
import { QUERY, clean } from './common.js';

export class Queries {
  constructor(space) { this.space = space; }
  query(n) { const q = this.space.store.get('query:' + n); return q ? JSON.parse(q) : null; }
  queries() { return this.space.store.list('query:').map(k => ({ name: k.slice(6), ...this.space.query(k.slice(6)) })).sort((a, b) => a.name.localeCompare(b.name)); }
  /** Ask it now, keep the answer and tell those who use it. */
  async answer(name, q) {
    const { error: _, ...rest } = q;
    let r;
    try { r = await this.space.tables({ does: 'ask', sql: q.sql }); } catch (e) { r = { error: e.message }; }
    const now = { ...rest, ...r.error ? { error: r.error } : { rows: r.rows }, time: Date.now() };
    this.space.store.put('query:' + name, JSON.stringify(now));
    if (!r.error) this.space.store.put('answer:' + name, r.csv); else this.space.store.delete('answer:' + name);
    for (const d of this.space.all()) {
      if (!this.space.libraries(this.space.store.get(`version:${d.name}:${this.space.info(d.name).rev}`), null).some(l => l.name === QUERY + name)) continue;
      this.space.unsure(d.name);
      const l = this.space.library(QUERY + name, d.name);
      if (this.space.open?.name === d.name) this.space.E.text('@share', JSON.stringify(l));
      this.space.send(d.name, { type: 'library', ...l });
    }
    return { name, ...now };
  }
  async ask_as(name, { sql, documents }) {
    const n = clean(name), was = this.space.query(n), all = (documents ?? was?.documents ?? []).map(d => clean(d)).filter(Boolean);
    if (!n || /["']/.test(n)) throw new Error('a query needs a name without quotes');
    if (typeof sql !== 'string' && !was) throw new Error('a new query needs its SQL');
    return this.space.answer(n, { ...was, sql: sql ?? was.sql, documents: [...new Set(all)] });
  }
  forget(n) { if (!this.space.query(n)) throw new Error(`there is no query "${n}"`); this.space.store.delete('query:' + n); this.space.store.delete('answer:' + n); this.space.open = null; for (const d of this.space.all()) { this.space.unsure(d.name); this.space.send(d.name, { type: 'library', ...this.space.library(QUERY + n, d.name) }); } return 'removed'; }
  /** Put or remove a table. All answers are asked for again. */
  async table(o) {
    const r = await this.space.tables(o);
    if (o.does !== 'list') for (const { name, ...q } of this.space.queries()) await this.space.answer(name, q);
    return r;
  }
}
