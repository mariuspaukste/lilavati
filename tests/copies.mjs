// Backups and broken documents as the owner meets them on a phone, with a real
// server behind the page. What the parts do by themselves is in backup.mjs and
// health.mjs.
//   node tests/copies.mjs dist dist/lilavati.wasm
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { chrome, site, sleep, suite } from './chrome.mjs';
import { unzip } from '../web/zip.js';

const [at = 'dist', wasm = 'dist/lilavati.wasm', ...only] = process.argv.slice(2);
const KEY = 'a-test-key-of-many-letters', port = 26000 + process.pid % 2000, home = `http://127.0.0.1:${port}`, { url, stop } = await site(at), browser = await chrome();
const child = spawn(process.execPath, ['worker/local.mjs', wasm], { env: { ...process.env, KEY, PORT: port, PAGE: url }, stdio: ['ignore', 'inherit', 'ignore'] });
for (let i = 0; ; i++) { try { await fetch(home); break; } catch { if (i > 100) throw new Error('the server does not start'); await sleep(50); } }
const use = async (name, args = {}) => { const r = await (await fetch(`${home}/${KEY}/mcp`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }), headers: { 'content-type': 'application/json', 'mcp-session-id': 'one' } })).json(); const s = r.result.content[0].text; try { return JSON.parse(s); } catch { return s; } };
const write = async (name, script) => { await use('open', { name }); await use('write_script', { script }); };
await write('Offer', 'page{ size = "A4" }\nheading("Offer")\n'); await write('Broken', 'heading("Sales")\nnothing_like_this("x")\n');
const page = await browser.open((await use('documents')).templates_page, { width: 390, height: 844, phone: true });
const press = async (words, within) => { await page.click(await page.until((w, q) => { const b = [...document.querySelectorAll(q + ' button')].find(b => b.offsetParent && (b.getAttribute('aria-label') === w || b.innerText.trim().startsWith(w))); if (!b) return; b.scrollIntoView({ block: 'nearest' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, words, within)); await sleep(300); };
const says = (q, s) => page.until((q, s) => document.querySelector(q)?.innerText.includes(s) && document.querySelector(q).innerText, q, s), look = async n => { if (process.env.LOOK) writeFileSync(`/tmp/w/${n}.png`, await page.picture()); };
const HOME = '#home main > section', program = (path, o) => fetch(`${home}/api/${path}`, { ...o, headers: { authorization: 'Bearer ' + KEY } });
let file;

const checks = {
  async 'health.says: a red line under the one that stopped, with the reason'() {
    await press('Show them', '#sheet'); await press('Later', '#login');
    assert.match(await says(HOME, 'nothing_like_this'), /It doesn’t work, line 2/); await look('c1');
    assert.equal((await (await program('documents')).json()).find(d => d.name === 'Broken').stops.line, 2);
  },
  async 'backup.daily: the night makes one'() {
    child.kill('SIGUSR1'); for (let i = 0; i < 50 && !(await use('backups')).copies.length; i++) await sleep(100);
    await press('Server', '#home header'); await press('Backups', '#pop'); assert.match(await says('#sheet', 'By itself'), /documents: 2/); await look('c2');
    await press('Make one now', '#sheet'); await says('#toast', 'Nothing has changed');
  },
  async 'backup.owner: one document comes back by hand, and says where from'() {
    await write('Offer', 'heading("Spoilt")\n'); await use('keep_changes').catch(() => {});
    await press('Open', '#sheet'); await says('#sheet', 'Offer'); await look('c3');
    await press('Bring back', '#sheet .link:nth-child(' + (1 + (await page.run(() => [...document.querySelectorAll('#sheet .link')].findIndex(l => l.innerText.startsWith('Offer'))))) + ')'); await press('Bring back', '#sheet .row .main, #sheet .row'); await says('#toast', 'Brought back: 1');
    await use('open', { name: 'Offer' }); assert.match(JSON.stringify(await use('read_script')), /heading\(\\*"Offer/);
    await press('Offer: more', HOME); await press('History', '#pop'); assert.match(await says('#sheet', 'From a backup'), /the present one/); await press('Close', '#sheet');
  },
  async 'backup.file: saved, everything deleted, brought in, brought back'() {
    await press('Server', '#home header'); await press('Backups', '#pop'); await press('Open', '#sheet'); await says('#sheet', 'Offer');
    await page.run(() => { const was = URL.createObjectURL; URL.createObjectURL = b => { window.saved = b; return was.call(URL, b); }; }); await press('Save to a file', '#sheet');
    file = Buffer.from(await page.until(async () => window.saved && btoa(String.fromCharCode(...new Uint8Array(await window.saved.arrayBuffer())))), 'base64');
    assert.ok((await unzip(new Uint8Array(file))).some(([n]) => n === 'documents/Offer.lua'));
    for (const n of ['Offer', 'Broken']) await use('remove_document', { name: n });
    await press('Bring back everything', '#sheet'); await look('c4'); await press('Bring back', '#sheet .row'); await says(HOME, 'Broken'); await says(HOME, 'Offer');
    assert.deepEqual(page.errors, []);
  },
  async 'backup.programs: a .zip for a program with the key, and for nobody else'() {
    const r = await program('backup'); assert.equal(r.headers.get('content-type'), 'application/zip');
    assert.ok((await unzip(new Uint8Array(await r.arrayBuffer()))).some(([n]) => n === 'backup.json')); assert.equal((await fetch(`${home}/api/backup`)).status, 401);
  },
  async 'backup.file.in: a file that somebody picks, and one that is none'() {
    const part = decodeURIComponent((await use('documents')).templates_page.split('#shelf=')[1]).replace(/shelf$/, 'copies');
    assert.equal((await (await fetch(part, { method: 'PUT', body: file })).json()).documents, 2); assert.match((await (await fetch(part, { method: 'PUT', body: 'x' })).json()).error, /isn’t a backup/);
    assert.equal((await fetch(part, { method: 'DELETE' })).status, 405);
  },
};
try { await suite('Backups on the page', checks, only); } finally { child.kill(); await browser.stop(); stop(); }
process.exit(process.exitCode);
