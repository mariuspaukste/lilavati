// Moving a report over with the tool `port`, on a server. The old PDFs and
// payloads are the originals beside the document; narratives, font files and
// what was learned are kept here. The rules are in spec/porting.md.
const PACKED = /\.(pdf|xlsx|docx|ttf|otf|woff)$/i, BIG = 8e6;
const stem = n => String(n).split(/[/\\]/).pop().replace(/\.[^.]*$/, '');
const coded = b => { let s = ''; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(s); };

export class Porting {
  constructor(space) { this.space = space; }
  kept(n) { return JSON.parse(this.space.store.get('porting:' + n) ?? '{"files":{}}'); }
  keep(n, k) { this.space.store.put('porting:' + n, JSON.stringify(k)); }
  /** What the engine gets for this call: all that is there, whatever it had open before. New files are kept first. */
  ready(n, a) {
    const o = this.space.originals, k = this.kept(n), given = Object.entries(a.files && typeof a.files === 'object' ? a.files : {}), people = new Set([...o.names(n), ...given.filter(([f]) => /\.pdf$/i.test(f)).map(([f]) => stem(f))]);
    for (const [f, v] of given) {
      if (/\.pdf$/i.test(f)) o.put(n, stem(f), 'pdf', Uint8Array.from(atob(v), c => c.charCodeAt(0)));
      else if (/\.json$/i.test(f) && people.has(stem(f))) o.put(n, stem(f), 'payload', v);
      else k.files[f] = PACKED.test(f) || typeof v === 'string' ? v : JSON.stringify(v);
    }
    if (a.rules) k.rules = a.rules;
    if (JSON.stringify(k.files).length > BIG) throw new Error('narratives and fonts may have 8 MB in all');
    if (given.length || a.rules) this.keep(n, k);
    const files = { ...k.files };
    for (const c of o.names(n)) {
      const about = o.about(n, c);
      if (about.original) files[c + '.pdf'] = coded(o.get(n, c, 'pdf'));
      if (about.payload) files[c + '.json'] = o.get(n, c, 'payload');
    }
    if (!Object.keys(files).some(f => f.endsWith('.pdf'))) throw new Error('There are no old PDFs yet. Ask the person to open this document in the page and drop them under Menu > Compare with originals, with the payloads as .json files of the same names. Then call port again');
    return { ...a, files, ...k.rules ? { rules: k.rules } : {}, before: { learned: k.learned ?? [], round: k.round ?? 0, last: k.last ?? null } };
  }
  /** What came of it stays: the letters for everybody, and whom it was learned from. Tells what has to be known of the fonts. */
  after(n) {
    const r = JSON.parse(this.space.E.text('@ported'));
    if (!r) return '';
    const { fonts, ...rest } = r, s = this.space, all = [];
    this.keep(n, { ...this.kept(n), ...rest });
    for (const f of fonts) {
      const a = s.learn(f.data, f.name), was = s.fonts().find(w => w.name === a.name && w.bold === a.bold && w.italic === a.italic), old = was && coded(s.fontFile(was.id));
      if (old === f.data) continue;
      // Another report may have brought other letters of the same font. The fuller file serves both best.
      if (old && old.length >= f.data.length) { s.learn(old, a.name); all.push(a.name); } else { if (old) all.push(a.name); s.addFont(f.data, f.name); }
    }
    return all.length ? `The server had another file of ${[...new Set(all)].join(' and ')} already, and the one with more letters stays for all documents. If check names missing letters, ask for the whole font file.` : '';
  }
  move(from, to) { const k = this.space.store.get('porting:' + from); if (k && to) this.space.store.put('porting:' + to, k); this.space.store.delete('porting:' + from); }
}
