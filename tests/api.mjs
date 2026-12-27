// The HTTP interface against its own description: every answer has a status and
// a shape that openapi.json tells of.
//   node tests/api.mjs dist/lilavati.wasm
import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { sleep, suite } from './chrome.mjs';
import { wrong } from './schema.mjs';

const KEY = 'a-test-key-of-many-letters', port = 20000 + process.pid % 2000, home = `http://127.0.0.1:${port}`;
const child = spawn(process.execPath, ['worker/local.mjs', process.argv[2] ?? 'dist/lilavati.wasm'], { env: { ...process.env, KEY, PORT: port }, stdio: 'inherit' });
for (let i = 0; ; i++) { try { await fetch(home); break; } catch { if (i > 100) throw new Error('the server does not start'); await sleep(50); } }
const spec = await (await fetch(home + '/openapi.json')).json(), met = new Set();
/** Asks, and holds the answer against the description. */
async function ask(method, path, body, { key = KEY, type = 'application/json' } = {}) {
  const r = await fetch(home + path, { method, body: body === undefined ? undefined : typeof body === 'string' || body instanceof Uint8Array ? body : JSON.stringify(body), headers: { ...key && { authorization: 'Bearer ' + key }, 'content-type': type } });
  const parts = path.split('/'), at = Object.keys(spec.paths).sort((a, b) => a.split('{').length - b.split('{').length).find(p => { const q = p.split('/'); return q.length === parts.length && q.every((x, i) => x.startsWith('{') || x === parts[i]); });
  const said = spec.paths[at]?.[method.toLowerCase()];
  const kind = (r.headers.get('content-type') ?? '').split(';')[0], got = kind === 'application/json' ? await r.json() : /pdf|zip/.test(kind) ? Buffer.from(await r.arrayBuffer()) : await r.text();
  if (said) {
    met.add(said.operationId);
    const of = said.responses[r.status] ?? (r.status === 400 || r.status === 401 ? { content: { 'application/json': { schema: { $ref: '#/components/schemas/Problem' } } } } : null);
    assert.ok(of, `${method} ${at} gave ${r.status}, which isn't described: ${JSON.stringify(got).slice(0, 200)}`);
    assert.ok(of.content[kind], `${method} ${at} gave ${kind}`);
    if (kind === 'application/json') assert.deepEqual(wrong(got, of.content[kind].schema, spec), []);
  }
  return { status: r.status, kind, got };
}
const SCRIPT = `local color = setting("color", "#1d7a66", { label = "Color" })
page{ size = "A4" }
sample{ name = "Sample Person", scores = { { skill = "Order", v = 4 } } }
heading("Report for " .. payload.name, { color = color })
for _, s in ipairs(payload.scores) do text(s.skill .. ": " .. s.v) end
`;
const lua = { type: 'text/x-lua' };

