// Documents that stopped working, rule by rule: spec/health.md.
//   node tests/health.mjs dist/lilavati.wasm, or native
import assert from 'node:assert/strict';
import { suite } from './chrome.mjs';
import { database, server, start, write } from './kit.mjs';
import { kept } from '../worker/store.js';

const [where = 'dist/lilavati.wasm', ...only] = process.argv.slice(2);
await start(where);
const of = (space, n) => { const d = space.all().find(d => d.name === n); return d.stops ?? (d.unknown ? 'unknown' : 'fine'); };
const KIT = 'library()\ncomponent("Card2", { t = "" }, function(p) return text(p.t) end)\n', USES = 'use("Kit")\nCard2{ t = "a" }\n';

const checks = {
  // Kept here since it needs a database, as these do.
  'store.any: texts and bytes of any size, whatever is in them'() {
    const s = kept(database()[0]), big = new Uint8Array(3_200_001).map((_, i) => i * 7);
    for (const [k, v] of [['empty', ''], ['none', new Uint8Array(0)], ['words', 'ą😀\0\n'], ['bytes', big], ['long', 'ž'.repeat(1_600_001)], ["it's", 'x']]) { s.put(k, v); assert.deepEqual(s.get(k), v, k); }
    s.put('bytes', 'short'); assert.equal(s.get('bytes'), 'short', 'nothing of the longer one is left'); assert.equal(s.get('nothing'), null);
    s.put('a%', '1'); s.put('ab', '2'); assert.deepEqual(s.list('a%'), ['a%']); s.delete('a%'); assert.equal(s.get('a%'), null); assert.equal(s.get('ab'), '2');
  },
  async 'health.save, health.says, health.clears: the line and the reason, until it works'() {
    const { space } = server(); write(space, 'A', 'heading("x")\n'); assert.equal(of(space, 'A'), 'fine');
    write(space, 'A', 'heading("x")\nnothing("y")\n'); assert.equal(of(space, 'A').line, 2); assert.match(of(space, 'A').what, /nothing/);
    const said = JSON.parse((await space.mcp({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'documents', arguments: {} } }, 's')).result.content[0].text);
    assert.equal(said.documents[0].stops.line, 2);
    write(space, 'A', 'heading("x")\n'); assert.equal(of(space, 'A'), 'fine');
  },
  async 'health.others: a component or a query that others use, also through a third'() {
    const { space } = server(); write(space, 'Kit', KIT); write(space, 'Page', USES); write(space, 'Middle', 'library()\nuse("Kit")\n'); write(space, 'Far', 'use("Middle")\nCard2{ t = "b" }\n'); write(space, 'Alone', 'text("a")\n');
    space.look(); assert.equal(of(space, 'Page'), 'fine');
    write(space, 'Kit', KIT.replace('Card2', 'Card3')); assert.deepEqual(['Page', 'Far', 'Alone'].map(n => of(space, n)), ['unknown', 'unknown', 'fine']);
    space.look(); assert.match(of(space, 'Page').what, /Card2/);
    write(space, 'Kit', KIT); space.look(); assert.equal(of(space, 'Page'), 'fine');
    await space.table({ does: 'put', name: 'sales', csv: 'n\n1\n' }); await space.ask_as('Q', { sql: 'SELECT n FROM sales', documents: ['Asks'] }); write(space, 'Asks', 'data("s", { query = "Q" })\ntext(sum(s.n))\n'); assert.equal(of(space, 'Asks'), 'fine');
    await space.table({ does: 'remove', name: 'sales' }); space.look(); assert.match(of(space, 'Asks').what, /sales/);
  },
  async 'health.engine: another build of the server looks again'() {
    const a = server(); write(a.space, 'A', 'text("a")\n'); const b = server({ store: a.store, build: 'two' }); assert.equal(of(b.space, 'A'), 'unknown'); b.space.look(); assert.equal(of(b.space, 'A'), 'fine');
  },
  async 'health.quiet, health.waiting: nobody notices that it looked'() {
    const a = server(); for (const n of ['A', 'B', 'C']) write(a.space, n, `text("${n}")\n`);
    a.space.store.put('draft:A', JSON.stringify({ text: 'nothing()\n', base: a.space.info('A').rev, time: 1 }));
    const b = server({ store: a.store, build: 'two' }), rest = () => JSON.stringify([...b.store.m].filter(([k]) => !k.startsWith('health:'))), was = rest();
    b.space.look(); assert.equal(rest(), was); assert.deepEqual(b.sent, []); assert.equal(of(b.space, 'A'), 'fine', 'what waits doesn’t count');
  },
  async 'health.budget: a little at a time, and what is unknown says so'() {
    const a = server(); for (let i = 0; i < 30; i++) write(a.space, `D${i}`, 'for i = 1, 40 do text("a" .. i) end\n');
    const b = server({ store: a.store, build: 'two' }), r = b.space.look({ ms: 0 }); assert.equal(r.left, 29, 'one at least'); assert.equal(b.space.all().filter(d => d.unknown).length, 29);
    let n = 0; while (b.space.look({ ms: 5 }).left) n++; assert.ok(n < 30); assert.equal(b.space.all().filter(d => d.unknown).length, 0);
  },
};
await suite('Documents that stopped', checks, only);
process.exit(process.exitCode);
