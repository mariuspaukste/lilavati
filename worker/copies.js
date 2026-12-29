// Copies of the server, in a database of their own: lists of what there was,
// and the parts that they name, each stored once and known by its SHA-256.
// The rules are in spec/backup.md.
const DAILY = 7, WEEKS = 4, MONTHS = 6, DAY = 864e5;

export const sum = async b => [...new Uint8Array(await crypto.subtle.digest('SHA-256', b))].map(x => x.toString(16).padStart(2, '0')).join('');
const bytes = v => typeof v === 'string' ? new TextEncoder().encode(v) : v;

/**
 * Which of these stay: the newest seven, then the newest of each of four weeks,
 * then the newest of each of six months. `all`: [id, time], the newest first.
 * Weeks and months are those of the calendar. If they were counted back from
 * today, each night would push out what the night before had chosen, and
 * nothing would ever get old.
 */
export function staying(all) {
  const stay = new Set(all.slice(0, DAILY).map(c => c[0]));
  let rest = all.slice(DAILY);
  for (const [of, most] of [[t => Math.floor(t / DAY / 7), WEEKS], [t => new Date(t).toISOString().slice(0, 7), MONTHS]]) {
    const had = new Set();
    let last = Infinity;
    for (const [id, time] of rest) { const k = of(time); if (had.has(k)) continue; if (had.size === most) break; had.add(k); stay.add(id); last = time; }
    rest = rest.filter(c => c[1] < last);
  }
  return stay;
}

export class Copies {
  /** whole(f): does all of f or nothing of it. */
  constructor(store, whole = f => f()) { this.store = store; this.whole = whole; }
  list() { return this.store.list('copy:').map(k => JSON.parse(this.store.get(k))).sort((a, b) => b.time - a.time); }
  about({ list: _, ...c }) { return c; }
  /** What the owner sees, and why the last one failed if it did. */
  all() { return { copies: this.list().map(this.about), failed: JSON.parse(this.store.get('failed') ?? 'null') }; }
  get(id) { const c = this.store.get('copy:' + id); if (!c) throw new Error('there is no such copy'); return JSON.parse(c); }
  /** Which of these parts aren't here yet. */
  lacks(sums) { return [...new Set(sums)].filter(s => !this.store.list('part:' + s).length); }
  async put(s, b) {
    b = bytes(b);
    if (await sum(b) !== s) throw new Error('a part isn’t what its sum says');
    this.store.put('part:' + s, b);
  }
  async part(s) {
    const b = this.store.get('part:' + s);
    if (b === null) throw new Error('this part is missing');
    if (await sum(b) !== s) throw new Error('this part is damaged');
    return b;
  }
  /** Put a copy on the list, once all of it is here. `mark` tells whether something is new in it. */
  add({ list, mark, by, time = Date.now() }) {
    const sums = Object.values(list.files).map(f => f.sum), gone = this.lacks(sums), last = this.list()[0];
    if (gone.length) return { lacks: gone };
    return this.whole(() => {
      this.store.delete('failed');
      if (last?.mark === mark) { this.store.put('copy:' + last.id, JSON.stringify({ ...last, seen: time })); this.sweep(); return { ...this.about(last), seen: time, same: true }; }
      const c = { id: `${time.toString(36)}${mark.slice(0, 6)}`, time, seen: time, by, mark, documents: list.documents.length, tables: list.tables.length, size: Object.values(list.files).reduce((n, f) => n + f.size, 0), list };
      this.store.put('copy:' + c.id, JSON.stringify(c));
      const all = this.list(), stay = staying(all.map(c => [c.id, c.time]));
      for (const c of all) if (!stay.has(c.id)) this.store.delete('copy:' + c.id);
      this.sweep();
      return this.about(c);
    });
  }
  /** Parts that no copy names any more. */
  sweep() { const used = new Set(this.list().flatMap(c => Object.values(c.list.files).map(f => f.sum))); for (const k of this.store.list('part:')) if (!used.has(k.slice(5))) this.store.delete(k); }
  fail(why) { this.store.put('failed', JSON.stringify({ time: Date.now(), why: String(why).slice(0, 300) })); }
  /** What the documents' side asks for, as it comes through the wall between the two databases. */
  async serve(does, o) {
    if (does === 'all') return this.all();
    if (does === 'get') return this.get(o.id);
    if (does === 'lacks') return this.lacks(o.sums);
    if (does === 'add') return this.add(o);
    if (does === 'fail') return this.fail(o.why);
    throw new Error(`copies can't ${does}`);
  }
}
