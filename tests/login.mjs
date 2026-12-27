// Someone opens the page, signs in, moves the templates of the browser into the
// database and goes on with them there, also on another device.
//   node tests/login.mjs dist dist/lilavati.wasm
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { chrome, site, sleep, suite } from './chrome.mjs';

const [at = 'dist', wasm = 'dist/lilavati.wasm', ...only] = process.argv.slice(2);
const KEY = 'a-test-key-of-many-letters', port = 26000 + process.pid % 2000, home = `http://localhost:${port}`, { url, stop } = await site(at), browser = await chrome();
const child = spawn(process.execPath, ['worker/local.mjs', wasm], { env: { ...process.env, KEY, PORT: port, PAGE: url }, stdio: 'inherit' });
for (let i = 0; ; i++) { try { await fetch(`http://127.0.0.1:${port}`); break; } catch { if (i > 100) throw new Error('the server does not start'); await sleep(50); } }
const use = async (name, args = {}) => { const r = await (await fetch(`http://127.0.0.1:${port}/${KEY}/mcp`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }), headers: { 'content-type': 'application/json', 'mcp-session-id': 'one' } })).json(); assert.ok(!r.result?.isError, JSON.stringify(r)); return r.result.content[0].text; };
const names = async () => JSON.parse(await use('documents')).documents.map(d => d.name).sort();
const here = url + (url.includes('?') ? '&' : '?') + 'server=' + encodeURIComponent(home), size = { width: 420, height: 880, phone: true };
const hand = page => ({
  press: async (words, within) => { await page.click(await page.until((w, q) => { const b = [...document.querySelectorAll(q + ' button')].find(b => b.offsetParent && (b.getAttribute('aria-label') === w || b.innerText.trim().startsWith(w))); if (!b) return; b.scrollIntoView({ block: 'nearest' }); const r = b.getBoundingClientRect(); return r.width && [r.x + r.width / 2, r.y + r.height / 2]; }, words, within)); await sleep(300); },
  cards: () => page.until(() => { const s = document.querySelector('#home main > section'); return s && !s.hidden && [...s.querySelectorAll('.doc b')].map(b => b.textContent).sort(); }),
  opened: name => page.until(n => decodeURIComponent(decodeURIComponent(location.hash)).endsWith('/live/' + n) && document.documentElement.dataset.ready && document.querySelector('#live-badge').dataset.on === 'edit', name),
});
const shot = async (page, n) => { if (process.env.LOOK) writeFileSync(`/tmp/w/l${n}.png`, await page.picture()); };
let kept = null;
/** The window of the server, with a device that has the passkey, or gets one. */
async function device() {
  const w = await browser.next();
  await w.to('WebAuthn.enable');
  const { authenticatorId } = await w.to('WebAuthn.addVirtualAuthenticator', { options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true } });
  if (kept) await w.to('WebAuthn.addCredential', { authenticatorId, credential: kept });
  await w.until(() => !document.querySelector('button').hidden);
  await shot(w, kept ? 'w2' : 'w1');
  // The window closes itself, so what the device got is kept as soon as it is there.
  await w.run(() => { window.close = () => {}; });
  await w.click('button');
  await w.until(() => document.querySelector('p').textContent.includes('Done'));
  if (!kept) kept = (await w.to('WebAuthn.getCredentials', { authenticatorId })).credentials[0];
}
const page = await browser.open(here, size), { press, cards, opened } = hand(page);
const drop = (...all) => page.run(all => { const d = new DataTransfer(); for (const [n, b] of all) d.items.add(new File([Uint8Array.from(atob(b), c => c.charCodeAt(0))], n)); document.querySelector('#home').dispatchEvent(new DragEvent('drop', { dataTransfer: d, bubbles: true, cancelable: true })); }, all.map(([n, s]) => [n, Buffer.from(s).toString('base64')]));

