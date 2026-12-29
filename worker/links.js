// Who may open what. Every document has three links that follow from the secret
// of the server, and any number of others that are given out one by one, with
// an end or without. Both kinds can be cancelled.
const KINDS = ['edit', 'fill', 'view'];
/** The parts of the owner's page. */
export const PARTS = ['shelf', 'owner', 'links', 'tables', 'queries', 'waiting', 'mark', 'fonts', 'copies', 'health'];

export async function keyring(secret, store) {
  const enc = new TextEncoder(), k = await crypto.subtle.importKey('raw', enc.encode(secret), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  const sign = async s => [...new Uint8Array(await crypto.subtle.sign('HMAC', k, enc.encode(s)))].map(b => b.toString(16).padStart(2, '0')).join('').slice(0, 40);
  // Cancelling counts up, and then other links follow from the secret.
  const time = name => +(store.get('links:' + name) ?? 0);
  const of = (kind, name) => sign(`${kind}\n${name}${kind !== 'shelf' && time(name) ? '\n' + time(name) : ''}`);
  const read = key => JSON.parse(store.get('link:' + key) ?? 'null');
  const live = (origin, page, key, name) => `${page}#live=${encodeURIComponent(`${origin}/${key}/live/${encodeURIComponent(name)}`)}`;
  const files = (origin, key, name) => Object.fromEntries(['pdf', 'html', 'lua'].map(x => [x, `${origin}/${key}/${encodeURIComponent(name)}.${x}`]));
  return {
    mark: await sign('owner'),
    /** What this key may do with this document or part, or null. Also asked again while someone is connected. */
    async role(key, name) {
      if (PARTS.includes(name) && key === await of('shelf', '')) return 'shelf';
      const l = /^[\w-]{20,60}$/.test(key) && read(key);
      if (l) return l.name === name && (!l.until || l.until > Date.now()) ? l.may : null;
      for (const kind of KINDS) if (key === await of(kind, name)) return kind;
      return null;
    },
    /** The page with the documents of this server on its list, to open, change and delete all of them. */
    async shelf(origin, page) { return `${page}#shelf=${encodeURIComponent(`${origin}/${await of('shelf', '')}/shelf`)}`; },
    /** Addresses to pass on. The page reads its part after the #, which browsers don't send to its server. */
    async links(origin, page, name) {
      const view = await of('view', name);
      return { edit: live(origin, page, await of('edit', name), name), customize: live(origin, page, await of('fill', name), name), look: live(origin, page, view, name), ...files(origin, view, name) };
    },
    /** One more link, for somebody. */
    give(origin, page, name, { may = 'view', label = '', days = 0 }) {
      if (!KINDS.includes(may)) throw new Error('a link may edit, fill or view');
      if (!(days >= 0 && days <= 3660)) throw new Error('days is a number up to 3660, or 0 for no end');
      if (this.given(origin, page, name).length >= 100) throw new Error('100 links for a document at most');
      const key = [...crypto.getRandomValues(new Uint8Array(24))].map(b => b.toString(16).padStart(2, '0')).join('');
      store.put('link:' + key, JSON.stringify({ name, may, label: String(label ?? '').trim().slice(0, 80), made: Date.now(), until: days ? Date.now() + days * 864e5 : 0 }));
      return this.given(origin, page, name).find(l => l.id === key.slice(0, 12));
    },
    given(origin, page, name) {
      return store.list('link:').map(k => [k.slice(5), JSON.parse(store.get(k))]).filter(([, l]) => l.name === name).sort((a, b) => b[1].made - a[1].made)
        .map(([key, l]) => ({ id: key.slice(0, 12), for: l.label, may: l.may, until: l.until ? new Date(l.until).toISOString() : null, over: !!l.until && l.until < Date.now(), link: live(origin, page, key, name), ...l.may === 'view' && files(origin, key, name) }));
    },
    /** A document has another name now. The links of its old name are over. */
    move(from, to) {
      for (const k of store.list('link:')) { const l = JSON.parse(store.get(k)); if (l.name === from) store.put(k, JSON.stringify({ ...l, name: to })); }
      store.put('links:' + from, '' + (time(from) + 1));
    },
    /** Cancel one link of a document, or all, also those that follow from the secret. */
    cancel(name, id) {
      const all = store.list('link:').filter(k => JSON.parse(store.get(k)).name === name), some = id ? all.filter(k => k.slice(5, 17) === id) : all;
      if (id && !some.length) throw new Error('there is no such link');
      for (const k of some) store.delete(k);
      if (!id) store.put('links:' + name, '' + (time(name) + 1));
    },
  };
}
