// What documents use of each other: components of one in another, and answers of
// queries. Whoever asks gets only what is theirs to have.
import { QUERY, clean, uses } from './common.js';

export class Library {
  constructor(space) { this.space = space; }
  /** What another document gets of this one: its text, if it says that it shares. */
  library(n, asker) {
    if (n.startsWith(QUERY)) {
      const q = this.space.query(n.slice(QUERY.length));
      // Whether it exists is nobody's business who may not ask it.
      if (!q || asker !== null && !q.documents.includes('*') && !q.documents.includes(asker)) return { name: n, why: `this document has no answer to "${n.slice(QUERY.length)}". The owner of the server decides which documents may ask a query` };
      return q.error ? { name: n, why: `${n.slice(QUERY.length)}: ${q.error}` } : { name: n, text: this.space.store.get('answer:' + n.slice(QUERY.length)) };
    }
    const i = this.space.info(n), text = i && this.space.store.get(`version:${n}:${i.rev}`);
    if (!i) return { name: n, why: `there is no document "${n}"` };
    return this.space.E.text('@shares', text) === 'true' ? { name: n, text } : { name: n, why: `"${n}" doesn't share its components. Put library() at its top` };
  }
  /** Give the engine what a text uses, before it runs: components of other documents, and answers as far as document `asker` may have them. Null may have all. */
  feed(text, asker) {
    for (let i = 0; i < 8; i++) {
      const needs = JSON.parse(this.space.E.text('@needs', text));
      if (!needs.length) break;
      for (const n of needs) { this.space.held.add(n); this.space.E.text('@share', JSON.stringify(this.space.library(n, asker))); }
    }
    // The engine may still hold an answer that another document got.
    for (const l of this.space.libraries(text, asker)) if (l.name.startsWith(QUERY)) this.space.E.text('@share', JSON.stringify(l));
  }
  /** All that a text uses, for someone who opens it. */
  libraries(text, asker) {
    const all = new Map(), todo = uses(text);
    while (todo.length && all.size < 40) { const n = todo.pop(); if (all.has(n)) continue; const l = this.space.library(n, asker); all.set(n, l); if (l.text && !n.startsWith(QUERY)) todo.push(...uses(l.text)); }
    return [...all.values()];
  }
  /** This document changed. Those that use its components follow. */
  pass(n) {
    const l = this.space.library(n, null);
    if (this.space.held.has(n)) this.space.E.text('@share', JSON.stringify(l));
    // Also those that use it through a third one.
    for (const d of this.space.store.list('doc:').map(k => k.slice(4))) if (d !== n && this.space.libraries(this.space.store.get(`version:${d}:${this.space.info(d).rev}`), d).some(l => l.name === n)) this.space.unsure(d);
    for (const k of this.space.store.list('doc:')) {
      const other = k.slice(4);
      if (other !== n && uses(this.space.store.get(`version:${other}:${this.space.info(other).rev}`)).includes(n)) { this.space.send(other, { type: 'library', ...l }); }
    }
  }
  /** Someone who writes wants to use another document. */
  ask(n, { name }) { return { type: 'library', ...this.space.library(clean(name), n) }; }
}