const checks = {
  // spec: server.described
  async 'the description is OpenAPI 3.1 whose references lead somewhere'() {
    assert.match(spec.openapi, /^3\.1\./);
    const walk = o => { if (o && typeof o === 'object') { if (o.$ref) assert.ok(o.$ref.slice(2).split('/').reduce((x, k) => x?.[k], spec), o.$ref); Object.values(o).forEach(walk); } };
    walk(spec);
    const ids = Object.values(spec.paths).flatMap(p => Object.values(p)).map(o => o.operationId).filter(Boolean);
    assert.equal(new Set(ids).size, ids.length);
    for (const [p, o] of Object.entries(spec.paths)) for (const v of p.matchAll(/\{(\w+)\}/g)) assert.ok([...o.parameters].some(x => x.name === v[1]), `${p} doesn't tell of ${v[1]}`);
  },
  // spec: server.key
  async 'without the key there is nothing'() {
    for (const key of [null, 'wrong', KEY.slice(1)]) assert.equal((await ask('GET', '/api/documents', undefined, { key })).status, 401);
  },
  async 'a document is saved, described, and filled with the data of others'() {
    assert.deepEqual((await ask('PUT', '/api/documents/Score%20report', SCRIPT, lua)).got, { name: 'Score report', pages: 1 });
    assert.equal((await ask('GET', '/api/documents')).got[0].name, 'Score report');
    const d = (await ask('GET', '/api/documents/Score%20report')).got;
    assert.equal(d.payload.name, 'Sample Person');
    assert.equal(d.settings[0].name, 'color');
    const { got } = await ask('POST', '/api/documents/Score%20report/html', { payload: { name: 'Rasa Upytė', scores: [{ skill: 'Listening', v: 9 }] }, settings: { color: '#aa3300' } });
    assert.match(got, /Rasa Upytė/); assert.match(got, /Listening: 9/); assert.match(got, /#aa3300/i); assert.doesNotMatch(got, /Sample Person/);
    // The document itself is as it was.
    const own = (await ask('GET', '/api/documents/Score%20report/html')).got;
    assert.match(own, /Sample Person/); assert.doesNotMatch(own, /Rasa|#aa3300/);
    assert.equal((await ask('GET', '/api/documents/Score%20report/lua')).got, SCRIPT);
    const pdf = await ask('POST', '/api/documents/Score%20report/pdf', { payload: { name: 'Jonas', scores: [] } });
    assert.equal(pdf.got.subarray(0, 5).toString(), '%PDF-');
  },
  // spec: documents.apart
  async 'a hundred reports from one document don’t mix'() {
    const all = await Promise.all(Array.from({ length: 100 }, (_, i) => ask('POST', '/api/documents/Score%20report/html', { payload: { name: `Person no ${i}.`, scores: [] } })));
    all.forEach((r, i) => assert.deepEqual([...r.got.matchAll(/Person no (\d+)\./g)].map(m => +m[1]).filter(n => n !== i), []));
  },
  // spec: documents.mistakes
  async 'mistakes are told, and nothing is saved'() {
    const r = await ask('PUT', '/api/documents/Score%20report', 'heading("a")\nnothing()\n', lua);
    assert.equal(r.status, 422); assert.equal(r.got.line, 2);
    assert.equal((await ask('GET', '/api/documents/Score%20report/lua')).got, SCRIPT);
    assert.equal((await ask('POST', '/api/documents/Score%20report/pdf', { payload: { name: 'x', scores: [{ skill: { a: 1 } }] } })).status, 422);
    assert.equal((await ask('POST', '/api/documents/Score%20report/pdf', { settings: { nope: 1 } })).status, 422);
    assert.equal((await ask('POST', '/api/documents/Score%20report/pdf', '{"payload":')).status, 400);
    assert.equal((await ask('GET', '/api/documents/Nobody')).status, 404);
    assert.equal((await ask('GET', '/api/documents/Score%20report/docx')).status, 404);
    assert.equal((await ask('GET', '/api/else')).status, 404);
  },
  async 'from a script to a PDF without keeping anything'() {
    const r = await ask('POST', '/api/render/pdf', { script: SCRIPT, payload: { name: 'Once', scores: [] } });
    assert.equal(r.got.subarray(0, 5).toString(), '%PDF-');
    assert.equal((await ask('POST', '/api/render/html', { script: 'text("' })).status, 422);
    assert.equal((await ask('GET', '/api/documents')).got.length, 1);
  },
  async 'tables and queries'() {
    const put = await ask('PUT', '/api/tables/sales', 'city,amount\nVilnius,10\nKaunas,5\n', { type: 'text/csv' });
    assert.deepEqual(put.got, { name: 'sales', rows: 2, columns: ['city', 'amount'] });
    assert.equal((await ask('PUT', '/api/tables/bad name', 'a\n1', { type: 'text/csv' })).status, 422);
    assert.equal((await ask('POST', '/api/tables/sales', 'amount,city\n7,Alytus\n', { type: 'text/csv' })).got.rows, 3);
    assert.equal((await ask('POST', '/api/tables/sales', 'town\nAlytus\n', { type: 'text/csv' })).status, 422);
    assert.equal((await ask('GET', '/api/tables')).got[0].rows, 3);
    assert.equal((await ask('PUT', '/api/queries/Total', { sql: 'select sum(amount) as total from sales', documents: ['*'] })).got.rows, 1);
    assert.match((await ask('PUT', '/api/queries/Total', { sql: 'delete from sales' })).got.error, /SELECT/);
    assert.equal((await ask('GET', '/api/queries')).got.length, 1);
    assert.equal((await ask('DELETE', '/api/queries/Total')).status, 200);
    assert.equal((await ask('DELETE', '/api/tables/sales')).status, 200);
    assert.equal((await ask('DELETE', '/api/tables/sales')).status, 422);
  },
  // spec: documents.versions
  async 'fonts, and what happened to a document'() {
    const file = readFileSync(new URL('../crates/core/fonts/serif-bold.ttf', import.meta.url));
    const put = await ask('PUT', '/api/fonts/Garden', file, { type: 'font/ttf' });
    assert.deepEqual([put.got.name, put.got.bold, put.got.italic], ['Garden', true, false]);
    assert.equal((await ask('PUT', '/api/fonts/Bad', 'no font', { type: 'font/ttf' })).status, 422);
    assert.equal((await ask('GET', '/api/fonts')).got.length, 1);
    assert.equal((await ask('DELETE', '/api/fonts/Garden')).status, 200);
    assert.equal((await ask('DELETE', '/api/fonts/Garden')).status, 422);
    await ask('PUT', '/api/documents/Twice', 'text("one")', lua); await ask('PUT', '/api/documents/Twice', 'text("two")', lua);
    const v = (await ask('GET', '/api/documents/Twice/versions')).got;
    assert.ok(v.length >= 2 && v[0].there, JSON.stringify(v));
    assert.equal((await ask('GET', '/api/documents/Nothing/versions')).status, 404);
    await ask('DELETE', '/api/documents/Twice');
  },
  // spec: documents.apart
  async 'many people at once, and one whose data is wrong doesn’t stop them'() {
    const payloads = [...Array.from({ length: 12 }, (_, i) => ({ name: 'Ona', id: i, scores: [] })), { name: 'Bad', id: 99, scores: [{ skill: { a: 1 } }] }];
    const r = await ask('POST', '/api/documents/Score%20report/many', { payloads, name: '{name}-{id}' }), z = r.got.toString('latin1');
    assert.equal(r.kind, 'application/zip');
    assert.equal(z.match(/%PDF-/g).length, 12); assert.match(z, /Ona-11\.pdf/); assert.match(z, /mistakes\.json[^]*"name": "Bad-99"/);
    assert.equal((await ask('POST', '/api/documents/Score%20report/many', { payloads: [] })).status, 400);
    assert.equal((await ask('GET', '/api/documents/Score%20report/lua')).got, SCRIPT);
  },
  // spec: compare.many
  async 'old PDFs of another system stand beside the document, for programs and for Claude'() {
    const from = f => readFileSync(new URL(`migrate/feedback/${f}`, import.meta.url)), at = '/api/documents/Feedback', people = ['rita', 'tom', 'ugne'], claude = async (name, args = {}) => { const r = await (await fetch(`${home}/${KEY}/mcp`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }), headers: { 'mcp-session-id': 'moving' } })).json(); return r.result.content[0].text; };
    await ask('PUT', at, from('report.lua').toString(), lua);
    for (const p of people) { assert.equal((await ask('PUT', `${at}/originals/${p}/pdf`, from(`old/${p}.pdf`), { type: 'application/pdf' })).got.name, p); await ask('PUT', `${at}/originals/${p}/payload`, from(`people/${p}.json`).toString()); }
    assert.equal((await ask('PUT', `${at}/originals/no/pdf`, 'no pdf', { type: 'application/pdf' })).status, 422);
    assert.deepEqual((await ask('GET', `${at}/originals`)).got.originals.map(o => o.is), ['waiting', 'waiting', 'waiting']);
    const all = (await ask('POST', `${at}/originals`)).got;
    assert.deepEqual([all.left, ...all.originals.map(o => `${o.name} ${o.is}`)], [0, 'rita same', 'tom same', 'ugne same'], JSON.stringify(all));
    // A change makes them unknown again, and what it broke is told with its place.
    const lines = from('report.lua').toString(), worse = lines.replace('margin = { 68,', 'margin = { 80,');
    assert.notEqual(worse, lines, 'the script has a margin'); await ask('PUT', at, worse, lua);
    assert.equal((await ask('GET', `${at}/originals`)).got.originals[0].is, 'waiting');
    await claude('open', { name: 'Feedback' });
    const seen = JSON.parse(await claude('compare'));
    assert.ok(seen.originals.every(o => o.is === 'different' || o.is === 'close'), JSON.stringify(seen));
    assert.match(await claude('compare', { name: 'rita' }), /^(different|close): .*% in place[^]*(lower|stands at)/);
    assert.match(await claude('compare', { name: 'nobody' }), /There are: rita, tom, ugne/);
    assert.match(await claude('compare', { do: 'payload', name: 'tom' }), /^\{/);
    assert.match(await claude('compare', { name: 'tom', page: 1 }), /no picture of page 1/);
    // What Claude suggests is compared before anybody agreed to it.
    await claude('write_script', { script: lines }); assert.match(await claude('changes'), /margin/);
    assert.ok(JSON.parse(await claude('compare')).originals.every(o => o.is === 'same'));
    assert.equal((await ask('POST', `${at}/originals/rita`)).got.is === 'same', false, 'the document itself is still as it was');
    await claude('keep_changes', { said: 'yes' });
    assert.equal((await ask('POST', `${at}/originals/rita`)).got.is, 'same');
    // What may differ in all.
    assert.equal((await ask('PUT', `${at}/originals`, { tolerance: 40, ignore: ['Rita*'] })).got.tolerance, 40);
    assert.equal((await ask('DELETE', `${at}/originals/tom`)).got.name, 'tom');
    assert.equal((await ask('POST', `${at}/originals/tom`)).status, 404);
    await claude('remove_document', { name: 'Feedback' }); await ask('PUT', at, SCRIPT, lua);
    assert.deepEqual((await ask('GET', `${at}/originals`)).got.originals, [], 'they went with their document');
  },
  // spec: port.library
  async 'texts of another system'() {
    const files = { 'en.json': JSON.stringify([{ skill: 'Order', results: [{ score: 'low', text: 'Hello [Name], begin with one drawer.' }] }]), 'lt.json': JSON.stringify([{ skill: 'Order', results: [{ score: 'low', text: 'Sveiki, [Name], pradėkite nuo vieno stalčiaus.' }] }]) };
    const guess = (await ask('POST', '/api/narrative', { files })).got;
    assert.deepEqual(guess.languages, ['en', 'lt']); assert.ok(guess.notes.some(n => n.includes('[Name]')), guess.notes.join());
    const sure = (await ask('POST', '/api/narrative', { files, rules: { ...guess.rules, values: { score: { low: '1-3' } }, names: { '[Name]': 'name' } } })).got;
    assert.equal(sure.csv, 'skill,score,en,lt\nOrder,1-3,"Hello {name}, begin with one drawer.","Sveiki, {name}, pradėkite nuo vieno stalčiaus."\n');
    assert.equal((await ask('POST', '/api/narrative', { files, rules: { take: 'nowhere/*' } })).status, 422);
  },
  async 'backup.programs: everything as one file'() {
    const { got, kind } = await ask('GET', '/api/backup'); assert.equal(kind, 'application/zip'); assert.equal(got.subarray(0, 2).toString(), 'PK');
  },
  // spec: server.described
  async 'every operation was tried'() { assert.deepEqual(Object.values(spec.paths).flatMap(p => Object.values(p)).map(o => o.operationId).filter(o => o && !met.has(o)), []); },
};
await suite('HTTP and its description', checks, process.argv.slice(3));
child.kill();
process.exit(process.exitCode);
