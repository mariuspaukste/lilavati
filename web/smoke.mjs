// Runs the built WASM the way the page does. Usage: node web/smoke.mjs dist/lilavati.wasm
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fromWasm } from './engine.js';

globalThis.Response ??= class {};
const E = await fromWasm(await readFile(process.argv[2]));
E.input(6, 800, 600, 1);
E.text('@load', await readFile(new URL('sample.lua', import.meta.url), 'utf8'));
const s = E.call('@state');
assert.equal(s.title, 'Sales report');
assert.ok(s.total > 10);
let l = E.paint(0);
assert.equal(l.u[0], 1);
assert.equal(l.u.at(-1), 0);
assert.ok(l.u.length > 800, `only ${l.u.length} words`);

// Edit, undo, save, load. Only a document without a script is changed by hand.
assert.throws(() => E.call('add', { kind: 'rect' }), /script/);
E.text('@load', E.text('@flat'));
const id = E.call('add', { kind: 'text', x: 10, y: 10, text: 'Ačiū {{ 1 + 1 }}' });
E.input(0, 15, 20, 0); E.input(1, 60, 60, 0); E.input(2, 60, 60, 0);
assert.notEqual(E.call('get', { id }).x, 10);
E.call('undo');
assert.equal(E.call('get', { id }).x, 10);
const saved = E.text('@save');
E.text('@load', saved);
assert.equal(E.text('@save'), saved);
const packed = E.bytes('@pack').slice();
assert.ok(packed.length < saved.length / 2, `packed ${packed.length} of ${saved.length}`);
E.text('@unpack', packed);
assert.equal(E.text('@save'), saved);
packed[40] ^= 1;
assert.throws(() => E.text('@unpack', packed), /damaged/);

// Runaway and deeply nested scripts must fail cleanly, not break the engine.
for (const bad of ['while true do end', 'local function f() return f() + 1 end f()', 'return ' + '('.repeat(5000), 'local t = {} t.t = t doc.rect(t)', 'x = ("a"):rep(1e12)', 'x = ("a"):rep(4294967298)',
  'local f = function(x) return x end for i = 1, 90 do local g = f f = function(x) return g(x) end end local function r(n) return f(n) + r(n + 1) end r(1)',
  'local function f() return xpcall(f, f) end while true do f() end', 'local s = "return load(...)(...)" while true do load(s)(s) end', 'local function f() return load(f) end while true do f() end', 'local t = setmetatable({}, {}) getmetatable(t).__newindex = t while true do t.x = 1 end'])
  assert.throws(() => E.text('@lua', bad), Error, bad);
assert.equal(E.text('@save'), saved);

// Sizes are 32 bits here, unlike in the native tests.
assert.equal(E.text('@lua', 'local t = {1, 2} t[4294967297] = 9 return t[1] .. " " .. t[4294967297] .. " " .. #t').trim(), '1 9 2');
E.text('@load', saved);

const pdf = E.bytes('@pdf');
const n = new DataView(pdf.buffer, pdf.byteOffset).getUint32(0, true);
assert.equal(Buffer.from(pdf.subarray(4 + n, 9 + n)).toString(), '%PDF-');
for (let i = 0; i < 6; i++) assert.ok(E.bytes('@font', '' + i).length > 10000);

const t = performance.now();
E.text('@lua', 'for i = 1, 10000 do doc.rect{ x = i % 100 * 7, y = i // 100 * 11, w = 6, h = 9 } end');
const made = performance.now();
for (let i = 0; i < 50; i++) { E.input(4, i % 2 ? 1 : -1, 0); E.paint(0); }
console.log(`ok: 10,000 elements by script in ${(made - t).toFixed(0)} ms, full repaint list in ${((performance.now() - made) / 50).toFixed(2)} ms`);

// Every example opens, draws, prints, and rearranges for a phone and back.
for (const f of ['script', 'talent', 'insights', 'offer', 'studio', 'pulse', 'languages', 'invoice', 'finance', 'operations', 'website', 'template', 'project', 'explorer', 'loan', 'certificate', 'shop', 'letters', 'inspection', 'slides', 'branches', 'lesson', 'assessment', 'feedback360', 'factsheet', 'motivation', 'leadership', 'workstyle']) {
  E.text('@load', await readFile(new URL(`examples/${f}.lua`, import.meta.url), 'utf8'));
  const before = E.text('@save');
  E.input(6, 390, 800, 1);
  E.input(8, 1);
  assert.ok(E.call('@state').page.w <= 390 || E.call('@state').page.fixed, f);
  assert.ok(E.paint(0).u.length > 100, f);
  E.input(8, 0);
  assert.equal(E.text('@save'), before, f);
  assert.ok(E.bytes('@pdf').length > 10000, f);
  assert.match(E.text('@html'), /^<!DOCTYPE html>[^]*<text [^]*<\/html>\n$/, f);
}

// A script, its mistakes, its settings, and two versions of it.
const script = 'local c = setting("color", "#257de0")\nheading("Hi")\ntext("One", { color = c })\n';
assert.equal(E.call('@write', script), null);
assert.equal(E.text('@save'), script);
assert.equal(E.call('@write', script + 'nothing()\n').line, 4);
assert.equal(E.call('list').nodes.length, 2);
E.text('@write', script);
E.text('@customize', JSON.stringify({ name: 'color', value: '#112233' }));
assert.ok(E.text('@save').startsWith('customized{ color = "#112233" }\n'));
assert.equal(E.call('get', { id: E.call('list').nodes[1].id }).fill, '#112233');
assert.deepEqual(E.call('@join', { base: script, theirs: script + 'text("Two")\n' }), []);
assert.equal(E.call('list').nodes.length, 3);
const mcp = m => JSON.parse(E.text('@mcp', JSON.stringify({ jsonrpc: '2.0', id: 1, ...m })) || 'null');
assert.ok(mcp({ method: 'tools/list' }).result.tools.length > 5);
assert.equal(mcp({ method: 'tools/call', params: { name: 'edit_script', arguments: { edits: [{ old: 'not there', new: '' }] } } }).result.isError, true);
