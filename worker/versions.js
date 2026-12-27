// What happened to a document: its versions, who made them and when.
import { diff } from '../web/diff.js';

export class Versions {
  constructor(space) { this.space = space; }
  /** The versions of this document, and not of one whose name goes on after it, such as "Plan:2". */
  kept(n) { const p = `version:${n}:`; return this.space.store.list(p).filter(k => /^\d+$/.test(k.slice(p.length))); }
  /** What happened, the oldest first. Before there was such a list, only times were kept. */
  log(n) {
    const l = this.space.store.get('log:' + n), i = this.space.info(n);
    if (l) return JSON.parse(l);
    return i ? this.space.kept(n).map(k => +k.slice(n.length + 9)).sort((a, b) => a - b).map(rev => ({ rev, time: i.times?.at(rev - i.rev - 1) ?? (rev === i.rev ? i.time : null), by: '', added: 0, removed: 0 })) : [];
  }
  /** The newest first, with whether its text is still there. */
  versions(n) {
    if (!this.space.info(n)) throw new Error(`there is no document "${n}"`);
    const has = new Set(this.space.kept(n).map(k => +k.slice(n.length + 9)));
    return this.space.log(n).reverse().map(e => ({ ...e, there: has.has(e.rev) }));
  }
  /** Mark a version, so that it stays. Without a label it is one like all others again. */
  mark(n, rev, label) {
    const all = this.space.log(n), e = all.find(e => e.rev === +rev);
    this.space.version(n, rev);
    if (!e) throw new Error('there is no such version on the list');
    if (label) e.label = String(label).slice(0, 80); else delete e.label;
    this.space.store.put('log:' + n, JSON.stringify(all));
    return e;
  }
  /** What changed from one version to another. Without `from`, from the one before it on the list. */
  compare(n, from, to) {
    const i = this.space.info(n);
    to = +to || i.rev;
    const before = this.space.log(n).filter(e => e.rev < to).at(-1)?.rev;
    from = +from || before || to;
    return { from, to, ...diff(this.space.version(n, from), this.space.version(n, to)) };
  }
  version(n, rev) { const s = this.space.store.get(`version:${n}:${+rev}`); if (s === null) throw new Error('this version isn’t kept any more'); return s; }
  history(n, { id, from, to, rev, label, versions }) {
    try {
      const is = versions ? this.space.versions(n) : label !== undefined ? this.space.mark(n, rev, label) : to ? this.space.compare(n, from, to) : { script: this.space.version(n, rev) };
      return { type: 'history', id, is };
    } catch (e) { return { type: 'history', id, error: e.message }; }
  }
}
