// Which documents have stopped working, found before somebody needs one. The
// rules are in spec/health.md.
export class Health {
  constructor(space) { this.space = space; }
  key(n) { return 'health:' + n; }
  /** What is known of a document as it is now: { stops } or { stops: null }, or nothing. */
  health(n) {
    const j = this.space.store.get(this.key(n)), h = j && JSON.parse(j);
    return h && h.rev === this.space.info(n)?.rev && h.engine === this.space.engine ? h : null;
  }
  /** The document that is in the engine was kept. */
  noted(n) {
    const m = JSON.parse(this.space.E.text('@stopped'));
    this.space.store.put(this.key(n), JSON.stringify({ rev: this.space.info(n).rev, engine: this.space.engine, stops: m ? { line: m.line || null, what: m.what } : null }));
  }
  /** Something that it uses changed, or it is gone. */
  unsure(n) { this.space.store.delete(this.key(n)); }
  /** Look at those that nobody looked at since something changed, for this long. Tells how many are left. */
  look({ ms = 1500 } = {}) {
    const s = this.space, end = Date.now() + ms, todo = s.all().map(d => d.name).filter(n => !this.health(n));
    let i = 0;
    for (; i < todo.length && (i === 0 || Date.now() < end); i++) { s.open = null; try { s.load(todo[i]); this.noted(todo[i]); } catch (e) { s.store.put(this.key(todo[i]), JSON.stringify({ rev: s.info(todo[i])?.rev, engine: s.engine, stops: { line: null, what: e.message } })); } }
    if (i) s.open = null;
    return { left: todo.length - i, stopped: s.all().filter(d => d.stops).map(d => ({ name: d.name, ...d.stops })) };
  }
}
