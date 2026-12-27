// The view that Claude shows in a chat, with a small stand-in for the chat.
//   node tests/app.mjs dist/lilavati.wasm
import { gunzipSync } from 'node:zlib';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { chrome, sleep, suite } from './chrome.mjs';

const [wasm = 'dist/lilavati.wasm', ...only] = process.argv.slice(2);
const KEY = 'a-test-key-of-many-letters', port = 26000 + process.pid % 2000;
const child = spawn(process.execPath, ['worker/local.mjs', wasm], { env: { ...process.env, KEY, PORT: port }, stdio: 'inherit' });
for (let i = 0; ; i++) { try { await fetch(`http://127.0.0.1:${port}`); break; } catch { if (i > 100) throw new Error('the server does not start'); await sleep(50); } }
let id = 0;
const rpc = async (method, params = {}) => (await fetch(`http://127.0.0.1:${port}/${KEY}/mcp`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: ++id, method, params }), headers: { 'content-type': 'application/json', 'mcp-session-id': 'one' } })).json();
const use = async (name, args = {}) => { const r = await rpc('tools/call', { name, arguments: args }); assert.ok(!r.result?.isError, JSON.stringify(r)); return r.result; };
const script = city => `page{ size = "web", title = "Cities" }\nheading("${city}")\nrow{ kpi("People", 12), kpi("Trees", 40) }\necharts({ xAxis = { type = "category", data = { "A", "B" } }, yAxis = {}, series = { { type = "bar", data = { 5, 3 } } } }, { h = 260 })\ntext("[Out](https://example.com)")\n`;
await use('open', { name: 'Cities' });
await use('write_script', { script: script('Vilnius') });

const read = (await rpc('resources/read', { uri: 'ui://lilavati/view' })).result.contents[0];
const csp = "default-src 'none'; script-src 'unsafe-inline' https://mariuspaukste.github.io; style-src 'unsafe-inline'; img-src data:; font-src data:";
// The chat: it holds the view in a sandbox and passes tool calls on.
const chat = `<!DOCTYPE html><meta charset="utf-8"><style>body{margin:0}iframe{border:0;width:100%;height:300px;display:block}</style><iframe sandbox="allow-scripts"></iframe><script>
const f = document.querySelector('iframe'), log = window.log = [], post = m => f.contentWindow.postMessage({ jsonrpc: '2.0', ...m }, '*');
addEventListener('message', async e => { const m = e.data; if (e.source !== f.contentWindow || m?.jsonrpc !== '2.0') return; log.push(m);
  if (m.method === 'ui/initialize') post({ id: m.id, result: { protocolVersion: '2026-01-26', hostInfo: { name: 'test', version: '1' }, hostCapabilities: {}, hostContext: { theme: 'light', displayMode: 'inline', availableDisplayModes: ['inline', 'fullscreen'], safeAreaInsets: { top: 0, right: 0, bottom: 20, left: 0 } } } });
  else if (m.method === 'ui/notifications/initialized') { const r = await (await fetch('/rpc', { method: 'POST', body: JSON.stringify({ method: 'tools/call', params: { name: 'show', arguments: { name: decodeURIComponent(location.hash.slice(1)) || 'Cities' } } }) })).json(); post({ method: 'ui/notifications/tool-result', params: r.result }); }
  else if (m.method === 'ui/notifications/size-changed') f.style.height = m.params.height + 'px';
  else if (m.method === 'tools/call') { const r = await (await fetch('/rpc', { method: 'POST', body: JSON.stringify(m) })).json(); post({ id: m.id, ...(r.error ? { error: r.error } : { result: r.result }) }); }
  else if (m.method === 'ui/request-display-mode') { f.style.height = m.params.mode === 'fullscreen' ? '100vh' : '520px'; post({ id: m.id, result: { mode: m.params.mode } }); }
  else if (m.id) post({ id: m.id, result: {} });
});
f.srcdoc = ${JSON.stringify(read.text.replace('<head>', `<head><meta http-equiv="Content-Security-Policy" content="${csp}">`)).replaceAll('</', '<\\/')};
</script>`;
const web = createServer(async (q, r) => {
  if (q.url === '/rpc') { let b = ''; for await (const c of q) b += c; const m = JSON.parse(b); r.setHeader('content-type', 'application/json'); return r.end(JSON.stringify(await rpc(m.method, m.params))); }
  r.setHeader('content-type', 'text/html; charset=utf-8'); r.end(chat);
});
await new Promise(done => web.listen(0, '127.0.0.1', done));
const browser = await chrome(), url = `http://127.0.0.1:${web.address().port}/`;
/** What was asked of the chat. */
const asked = method => page.run(m => log.filter(x => x.method === m), method);
const answers = () => page.run(() => log.length);
let page;
/** Clicks inside the view, by its place. */
const tap = async (x, y) => { await page.click([x, y]); await sleep(500); };

