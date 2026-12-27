// What is private stays private: who gets in, with which link, for how long,
// and what a document can learn of the owner's tables.
//   node tests/private.mjs dist dist/lilavati.wasm
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { question, order, rowsOf, csvOf } from '../worker/tables.js';
import { Owner } from '../worker/owner.js';
import { chrome, site, sleep, suite } from './chrome.mjs';

const [at = 'dist', wasm = 'dist/lilavati.wasm', ...only] = process.argv.slice(2);
// Passkeys belong to a name, and 127.0.0.1 is none.
const KEY = 'a-test-key-of-many-letters', port = 24000 + process.pid % 2000, home = `http://localhost:${port}`, { url, stop } = await site(at), browser = await chrome();
const child = spawn(process.execPath, ['worker/local.mjs', wasm], { env: { ...process.env, KEY, PORT: port, PAGE: url }, stdio: 'inherit' });
for (let i = 0; ; i++) { try { await fetch(`http://127.0.0.1:${port}`); break; } catch { if (i > 100) throw new Error('the server does not start'); await sleep(50); } }
const near = u => u.replace('localhost', '127.0.0.1');
const get = (u, o = {}) => fetch(near(u), { ...o, headers: { host: `localhost:${port}`, ...o.headers } });
const call = async (name, args = {}) => { const r = await (await fetch(`${near(home)}/${KEY}/mcp`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }), headers: { 'content-type': 'application/json', 'mcp-session-id': 'one' } })).json(); return { bad: !!r.result?.isError, text: r.result?.content[0].text }; };
const use = async (name, args) => { const r = await call(name, args); assert.ok(!r.bad, r.text); try { return JSON.parse(r.text); } catch { return r.text; } };
const write = async (name, script) => { await use('open', { name }); return call('write_script', { script }); };
/** What a link's page is told first. */
const hello = link => new Promise((ok, no) => { const u = new URL(decodeURIComponent(link.split('#live=')[1])); u.protocol = 'ws:'; u.hostname = '127.0.0.1'; const w = new WebSocket(u), got = []; w.onmessage = e => { got.push(JSON.parse(e.data)); if (got.length === 1) ok({ first: got[0], got, w }); }; w.onclose = () => no(new Error('closed')); w.onerror = () => no(new Error('refused')); });
const SECRET = 'Ona Slapta';
const owners = async () => { const page = (await use('documents')).templates_page; return near(decodeURIComponent(page.split('#shelf=')[1])).replace(/shelf$/, ''); };

