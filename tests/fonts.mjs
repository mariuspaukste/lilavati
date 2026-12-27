// Fonts that somebody brings in: drawn, measured and kept.
//   node tests/fonts.mjs dist
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { chrome, site, sleep, suite } from './chrome.mjs';

const [where = 'dist', ...only] = process.argv.slice(2);
const place = await site(where), browser = await chrome();
let page;
const ready = async () => { await page.until(() => document.documentElement.dataset.ready); await page.until(() => document.querySelector('#code textarea')?.value.length > 20); };
const write = async s => { await page.run(s => { const a = document.querySelector('#code textarea'); a.focus(); a.value = s; a.dispatchEvent(new Event('input')); }, s); await sleep(500); };
/** Dots with ink, column by column: another font makes another picture. */
const ink = () => page.run(() => { const c = document.getElementById('scene'), d = c.getContext('2d').getImageData(0, 0, c.width, Math.min(c.height, 300)).data; let n = 0, right = 0; for (let i = 0; i < d.length; i += 4) if (d[i] < 90 && d[i + 3] > 200) { n++; right = Math.max(right, i / 4 % c.width); } return [n, right]; });
const press = (words, within) => page.run((w, q) => { const b = [...document.querySelectorAll(q + ' button')].find(b => b.offsetParent && (b.getAttribute('aria-label') === w || b.innerText.trim().startsWith(w))); if (!b) throw new Error('no ' + w + ' in ' + document.querySelector(q)?.innerText.slice(0, 200) + ' | ' + document.querySelector('#sheet')?.innerText.slice(0, 80) + document.querySelector('#toast')?.textContent); b.click(); }, words, within);
// The engine's own serif, under another name.
const FILE = readFileSync(new URL('../crates/core/fonts/serif-regular.ttf', import.meta.url)).toString('base64');
const give = (name, b64) => page.run((name, b64) => { const d = new DataTransfer(); d.items.add(new File([Uint8Array.from(atob(b64), c => c.charCodeAt(0))], name)); const f = document.querySelector('#file'); f.files = d.files; f.onchange(); }, name, b64);
const checks = {
  async 'a file is brought in, and the document is drawn with it'() {
    page = await browser.open(place.url, { width: 1200, height: 800 }); await ready();
    // The engine of the development server remembers those of the last run.
    await page.click('#menu'); await sleep(200); await press('Fonts', '#pop'); await sleep(200);
    if (await page.run(() => !!document.querySelector('#sheet .faces button'))) await press('Remove', '#sheet').catch(() => {});
    await sleep(300); await press('Close', '#sheet');
    await write('page{ font = "Lila Serif" }\nheading("Letters with feet")\ntext("' + 'wide words mmmm '.repeat(5) + '")');
    const before = await ink();
    await page.click('#menu'); await sleep(200); await press('Fonts', '#pop'); await sleep(200);
    assert.match(await page.run(() => document.querySelector('#sheet').innerText), /Lila Serif: used here/);
    await press('Add font files', '#sheet'); await give('some.ttf', FILE); await sleep(900);
    const said = await page.run(() => document.querySelector('#sheet').innerText);
    assert.ok(!/used here/.test(said), said);
    await press('Close', '#sheet'); await sleep(300);
    const after = await ink();
    assert.ok(Math.abs(after[1] - before[1]) > 3, `${before} and ${after}`);
  },
  async 'it is still there the next time'() {
    const was = await ink();
    await page.run(() => location.reload()); await sleep(1500); await ready();
    await page.run(() => document.querySelector('#home .doc button')?.click()); await page.until(() => document.querySelector('#home').hidden); await sleep(800);
    const now = await ink();
    assert.ok(Math.abs(now[1] - was[1]) < 3, `${was} and ${now}`);
  },
  // spec: letters.brought
  async 'what is no font is refused, with a reason'() {
    await page.click('#menu'); await sleep(200); await press('Fonts', '#pop'); await sleep(200); await press('Add font files', '#sheet');
    await give('x.ttf', btoa('hello, this is no font')); await sleep(400);
    assert.match(await page.run(() => document.querySelector('#toast').textContent), /isn't a font/);
    await press('Remove', '#sheet'); await sleep(600);
    assert.ok(!/Lila Serif/.test(await page.run(() => document.querySelector('#sheet .faces').innerText)));
  },
};
await suite('Fonts', checks, only);
await browser.stop(); place.stop();
process.exit(process.exitCode);
