// Charts of ECharts and drawings with D3: alive on the page, sharp in the PDF,
// and the same when the server makes it.
//   node tests/charts.mjs dist dist/lilavati.wasm
//   node tests/charts.mjs 'http://127.0.0.1:8080/?native' dist/lilavati.wasm
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';
import { chrome, site, sleep, suite } from './chrome.mjs';
import { clean, load, one } from '../web/charts.js';

const [where = 'dist', wasm = 'dist/lilavati.wasm', ...only] = process.argv.slice(2);
const place = await site(where), browser = await chrome();
const example = n => readFileSync(new URL(`../web/examples/${n}.lua`, import.meta.url), 'utf8');
const BARS = `page{ size = "A4", title = "Bars" }
heading("Bars")
echarts({ xAxis = { type = "category", data = { "Vilnius", "Kaunas" } }, yAxis = {}, series = { { type = "bar", data = { 5, 3 } } } }, { h = 260, pick = "city", alt = "Two cities" })
text("Chosen: {{ input.city or 'nobody' }}")
`;
let page;
const open = async (name, size) => {
  await page?.close();
  const u = new URL(place.url); u.searchParams.set('open', `examples/${name}.lua`);
  page = await browser.open(u.href, size);
  await page.until(() => document.documentElement.dataset.ready);
};
/** The PDF that the menu makes, as text of all its streams. */
async function pdf() {
  await page.run(() => { window.got = []; const o = window.real ??= URL.createObjectURL; URL.createObjectURL = x => { got.push(x); return o.call(URL, x); }; });
  await page.click('#menu'); await sleep(200);
  await page.run(() => [...document.querySelectorAll('#pop button')].find(b => b.innerText.startsWith('Export PDF')).click());
  const s = await page.until(async () => { const x = got.find(x => x.type === 'application/pdf'); if (!x) return ''; let s = ''; for (const c of new Uint8Array(await x.arrayBuffer())) s += String.fromCharCode(c); return btoa(s); });
  return read(Buffer.from(s, 'base64'));
}
function read(b) {
  if (process.env.KEEP) writeFileSync(process.env.KEEP, b);
  const raw = b.toString('latin1');
  let all = '';
  for (const m of raw.matchAll(/stream\r?\n/g)) { if (raw.slice(m.index - 3, m.index) === 'end') continue; try { all += inflateSync(b.subarray(m.index + m[0].length, raw.indexOf('endstream', m.index))).toString('latin1'); } catch { /* not packed */ } }
  return { raw, all, size: b.length, pictures: (raw.match(/\/Subtype\/Image/g) ?? []).length };
}

