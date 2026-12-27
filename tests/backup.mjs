// Copies of a server, rule by rule: spec/backup.md.
//   node tests/backup.mjs dist/lilavati.wasm, or native
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { Copies, staying, sum } from '../worker/copies.js';
import { night } from '../worker/backup.js';
import { unzip, zip } from '../web/zip.js';
import { suite } from './chrome.mjs';
import { memory, script, server, start, write } from './kit.mjs';

const [where = 'dist/lilavati.wasm', ...only] = process.argv.slice(2);
await start(where);
const text = b => new TextDecoder().decode(b), PDF = new TextEncoder().encode('%PDF-1.4 old one'), DAY = 864e5;
/** A server with one of everything. */
async function full(o) {
  const s = server(o), { space } = s;
  write(space, 'Offer', 'heading("Offer")\n'); write(space, 'Offer', 'heading("Offer, sent")\n'); space.mark('Offer', space.info('Offer').rev, 'As sent'); write(space, 'Offer', 'heading("Offer, new")\n');
  write(space, 'Plan: a*b?', 'heading("With signs")\n'); write(space, 'Café Ą😀', 'text("x")\n');
  space.store.put('draft:Offer', JSON.stringify({ text: 'heading("Waits")\n', base: space.info('Offer').rev, time: 5, note: 'Other words' }));
  space.originals.put('Offer', 'asha', 'pdf', PDF); space.originals.put('Offer', 'asha', 'payload', '{"a":1}'); space.originals.setMay('Offer', { tolerance: 3 });
  await space.table({ does: 'put', name: 'sales', csv: 'city,code,n\nVilnius,007,12.5\n"a ""b"", c",,-3\n' });
  await space.ask_as('Sums', { sql: 'SELECT sum(n) AS n FROM sales', documents: ['Offer'] });
  return s;
}
const FONT = n => readFileSync(new URL(`../crates/core/fonts/${n}.ttf`, import.meta.url)).toString('base64');
/** And what makes documents depend on others: a font in two styles, components, and a setting. */
async function more(o) {
  const s = await full(o), { space } = s;
  space.addFont(FONT('serif-bold'), 'Garden'); space.addFont(FONT('serif-regular'), 'Garden');
  write(space, 'Kit', 'library()\ncomponent("Card2", { t = "" }, function(p) return text(p.t) end)\n'); write(space, 'A page', 'use("Kit")\nCard2{ t = "a" }\n'); space.asks('Kit', false); space.porting.keep('Kit', { files: { 'narratives.csv': 'a,b' }, learned: ['asha'] });
  return s;
}
const files = async (space, id) => { const m = new Map(await unzip(await space.backup.file(id))); return { m, list: JSON.parse(text(m.get('backup.json'))) }; };