const checks = {
  // spec: claude.shows
  async 'the tool says what shows it, and the rest is hidden from Claude'() {
    const tools = (await rpc('tools/list')).result.tools, of = n => tools.find(t => t.name === n);
    assert.equal(of('show')._meta.ui.resourceUri, 'ui://lilavati/view');
    assert.deepEqual(of('panel_read')._meta.ui.visibility, ['app']);
    assert.deepEqual(of('panel_save')._meta.ui.visibility, ['app']);
    assert.equal(read.mimeType, 'text/html;profile=mcp-app');
    assert.ok((await rpc('initialize', { protocolVersion: '2025-11-25' })).result.capabilities.resources);
  },
  // spec: claude.shows
  async 'the page, the phone, paper and the script come through the chat'() {
    page = await browser.open(url, { width: 760, height: 800 });
    await page.until(() => log.filter(m => m.method === 'tools/call').length === 1);
    await sleep(700);
    for (const x of [105, 175, 240, 310]) await tap(x, 28);
    const parts = (await asked('tools/call')).map(m => m.params.arguments.part);
    assert.deepEqual(parts, ['page', 'phone', 'paper', 'styles', 'script']);
    if (process.env.KEEP) for (const [n, x] of [['page', 40], ['phone', 105], ['paper', 175], ['styles', 240], ['script', 310]]) { await tap(x, 28); writeFileSync(`${process.env.KEEP}-${n}.png`, await page.picture()); }
    assert.deepEqual(page.errors, []);
  },
  // spec: claude.styles
  async 'another style by a tap in the view, and Claude is told'() {
    const p = await browser.open(url, { width: 390, height: 700 }); await sleep(1500);
    const at = await p.run(() => [document.querySelector('iframe').getBoundingClientRect().width, log.length]);
    const list = JSON.parse(gunzipSync(Buffer.from(JSON.parse((await use('panel_read', { name: 'Cities', part: 'styles' })).content[0].text).gz, 'base64')).toString()); assert.equal(list.length, 9); assert.ok(list.every(s => s.png.length > 500 && s.about));
    await p.click([205, 28]); await sleep(1200); if (process.env.LOOK) writeFileSync(process.env.LOOK + '/app-styles.png', await p.picture());
    assert.equal((await p.run(() => log.filter(m => m.method === 'tools/call').at(-1).params.arguments.part)), 'styles', JSON.stringify(at));
    await p.click([280, 160]); await sleep(900);
    const save = await p.run(() => log.find(m => m.method === 'tools/call' && m.params.name === 'panel_save')?.params.arguments); assert.ok(save?.style, 'a style was tapped');
    assert.match((await use('read_script')).content[0].text, new RegExp(`style\\("${save.style}"\\)`)); assert.ok((await p.run(() => log.filter(m => m.method === 'ui/update-model-context').map(m => m.params.content[0].text))).some(t => t.includes(save.style)));
    if (process.env.LOOK) writeFileSync(process.env.LOOK + '/app-styled.png', await p.picture());
    assert.deepEqual(p.errors.filter(e => !/favicon|net::/.test(e)), []); await use('write_script', { script: script('Vilnius') });
  },
  async 'parts are drawings with their words'() {
    const { gz } = JSON.parse((await use('panel_read', { name: 'Cities', part: 'phone' })).content[0].text);
    const s = await new Response(new Blob([Buffer.from(gz, 'base64')]).stream().pipeThrough(new DecompressionStream('gzip'))).text();
    assert.match(s, /class="phone"/); assert.match(s, />Vilnius</); assert.doesNotMatch(s, /open the web page/);
  },
  // spec: changes.waits
  async 'changes that wait are seen there, and kept'() {
    const other = async (name, args = {}) => (await (await fetch(`http://127.0.0.1:${port}/${KEY}/mcp`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }), headers: { 'content-type': 'application/json', 'mcp-session-id': 'two' } })).json()).result;
    await other('open', { name: 'Cities' });
    await other('edit_script', { edits: [{ old: 'Vilnius', new: 'Kaunas' }], note: 'The other city' });
    const p = await browser.open(url, { width: 760, height: 640 }); await sleep(1500);
    const got = await p.run(() => log.filter(m => m.method === 'tools/call').map(m => m.params));
    assert.equal(got[0].arguments.part, 'changes');
    if (process.env.LOOK) writeFileSync(process.env.LOOK + '/app-changes.png', await p.picture());
    const place = await p.run(() => { const r = document.querySelector('iframe').getBoundingClientRect(); return [r.width, r.height]; });
    // Keep stands at the end of the last line, before Open editor.
    await p.click([place[0] - 170, place[1] - 24]); await sleep(900);
    assert.ok((await p.run(() => log.filter(m => m.method === 'tools/call').map(m => m.params))).some(c => c.name === 'panel_answer' && c.arguments.keep), 'Keep was pressed');
    assert.match((await use('read_script')).content[0].text, /Kaunas/);
    await other('edit_script', { edits: [{ old: 'Kaunas', new: 'Vilnius' }] }); await other('keep_changes', { said: 'yes' });
  },
  // spec: changes.some
  async 'some changes are kept and others not, unless they need each other'() {
    const other = async (name, args = {}) => (await (await fetch(`http://127.0.0.1:${port}/${KEY}/mcp`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }), headers: { 'content-type': 'application/json', 'mcp-session-id': 'two' } })).json()).result;
    const line = n => `text("Line ${n}")\n`, base = 'heading("A")\n' + [1, 2, 3, 4, 5, 6, 7, 8].map(line).join('');
    await use('open', { name: 'Parts' }); await use('write_script', { script: base });
    await other('open', { name: 'Parts' }); await other('write_script', { script: 'local word = "New"\n' + base.replace('"Line 7"', 'word') });
    const wait = async () => { const r = JSON.parse((await use('panel_read', { name: 'Parts', part: 'changes' })).content[0].text); return { time: r.waiting.time, ...JSON.parse(gunzipSync(Buffer.from(r.gz, 'base64')).toString()) }; };
    const w = await wait(); assert.equal(w.places.length, 2); assert.equal(w.places[1].name, 'A'); assert.deepEqual(w.places[1].rows.find(r => r.k !== ' ').bits.map(b => b[1]).includes(' '), true);
    // The second uses what the first makes.
    const no = await other('panel_answer', { name: 'Parts', keep: true, time: w.time, only: [1] }); assert.match(no.content[0].text, /don't work without the others/);
    assert.ok((await wait()).places.length === 2, 'all of it still waits');
// In the view of a phone: the second one is ticked off.
    const p = await browser.open(url + '#Parts', { width: 390, height: 640 }); await sleep(1500);
    if (process.env.LOOK) writeFileSync(process.env.LOOK + '/app-some.png', await p.picture());
    await p.click([26, 228]); await sleep(300);
    if (process.env.LOOK) writeFileSync(process.env.LOOK + '/app-some2.png', await p.picture());
    assert.deepEqual(p.errors.filter(e => !/favicon|net::/.test(e)), []);
    const yes = JSON.parse((await use('panel_answer', { name: 'Parts', keep: true, time: w.time, only: [0] })).content[0].text); assert.ok(yes.kept && yes.some);
    await use('open', { name: 'Parts', existing: true }); const s = (await use('read_script')).content[0].text; assert.match(s, /local word/); assert.match(s, /Line 7/);
    assert.equal((await other('changes')).content[0].text, 'Nothing is waiting.');
    await use('open', { name: 'Cities', existing: true });
  },
  async 'someone changes the script there'() {
    const rev = JSON.parse((await use('panel_read', { name: 'Cities', part: 'script' })).content[0].text).rev;
    const save = async (text, r) => JSON.parse((await use('panel_save', { name: 'Cities', script: text, rev: r })).content[0].text);
    assert.match((await save('headin("x")', rev)).mistake, /headin/);
    assert.equal((await save(script('Kaunas'), rev)).rev, rev + 1);
    assert.deepEqual(await save(script('Riga'), rev), { late: true }, 'nobody’s work is lost');
    assert.match(JSON.stringify(await use('read_script')), /Kaunas/);
  },
};
await suite('In the chat', checks, only);
await browser.stop(); web.close(); child.kill();
process.exit(process.exitCode);
