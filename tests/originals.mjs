// The document beside old PDFs of another system, in the page: five reports
// that were moved over by hand, with the PDFs that their old systems made.
//   node tests/originals.mjs dist [-p FOLDER for pictures] [part of a name…]
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { chrome, site, sleep, suite } from './chrome.mjs';

const args = process.argv.slice(2), p = args.indexOf('-p'), folder = p < 0 ? '' : args.splice(p, 2)[1], [where = 'dist', ...only] = args;
const place = await site(where), browser = await chrome(), at = f => new URL(`migrate/${f}`, import.meta.url);
let page;
const shot = async n => { if (folder) writeFileSync(`${folder}/${n}.png`, await page.picture()); };
async function fresh(script, size = { width: 1200, height: 860 }) {
  await page?.close();
  page = await browser.open(place.url, size);
  await page.until(() => document.documentElement.dataset.ready);
  await page.run(s => { const a = document.querySelector('#code textarea'); a.value = s; a.dispatchEvent(new Event('input')); a.blur(); }, script);
  await sleep(600);
}
const write = async f => { await page.run(() => document.querySelector('#sheet').close()); await page.run(f); await sleep(500); };
const open = async () => { await page.click('#menu'); await press('Compare with originals', '#pop'); await sleep(200); };
const press = async (words, within = '#sheet') => page.click(await page.until((w, q) => { const b = [...document.querySelectorAll(q + ' button')].find(b => b.offsetParent && (b.getAttribute('aria-label') === w || b.innerText.trim().startsWith(w))); if (!b) return; b.scrollIntoView({ block: 'center' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, words, within));
const drop = async list => page.run(all => { const d = new DataTransfer(); for (const [n, b] of all) d.items.add(new File([Uint8Array.from(atob(b), c => c.charCodeAt(0))], n)); document.querySelector('#sheet').dispatchEvent(new DragEvent('drop', { dataTransfer: d, bubbles: true, cancelable: true })); }, list.map(([n, b]) => [n, Buffer.from(b).toString('base64')]));
const report = (name, ...who) => who.flatMap(w => [[`${w}.pdf`, readFileSync(at(`${name}/old/${w}.pdf`))], [`${w}.json`, readFileSync(at(`${name}/people/${w}.json`))]]);
/** The list, once all are compared. */
const people = async () => { await shot('last'); return page.until(() => { const b = document.querySelector('#sheet progress'), l = [...document.querySelectorAll('.person')]; return b?.hidden && l.length && l.map(e => [e.querySelector('b').textContent, e.querySelector('.badge').textContent, e.querySelector('small').textContent]); }); };
const checks = {
  // spec: compare.many
  async 'old PDFs and data dropped in are compared at once, and stay here'() {
    await fresh(readFileSync(at('feedback/report.lua'), 'utf8'));
    await open(); await shot('empty');
    await drop(report('feedback', 'rita', 'tom', 'ugne'));
    assert.deepEqual((await people()).map(p => p.slice(0, 2)).sort(), [['rita', 'Same'], ['tom', 'Same'], ['ugne', 'Same']]);
    await shot('list');
    await write(() => {}); await open();
    assert.equal((await people()).length, 3);
  },
  // spec: compare.many
  async 'a change shows what it broke, and where'() {
    await write(() => { const a = document.querySelector('#code textarea'); a.value = a.value.replace('margin = { 68,', 'margin = { 84,').replace('What others see', 'What others think'); a.dispatchEvent(new Event('input')); });
    await open();
    const all = await people();
    assert.ok(all.every(p => p[1] !== 'Same'), JSON.stringify(all)); assert.match(all.find(p => p[0] === 'rita')[2], /Missing words: 1.*Moved words/);
    await press('rita'); await page.until(() => document.querySelector('.leaf canvas')); await sleep(400); await shot('over');
    const list = await page.run(() => [...document.querySelectorAll('.place > button:first-child')].map(b => b.innerText));
    assert.ok(list.some(s => s === 'see') && list.some(s => s === 'think'), list.join(' | ')); assert.ok(list.some(s => /everything is 1[12](\.\d)? points lower/.test(s)), list.join(' | '));
    // The marks lie on the words.
    const ink = await page.run(() => { const c = document.querySelectorAll('.leaf canvas')[0], m = document.querySelector('.leaf i.gone'), r = c.getBoundingClientRect(), b = m.getBoundingClientRect(), k = c.width / r.width, d = c.getContext('2d').getImageData((b.x - r.x) * k, (b.y - r.y) * k, b.width * k, b.height * k).data; let n = 0; for (let i = 1; i < d.length; i += 4) if (d[i] < 200) n++; return n / (d.length / 4); });
    assert.ok(ink > .08, `${ink} of the mark is ink`);
    for (const w of ['Side by side', 'Old', 'New']) { await press(w); await page.until(n => document.querySelectorAll('.leaf').length === n, w === 'Side by side' ? 2 : 1); await sleep(300); await shot(w); }
  },
  // spec: compare.may
  async 'what may differ is said once, and holds for all'() {
    await press('Side by side'); await sleep(200);
    await page.run(() => [...document.querySelectorAll('.place')].find(p => p.querySelector('button').innerText === 'think').querySelectorAll('button')[1].click()); await sleep(500);
    await page.until(() => document.querySelector('.leaf canvas'));
    await page.run(() => [...document.querySelectorAll('.place')].find(p => p.querySelector('button').innerText === 'see').querySelectorAll('button')[1].click()); await sleep(500);
    await page.until(() => document.querySelector('.leaf canvas'));
    await press('Back');
    assert.ok((await people()).every(p => !/Missing|Extra/.test(p[2])), JSON.stringify(await people()));
    await press('What may differ'); assert.equal(await page.run(() => document.querySelector('#sheet textarea').value), 'think\nsee');
    await page.run(() => { document.querySelector('#sheet input[type=number]').value = 20; }); await press('Save');
    assert.ok((await people()).every(p => p[1] === 'Same'), JSON.stringify(await people()));
  },
  async 'a list of people becomes a PDF for each'() {
    await fresh('page{ size = "A4" }\nsample{ name = "Asha" }\nheading("For " .. payload.name)\ntext("Yours is number " .. payload.id)\n');
    await page.run(() => { window.saved = []; URL.createObjectURL = b => { b.arrayBuffer().then(a => saved.push(new TextDecoder('latin1').decode(a))); return 'blob:none'; }; HTMLAnchorElement.prototype.click = () => {}; });
    await open(); await drop([['people.json', JSON.stringify([{ id: 1, name: 'Ona' }, { id: 2, name: 'Raj' }, { id: { a: 1 }, name: 'Zoe' }])]]);
    assert.equal((await page.until(() => { const l = document.querySelectorAll('.person'); return l.length === 3 && [...l].map(e => e.innerText); })).length, 3); await shot('people');
    await press('PDFs for all');
    const z = await page.until(() => window.saved[0]);
    assert.equal(z.match(/%PDF-/g).length, 2, z.slice(0, 200)); assert.match(z, /mistakes\.json[^]*error/);
  },
  async 'reports of 11 pages, on a phone'() {
    await fresh(readFileSync(at('bigfive/report.lua'), 'utf8').replace('Neuroticism', 'Worry'), { width: 390, height: 760, phone: true });
    await open(); await drop(report('bigfive', 'ada'));
    const [one] = await people(); await shot('phone-list'); assert.equal(one[0], 'ada');
    await press('ada'); await page.until(() => document.querySelectorAll('.leaf canvas').length === 2); await sleep(500); await shot('phone-over');
    assert.equal(await page.run(() => document.querySelectorAll('.pages button').length), 11);
    assert.ok(await page.run(() => document.querySelector('#sheet').scrollWidth <= document.querySelector('#sheet').clientWidth + 1), 'nothing sticks out');
    await press('Page 5'); await page.until(() => document.querySelectorAll('.leaf canvas').length === 2); await sleep(400); await shot('phone-5');
    assert.deepEqual(page.errors, []);
  },
};
await suite('Beside old PDFs', checks, only);
await browser.stop(); place.stop();
