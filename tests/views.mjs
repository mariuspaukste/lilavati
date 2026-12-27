// The result as on a phone, a tablet, a computer and on paper.
//   node tests/views.mjs dist
//   node tests/views.mjs 'http://127.0.0.1:8080/?native' [part of a name…]
import assert from 'node:assert/strict';
import { chrome, site, sleep, suite } from './chrome.mjs';

const [where = 'dist', ...only] = process.argv.slice(2);
const place = await site(where), browser = await chrome();
let page;
const open = async (name, size) => {
  await page?.close();
  const u = new URL(place.url); u.searchParams.set('open', `examples/${name}.lua`);
  page = await browser.open(u.href, size);
  await page.until(() => document.documentElement.dataset.ready);
  await sleep(300);
};
const choose = async name => { await page.click('#mode'); await sleep(100); await page.run(n => [...document.querySelectorAll('#pop button')].find(b => b.firstChild.textContent === n).click(), name); await sleep(700); };
const stage = () => page.run(() => { const s = document.querySelector('#stage'); return [s.clientWidth, s.clientHeight, s.classList.contains('device')]; });
/** Whether the canvas shows anything but one color. */
const drawn = q => page.until(q => { const c = document.querySelector(q); if (!c?.width) return; const d = c.getContext('2d').getImageData(0, 0, c.width, Math.min(c.height, 900)).data, s = new Set(); for (let i = 0; i < d.length; i += 404) s.add(d[i] << 16 | d[i + 1] << 8 | d[i + 2]); return s.size > 5; }, q);

const checks = {
  // spec: base.devices
  async 'screens of other sizes on a computer'() {
    await open('invoice', { width: 1500, height: 1000 });
    for (const [n, w] of [['Phone', 390], ['Tablet', 820], ['Computer', 1366]]) {
      await choose(n);
      assert.deepEqual((await stage()).filter((_, i) => i !== 1), [w, true], n);
      assert.match(await page.run(() => document.querySelector('#mode').textContent), new RegExp(n));
      await drawn('#scene');
    }
    await choose('View');
    assert.deepEqual((await stage()).filter((_, i) => i !== 1), [1500, false]);
  },
  // spec: base.devices
  async 'a phone shows a larger screen smaller'() {
    await open('hiring', { width: 390, height: 844, phone: true });
    await choose('Computer');
    assert.equal((await stage())[0], 390);
    await drawn('#scene');
    // Not as on a phone: two columns stand side by side.
    const charts = await page.run(() => [...document.querySelectorAll('#live .chart')].map(c => c.offsetLeft));
    assert.ok(new Set(charts).size > 1, charts.join());
  },
  // spec: base.devices
  async 'paper has the sheets of the PDF'() {
    await open('hiring', { width: 1280, height: 900 });
    await choose('Paper');
    await page.until(() => document.querySelectorAll('#paper canvas').length === 3);
    await drawn('#paper canvas');
    assert.equal(await page.run(() => document.querySelector('#paper canvas').getAttribute('aria-label')), 'Page 1 / 3');
    assert.deepEqual(page.errors, []);
    await choose('View');
    assert.ok(await page.run(() => document.querySelector('#paper').hidden));
  },
  async 'paper beside the script follows it'() {
    await open('hiring', { width: 1400, height: 900 });
    await choose('Script'); await choose('Paper');
    await page.until(() => document.querySelectorAll('#paper canvas').length === 3);
    assert.ok(await page.run(() => document.body.classList.contains('script')));
    await page.run(() => { const a = document.querySelector('#code textarea'); a.focus(); a.value += '\nnewpage()\nheading("More")\n'; a.dispatchEvent(new Event('input')); });
    await page.until(() => document.querySelectorAll('#paper canvas').length === 4);
  },
};
await suite('Views', checks, only);
await browser.stop(); place.stop();
process.exit(process.exitCode);
