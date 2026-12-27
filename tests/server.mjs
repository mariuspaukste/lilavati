// The page and a server of one's own: its documents stand on the list, can be
// opened together, taken over, put there and deleted.
//   node tests/server.mjs dist dist/lilavati.wasm
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { chrome, site, sleep, suite } from './chrome.mjs';

const [at = 'dist', wasm = 'dist/lilavati.wasm', ...only] = process.argv.slice(2);
const KEY = 'a-test-key-of-many-letters', port = 22000 + process.pid % 2000, { url, stop } = await site(at), browser = await chrome();
const child = spawn(process.execPath, ['worker/local.mjs', wasm], { env: { ...process.env, KEY, PORT: port, PAGE: url }, stdio: 'inherit' });
for (let i = 0; ; i++) { try { await fetch(`http://127.0.0.1:${port}`); break; } catch { if (i > 100) throw new Error('the server does not start'); await sleep(50); } }
const use = async (name, args = {}) => { const r = await (await fetch(`http://127.0.0.1:${port}/${KEY}/mcp`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }), headers: { 'content-type': 'application/json', 'mcp-session-id': 'one' } })).json(); assert.ok(!r.result?.isError, JSON.stringify(r)); return r.result.content[0].text; };
const listed = async () => { const j = JSON.parse(await use('documents')); return { names: j.documents.map(d => d.name), page: j.templates_page }; };