const checks = {
  async 'backup.daily: at three at night, there, also when the clocks change'() {
    const hour = (t, z) => new Date(t).toLocaleString('en-GB', { timeZone: z, hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
    for (const z of ['Europe/Vilnius', 'UTC', 'Asia/Kolkata', 'America/New_York', 'Pacific/Chatham']) for (let d = 0; d < 400; d += 7) {
      const now = Date.UTC(2026, 0, 1, d % 24, 7) + d * DAY, t = night(z, now);
      assert.ok(t > now + 36e5 - 1 && t < now + 27.1 * 36e5, `${z} ${d}: ${(t - now) / 36e5} hours`); assert.match(hour(t, z), /^03:/);
    }
    // In spring three o'clock is skipped in Vilnius. Then it is the next night, and nothing hangs.
    assert.ok(night('Europe/Vilnius', Date.UTC(2026, 2, 28, 23)) < Date.UTC(2026, 2, 31));
  },
  // spec: base.zip
  async 'backup.holds, backup.file: one of everything, in a file that others can read'() {
    const { space } = await full(), c = await space.backup.make(), { m, list } = await files(space, c.id);
    assert.deepEqual([c.documents, c.tables], [3, 1]);
    assert.equal(text(m.get('documents/Offer.lua')), 'heading("Offer, new")\n');
    const o = list.documents.find(d => d.name === 'Offer');
    assert.deepEqual([o.named.map(v => [v.label, text(m.get(v.script))]), text(m.get(o.waiting.script)), o.waiting.note, o.may.tolerance], [[['As sent', 'heading("Offer, sent")\n']], 'heading("Waits")\n', 'Other words', 3]);
    assert.deepEqual([text(m.get(o.originals[0].pdf)), text(m.get(o.originals[0].payload))], [text(PDF), '{"a":1}']);
    assert.equal(text(m.get('tables/sales.csv')), 'city,code,n\nVilnius,007,12.5\n"a ""b"", c",,-3\n');
    assert.deepEqual(list.queries, [{ name: 'Sums', sql: 'SELECT sum(n) AS n FROM sales', documents: ['Offer'] }]);
    // Names with signs become names of files that every system takes, and stay apart.
    assert.ok([...m.keys()].every(k => !/[:*?"<>|\\]/.test(k)), [...m.keys()].join()); assert.equal(m.size, new Set([...m.keys()].map(k => k.toLowerCase())).size);
    for (const [p, f] of Object.entries(list.files)) assert.equal(await sum(m.get(p)), f.sum, p);
  },
  async 'backup.leaves: nothing that opens anything'() {
    const { space, store } = await full();
    store.put('given:abc', 'SECRETLINK'); store.put('owner:passkey', 'SECRETKEY'); store.put('word:x', 'SECRETWORD'); store.put('links:Offer', '3'); store.put('origin', 'https://SECRET');
    const { m } = await files(space, (await space.backup.make()).id);
    for (const [p, b] of m) assert.doesNotMatch(p + text(b), /SECRET/);
  },
  async 'backup.moment: people who write in between don’t get half into it'() {
    const s = server(), { space } = s;
    for (let i = 0; i < 12; i++) write(space, `D${i}`, 'text("round 0")\n');
    const going = space.backup.make();
    for (let r = 1; r < 20; r++) { for (let i = 0; i < 12; i++) write(space, `D${i}`, `text("round ${r}")\n`); await new Promise(ok => setTimeout(ok)); }
    const { m } = await files(space, (await going).id), said = new Set([...m].filter(([p]) => p.startsWith('documents/')).map(([, b]) => text(b)));
    assert.equal(said.size, 1, [...said].join());
  },
  async 'backup.same, backup.once: what is there already isn’t stored again'() {
    const { space, copies } = await full(), a = await space.backup.make(), n = copies.store.list('part:').length, b = await space.backup.make();
    assert.equal(b.same, true); assert.equal(b.id, a.id); assert.ok(b.seen >= a.seen); assert.equal((await space.backup.all()).copies.length, 1);
    write(space, 'Plan: a*b?', 'heading("Other")\n');
    assert.notEqual((await space.backup.make()).id, a.id); assert.equal(copies.store.list('part:').length, n + 1);
  },
  async 'backup.whole, backup.fails: wherever it is stopped, there is no half copy'() {
    const { space, store, copies } = await full(); await space.backup.make(); write(space, 'Offer', 'heading("Later")\n');
    const before = await copies.all();
    let steps = 0;
    for (let at = 1; ; at++) {
      let n = 0;
      const again = server({ store, copies, fault: does => { if (does !== 'fail' && ++n === at) throw new Error(`stopped at ${does}`); } });
      const r = await again.space.backup.make().catch(e => e);
      if (!(r instanceof Error)) { steps = at - 1; break; }
      const now = await copies.all(); assert.match(store.get('nobackup'), /stopped at/, 'the list of documents says so too');
      assert.deepEqual(now.copies, before.copies, `step ${at}`); assert.match(now.failed.why, /stopped at/);
      for (const c of copies.list()) for (const f of Object.values(c.list.files)) await copies.part(f.sum);
    }
    assert.ok(steps > 4, `${steps} steps were stopped`); assert.equal((await copies.all()).failed, null, 'once it works, nothing is said'); assert.equal(store.get('nobackup'), null);
    // A list that names what isn't there isn't taken either.
    assert.deepEqual(await copies.serve('add', { list: { files: { x: { sum: 'no', size: 1 } }, documents: [], tables: [] }, mark: 'm', by: 'hand' }), { lacks: ['no'] });
  },
  async 'backup.apart: what is done to documents doesn’t reach a copy'() {
    const { space } = await full(), { id } = await space.backup.make(), was = Buffer.from(await space.backup.file(id));
    for (const d of space.all()) space.remove(d.name);
    await space.table({ does: 'remove', name: 'sales' }); space.forget('Sums');
    assert.ok(was.equals(Buffer.from(await space.backup.file(id))));
    await assert.rejects(space.backup.copies.ask('delete', { id }), /can't delete/); await assert.rejects(space.backup.file('nothing'), /no such copy/);
  },
  async 'backup.keeps, backup.sweep: a year of nights'() {
    const copies = new Copies(memory()), now = Date.UTC(2026, 11, 27, 1);
    for (let d = 400; d >= 0; d--) { const b = new TextEncoder().encode('day ' + d), h = await sum(b); await copies.put(h, b); copies.add({ list: { documents: [], tables: [], files: { a: { sum: h, size: b.length } } }, mark: h, by: 'night', time: now - d * DAY }); }
    const ages = copies.list().map(c => (now - c.time) / DAY);
    assert.deepEqual(ages.slice(0, 7), [0, 1, 2, 3, 4, 5, 6]); assert.ok(ages.length >= 15 && ages.length <= 17, ages.join());
    assert.ok(ages.some(a => a >= 25 && a <= 45) && ages.at(-1) > 120, ages.join());
    assert.equal(copies.store.list('part:').length, ages.length);
    // Whatever the times are, the newest seven stay, and never more than 17.
    for (let k = 0; k < 300; k++) { let t = now; const all = Array.from({ length: k % 60 }, (_, i) => [i, t -= (i * 7919 + k * 104729) % (9 * DAY)]), s = staying(all); assert.ok(all.slice(0, 7).every(c => s.has(c[0])) && s.size <= 17); }
  },
  async 'backup.back.adds, backup.back.never, backup.back.same: nothing gets lost by it'() {
    const { space, sent } = await full(), { id } = await space.backup.make(), rev = space.info('Café Ą😀').rev;
    write(space, 'Offer', 'heading("Wrong")\n'); write(space, 'Newer', 'text("since then")\n'); await space.table({ does: 'put', name: 'more', csv: 'a\n1\n' });
    const r = await space.backup.back(id);
    assert.deepEqual(r.back, [{ kind: 'document', name: 'Offer' }]); assert.deepEqual(r.failed, []); assert.equal(script(space, 'Offer'), 'heading("Offer, new")\n');
    const v = space.versions('Offer'); assert.equal(v[0].by, 'backup'); assert.match(v[0].note, /^from the copy of 20/); assert.equal(space.version('Offer', v[1].rev), 'heading("Wrong")\n');
    assert.equal(script(space, 'Newer'), 'text("since then")\n'); assert.ok((await space.tables({ does: 'list' })).some(t => t.name === 'more')); assert.equal(space.info('Café Ą😀').rev, rev);
    assert.ok(sent.some(([n, m]) => n === 'Offer' && m.type === 'doc' && m.by === 'backup'), 'whoever has it open sees it');
    assert.deepEqual((await space.backup.back(id)).back, []);
  },
  async 'backup.back.lost, backup.back.tables: all of it on an empty server'() {
    const a = await full(), { id } = await a.space.backup.make(), b = server({ copies: a.copies }), r = await b.space.backup.back(id);
    assert.deepEqual(r.failed, []); assert.equal(r.same.length, 0);
    for (const d of a.space.all()) assert.equal(script(b.space, d.name), script(a.space, d.name), d.name);
    const v = b.space.versions('Offer').find(v => v.label === 'As sent'); assert.equal(b.space.version('Offer', v.rev), 'heading("Offer, sent")\n');
    assert.equal(b.space.draft('Offer').text, 'heading("Waits")\n'); assert.equal(b.space.answerDraft('Offer', { keep: true }).kept, true);
    assert.equal(text(b.space.originals.get('Offer', 'asha', 'pdf')), text(PDF)); assert.equal(b.space.originals.may('Offer').tolerance, 3);
    assert.deepEqual(b.tables.ask('SELECT * FROM sales'), a.tables.ask('SELECT * FROM sales')); assert.equal(b.space.query('Sums').rows, 1);
    // A table that differs is replaced, with one step back.
    await b.space.table({ does: 'add', name: 'sales', csv: 'city\nRiga\n' }); assert.deepEqual((await b.space.backup.back(id)).back.filter(x => x.kind === 'table'), [{ kind: 'table', name: 'sales' }]);
    assert.equal(b.tables.known('sales').rows, 2); await b.space.table({ does: 'undo', name: 'sales' }); assert.equal(b.tables.known('sales').rows, 3);
  },
  async 'backup.holds, backup.back.lost, backup.back.same: fonts, components and who is asked'() {
    const a = await more(), { id } = await a.space.backup.make(), b = server({ copies: a.copies }), { list, m } = await files(a.space, id);
    assert.deepEqual(list.fonts.map(f => [f.name, f.bold, f.italic]).sort(), [['Garden', false, false], ['Garden', true, false]]); assert.ok(m.has('fonts/Garden.ttf') && m.has('fonts/Garden Bold.ttf'));
    assert.deepEqual(list.documents.filter(d => d.ask === false).map(d => d.name), ['Kit']);
    const r = await b.space.backup.back(id); assert.deepEqual(r.failed, []); assert.equal(r.back.filter(x => x.kind === 'font').length, 2);
    for (const bold of [true, false]) { const f = s => Buffer.from(s.space.fontFile(s.space.fonts().find(f => f.bold === bold).id)); assert.ok(f(a).equals(f(b)), `bold: ${bold}`); }
    assert.deepEqual(['Kit', 'A page'].map(n => b.space.info(n).ask), [false, undefined]); assert.deepEqual(b.space.porting.kept('Kit'), a.space.porting.kept('Kit'));
    b.space.look(); assert.deepEqual(b.space.all().filter(d => d.stops).map(d => d.name), [], 'a page finds the components it uses, in whatever order they came');
    assert.deepEqual((await b.space.backup.back(id)).back, [], 'nothing twice');
    // Another font of the same name and style is replaced by the one in the copy.
    b.space.addFont(FONT('mono-regular'), 'Garden'); assert.deepEqual((await b.space.backup.back(id)).back.map(x => x.kind), ['font']); assert.equal(b.space.fonts().length, 2);
  },
  async 'backup.back.some: one document alone'() {
    const { space } = await full(), { id } = await space.backup.make();
    space.remove('Offer'); space.remove('Plan: a*b?'); await space.table({ does: 'remove', name: 'sales' });
    assert.deepEqual((await space.backup.back(id, 'Offer')).back, [{ kind: 'document', name: 'Offer' }]);
    assert.equal(space.info('Plan: a*b?'), null); assert.equal((await space.tables({ does: 'list' })).length, 0);
    await assert.rejects(space.backup.back(id, 'Nothing'), /has no document/);
  },
  async 'backup.checked, backup.back.rest: a damaged part is named, all others come back'() {
    const a = await full(), { id } = await a.space.backup.make(), bad = (await a.copies.get(id)).list.files['documents/Offer.lua'].sum;
    await assert.rejects(a.copies.put(bad, new Uint8Array([1])), /isn’t what its sum says/);
    a.copies.store.put('part:' + bad, new TextEncoder().encode('something else'));
    const b = server({ copies: a.copies }), r = await b.space.backup.back(id);
    assert.deepEqual(r.failed, [{ kind: 'document', name: 'Offer', why: 'this part is damaged' }]); assert.equal(b.space.info('Offer'), null, 'nothing half made'); assert.equal(r.back.filter(x => x.kind === 'document').length, 2);
    a.copies.store.delete('part:' + bad); assert.match((await server({ copies: a.copies }).space.backup.back(id, 'Offer')).failed[0].why, /is missing/);
    // One that is there stays as it is.
    await a.space.backup.back(id); assert.equal(script(a.space, 'Offer'), 'heading("Offer, new")\n');
  },
  // spec: base.zip
  async 'backup.file.in: the file on a new server, and files that aren’t right'() {
    const a = await full(), file = await a.space.backup.file((await a.space.backup.make()).id), b = server(), c = await b.space.backup.take(file);
    assert.equal(c.by, 'file'); assert.deepEqual((await b.space.backup.back(c.id)).failed, []); assert.equal(script(b.space, 'Offer'), script(a.space, 'Offer'));
    assert.equal((await b.space.backup.take(file)).same, true);
    const parts = await unzip(file), with_ = f => zip(parts.map(f).filter(Boolean)), no = (z, why) => assert.rejects(server().space.backup.take(z), why);
    await no(with_(p => p[0] === 'documents/Offer.lua' ? null : p), /Offer\.lua is missing/); await no(with_(p => p[0] === 'documents/Offer.lua' ? [p[0], 'x'] : p), /changed or damaged/);
    await no(with_(p => p[0] === 'backup.json' ? [p[0], text(p[1]).replace('"version": 1', '"version": 2')] : p), /newer Lilavati/); await no(new Uint8Array(100), /isn’t a backup: /); await no(with_(p => p[0] === 'backup.json' ? [p[0], '{"lilavati":"backup","version":1,"files":{}}'] : p), /isn’t a backup of/); await no(zip([['a.txt', 'a']]), /isn’t a backup/);
    // Cut or changed anywhere it is refused, or it is whole. It never comes in half.
    for (let i = 0; i < 120; i++) { const z = file.slice(); if (i % 2) z[(i * 7919) % z.length] ^= 0x55; const s = server(), r = await s.space.backup.take(i % 2 ? z : z.subarray(0, (i * 104729) % z.length)).catch(() => null); if (r) assert.deepEqual((await s.space.backup.back(r.id)).failed, []); else assert.equal(s.copies.list().length, 0); }
  },
  async 'backup.file.big: large old PDFs stay out of the file, and it says so'() {
    const { space } = server(); write(space, 'Big', 'text("x")\n');
    for (let i = 0; i < 6; i++) { const b = new Uint8Array(11e6); b.set(PDF); b[50] = i; space.originals.put('Big', 'p' + i, 'pdf', b); }
    const { m, list } = await files(space); assert.match(list.left_out, /^6 PDFs/); assert.equal(m.size, 2); assert.ok(list.documents[0].originals.every(o => !o.pdf));
    assert.equal((await server().space.backup.take(await space.backup.file())).documents, 1);
    space.originals.put('Big', 'p0', 'payload', '{}'); assert.equal((await files(space)).list.documents[0].originals.find(o => o.name === 'p0').payload, 'originals/Big/p0.json', 'the data stays');
  },
  async 'backup.claude: Claude lists and makes, and has no way to bring back'() {
    const { space } = await full(), use = async a => (await space.mcp({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'backups', arguments: a } }, 's')).result.content[0].text;
    assert.equal(JSON.parse(await use({ do: 'make' })).by, 'Claude'); assert.equal(JSON.parse(await use({})).copies.length, 1);
    write(space, 'Offer', 'heading("Now")\n'); await use({ do: 'back', id: (await space.backup.all()).copies[0].id }); assert.equal(script(space, 'Offer'), 'heading("Now")\n');
  },
};
await suite('Backup', checks, only);
process.exit(process.exitCode);
