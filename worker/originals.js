// PDFs that another system made, kept with the document that has to give the
// same: for each person the payload and the old PDF. Whoever changes the
// script sees for all of them at once what still differs.
import { zip } from '../web/zip.js';

const MOST = 500, BIG = 12e6;
const safe = n => String(n ?? '').trim().replace(/[\s/\\]+/g, ' ').replace(/\.(pdf|json)$/i, '').slice(0, 80);
/** What of an answer is kept for the list. */
const short = r => ({ is: r.is, score: r.score, pages: r.pages, gone: r.gone?.length, added: r.added?.length, moved: r.moved?.length, styles: r.styles?.reduce((n, s) => n + s.words, 0), things: (r.gone_things?.length ?? 0) + (r.added_things?.length ?? 0), error: r.error });

export class Originals {
  constructor(space) { this.space = space; this.store = space.store; }
  key(d, c = '') { return `case:${d}\n${c}`; }
  about(d, c) { const j = this.store.get(this.key(d, c)); return j ? JSON.parse(j) : null; }
  names(d) { const p = this.key(d); return this.store.list(p).map(k => k.slice(p.length)).sort((a, b) => a.localeCompare(b, 'en', { numeric: true })); }
  /** What may differ in all of them: { tolerance, ignore, areas }. */
  may(d) { return JSON.parse(this.store.get('may:' + d) ?? '{}'); }
  setMay(d, m) {
    const list = (v, ok) => Array.isArray(v) ? v.filter(ok).slice(0, 200) : [], o = { ignore: list(m?.ignore, s => typeof s === 'string' && s && s.length < 200), areas: list(m?.areas, a => Array.isArray(a) && a.length === 5 && a.every(Number.isFinite)) };
    if (m?.tolerance > 0 && m.tolerance <= 200) o.tolerance = +m.tolerance;
    this.store.put('may:' + d, JSON.stringify(o));
    for (const c of this.names(d)) this.write(d, c, { result: undefined });
    return o;
  }
  /** Everyone, and whether what is known about them is still true. */
  list(d) {
    const rev = this.space.info(d)?.rev;
    return this.names(d).map(c => { const a = this.about(d, c); return { name: c, payload: !!a.payload, original: !!a.original, pictures: a.pictures ?? 0, ...a.result && a.result.rev === rev ? a.result : { is: a.original ? 'waiting' : 'no original' } }; });
  }
  write(d, c, change) { const a = { ...this.about(d, c), ...change }; this.store.put(this.key(d, c), JSON.stringify(a)); return a; }
  put(d, name, what, body) {
    const c = safe(name);
    if (!this.space.info(d)) throw new Error(`there is no document "${d}"`);
    if (!c) throw new Error('an original needs a name');
    if (!this.about(d, c) && this.names(d).length >= MOST) throw new Error(`there are ${MOST} originals already. Take some away first`);
    const at = `${d}\n${c}`;
    if (what === 'pdf') {
      if (body.length > BIG) throw new Error('a PDF may have 12 MB at most');
      if (!new TextDecoder('latin1').decode(body.subarray(0, 1024)).includes('%PDF')) throw new Error('this is no PDF');
      this.unpicture(d, c);
      this.store.put('old:' + at, body);
      this.write(d, c, { original: true, pictures: 0, result: undefined });
    } else if (what === 'payload') {
      const v = typeof body === 'string' ? JSON.parse(body) : body;
      if (!v || typeof v !== 'object') throw new Error('a payload is a JSON object or list');
      this.store.put('payload:' + at, JSON.stringify(v));
      this.write(d, c, { payload: true, result: undefined });
    } else if (/^page\/\d+$/.test(what)) {
      const n = +what.slice(5), a = this.about(d, c);
      if (!a?.original || n < 1 || n > 60 || body.length > 1.5e6 || body[0] !== 0xFF || body[1] !== 0xD8) throw new Error('a picture is a JPEG of a page of an original that is there');
      this.store.put(`old-page:${at}\n${n}`, body);
      this.write(d, c, { pictures: Math.max(a.pictures ?? 0, n) });
    } else if (what === 'result') {
      // The page has compared it by itself.
      const r = JSON.parse(body), a = this.about(d, c);
      if (!a?.original || !['same', 'close', 'different', 'failed'].includes(r?.is) || body.length > 2000) throw new Error('this is no result');
      this.write(d, c, { result: { ...Object.fromEntries(['is', 'score', 'pages', 'gone', 'added', 'moved', 'styles', 'things', 'error'].map(k => [k, r[k]])), rev: this.space.info(d).rev } });
    } else throw new Error('there is pdf, payload and page');
    return { name: c };
  }
  get(d, c, what) { return this.store.get(what === 'pdf' ? `old:${d}\n${c}` : what === 'payload' ? `payload:${d}\n${c}` : `old-page:${d}\n${c}\n${+what.slice(5)}`); }
  unpicture(d, c) { for (const k of this.store.list(`old-page:${d}\n${c}\n`)) this.store.delete(k); }
  drop(d, c) {
    if (!this.about(d, c)) throw new Error(`there is no original "${c}"`);
    this.unpicture(d, c);
    for (const k of ['old:', 'payload:', 'case:']) this.store.delete(`${k}${d}\n${c}`);
    return { name: c };
  }
  /** The document has another name, or is gone. */
  move(from, to) {
    for (const c of this.names(from)) {
      for (const k of [...['old:', 'payload:', 'case:'].map(k => `${k}${from}\n${c}`), ...this.store.list(`old-page:${from}\n${c}\n`)]) {
        const v = this.store.get(k);
        if (to && v !== null) this.store.put(k.replace(`:${from}\n`, () => `:${to}\n`), v);
        this.store.delete(k);
      }
    }
    const m = this.store.get('may:' + from);
    if (to && m !== null) this.store.put('may:' + to, m);
    this.store.delete('may:' + from);
  }
  /** The document as it is now, or with the changes that wait, filled with a payload. */
  filled(d, a, form = 'pdf', draft = false) {
    const s = this.space, E = s.E;
    if (draft) s.loadDraft(d); else s.load(d);
    try {
      if (typeof a.language === 'string') E.text('@reader', a.language);
      for (const [name, value] of Object.entries(a.settings ?? {})) E.text('@customize', JSON.stringify({ name, value }));
      if (a.payload !== undefined) E.call('payload', { value: a.payload });
      const m = E.call('@state').mistake;
      if (m) throw Object.assign(new Error(m.what), { line: m.line || undefined });
      return s.made(form);
    } finally { s.open = null; E.text('@reader', ''); }
  }
  /** One of them compared. */
  judge(d, c, draft = false) {
    const a = this.about(d, c), rev = this.space.info(d)?.rev;
    if (!a) throw new Error(`there is no original "${c}". There are: ${this.names(d).slice(0, 40).join(', ') || 'none yet'}`);
    if (!a.original) throw new Error(`"${c}" has a payload but no PDF to compare with`);
    let r;
    try {
      const p = this.get(d, c, 'payload'), old = this.get(d, c, 'pdf');
      r = this.compare(old, this.filled(d, p ? { payload: JSON.parse(p) } : {}, 'pdf', draft), this.may(d));
    } catch (e) { r = { is: 'failed', score: 0, error: e.line ? `line ${e.line}: ${e.message}` : e.message }; }
    if (!draft) this.write(d, c, { result: { ...short(r), rev } });
    return r;
  }
  compare(old, now, may = {}) {
    const head = new TextEncoder().encode(JSON.stringify({ ...may, old: old.length })), raw = new Uint8Array(4 + head.length + old.length + now.length);
    new DataView(raw.buffer).setUint32(0, head.length, true);
    raw.set(head, 4); raw.set(old, 4 + head.length); raw.set(now, 4 + head.length + old.length);
    return JSON.parse(this.space.E.text('@compare', raw));
  }
  /** All that aren't known yet, as many as fit in the time. */
  judgeAll(d, { ms = 15000, draft = false } = {}) {
    const end = Date.now() + ms, all = this.list(d), out = [];
    let left = 0;
    for (const x of all) {
      if (!x.original || !draft && x.is !== 'waiting') { out.push(x); continue; }
      if (Date.now() > end) { left++; out.push(x); continue; }
      out.push({ name: x.name, payload: x.payload, original: true, ...short(this.judge(d, x.name, draft)) });
    }
    return { originals: out, left };
  }
  /** Many people at once: a .zip with a PDF for each, and mistakes.json if some didn't work. */
  many(d, { payloads, name = '{n}', ...more }) {
    const files = [], bad = [], met = new Set();
    payloads.forEach((payload, i) => {
      const of = k => k === 'n' ? i + 1 : k.split('.').reduce((o, k) => o?.[k], payload) ?? '';
      let n = safe(name.replace(/\{([\w.]+)\}/g, (_, k) => of(k))).replace(/[:*?"<>|]/g, '') || `${i + 1}`;
      for (let k = 2, b = n; met.has(n); k++) n = `${b} (${k})`;
      met.add(n);
      try { files.push([n + '.pdf', this.filled(d, { ...more, payload })]); } catch (e) { bad.push({ n: i + 1, name: n, error: e.message, line: e.line }); }
    });
    if (bad.length) files.push(['mistakes.json', JSON.stringify(bad, null, 1)]);
    return { zip: zip(files), made: files.length - !!bad.length, bad };
  }
}

const JSONS = { 'cache-control': 'no-store', 'access-control-allow-origin': '*' };
/** The same for the page and for programs. Gives null if there is nothing at this address. */
export async function serve(space, request, d, c, what, asks) {
  const o = space.originals, m = request.method, json = v => Response.json(v, { headers: JSONS }), raw = async () => new Uint8Array(await request.arrayBuffer());
  if (!space.info(d)) throw Object.assign(new Error(`there is no document "${d}"`), { status: 404 });
  if (!c) {
    if (m === 'GET') return json({ originals: o.list(d), may: o.may(d) });
    if (m === 'PUT') return json(o.setMay(d, JSON.parse(await request.text() || '{}')));
    if (m === 'POST') return json(o.judgeAll(d));
    return null;
  }
  if (m === 'PUT') return json(o.put(d, c, what || 'pdf', /^(payload|result)$/.test(what) ? await request.text() : await raw()));
  if (!o.about(d, c)) throw Object.assign(new Error(`there is no original "${c}"`), { status: 404 });
  if (m === 'DELETE' && !what) return json(o.drop(d, c));
  if (m === 'POST' && !what) return json(o.judge(d, c));
  if (m === 'GET' && what) {
    const v = o.get(d, c, what);
    if (v === null) throw Object.assign(new Error('this isn’t there'), { status: 404 });
    return new Response(v, { headers: { ...JSONS, 'x-content-type-options': 'nosniff', 'content-type': what === 'pdf' ? 'application/pdf' : what === 'payload' ? 'application/json' : 'image/jpeg' } });
  }
  return null;
}
