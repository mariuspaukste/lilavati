// Changes by Claude that wait beside a document until a person says yes.
import { diff, only } from '../web/diff.js';

export class Drafts {
  constructor(space) { this.space = space; }
  draft(n) { const d = this.space.store.get('draft:' + n); return d ? JSON.parse(d) : null; }
  /** Whether what Claude changes has to wait. Not in what it made in this very chat, until a person changes something there. */
  waits(n, session) { const i = this.space.info(n); return !!i && i.ask !== false && !(i.own !== undefined && i.own === (session || '')); }
  /** Put a document into the engine, with the changes that wait. */
  loadDraft(n) {
    const o = this.space.load(n), d = this.space.draft(n);
    if (!d) return o;
    this.space.feed(d.text, n);
    this.space.E.text('@write', d.text);
    return this.space.open = { ...o, draft: true };
  }
  /** What Claude did to what is in the engine: kept at once, or put aside until somebody agrees. Says which. */
  settled(n, session, note) {
    const now = this.space.E.text('@save'), was = this.space.draft(n), i = this.space.info(n);
    if (!was && !this.space.waits(n, session)) { if (this.space.open) this.space.keep('Claude', null, { note, session }); return null; }
    if (now === (was?.text ?? this.space.open?.text)) return null;
    this.space.open = null;
    if (now === this.space.store.get(`version:${n}:${was?.base ?? i.rev}`)) { this.space.drop(n); return { waiting: false }; }
    const d = { text: now, base: was?.base ?? i.rev, time: Date.now(), note: [was?.note, note].filter(Boolean).join('. ') || undefined };
    this.space.store.put('draft:' + n, JSON.stringify(d));
    this.space.send(n, { type: 'waiting', waiting: this.space.waiting(n) });
    return this.space.waiting(n);
  }
  /** What waits, for those who decide. */
  waiting(n) {
    const d = this.space.draft(n);
    if (!d) return null;
    const c = diff(this.space.store.get(`version:${n}:${d.base}`) ?? '', d.text);
    return { time: d.time, note: d.note, base: d.base, added: c.added, removed: c.removed, places: c.places, text: d.text };
  }
  drop(n) { this.space.store.delete('draft:' + n); if (this.space.open?.name === n) this.space.open = null; this.space.send(n, { type: 'waiting', waiting: null }); }
  /** Somebody agreed, or didn't. `time` is that of the changes they saw, `only` the numbers of the places they want, if not all. Gives what clashed with changes made since. */
  answerDraft(n, { keep, time, only: picks, by = 'Claude, agreed' }) {
    const d = this.space.draft(n);
    if (!d) throw new Error('nothing is waiting');
    if (time !== undefined && time !== d.time) throw new Error('the changes are others by now. Look at them again');
    if (!keep) { this.space.drop(n); return { dropped: true }; }
    let text = d.text;
    if (Array.isArray(picks)) {
      const { places } = diff(this.space.store.get(`version:${n}:${d.base}`) ?? '', d.text), some = picks.filter(i => Number.isInteger(i) && i >= 0 && i < places.length);
      if (!some.length) { this.space.drop(n); return { dropped: true }; }
      text = only(d.text, places, some);
      // Part of a change may not work without the rest. Then nothing is kept, and all of it goes on waiting.
      const m = this.space.tried(n, text, d.text);
      if (m) throw new Error(`these don't work without the others: ${m}`);
    }
    const r = this.space.edit(n, { rev: d.base, text }, by, d.note);
    if (r?.type === 'error') throw new Error(r.message);
    if (r?.late) throw new Error('the document has changed too much since then. Drop the changes and make them again');
    this.space.drop(n);
    return { kept: true, rev: this.space.info(n).rev, ...Array.isArray(picks) ? { some: true } : {}, ...r?.clashes ? { clashes: r.clashes } : {} };
  }
  /** What a part of some changes would lack without the others: a mistake, or a name that nobody makes any more. */
  tried(n, text, whole) {
    const look = t => { this.space.load(n); this.space.feed(t, n); this.space.E.text('@write', t); return { m: this.space.E.call('@state').mistake, tips: (this.space.E.call('@names').tips ?? []).filter(x => x.level).map(x => x.what) }; };
    const all = look(whole), some = look(text), new_ = some.tips.find(x => !all.tips.includes(x));
    this.space.open = null;
    return some.m && !all.m ? `${some.m.line ? `line ${some.m.line}: ` : ''}${some.m.what}` : new_?.replace(/ Did you mean.*$/, '') ?? '';
  }
  /** The same for someone in the page, and what happened to the document. */
  decide(n, { keep, time, only }) { try { return { type: 'decided', ...this.space.answerDraft(n, { keep: !!keep, time, only }) }; } catch (e) { return { type: 'decided', error: e.message }; } }
  /** Whether changes by Claude wait in this document. */
  asks(n, ask) { const i = this.space.info(n); if (!i) throw new Error(`there is no document "${n}"`); this.space.store.put('doc:' + n, JSON.stringify({ ...i, ask: !!ask })); return { ask: !!ask }; }
}
