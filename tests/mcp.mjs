// Both MCP servers against the Model Context Protocol and its own JSON
// Schemas: https://modelcontextprotocol.io/specification
//   node tests/mcp.mjs target/release/lilavati-mcp     over stdin and stdout
//   node tests/mcp.mjs dist/lilavati.wasm              over HTTP, as on Cloudflare
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { sleep, suite } from './chrome.mjs';
import { wrong } from './schema.mjs';

const [what = 'dist/lilavati.wasm', ...only] = process.argv.slice(2);
const http = what === 'native' || what.endsWith('.wasm'), KEY = 'a-test-key-of-many-letters', port = 18000 + process.pid % 2000;
const VERSIONS = ['2025-03-26', '2025-06-18', '2025-11-25'], NEWEST = VERSIONS.at(-1);
const schemas = Object.fromEntries(VERSIONS.map(v => [v, JSON.parse(readFileSync(new URL(`specs/mcp/${v}.json`, import.meta.url)))]));
const fits = (v, name, version = NEWEST) => { const s = schemas[version], all = s.$defs ?? s.definitions; const w = wrong(v, { $ref: `#/${s.$defs ? '$defs' : 'definitions'}/${name}` }, s); assert.deepEqual(w, [], `${name} of ${version}`); assert.ok(all[name]); };

const dir = mkdtempSync(join(tmpdir(), 'lilavati-mcp-'));
writeFileSync(join(dir, 'one.lua'), 'local c = setting("color", "#257de0", { label = "Brand color" })\nheading("Hello", { color = c })\ntext("One")\n');
const child = http
  ? spawn(process.execPath, ['worker/local.mjs', what], { env: { ...process.env, KEY, PORT: port }, stdio: 'inherit' })
  : spawn(what, [dir], { stdio: ['pipe', 'pipe', 'inherit'] });
const url = `http://127.0.0.1:${port}/${KEY}/mcp`;
const post = (body, headers = {}) => fetch(url, { method: 'POST', body: typeof body === 'string' ? body : JSON.stringify(body), headers: { 'content-type': 'application/json', accept: 'application/json, text/event-stream', ...headers } });
const said = [], waits = [];
if (!http) createInterface({ input: child.stdout }).on('line', l => { const w = waits.shift(); w ? w(l) : said.push(l); });
else for (let i = 0; ; i++) { try { await fetch(url); break; } catch { if (i > 100) throw new Error('the server does not start'); await sleep(50); } }
/** Sends a line or a body as it is and gives what comes back, read as JSON. */
async function raw(body) {
  if (http) { const r = await post(body); return r.status === 202 ? null : r.json().catch(() => null); }
  child.stdin.write((typeof body === 'string' ? body : JSON.stringify(body)) + '\n');
  return JSON.parse(await new Promise((d, no) => { said.length ? d(said.shift()) : waits.push(d); setTimeout(() => no(new Error(`no answer to ${JSON.stringify(body)}`)), 20000).unref(); }));
}
let id = 0;
async function ask(method, params, version = NEWEST) {
  const m = await raw({ jsonrpc: '2.0', id: ++id, method, params });
  fits(m, 'JSONRPCMessage', version);
  assert.equal(m.id, id);
  assert.ok('result' in m !== 'error' in m, 'one of result and error');
  return m.error ?? m.result;
}
const start = (version = NEWEST) => ask('initialize', { protocolVersion: version, capabilities: {}, clientInfo: { name: 'test', version: '1' } }, VERSIONS.includes(version) ? version : NEWEST);
const use = async (name, args = {}) => { const r = await ask('tools/call', { name, arguments: args }); if (!('code' in r)) fits(r, 'CallToolResult'); return r; };
const words = r => r.content.filter(c => c.type === 'text').map(c => c.text).join('\n');

