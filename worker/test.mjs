// spec: sharing.same
// Several people and Claude change one document at the same time, over slow and
// breaking connections. In the end all must see the same, with nothing lost.
//   node worker/test.mjs dist/lilavati.wasm [rounds]
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fromWasm } from '../web/engine.js';
import { together } from '../web/together.js';
import { Space } from './space.js';

// Without a build for the web: `native`, the engine of this computer.
const own = process.argv[2] === 'native' && (await import('../tests/native.mjs')).fromWasm, bytes = own ? null : await readFile(process.argv[2]), engine = () => own ? own() : fromWasm(bytes);
globalThis.Response ??= class {};
let seed = 5, twice = 0;
const dice = n => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return (seed >>> 8) % n; };
const real = setTimeout, wait = ms => new Promise(r => real(r, ms));
const rest = wait;
// Hours go by in seconds.
const realTimeout = setTimeout;
globalThis.setTimeout = (f, ms = 0, ...a) => realTimeout(f, ms / 20, ...a);

for (let round = 0; round < +(process.argv[3] ?? 12); round++) {
  const kept = new Map(), sockets = new Set();
  const store = { get: k => kept.get(k) ?? null, put: (k, v) => kept.set(k, v), delete: k => kept.delete(k), list: p => [...kept.keys()].filter(k => k.startsWith(p)) };
  const server = await engine();
  const fresh = () => new Space(server, store, (n, m) => { for (const s of sockets) s.down(m); }, async () => ({}));
  let space = fresh();
  globalThis.WebSocket = class {
    readyState = 0;
    constructor() {
      realTimeout(() => { if (this.readyState === 3) return; this.readyState = 1; sockets.add(this); this.down(space.hello('Plan', 'edit')); }, dice(10));
    }
    // Messages stay in order, each with a delay of its own.
    queue = Promise.resolve();
    down(m) { const s = JSON.stringify(m), d = dice(12); this.queue = this.queue.then(() => new Promise(r => realTimeout(r, d))).then(() => { if (this.readyState === 1) this.onmessage({ data: s }); }); }
    up = Promise.resolve();
    send(s) { const d = dice(12); this.up = this.up.then(() => new Promise(r => realTimeout(r, d))).then(() => { if (this.readyState !== 1) return; const r = space.edit('Plan', JSON.parse(s)); if (r) this.down(r); }); }
    close() { if (this.readyState === 3) return; this.readyState = 3; sockets.delete(this); realTimeout(() => this.onclose?.(), 1); }
  };
  const claude = async (name, args) => (await space.mcp({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }, 's')).result;
  await claude('open', { name: 'Plan' });
  space.asks('Plan', false);
  await claude('write_script', { script: 'text("start")\ntext("middle")\ntext("end")\n' });
  const people = [];
  for (let i = 0; i < 3; i++) {
    const E = await engine(), p = { E, said: [], ws: null };
    const Socket = globalThis.WebSocket;
    globalThis.WebSocket = class extends Socket { constructor(a) { super(a); p.ws = this; } };
    await new Promise(ok => { p.live = together({ E, address: '', start: m => { E.text('@resume', m.text); ok(); }, update: () => {}, busy: () => dice(6) === 0, say: s => p.said.push(s), status: () => {} }); });
    globalThis.WebSocket = Socket;
    people.push(p);
  }
  const texts = [];
  for (let step = 0; step < 40; step++) {
    const who = dice(4), t = `${round}-${step}`;
    if (who === 3) {
      if (dice(5) === 0) space = fresh();
      const lines = space.store.get('version:Plan:' + space.info('Plan').rev).split('\n'), near = lines[dice(lines.length - 1)];
      assert.ok(!(await claude('edit_script', { edits: [{ old: near + '\n', new: `${near}\ntext("${t}")\n` }] })).isError);
      texts.push(t);
    } else {
      const p = people[who], lines = p.E.text('@save').split('\n');
      if (dice(3)) { lines.splice(dice(lines.length), 0, `text("${t}")`); texts.push(t); } else { const at = dice(lines.length); if (lines[at].endsWith('")')) lines[at] = lines[at].replace('")', `", { size = ${10 + dice(9)} })`); }
      p.E.text('@write', lines.join('\n'));
      p.live.touch();
      if (dice(12) === 0) p.ws.close();
    }
    await wait(dice(14));
  }
  for (let i = 0; i < 200; i++) { await rest(30); const s = store.get('doc:Plan'); if (people.every(p => p.E.text('@save') === space.E.text('@save'))) { await rest(150); if (store.get('doc:Plan') === s) break; } }
  const end = space.E.text('@save');
  assert.equal(space.E.call('@state').mistake, null, end);
  const there = space.E.call('list').nodes.map(n => n.text);
  // Nothing may be lost. When two change and move the same line at once, it can
  // stand there twice, which people see and settle.
  assert.deepEqual(['start', 'middle', 'end', ...texts].filter(t => !there.includes(t)), [], `round ${round}: everything is there`);
  twice += there.length - new Set(there).size;
  for (const [i, p] of people.entries()) assert.equal(p.E.text('@save'), end, `round ${round}, person ${i} sees the same. ${p.said}`);
  for (const p of people) p.live.leave();
}
// Documents that use the components of another one, and only if it shares them.
{
  const kept = new Map(), sent = [];
  const store = { get: k => kept.get(k) ?? null, put: (k, v) => kept.set(k, v), delete: k => kept.delete(k), list: p => [...kept.keys()].filter(k => k.startsWith(p)) };
  let space = new Space(await engine(), store, (n, m) => sent.push([n, m]), async () => ({}));
  const claude = async (name, args) => (await space.mcp({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }, 's')).result;
  const write = async (name, script) => { await claude('open', { name }); return claude('write_script', { script }); };
  const kit = w => `library()\ncomponent("Tag", { t = "" }, function(p) return text("${w} " .. p.t) end)\n`;
  await write('Kit', kit('one'));
  await write('Private', 'text("secret")\n');
  const page = 'use("Kit")\nTag{ t = "here" }\n';
  let r = await write('Page', page);
  assert.ok(!r.isError, r.content?.[0].text);
  assert.match(space.files('Page', 'html')[0], /one here/);
  assert.deepEqual(space.hello('Page', 'edit').library.map(l => l.name), ['Kit']);
  sent.length = 0;
  await write('Kit', kit('two'));
  assert.ok(sent.some(([n, m]) => n === 'Page' && m.type === 'library' && m.text.includes('two')));
  assert.match(space.files('Page', 'html')[0], /two here/);
  // After a sleep nothing is in the engine any more.
  space = new Space(await engine(), store, (n, m) => sent.push([n, m]), async () => ({}));
  assert.match(space.files('Page', 'html')[0], /two here/);
  assert.match(space.ask('Page', { name: 'Private' }).why, /doesn't share/);
  assert.equal(space.ask('Page', { name: 'Private' }).text, undefined);
  r = await write('Page', 'use("Private")\n');
  assert.match(r.content[0].text, /doesn't share/);
}
// What Claude changes waits for a yes, unless it made the document in this chat.
{
  const kept = new Map(), sent = [];
  const store = { get: k => kept.get(k) ?? null, put: (k, v) => kept.set(k, v), delete: k => kept.delete(k), list: p => [...kept.keys()].filter(k => k.startsWith(p)) };
  let space = new Space(await engine(), store, (n, m) => sent.push([n, m]), async () => ({}));
  const as = chat => async (name, args = {}) => (await space.mcp({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }, chat)).result;
  const one = as('one'), two = as('two'), now = () => space.version('Plan', space.info('Plan').rev), said = r => r.content.map(c => c.text).join('\n');
  await one('open', { name: 'Plan' });
  await one('write_script', { script: 'text("a")\ntext("b")\n', note: 'first' });
  assert.match(now(), /"b"/, 'its own document is changed at once');
  assert.match(said(await two('open', { name: 'Plan' })), /waits until the person agrees/);
  let r = await two('edit_script', { edits: [{ old: 'text("b")', new: 'text("c")' }], note: 'b is c now' });
  assert.match(said(r), /-\s+2  text\("b"\)\n\+\s+2  text\("c"\)/);
  assert.match(now(), /"b"/, 'the document is as it was');
  assert.ok(sent.at(-1)[1].type === 'waiting' && sent.at(-1)[1].waiting.added === 1);
  assert.match(said(await two('read_script')), /"c"/, 'it goes on with its own text');
  await two('edit_script', { edits: [{ old: 'text("c")', new: 'text("c")\ntext("d")' }] });
  // Someone changes the first line meanwhile. Both end up in it. After a sleep too.
  space = new Space(await engine(), store, (n, m) => sent.push([n, m]), async () => ({}));
  assert.equal(space.edit('Plan', { rev: space.info('Plan').rev, text: now().replace('"a"', '"A"') }), null);
  assert.ok((await two('keep_changes')).isError, 'not without the words of the person');
  assert.equal(space.decide('Plan', { keep: true, time: 1 }).error, 'the changes are others by now. Look at them again');
  r = await two('keep_changes', { said: 'yes, please' });
  assert.ok(!r.isError, said(r));
  assert.match(now(), /"A"[^]*"c"[^]*"d"/);
  assert.equal(space.draft('Plan'), null);
  // The chat that made it has to ask too, now that a person has changed something.
  await one('open', { name: 'Plan' });
  await one('write_script', { script: 'text("gone")\n' });
  assert.match(now(), /"A"/);
  await one('drop_changes');
  assert.equal(said(await one('changes')), 'Nothing is waiting.');
  const all = space.versions('Plan');
  assert.deepEqual(all.map(v => v.by), ['Claude, agreed', 'person', 'Claude', 'new']);
  assert.equal(all[0].note, 'b is c now');
  assert.equal(all.at(-2).note, 'first');
  const c = space.compare('Plan', all[1].rev, all[0].rev);
  assert.deepEqual([c.added, c.removed], [2, 1]);
  assert.match(said(await one('history', { rev: all[0].rev })), /text\("d"\)/);
  space.mark('Plan', 2, 'as printed');
  await one('earlier', { rev: 2 });
  assert.match(said(await one('changes')), /as in version 2/);
  assert.ok(space.decide('Plan', { keep: true, time: space.draft('Plan').time }).kept);
  space.asks('Plan', false);
  for (let i = 0; i < 120; i++) await one('write_script', { script: `text("${i}")\n` });
  const later = space.versions('Plan');
  assert.ok(later.find(v => v.label === 'as printed').there && !later.find(v => v.rev === 3).there && later.length === 125, 'old ones go, the marked one stays');
  await space.rename('Plan', 'Plan B').catch(() => {});
  assert.equal(space.versions('Plan B').length, 125);
}
console.log(`all see the same, and nothing was lost. Lines there twice: ${twice}`);
process.exit(0);