const checks = {
  // spec: list.asks
  async 'the first thing is a question, and one can go on without an answer'() {
    await page.until(() => document.documentElement.dataset.ready);
    assert.match(await page.until(() => document.querySelector('#login')?.hidden === false && document.querySelector('#login').innerText), /no passkey yet/);
    await press('Go on without', '#login');
    assert.ok(await page.run(() => document.querySelector('#login').hidden));
    await drop(['One.lua', 'heading("First")\n']); await sleep(500);
    await page.run(() => { const c = document.querySelector('#code textarea'); c.value = 'heading("Second")\n'; c.dispatchEvent(new Event('input', { bubbles: true })); }); await sleep(1500);
    await page.click('#back'); await sleep(500);
    await drop(['Two.lua', 'heading("Two")\n'], ['Žolė.lua', readFileSync(new URL('../web/sample.lua', import.meta.url), 'utf8')]); await sleep(700);
    assert.equal(await page.run(() => [...document.querySelectorAll('#home main > .list .doc')].length), 3);
    await page.to('Page.reload'); await sleep(1500);
    assert.ok(await page.run(() => document.querySelector('#login').hidden), 'it isn’t asked again');
  },
  // spec: list.moves
  async 'the owner’s link makes the passkey, and everything moves into the database'() {
    await use('open', { name: 'Two' }); await use('write_script', { script: 'heading("From Claude")\n' });
    const link = JSON.parse(await use('documents')).templates_page.split('#shelf=')[1].replace('127.0.0.1', 'localhost');
    await page.run(l => { location.hash = 'shelf=' + l; }, link);
    await press('Show them', '#sheet'); await sleep(300); await shot(page, 1);
    const d = device(); await press('Create a passkey', '#login'); await d;
    assert.match(await page.until(() => document.querySelector('#sheet').open && document.querySelector('#sheet').innerText), /Move templates to your database: 3/);
    await shot(page, 2);
    await press('Move all', '#sheet');
    await page.until(() => !document.querySelector('#sheet').open && document.querySelector('#toast').textContent.includes('All of them'));
    const all = await cards();
    for (const n of ['One', 'Two', 'Two (2)', 'Žolė']) assert.ok(all.includes(n), n + ' in ' + all);
    assert.deepEqual(all, await names());
    assert.ok(await page.run(() => document.querySelector('#home main > .list').hidden), 'nothing is left in the browser');
    await use('open', { name: 'Two', existing: true }); assert.match(await use('read_script'), /From Claude/, 'what was there isn’t touched');
    await shot(page, 3);
  },
  // spec: list.moves, documents.versions
  async 'earlier versions came along, and can be brought back'() {
    await press('One: more', '#home'); await press('History', '#pop');
    assert.ok(await page.until(() => document.querySelectorAll('#sheet .version').length > 1)); await shot(page, 4);
    await page.run(() => document.querySelectorAll('#sheet .version')[1].click()); await page.until(() => document.querySelector('#sheet .versions .row button.main')); await press('Bring back', '#sheet'); await sleep(500);
    await use('open', { name: 'One', existing: true }); assert.match(await use('read_script'), /First/);
  },
  async 'new, copied and renamed ones are in the database'() {
    await press('One: more', '#home'); await press('Make a copy', '#pop'); await sleep(500);
    assert.ok((await names()).includes('One (copy)'));
    await press('One (copy): more', '#home'); await press('Rename', '#pop');
    await page.run(() => { document.querySelector('#sheet input').value = 'Plan'; }); await press('Rename', '#sheet'); await sleep(400);
    const all = await names(); assert.ok(all.includes('Plan') && !all.includes('One (copy)'), all);
    await press('New', '#home .bar'); await opened('Untitled');
    await page.run(() => { const c = document.querySelector('#code textarea'); c.value = 'heading("By hand")\n'; c.dispatchEvent(new Event('input', { bubbles: true })); }); await sleep(1500);
    await use('open', { name: 'Untitled', existing: true }); assert.match(await use('read_script'), /By hand/);
    await page.click('#back'); assert.ok((await cards()).includes('Untitled'));
  },
  async 'another device signs in at the login screen, and sees the same'() {
    const other = await browser.open(here, size), h = hand(other);
    assert.match(await other.until(() => document.querySelector('#login')?.hidden === false && document.querySelector('#login').innerText), /Sign in/); await shot(other, 5);
    const d = device(); await h.press('Sign in', '#login'); await d;
    await other.until(() => document.querySelector('#login').hidden);
    assert.deepEqual(await h.cards(), await names());
    assert.ok(!await other.run(() => JSON.stringify(performance.getEntriesByType('resource').map(r => r.name))).then(s => /\/[0-9a-f]{40}\/shelf/.test(s)), 'no key in the addresses');
    await h.press('Server', '#home header'); await h.press('Sign out', '#pop'); await h.press('Sign out', '#sheet');
    await other.until(() => document.querySelector('#login')?.hidden === false && !document.querySelector('#home .doc'));
    // The first one is still in.
    await page.to('Page.reload'); await sleep(1200); await page.click('#back').catch(() => {}); assert.ok((await cards()).length > 4);
    assert.deepEqual([...page.errors, ...other.errors], []);
  },
  async 'a link of a document needs no signing in, and letters are plain'() {
    await use('open', { name: 'One', existing: true });
    const guest = await browser.open(JSON.parse(await use('share')).links.look, size);
    await guest.until(() => document.documentElement.dataset.ready);
    assert.ok(await guest.run(() => document.querySelector('#home').hidden));
    assert.ok(!await page.run(() => [...document.querySelectorAll('button, h1, b')].some(b => /pixel/i.test(getComputedStyle(b).fontFamily))));
  },
};
await suite('Signing in', checks, only);
await browser.stop(); child.kill(); stop();
process.exit(process.exitCode);