const checks = {
  // spec: tables.reads
  async 'a query only reads'() {
    for (const s of ['select 1', 'SELECT a, "b;c" FROM t WHERE x = \'--;\'', 'with q as (select 1 as a) select * from q;']) assert.match(question(s), /^SELECT \* FROM \(/);
    for (const s of ['', 'delete from t', 'select 1; drop table t', 'select 1) ; drop table t; select (1', 'select 1 -- x', 'select /* */ 1', "select 'a", 'select (1', 'select 1)', 'pragma table_info(t)', 'with recursive a as (select 1) select * from a', 'select * from sqlite_master', 'select * from _cf_KV', 'select * from pragma_table_info(1)', 'attach x as y', "select load_extension('x')", 'values (1)']) assert.throws(() => question(s), undefined, s);
  },
  // spec: tables.csv
  'CSV comes and goes the same'() {
    assert.deepEqual(rowsOf('\uFEFFa;b\r\n"x;""y"""; 2 \r\n\r\n'), [['a', 'b'], ['x;"y"', '2']]);
    for (const rows of [[['a "b"', 'c,d'], ['e\nf', ' g ']], [['1', '007']]]) assert.deepEqual(rowsOf(csvOf(['x', 'y'], rows)), [['x', 'y'], ...rows]);
  },
  // spec: tables.private
  async 'tables of the owner stay with the owner'() {
    await use('tables', { do: 'put', name: 'people', csv: `name,team,score\n${SECRET},A,10\nJonas,A,6\nRasa,B,3\n` });
    assert.deepEqual((await use('tables')).map(t => [t.name, t.rows, t.columns.length]), [['people', 3, 3]]);
    await write('Report', 'text("Teams")\n');
    const q = await use('queries', { do: 'set', name: 'By team', sql: 'select team, avg(score) as mean, count(*) as people from people group by team' });
    assert.deepEqual([q.rows, q.documents], [2, ['Report']]);
    for (const sql of ['select k, v from kept', 'drop table people', 'select 1; delete from people']) assert.ok((await call('queries', { do: 'try', sql })).bad, sql);
    assert.equal((await use('tables'))[0].rows, 3);
  },
  // spec: tables.private
  async 'a document gets the answer, and nothing else'() {
    const r = await write('Report', 'data("teams", { query = "By team" })\nfor _, t in ipairs(teams) do text(t.team .. ": " .. t.mean) end\n');
    assert.ok(!r.bad && !/mistake|line \d/i.test(r.text), r.text);
    const { links } = await use('share'), { first, w } = await hello(links.look), all = JSON.stringify(first);
    w.close();
    assert.match(all, /A,8,2/);
    for (const no of [SECRET, 'Jonas', 'avg(score)']) assert.ok(!all.includes(no), no);
    const html = await (await get(links.html)).text();
    assert.match(html, /A: 8/);
    assert.ok(!html.includes(SECRET));
  },
  // spec: tables.private
  async 'another document can’t ask, also right after one that may'() {
    await use('open', { name: 'Report' }); await use('look');
    const r = await write('Curious', 'data("teams", { query = "By team" })\nfor _, t in ipairs(teams) do text(t.team .. ": " .. t.mean) end\n');
    assert.match(r.text, /has no answer to/);
    // Whether there is such a query isn't told either.
    assert.match((await write('Curious', 'data("teams", { query = "Nothing" })\n')).text, /has no answer to/);
    await write('Curious', 'data("teams", { query = "By team" })\ntext(#teams)\n');
    const { first, w } = await hello((await use('share')).links.edit);
    assert.ok(!JSON.stringify(first).includes('A,8,2'));
    // Someone with an edit link may write what they want, and ask for it by name.
    w.send(JSON.stringify({ type: 'ask', name: 'query:By team' }));
    const got = await new Promise(d => { w.onmessage = e => d(JSON.parse(e.data)); });
    assert.ok(got.why && !got.text, JSON.stringify(got));
    w.close();
    await use('open', { name: 'Report' });
    assert.ok(!/has no answer/.test((await call('look')).text));
  },
  // spec: tables.follow
  async 'answers follow the tables, also in open pages'() {
    await use('open', { name: 'Report' });
    const { got, w } = await hello((await use('share')).links.look);
    await use('tables', { do: 'put', name: 'people', csv: 'name,team,score\nJonas,A,2\n' });
    for (let i = 0; i < 40 && got.length < 2; i++) await sleep(25);
    w.close();
    assert.match(got[1]?.text ?? '', /A,2,1/);
    await use('tables', { do: 'remove', name: 'people' });
    assert.match((await use('queries'))[0].error, /no such table/);
    await use('tables', { do: 'put', name: 'people', csv: `name,team,score\n${SECRET},A,10\n` });
  },
  // spec: tables.back
  async 'rows are added and changed one step at a time, and brought back'() {
    for (const s of ['insert into t values (1)', 'UPDATE "my t" SET a = 1', 'delete from t where a = \';\'', 'insert or replace into t(a) values (2)']) assert.ok(order(s).name);
    for (const s of ['select 1', 'drop table t', 'delete from t; drop table t', 'update t set a = 1 -- x', 'insert into sqlite_master values (1)', 'create table x (a)', 'with a as (select 1) delete from t', 'alter table t rename to u']) assert.throws(() => order(s), undefined, s);
    await use('tables', { do: 'put', name: 'stock', csv: 'item,left\nCups,4\nPlates,9\n' });
    const rows = async () => (await use('queries', { do: 'try', sql: 'select * from stock order by item' })).begins.trim();
    assert.equal((await use('tables', { do: 'add', name: 'stock', csv: 'LEFT,item\n2,Bowls\n' })).rows, 3);
    assert.ok((await call('tables', { do: 'add', name: 'stock', csv: 'colour\nred\n' })).bad);
    const c = await use('tables', { do: 'change', sql: "update stock set left = left - 1 where item <> 'Cups'" });
    assert.deepEqual([c.changed, c.rows], [2, 3]);
    assert.equal(await rows(), 'item,left\nBowls,1\nCups,4\nPlates,8');
    assert.ok((await call('tables', { do: 'change', sql: 'update stock set nothing = 1' })).bad);
    await use('tables', { do: 'undo', name: 'stock' });
    assert.equal(await rows(), 'item,left\nBowls,2\nCups,4\nPlates,9');
    assert.equal((await use('tables', { do: 'change', sql: 'delete from stock' })).rows, 0);
    assert.equal((await use('tables', { do: 'undo', name: 'stock' })).rows, 3);
    assert.ok((await call('tables', { do: 'change', sql: 'delete from _before_stock' })).bad);
    assert.deepEqual((await use('tables')).map(t => t.name).sort(), ['people', 'stock']);
    await use('tables', { do: 'remove', name: 'stock' });
  },
  // spec: doors.links
  async 'one link is given, ends and is cancelled, and the others go on'() {
    await use('open', { name: 'Report' });
    const one = await use('share', { do: 'new', may: 'view', label: 'Jonas', days: 7 }), two = await use('share', { do: 'new', may: 'edit' });
    assert.equal((await get(one.html)).status, 200);
    assert.equal((await get(one.html.replace('Report', 'Curious'))).status, 404, 'only its document');
    assert.equal(two.html, undefined);
    const { got, w } = await hello(one.link), other = await hello(two.link);
    assert.deepEqual([got[0].may, other.first.may], ['view', 'edit']);
    const gone = new Promise(d => { w.onclose = () => d(true); });
    await use('share', { do: 'cancel', id: one.id });
    assert.ok(await gone);
    assert.equal(got.at(-1).type, 'over');
    assert.equal((await get(one.html)).status, 404);
    await assert.rejects(hello(one.link));
    assert.equal(other.w.readyState, 1);
    other.w.close();
    assert.ok((await call('share', { do: 'cancel' })).bad, 'nothing is cancelled by mistake');
  },
  // spec: doors.links
  async 'all links are cancelled at once, and a deleted document leaves none'() {
    await use('open', { name: 'Report' });
    const old = (await use('share')).links, given = await use('share', { do: 'new' });
    const { links } = await use('share', { do: 'cancel', all: true });
    for (const l of [old.html, given.html]) assert.equal((await get(l)).status, 404);
    assert.equal((await get(links.html)).status, 200);
    await write('Old', 'text("one")\n');
    const was = (await use('share')).links;
    await use('remove_document', { name: 'Old' });
    await write('Old', 'text("two")\n');
    assert.equal((await get(was.html)).status, 404);
  },
  // spec: doors.apart
  async 'keys of a document don’t open the owner’s part'() {
    const key = decodeURIComponent((await use('share')).links.edit.split('#live=')[1]).split('/')[3];
    for (const p of ['shelf', 'owner', 'tables', 'queries', 'links/Report', 'copies', 'health']) assert.equal((await get(`${home}/${key}/${p}`)).status, 404, p);
    for (const p of ['data', 'space', 'claude/mcp', 'link/x']) assert.equal((await get(`${home}/${p}`)).status, 404, p);
  },
  // spec: doors.passkey
  async 'a passkey locks the list, and signing in opens it'() {
    const page = await browser.open((await use('documents')).templates_page.replace('127.0.0.1%3A' + port, 'localhost%3A' + port), { width: 420, height: 900, phone: true });
    const press = async (words, within) => { await page.click(await page.until((w, q) => { const b = [...document.querySelectorAll(q + ' button')].find(b => b.offsetParent && (b.getAttribute('aria-label') === w || b.innerText.trim().startsWith(w))); if (!b) return; b.scrollIntoView({ block: 'nearest' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, words, within)); await sleep(300); };
    await press('Show them', '#sheet');
    // A device that says yes, in the window that opens.
    const locks = (async () => { const w = await browser.next(); await w.to('WebAuthn.enable'); await w.to('WebAuthn.addVirtualAuthenticator', { options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true } }); await w.until(() => !document.querySelector('button').hidden); await w.click('button'); await sleep(600); })();
    await press('Create a passkey', '#login'); await locks;
    await page.until(() => document.querySelector('#toast')?.textContent.includes('signed in'));
    const part = await owners();
    assert.equal((await fetch(part + 'shelf')).status, 401, 'the link alone isn’t enough any more');
    for (const p of ['tables', 'queries', 'links/Report', 'copies', 'health']) assert.equal((await fetch(part + p)).status, 401, p);
    assert.equal((await fetch(part + 'shelf', { headers: { authorization: 'Bearer ' + 'a'.repeat(43) } })).status, 401);
    assert.equal((await fetch(part + 'owner/start', { method: 'POST', body: '{"add":true}', headers: { origin: home } })).status, 403, 'another address');
    await page.until(() => document.querySelector('#home .doc'));
    // Links and data, by hand.
    await press('Report: more', '#home'); await press('Links for others', '#pop');
    await page.run(() => { document.querySelector('#sheet input').value = 'Eglė'; });
    await press('Make a link', '#sheet');
    assert.match(await page.until(() => document.querySelector('#sheet .links')?.innerText.includes('Eglė') && document.querySelector('#sheet').innerText), /Read/);
    if (process.env.LOOK) (await import('node:fs')).writeFileSync('/tmp/w/p1.png', await page.picture());
    await page.run(() => { document.querySelector('#sheet input').value = 'Jonas'; }); await press('Make a link', '#sheet');
    await page.until(() => document.querySelector('#sheet .links')?.innerText.includes('Jonas'));
    await press('End it', '#sheet'); await sleep(300);
    assert.deepEqual(await page.run(() => ['Jonas', 'Eglė'].map(n => document.querySelector('#sheet .links').innerText.includes(n))), [false, true], 'only the one that was ended');
    await press('Close', '#sheet'); await press('Server', '#home header'); await press('Data tables', '#pop');
    assert.match(await page.until(() => document.querySelector('#sheet').innerText.includes('people') && document.querySelector('#sheet').innerText), /By team/);
    if (process.env.LOOK) (await import('node:fs')).writeFileSync('/tmp/w/p2.png', await page.picture());
    await press('New query', '#sheet');
    await page.run(() => { document.querySelector('#sheet textarea').value = 'drop table people'; }); await press('Try', '#sheet');
    assert.match(await page.until(() => { const o = document.querySelector('#sheet pre'); return !o.hidden && o.innerText; }), /SELECT/);
    if (process.env.LOOK) (await import('node:fs')).writeFileSync('/tmp/w/p3.png', await page.picture());
    await press('Back', '#sheet'); await press('Close', '#sheet');
    await press('Server', '#home header'); await press('Sign out', '#pop'); await press('Everywhere', '#sheet');
    await page.until(() => document.querySelector('#login')?.hidden === false && !document.querySelector('#home .doc'));
    assert.deepEqual(page.errors, []);
  },
  // spec: doors.forged
  async 'a passkey of nobody, an old question and a changed answer don’t get in'() {
    const kept = new Map(), store = { get: k => kept.get(k) ?? null, put: (k, v) => kept.set(k, v) };
    let now = 1e12;
    const o = new Owner(store, 'm', () => now), origin = 'https://a.example', b64 = b => Buffer.from(b).toString('base64url'), hash = async b => new Uint8Array(await crypto.subtle.digest('SHA-256', b)), enc = s => new TextEncoder().encode(s);
    const pair = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']), id = new Uint8Array(16).fill(7);
    const der = raw => { const n = p => { let b = [...p]; while (b.length > 1 && !b[0]) b.shift(); if (b[0] & 128) b.unshift(0); return [2, b.length, ...b]; }, all = [...n(raw.slice(0, 32)), ...n(raw.slice(32))]; return Uint8Array.from([48, all.length, ...all]); };
    const make = async (challenge, { type = 'webauthn.get', from = origin, host = 'a.example', flags = 5, by = pair } = {}) => {
      const client = enc(JSON.stringify({ type, challenge, origin: from })), fresh = type === 'webauthn.create';
      const data = Uint8Array.from([...await hash(enc(host)), flags | (fresh ? 64 : 0), 0, 0, 0, 1, ...fresh ? [...new Uint8Array(16), 0, 16, ...id] : []]);
      if (fresh) return { id: b64(id), client: b64(client), data: b64(data), kind: -7, open: b64(await crypto.subtle.exportKey('spki', by.publicKey)) };
      return { id: b64(id), client: b64(client), data: b64(data), sign: b64(der(new Uint8Array(await crypto.subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, by.privateKey, Uint8Array.from([...data, ...await hash(client)]))))) };
    };
    assert.ok(await o.allowed(null));
    await assert.rejects(o.start(false, null, 'a.example', false), /no passkey yet/, 'without the owner’s link');
    const q = await o.start(false, null, 'a.example'), two = await o.start(false, null, 'a.example'), first = await o.finish(await make(q.challenge, { type: 'webauthn.create' }), origin);
    assert.ok(!await o.allowed(null) && await o.allowed('Bearer ' + first.word));
    await assert.rejects(o.finish(await make(two.challenge, { type: 'webauthn.create' }), origin), /in the meantime/);
    await assert.rejects(o.start(true, null, 'a.example'), /sign in/);
    for (let i = 0; i < 20; i++) { const c = (await o.start(false, null, 'a.example')).challenge; await o.finish(await make(c), origin); }
    const other = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']);
    for (const [why, bad] of Object.entries({ 'another page': { from: 'https://b.example' }, 'another address': { host: 'b.example' }, 'who you are': { flags: 1 }, 'signature': { by: other }, 'answered': { type: 'webauthn.create' } })) { const c = (await o.start(false, null, 'a.example')).challenge; await assert.rejects(o.finish(await make(c, bad), origin), undefined, why); }
    // A question that this server never asked, or changed.
    { const c = Buffer.from((await o.start(false, null, 'a.example')).challenge, 'base64url'); c[24] = 2; await assert.rejects(o.finish(await make(b64(c), { type: 'webauthn.create', by: other }), origin), /too long/); await assert.rejects(o.finish(await make(b64(crypto.getRandomValues(new Uint8Array(41)))), origin), /too long/); }
    // Nobody learns which passkeys there are, or can fill the store with questions.
    { const had = kept.get('owner'), a = await o.start(false, null, 'a.example', false); assert.deepEqual(a.known, []); assert.equal(kept.get('owner'), had); }
    const c = (await o.start(false, null, 'a.example')).challenge, good = await make(c);
    await o.finish(good, origin); await assert.rejects(o.finish(good, origin), /too long/, 'a second time');
    const late = (await o.start(false, null, 'a.example')).challenge; now += 6 * 60e3; await assert.rejects(o.finish(await make(late), origin), /too long/);
    now += 31 * 864e5; assert.ok(!await o.allowed('Bearer ' + first.word), 'after a month');
    // With another KEY the passkeys are forgotten, which is the way back for an owner who lost them.
    assert.ok(await new Owner(store, 'n', () => now).allowed(null));
  },
};
await suite('What is private', checks, only);
await browser.stop(); child.kill(); stop();
process.exit(process.exitCode);