await use('open', { name: 'From Claude' });
await use('write_script', { script: 'page{ size = "A4", title = "From Claude" }\nheading("Rivers")\n' });
const { page: link } = await listed();
const page = await browser.open(link, { width: 1100, height: 800 });
const press = async (words, within) => { await page.click(await page.until((w, q) => { const b = [...document.querySelectorAll(q + ' button')].find(b => b.offsetParent && (b.getAttribute('aria-label') === w || b.innerText.trim().startsWith(w))); if (!b) return; b.scrollIntoView({ block: 'nearest' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, words, within)); await sleep(300); };
const far = () => page.until(() => { const s = document.querySelector('#home main > section'); return s && !s.hidden && s.querySelector('.doc') && [...s.querySelectorAll('.doc b')].map(b => b.textContent); });
const files = (where, ...names) => page.run((where, all) => { const d = new DataTransfer(); for (const [n, b] of all) d.items.add(new File([Uint8Array.from(atob(b), c => c.charCodeAt(0))], n)); document.querySelector(where).dispatchEvent(new DragEvent('drop', { dataTransfer: d, bubbles: true, cancelable: true })); }, where, names.map(n => [n, readFileSync(new URL('import/' + n, import.meta.url)).toString('base64')]));

const checks = {
  // spec: list.server
  async 'the link asks before a server is on the list'() {
    await page.until(() => document.documentElement?.dataset.ready);
    assert.match(await page.until(() => document.querySelector('#sheet').innerText), /127\.0\.0\.1/);
    assert.equal(await page.run(() => location.hash), '', 'the key doesn’t stay in the address');
    await press('Show them', '#sheet'); await press('Later', '#login');
    if (process.env.LOOK) { await sleep(1500); console.log(await page.run(() => document.querySelector('#home main > section')?.innerText + ' / ' + document.querySelector('#toast')?.textContent), page.errors); }
    assert.deepEqual(await far(), ['From Claude']);
  },
  async 'a document of the server becomes a template here'() {
    await press('From Claude: more', '#home main > section'); await press('Copy to this browser', '#pop');
    assert.match(await page.run(() => document.querySelector('#code textarea').value), /Rivers/);
  },
  async 'a file goes into the database'() {
    await page.click('#back'); await far();
    await files('#home', 'badge.svg'); await page.until(() => location.hash.includes('badge') && document.documentElement?.dataset.ready); await sleep(600);
    assert.ok((await listed()).names.includes('badge'));
    await page.click('#back'); await sleep(500); await press('Later', '#login'); await far();
    await press('badge: more', '#home main > section'); await press('Delete', '#pop'); await press('Delete', '#sheet'); await sleep(300);
    assert.deepEqual((await listed()).names, ['From Claude']);
  },
  // spec: documents.fonts
  async 'a font of the server is there for all who open the document'() {
    const file = readFileSync(new URL('../crates/core/fonts/serif-bold.ttf', import.meta.url)), shelf = link.match(/shelf=(.*)/)[1], at = decodeURIComponent(shelf).replace(/shelf$/, 'fonts');
    const r = await (await fetch(at + '?name=Garden', { method: 'PUT', body: file })).json();
    assert.deepEqual([r.name, r.bold], ['Garden', true], JSON.stringify(r));
    assert.equal(JSON.parse(await use('fonts')).fonts.length, 1);
    await use('open', { name: 'Fonts' }); await use('write_script', { script: 'page{ size = "A4", font = "Garden" }\ntext("**Hello**")\n' });
    const other = await browser.open(JSON.parse(await use('links')).look, { width: 900, height: 700 });
    await other.until(() => document.documentElement?.dataset.ready);
    assert.ok(await other.until(() => [...document.fonts].some(f => f.family === 'lila7')), 'the letters came along');
    const pdf = Buffer.from(await (await fetch(JSON.parse(await use('links')).pdf)).arrayBuffer()).toString('latin1');
    assert.match(pdf, /LILAVA\+Garden-Bold/);
    await use('fonts', { do: 'remove', name: 'Garden' });
    assert.equal(JSON.parse(await use('fonts')).fonts.length, 0);
    await use('remove_document', { name: 'Fonts' }); await use('open', { name: 'From Claude' });
  },
  async 'a Word file dropped on a shared document is there for Claude'() {
    await page.run(() => sessionStorage.clear());
    await press('From Claude: more', '#home main > section'); await press('Open', '#pop');
    await page.until(() => document.querySelector('#live-badge')?.dataset.on === 'edit' && document.documentElement?.dataset.ready);
    // What Claude changes from another chat waits here for a yes.
    const other = async (name, args = {}) => { const r = await (await fetch(`http://127.0.0.1:${port}/${KEY}/mcp`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }), headers: { 'content-type': 'application/json', 'mcp-session-id': 'two' } })).json(); return r.result.content.map(c => c.text).join('\n'); };
    await other('open', { name: 'From Claude' });
    assert.match(await other('edit_script', { edits: [{ old: 'Rivers', new: 'Lakes' }], note: 'Lakes are meant' }), /waits for the person/);
    await press('See', '#suggest');
    assert.match(await page.until(() => document.querySelector('#sheet .diff')?.innerText), /Rivers[^]*Lakes/);
    if (process.env.LOOK) writeFileSync(process.env.LOOK + '/suggest.png', await page.picture());
    assert.match(await page.run(() => document.querySelector('#code textarea').value), /Rivers/);
    await press('Keep', '#sheet');
    await page.until(() => /Lakes/.test(document.querySelector('#code textarea').value) && !document.querySelector('#suggest'));
    await page.click('#menu'); await press('History', '#pop');
    assert.match(await page.until(() => document.querySelector('#sheet .version')?.innerText), /you agreed[^]*Lakes are meant/);
    await page.run(() => document.querySelector('#sheet .version').click()); await page.until(() => document.querySelector('#sheet .diff ins')); await press('Close', '#sheet');
    await files('body', 'feedback.docx', 'feedback.texts.xlsx'); await press('Replace it', '#sheet'); await sleep(1500);
    await use('open', { name: 'From Claude', existing: true });
    assert.match(await use('read_script'), /texts\("library"/);
  },
  // spec: changes.some, changes.shows
  async 'only some of the changes are kept, and the page shows before and after'() {
    const base = 'page{ size = "A4" }\nheading("Rivers")\ntext("Long and short ones.")\n\nspace(20)\nspace(20)\nspace(20)\nspace(20)\nheading("Lakes")\ntext("Deep ones, and a very long line that goes on and on, so that there is something to leave out where nothing changed at all, in the end quiet.")\n';
    await use('open', { name: 'Waters' }); await use('write_script', { script: base });
    const own = await browser.open(JSON.parse(await use('links')).edit, { width: 390, height: 760, phone: true });
    await own.until(() => document.querySelector('#live-badge')?.dataset.on === 'edit' && document.documentElement?.dataset.ready);
    const other = async (name, args = {}) => (await (await fetch(`http://127.0.0.1:${port}/${KEY}/mcp`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }), headers: { 'content-type': 'application/json', 'mcp-session-id': 'three' } })).json()).result.content[0].text;
    await other('open', { name: 'Waters' }); await other('edit_script', { edits: [{ old: 'Long and short', new: 'Long and wide' }, { old: 'the end quiet', new: 'the end loud' }], note: 'Other words' });
    const push = async (words, q) => { await own.touch(await own.until((w, q) => { const b = [...document.querySelectorAll(q + ' button')].find(b => b.offsetParent && b.innerText.trim().startsWith(w)); if (!b) return; b.scrollIntoView({ block: 'nearest' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, words, q)); await sleep(300); };
    await push('See', '#suggest');
    await own.until(() => document.querySelectorAll('#sheet .sight img').length === 2 && [...document.querySelectorAll('#sheet .sight img')].every(i => i.complete && i.naturalWidth));
    if (process.env.LOOK) writeFileSync(process.env.LOOK + '/changes.png', await own.picture());
    assert.deepEqual(await own.run(() => [...document.querySelectorAll('#sheet .change .head b:first-child')].map(b => b.textContent).filter(s => /^[A-Z]/.test(s))), ['Rivers', 'Lakes']);
    assert.deepEqual(await own.run(() => [...document.querySelectorAll('#sheet .change .mixed')].map(d => [d.querySelector('del').textContent, d.querySelector('ins').textContent])), [['short', 'wide'], ['quiet', 'loud']]);
    assert.ok(await own.run(() => document.querySelector('#sheet').scrollWidth <= document.querySelector('#sheet').clientWidth + 1), 'nothing sticks out');
    const seen = () => own.run(() => { const r = document.querySelector('#sheet .stay .main').getBoundingClientRect(); return r.top > 0 && r.bottom <= innerHeight; }); assert.ok(await seen(), 'Keep is in reach');
    await own.run(() => document.querySelectorAll('#sheet .change input')[1].click()); await sleep(400);
    if (process.env.LOOK) { await own.run(() => document.querySelector('#sheet .change').scrollIntoView()); await sleep(200); writeFileSync(process.env.LOOK + '/changes2.png', await own.picture()); }
    await push('Keep 1 of 2', '#sheet');
    await use('open', { name: 'Waters', existing: true }); assert.equal((await use('read_script')).includes('Long and wide'), true); assert.equal((await use('read_script')).includes('the end quiet'), true);
    await sleep(300); assert.match(await own.run(() => document.querySelector('#code textarea').value), /wide[^]*quiet/); assert.deepEqual(own.errors, []);
    await use('open', { name: 'Waters' }); await use('write_script', { script: 'heading("Old")\nnothing("x")\n' }).catch(() => {});
    await other('open', { name: 'Waters' }); await other('write_script', { script: 'heading("New")\n' });
    await push('See', '#suggest'); await own.until(() => /It didn’t work: line 2/.test(document.querySelector('#sheet .sight')?.textContent) && document.querySelector('#sheet .sight img')?.naturalWidth); await push('Discard', '#sheet');
    await use('remove_document', { name: 'Waters' });
  },
  async 'originals of a shared document are there for all, and for Claude'() {
    const at = f => readFileSync(new URL(`migrate/feedback/${f}`, import.meta.url));
    await use('open', { name: 'Moved' }); await use('write_script', { script: at('report.lua').toString() });
    const own = await browser.open(JSON.parse(await use('links')).edit, { width: 1100, height: 800 });
    await own.until(() => document.querySelector('#live-badge')?.dataset.on === 'edit' && document.documentElement?.dataset.ready);
    const push = async (words, within) => { await own.click(await own.until((w, q) => { const b = [...document.querySelectorAll(q + ' button')].find(b => b.offsetParent && (b.getAttribute('aria-label') === w || b.innerText.trim().startsWith(w))); if (!b) return; b.scrollIntoView({ block: 'nearest' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, words, within)); await sleep(300); };
    await own.click('#menu'); await push('Compare with originals', '#pop'); await sleep(300);
    await own.run(all => { const d = new DataTransfer(); for (const [n, b] of all) d.items.add(new File([Uint8Array.from(atob(b), c => c.charCodeAt(0))], n)); document.querySelector('#sheet').dispatchEvent(new DragEvent('drop', { dataTransfer: d, bubbles: true, cancelable: true })); }, ['rita', 'tom'].flatMap(w => [[w + '.pdf', at(`old/${w}.pdf`).toString('base64')], [w + '.json', at(`people/${w}.json`).toString('base64')]]));
    assert.deepEqual((await own.until(() => { const l = [...document.querySelectorAll('.person .badge')]; return l.length === 2 && document.querySelector('#sheet progress')?.hidden && l.map(b => b.textContent); })), ['Same', 'Same']);
    await sleep(1500);
    // Claude sees the same ones, with a picture of the old page.
    const said = await use('compare');
    assert.match(said, /rita/); assert.match(said, /same/i);
    const rpc = await (await fetch(`http://127.0.0.1:${port}/${KEY}/mcp`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'compare', arguments: { name: 'rita', page: 1 } } }), headers: { 'content-type': 'application/json' } })).json();
    assert.ok(rpc.result.content.some(c => c.type === 'image'), JSON.stringify(rpc).slice(0, 600));
    assert.deepEqual(own.errors, []);
    await use('remove_document', { name: 'Moved' });
  },
};
await suite('The page and a server', checks, only);
await browser.stop(); child.kill(); stop();
process.exit(process.exitCode);