const checks = {
  // spec: claude.protocol
  async 'initialize: the version that was asked for'() { for (const v of VERSIONS) { const r = await start(v); fits(r, 'InitializeResult', v); assert.equal(r.protocolVersion, v); assert.ok(r.capabilities.tools); assert.ok(r.serverInfo.name); } },
  // spec: claude.protocol
  async 'initialize: a version nobody knows gets one that is known'() { const r = await start('1999-01-01'); assert.ok(VERSIONS.includes(r.protocolVersion) || r.protocolVersion === '2024-11-05', r.protocolVersion); },
  async 'ping'() { assert.deepEqual(await ask('ping'), {}); },
  // spec: claude.protocol
  async 'a method that is not there: -32601'() { assert.equal((await ask('no/such')).code, -32601); },
  // spec: claude.protocol
  async 'broken JSON: -32700'() { const r = http ? await post('{"jsonrpc":').then(async r => { assert.equal(r.status, 400); return r.json(); }) : await raw('{"jsonrpc":'); assert.equal(r.error.code, -32700); assert.equal(r.id, null); delete r.id; fits(r, 'JSONRPCMessage'); },
  // spec: claude.protocol
  async 'no request at all: -32600'() { for (const m of [{ jsonrpc: '2.0', id: 7 }, { id: 7, method: 5 }, '[]', '3']) assert.equal((await raw(m)).error.code, -32600, JSON.stringify(m)); },
  // spec: claude.protocol
  async 'notifications get no answer'() {
    const m = { jsonrpc: '2.0', method: 'notifications/initialized' };
    if (http) { const r = await post(m); assert.equal(r.status, 202); assert.equal(await r.text(), ''); return; }
    child.stdin.write(JSON.stringify(m) + '\n' + JSON.stringify({ jsonrpc: '2.0', method: 'notifications/cancelled', params: { requestId: 1 } }) + '\n');
    assert.deepEqual(await ask('ping'), {});
    assert.equal(said.length, 0);
  },
  // spec: claude.protocol
  async 'ids of words, as sent'() { const r = await raw({ jsonrpc: '2.0', id: 'ęž-1', method: 'ping' }); assert.equal(r.id, 'ęž-1'); },
  // spec: programs.tools, claude.short
  async 'tools/list: every tool is described as it should be'() {
    for (const v of VERSIONS) fits(await ask('tools/list', undefined, v), 'ListToolsResult', v);
    const { tools } = await ask('tools/list');
    assert.ok(tools.length > 8);
    assert.equal(new Set(tools.map(t => t.name)).size, tools.length);
    for (const t of tools) {
      assert.match(t.name, /^[\w.-]{1,128}$/); assert.ok(t.description.length <= 1000, `${t.name}: ${t.description.length} letters`);
      assert.equal(t.inputSchema.type, 'object');
      assert.ok(t.description.length > 20, t.name);
      assert.ok(t.annotations?.title ?? t.title, `${t.name} has no title`);
      assert.equal(typeof t.annotations?.readOnlyHint, 'boolean', t.name);
      for (const k of t.inputSchema.required ?? []) assert.ok(k in t.inputSchema.properties, `${t.name} asks for ${k}`);
      for (const [k, p] of Object.entries(t.inputSchema.properties ?? {})) assert.ok(p.type || p.anyOf || p.oneOf || p.enum, `${t.name}.${k} has no type`);
    }
  },
  // spec: claude.protocol
  async 'tools/call: a tool that is not there: -32602'() { assert.equal((await use('no_such')).code, -32602); assert.equal((await ask('tools/call', {})).code, -32602); },
  async 'tools/call: mistakes in what is asked are told to the model'() {
    const r = await use('open', http ? { name: '' } : { file: '../../etc/passwd' });
    assert.equal(r.isError, true);
    assert.ok(words(r).length > 10);
  },
  // spec: programs.tools
  async 'every tool survives nonsense'() {
    const { tools } = await ask('tools/list');
    for (const t of tools) for (const a of [undefined, {}, { document: 5, file: [], script: {}, edits: 'x', name: null, page: -1, width: 1e99, topic: 3 }, { document: '\u0000', file: '..', page: 1e9 }]) {
      const r = await ask('tools/call', { name: t.name, arguments: a });
      if (!('code' in r)) fits(r, 'CallToolResult');
    }
    assert.deepEqual(await ask('ping'), {});
  },
  async 'a document from the first line to the picture'() {
    const at = http ? { name: 'Test paper' } : { file: 'one.lua' };
    let r = await use('open', at);
    assert.ok(!r.isError, words(r));
    r = await use('write_script', { ...http && at, script: 'local c = setting("color", "#aa3300", { label = "Brand color" })\npage{ size = "A4" }\nheading("Rivers", { color = c })\ndata("km", "river,km\\nNeris,510\\nNemunas,937\\n")\nchart{ "km", x = "river", y = "km" }\n' });
    assert.ok(!r.isError, words(r));
    assert.match(words(await use('read_script', at)), /heading\("Rivers"/);
    r = await use('edit_script', { ...http && at, edits: [{ old: 'heading("Rivers"', new: 'heading("Long rivers"' }] });
    assert.ok(!r.isError, words(r));
    assert.match(words(await use('look', http ? at : {})), /Long rivers/);
    r = await use('picture', http ? at : {});
    const p = r.content.find(c => c.type === 'image');
    assert.equal(p.mimeType, 'image/png');
    assert.match(p.data, /^[A-Za-z0-9+/]+=*$/);
    const b = Buffer.from(p.data, 'base64');
    assert.equal(b.subarray(1, 4).toString(), 'PNG');
    assert.ok(b.readUInt32BE(16) > 300 && b.readUInt32BE(16) <= 2000, 'its width');
    r = await use('import', { ...http && at, name: 'feedback.docx', text: readFileSync(new URL('import/feedback.docx', import.meta.url)).toString('base64'), texts: 'part,score,en\nPlanning,0-5,Plan more\nPlanning,6-10,Plans well\n' });
    assert.ok(!r.isError && /The script has/.test(words(r)), words(r));
    r = await use('texts', { do: 'find', facts: { part: 'Planning', score: 8 } });
    assert.match(words(r), /Plans well/, words(r));
    r = await use('edit_script', { ...http && at, edits: [{ old: 'nowhere to be found', new: 'x' }] });
    assert.equal(r.isError, true, 'an edit that fits nowhere is a mistake');
    r = await use('write_script', { ...http && at, script: 'heading("A")\nnothing()\n' });
    assert.match(words(r), /line 2/i);
  },
  async 'help: the whole guide, topic by topic'() {
    assert.match(words(await use('help')), /chart/);
    assert.match(words(await use('help', { topic: 'table' })), /merge/);
    assert.ok(words(await use('help', { topic: 'nosuchthing' })).length > 20);
  },
};
if (http) Object.assign(checks, {
  async 'http: GET has no stream here: 405'() { const r = await fetch(url, { headers: { accept: 'text/event-stream' } }); assert.equal(r.status, 405); },
  async 'http: DELETE ends a session'() { assert.ok([200, 202, 204, 405].includes((await fetch(url, { method: 'DELETE' })).status)); },
  async 'http: the type of an answer'() { const r = await post({ jsonrpc: '2.0', id: 1, method: 'ping' }); assert.match(r.headers.get('content-type'), /^application\/json/); },
  async 'http: a protocol version nobody knows: 400'() { assert.equal((await post({ jsonrpc: '2.0', id: 1, method: 'ping' }, { 'mcp-protocol-version': '1999-01-01' })).status, 400); for (const v of VERSIONS) assert.equal((await post({ jsonrpc: '2.0', id: 1, method: 'ping' }, { 'mcp-protocol-version': v })).status, 200); },
  // spec: claude.key
  async 'http: another web page may not talk to it'() { assert.equal((await post({ jsonrpc: '2.0', id: 1, method: 'ping' }, { origin: 'https://evil.example' })).status, 403); assert.equal((await post({ jsonrpc: '2.0', id: 1, method: 'ping' }, { origin: 'https://claude.ai' })).status, 200); },
  async 'http: a session has a name that fits a header'() { const r = await post({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: NEWEST, capabilities: {}, clientInfo: { name: 't', version: '1' } } }); assert.match(r.headers.get('mcp-session-id'), /^[\x21-\x7e]+$/); },
  // spec: claude.key
  async 'http: without the key there is nothing'() { for (const p of ['wrong/mcp', `${KEY.slice(1)}/mcp`, `${KEY}/other`]) assert.equal((await fetch(`http://127.0.0.1:${port}/${p}`, { method: 'POST', body: '{}' })).status, 404, p); },
});
else Object.assign(checks, {
  // spec: programs.stdio
  async 'stdio: one message a line, whatever is in it'() { const r = await raw({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'write_script', arguments: { script: 'text("a\\nb")\ntext("\\u{2028}")\n' } } }); assert.equal(r.id, 1); assert.equal(said.length, 0); },
  // spec: programs.folder
  async 'stdio: files stay inside the folder'() { for (const file of ['/etc/passwd', '../x.lua', 'a/../../x.lua', 'x.txt']) assert.equal((await use('save', { file })).isError, true, file); assert.ok(!(await use('save', { file: 'two.lua' })).isError); assert.ok(!(await use('export_pdf', { file: 'two.pdf' })).isError); assert.equal(readFileSync(join(dir, 'two.pdf')).subarray(0, 5).toString(), '%PDF-'); },
});
await suite(`MCP over ${http ? 'HTTP' : 'stdin and stdout'}`, checks, only);
child.kill();
rmSync(dir, { recursive: true, force: true });