const checks = {
  // spec: charts.live
  async 'charts come alive, and pressing one changes the document'() {
    await open('teashop', { width: 1180, height: 1000 });
    await page.until(() => document.querySelectorAll('#live .chart svg').length === 7);
    const before = await page.run(() => document.title && document.querySelector('#live .chart svg').innerHTML.length);
    assert.ok(before > 2000);
    // The longest bar is Vilnius.
    const at = await page.until(() => { const t = [...document.querySelectorAll('#live .chart text')].find(t => t.textContent === 'Kaunas'); if (!t) return; const r = t.getBoundingClientRect(); return [r.right + 30, r.y + r.height / 2]; });
    await sleep(1200); await page.click(at);
    await page.until(() => { const l = [...document.querySelectorAll('#live .chart')][1]; return new Set([...l.querySelectorAll('path')].map(p => p.getAttribute('fill')).filter(f => f && f !== 'none')).size > 1; });
    assert.deepEqual(page.errors, []);
  },
  // spec: charts.paper
  async 'in the PDF they are lines and words, not pictures'() {
    await open('teashop', { width: 1180, height: 1000 });
    await page.until(() => document.querySelectorAll('#live .chart svg').length === 7);
    const p = await pdf();
    assert.equal(p.pictures, 0);
    assert.match(p.raw, /\/ShadingType 2/);
    assert.ok(p.size < 200_000, `${p.size} bytes`);
  },
  // spec: charts.paper
  async 'a drawing with D3 goes into the PDF as it is'() {
    await open('atlas', { width: 1180, height: 1000 });
    await page.until(() => document.querySelectorAll('#live iframe').length === 3);
    await sleep(1500);
    // As tall as at its full width: 440 of 480 for the first two.
    const [w, h] = await page.run(() => { const f = document.querySelector('#live iframe').parentElement; return [f.offsetWidth, f.offsetHeight]; });
    assert.ok(h >= w * 440 / 480 - 1 && h < w, `${w} x ${h}`);
    const p = await pdf();
    assert.equal(p.pictures, 0);
    assert.doesNotMatch(p.raw, /see the web version/);
    assert.ok((p.all.match(/ c\n| l\n/g) ?? []).length > 2000);
  },
  async 'on a phone'() {
    await open('hiring', { width: 390, height: 844, phone: true });
    await page.until(() => document.querySelectorAll('#live .chart svg').length >= 2);
    const wide = await page.run(() => Math.max(...[...document.querySelectorAll('#live .chart')].map(c => c.offsetWidth)));
    assert.ok(wide < 400, `${wide} px`);
    assert.deepEqual(page.errors, []);
  },
  // spec: charts.shut
  async 'an option can’t reach the page'() {
    const o = clean({ title: { link: 'javascript:alert(1)', sublink: 'https://a.lt' }, tooltip: { formatter: '<img src=x onerror=alert(1)>', renderMode: 'html', extraCssText: 'x' }, series: [{ data: [{ link: 'data:text/html,x' }], tooltip: { renderMode: 'html' } }] });
    assert.deepEqual(o, { title: { sublink: 'https://a.lt' }, tooltip: { formatter: '<img src=x onerror=alert(1)>', renderMode: 'richText', confine: true }, series: [{ data: [{}], tooltip: { renderMode: 'richText', confine: true } }] });
  },
  async 'mistakes are said in words'() {
    await load();
    const why = option => one([JSON.stringify({ option }), 100, 100])[4];
    assert.match(why({}), /no series/);
    assert.match(why({ series: [{ type: 'bars' }] }), /no series of type "bars"/);
    assert.match(why({ series: [{ type: 'bar', data: [1] }] }), /./, 'a bar without axes');
    assert.equal(why({ xAxis: {}, yAxis: {}, series: [{ type: 'bar', data: [1] }] }), null);
  },
  // spec: charts.paper
  async 'the server draws them too'() {
    const KEY = 'a-test-key-of-many-letters', port = 24000 + process.pid % 2000;
    const child = spawn(process.execPath, ['worker/local.mjs', wasm], { env: { ...process.env, KEY, PORT: port }, stdio: 'inherit' });
    try {
      for (let i = 0; ; i++) { try { await fetch(`http://127.0.0.1:${port}`); break; } catch { if (i > 100) throw new Error('the server does not start'); await sleep(50); } }
      const use = async (name, args = {}) => (await (await fetch(`http://127.0.0.1:${port}/${KEY}/mcp`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }), headers: { 'content-type': 'application/json' } })).json()).result;
      await use('open', { name: 'Bars' });
      const fine = await use('write_script', { script: BARS });
      assert.doesNotMatch(JSON.stringify(fine), /can't be drawn/);
      assert.doesNotMatch(JSON.stringify(await use('check')), /echarts|open the web page/);
      const wrong = await use('write_script', { script: BARS.replace('"bar"', '"bars"') });
      assert.match(JSON.stringify(wrong), /no series of type/, 'Claude hears of it at once');
      const r = await fetch(`http://127.0.0.1:${port}/api/render/pdf`, { method: 'POST', headers: { authorization: `Bearer ${KEY}` }, body: JSON.stringify({ script: BARS }) });
      assert.equal(r.status, 200);
      const p = read(Buffer.from(await r.arrayBuffer()));
      assert.equal(p.pictures, 0);
      assert.match(p.raw, /\/Figure/);
      const h = await (await fetch(`http://127.0.0.1:${port}/api/render/html`, { method: 'POST', headers: { authorization: `Bearer ${KEY}` }, body: JSON.stringify({ script: example('teashop') }) })).text();
      assert.match(h, /linearGradient/);
      assert.doesNotMatch(h, /open the web page to see it/);
    } finally { child.kill(); }
  },
};
await suite('Charts', checks, only);
await browser.stop(); place.stop();
process.exit(process.exitCode);
