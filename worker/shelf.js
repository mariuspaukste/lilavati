// What the owner's page on the list asks for: documents, links, tables and
// queries, and signing in. The key in the address is the owner's, and once
// there is a passkey, a word from it has to come along.
import { nonce, page } from './owner.js';

const OPEN = { 'access-control-allow-origin': '*', 'access-control-allow-methods': 'GET, POST, PUT, DELETE', 'access-control-allow-headers': 'content-type, authorization', 'cache-control': 'no-store' };
const answer = (v, status = 200) => Response.json(v, { status, headers: OPEN });

export async function shelf(space, owner, request, what, more, home, mine) {
  if (request.method === 'OPTIONS') return new Response(null, { status: 204, headers: OPEN });
  const word = request.headers.get('authorization'), m = request.method, n = decodeURIComponent(more.join('/')), origin = request.headers.get('x-origin');
  if (what === 'owner') {
    if (m === 'GET' && !n) return page(home, nonce());
    // Only the server's own page may do these.
    if (m !== 'POST' || request.headers.get('origin') !== origin) return answer({ error: 'not from this page' }, 403);
    try {
      const a = JSON.parse(await request.text() || '{}');
      if (n === 'state') return answer({ locked: owner.locked });
      if (n === 'start') return answer(await owner.start(!!a.add, word, new URL(origin).hostname, mine));
      if (n === 'finish') return answer(await owner.finish(a, origin));
    } catch (e) { return answer({ error: e.message }, 422); }
    return answer({ error: 'there is nothing here' }, 404);
  }
  if (!mine && !owner.locked) return answer({ error: 'this server has no passkey yet', locked: false }, 401);
  if (!await owner.allowed(word)) return answer({ error: 'sign in', locked: true }, 401);
  const body = async () => JSON.parse(await request.text() || '{}');
  try {
    const asks = new URL(request.url).searchParams;
    if (what === 'shelf' && n && m === 'POST') return answer(await space.rename(n, (await body()).name));
    if (what === 'shelf' && n && m === 'GET' && asks.has('versions')) return answer(space.versions(n));
    if (what === 'shelf' && n && m === 'GET' && asks.has('compare')) return answer({ name: n, ...space.compare(n, asks.get('compare'), asks.get('to')) });
    if (what === 'shelf' && n && m === 'GET' && asks.has('waiting')) return answer({ name: n, ask: space.info(n)?.ask !== false, waiting: space.waiting(n) });
    if (what === 'fonts') {
      if (m === 'PUT') { const b = new Uint8Array(await request.arrayBuffer()); let s = ''; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return answer(space.addFont(btoa(s), asks.get('name') ?? undefined)); }
      if (m === 'DELETE') return answer(space.dropFont(n));
      if (!n) return answer(space.fonts());
      const f = space.fontFile(n);
      return f ? new Response(f, { headers: { ...OPEN, 'content-type': 'font/ttf' } }) : answer({ error: 'there is no such font' }, 404);
    }
    if (what === 'waiting' && n && m === 'POST') { const a = await body(); return answer('ask' in a ? space.asks(n, a.ask) : space.answerDraft(n, a)); }
    if (what === 'mark' && n && m === 'POST') { const a = await body(); return answer(space.mark(n, a.rev, a.label)); }
    if (what === 'shelf' && n && m === 'GET' && asks.has('rev')) return answer({ name: n, script: space.version(n, asks.get('rev')) });
    if (what === 'shelf') return answer(!n && m === 'DELETE' ? await owner.out(asks.has('all') ? null : word) : !n ? { documents: await space.shelved(m), locked: owner.locked, ...space.store.get('nobackup') ? { backup: space.store.get('nobackup') } : {} } : await space.shelved(m, n, m === 'PUT' ? await request.text() : ''));
    if (what === 'links') {
      if (!space.info(n)) throw new Error(`there is no document "${n}"`);
      if (m === 'POST') return answer(space.links.give(n, await body()));
      if (m === 'DELETE') { if (!asks.get('id') && !asks.has('all')) throw new Error('say which link, or all'); space.links.cancel(n, asks.get('id')); }
      return answer({ links: await space.address(n), given: space.links.given(n) });
    }
    if (what === 'health') return answer(space.look());
    if (what === 'copies') {
      if (m === 'GET' && !n) return answer(await space.backup.all());
      if (m === 'GET' && asks.has('list')) return answer(await space.backup.names(n));
      if (m === 'GET') return new Response(await space.backup.file(n), { headers: { ...OPEN, 'content-type': 'application/zip' } });
      if (m === 'PUT') return answer(await space.backup.take(new Uint8Array(await request.arrayBuffer())));
      if (m === 'POST') return answer(n ? await space.backup.back(n, (await body()).document) : await space.backup.make());
      return answer({ error: 'copies can’t be deleted' }, 405);
    }
    if (what === 'tables') return answer(m === 'PUT' ? await space.table({ does: 'put', name: n, csv: await request.text() }) : m === 'DELETE' ? await space.table({ does: 'remove', name: n }) : await space.table({ does: 'list' }));
    if (what === 'queries') {
      if (m === 'POST') { const r = await space.tables({ does: 'ask', sql: (await body()).sql }); return answer({ rows: r.rows, begins: r.csv.split('\n').slice(0, 11).join('\n') }); }
      return answer(m === 'PUT' ? await space.ask_as(n, await body()) : m === 'DELETE' ? space.forget(n) : space.queries());
    }
  } catch (e) { space.open = null; return answer({ error: e.message }, 422); }
  return answer({ error: 'there is nothing here' }, 404);
}
