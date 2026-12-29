// Fonts beside the built-in ones, for all documents of a server.

export class Fonts {
  constructor(space) { this.space = space; }
  learn(data, name) { return JSON.parse(this.space.E.text('@addfont', JSON.stringify({ data, name }))); }
  fonts() { return this.space.store.list('about:font:').map(k => JSON.parse(this.space.store.get(k))); }
  /** A file, as base64. The same style of the same family is replaced. */
  addFont(data, name) {
    if (data.length > 1.9e6) throw new Error('a font may have 1.4 MB at most. Take one with fewer letters');
    if (this.space.fonts().length >= 40) throw new Error('there are 40 font files already. Remove some first');
    const a = this.space.learn(data, name), id = [...data].reduce((h, c) => (Math.imul(h, 31) + c.charCodeAt(0)) >>> 0, 7).toString(36) + data.length.toString(36), key = `font:${a.name}|${a.bold ? 'b' : ''}${a.italic ? 'i' : ''}`, about = { ...a, id };
    this.space.store.put(key, data); this.space.store.put('about:' + key, JSON.stringify(about));
    this.space.open = null;
    for (const d of this.space.all()) { const f = this.space.fontsOf(d.name); if (f.some(f => f.id === id)) this.space.send(d.name, { type: 'fonts', fonts: f }); }
    return about;
  }
  dropFont(name) { const all = this.space.fonts().filter(f => f.name.toLowerCase() === String(name).toLowerCase()); if (!all.length) throw new Error(`there is no font ${name}`); for (const f of all) { const key = `font:${f.name}|${f.bold ? 'b' : ''}${f.italic ? 'i' : ''}`; this.space.store.delete(key); this.space.store.delete('about:' + key); } this.space.E.text('@dropfont', all[0].name); this.space.open = null; return { removed: all[0].name }; }
  fontFile(id) { const f = this.space.fonts().find(f => f.id === id); return f ? Uint8Array.from(atob(this.space.store.get(`font:${f.name}|${f.bold ? 'b' : ''}${f.italic ? 'i' : ''}`)), c => c.charCodeAt(0)) : null; }
  /** Those that a document speaks of, or something that it uses. */
  fontsOf(n) { const i = this.space.info(n); if (!i) return []; const text = this.space.store.get(`version:${n}:${i.rev}`), all = (text + (this.space.draft(n)?.text ?? '') + this.space.libraries(text, n).map(l => l.text ?? '').join('')).toLowerCase(); return this.space.fonts().filter(f => all.includes(f.name.toLowerCase())); }
}
