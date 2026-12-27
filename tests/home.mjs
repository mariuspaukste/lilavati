// The listing page: templates are made, saved by themselves, copied, updated
// from files, taken out and brought in again, all in the browser's own storage.
//   node tests/home.mjs dist
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { chrome, site, sleep, suite } from './chrome.mjs';

const [where = 'dist', ...only] = process.argv.slice(2);
const place = await site(where), browser = await chrome();
let page;
async function fresh(size) {
  await page?.close();
  page = await browser.open(place.url, size);
  await page.until(() => document.documentElement.dataset.ready);
  // What would be downloaded is kept here instead.
  await page.run(() => { window.files = []; const make = URL.createObjectURL; URL.createObjectURL = b => { if (b.type !== 'image/png') b.text().then(t => window.files.push(t)); return make(b); }; });
}
const again = async () => { await page.go(await page.run(() => location.href)); await page.until(() => document.documentElement.dataset.ready); };
const press = async (words, within) => { await page.click(await page.until((w, q) => { const b = [...document.querySelectorAll(q + ' button')].find(b => b.offsetParent && (b.getAttribute('aria-label') === w || b.innerText.trim().startsWith(w))); if (!b) return; b.scrollIntoView({ block: 'nearest' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, words, within)); await sleep(300); };
const names = () => page.run(() => [...document.querySelectorAll('#home .doc b')].map(b => b.textContent));
const list = async () => { await page.click('#back'); await page.until(() => !document.querySelector('#home').hidden && document.querySelector('#home .list').children.length); await sleep(200); };
const more = async name => { await press(name + ': more', '#home'); };
const script = () => page.run(() => document.querySelector('#code textarea').value);
const write = async s => { await page.run(s => { const a = document.querySelector('#code textarea'); a.focus(); a.value = s; a.dispatchEvent(new Event('input')); }, s); await sleep(500); };
const give = files => page.run(files => { const d = new DataTransfer(); for (const [n, t] of files) d.items.add(new File([t], n)); document.querySelector('#home').dispatchEvent(new DragEvent('drop', { dataTransfer: d, bubbles: true, cancelable: true })); }, files);
const bytes = (...names) => page.run(all => { const d = new DataTransfer(); for (const [n, b] of all) d.items.add(new File([Uint8Array.from(atob(b), c => c.charCodeAt(0))], n)); document.querySelector('#home').dispatchEvent(new DragEvent('drop', { dataTransfer: d, bubbles: true, cancelable: true })); }, names.map(n => [n, readFileSync(new URL('import/' + n, import.meta.url)).toString('base64')]));
const doc = (title, words = 'Hello') => `page{ size = "A4", title = "${title}" }\nheading("${title}")\ntext("${words}")\n`;

const checks = {
  // spec: list.saves
  async 'a new template saves itself and is there the next time'() {
    await fresh();
    await write(doc('Offer'));
    await list();
    assert.ok((await names()).includes('Offer'), await names());
    await again();
    assert.equal(await page.run(() => document.querySelector('#home').hidden), false, 'it begins with the list');
    await press('Open Offer', '#home');
    assert.match(await script(), /heading\("Offer"\)/);
    // The same tab goes on where it was.
    await again();
    assert.equal(await page.run(() => document.querySelector('#home').hidden), true);
    assert.match(await script(), /heading\("Offer"\)/);
  },
  // spec: list.saves
  async 'a change is saved, and the version before it can be brought back'() {
    await fresh();
    await write(doc('Plan', 'first'));
    await list(); await press('Open Plan', '#home');
    await write(doc('Plan', 'second'));
    await list(); await more('Plan'); await press('History', '#pop');
    await page.run(() => [...document.querySelectorAll('#sheet .version')].at(1).click()); await page.until(() => document.querySelector('#sheet .diff, #sheet .versions p')); await press('Bring back', '#sheet'); await sleep(400);
    assert.match(await script(), /first/);
    assert.equal((await (await list(), names())).filter(n => n === 'Plan').length, 1);
  },
  async 'copy, rename, search, delete'() {
    await fresh();
    await write(doc('Invoice', 'Apples')); await list();
    await more('Invoice'); await press('Make a copy', '#pop');
    assert.ok((await names()).includes('Invoice (copy)'));
    await more('Invoice (copy)'); await press('Rename', '#pop');
    await page.run(() => { document.querySelector('#sheet input').value = 'Second <b>'; }); await press('Rename', '#sheet');
    assert.ok((await names()).includes('Second <b>'));
    // A name that someone gave stays, whatever the script calls itself.
    await press('Open Second <b>', '#home'); await write(doc('Other', 'Pears')); await list();
    assert.ok((await names()).includes('Second <b>'));
    await page.click('#home input[type=search]'); await page.type('pears'); await sleep(200);
    assert.deepEqual(await names(), ['Second <b>']);
    await more('Second <b>'); await press('Delete', '#pop'); await press('Delete', '#sheet');
    await page.run(() => { const i = document.querySelector('#home input'); i.value = ''; i.dispatchEvent(new Event('input')); }); await sleep(200);
    assert.ok(!(await names()).includes('Second <b>'));
  },
  // spec: list.files
  async 'a file is imported, and the same file updates it'() {
    await fresh(); await list();
    await give([['Report.lua', doc('Report', 'one')]]); await sleep(500);
    assert.match(await script(), /one/);
    await list(); await give([['Report.lua', doc('Report', 'two')]]); await sleep(300);
    await press('Update', '#sheet');
    assert.match(await script(), /two/);
    await list();
    assert.equal((await names()).filter(n => n === 'Report').length, 1);
    await give([['Report.lua', doc('Report', 'three')]]); await sleep(300); await press('Keep both', '#sheet'); await list();
    assert.equal((await names()).filter(n => n === 'Report').length, 2);
    await give([['notes.md', '# From elsewhere\n\n- a\n- b\n']]); await sleep(500);
    assert.match(await script(), /From elsewhere/);
    await list(); await give([['x.exe', 'MZ']]); await sleep(200);
    assert.match(await page.run(() => document.querySelector('#toast').textContent), /x\.exe/);
  },
  // spec: port.page
  async 'designs from Word, with a spreadsheet of texts, and from Photoshop become templates'() {
    await fresh(); await list(); await bytes('feedback.docx', 'feedback.texts.xlsx'); await sleep(800);
    assert.match(await script(), /texts\("library"/);
    assert.match(await script(), /ipairs\(each\(payload\.scores\)\)/);
    await list(); assert.ok((await names()).includes('feedback'), await names());
    await bytes('card.psd'); await sleep(800);
    assert.match(await script(), /payload\.guest\.name/);
    await list(); await bytes('badge.svg'); await sleep(800);
    assert.match(await script(), /payload\.person\.name/);
  },
  // spec: list.files
  async 'all of them go out in one file and come back'() {
    await fresh(); await write(doc('Ąžuolas', 'one')); await list(); await more('Ąžuolas'); await press('Make a copy', '#pop');
    const was = (await names()).sort();
    await press('Export all', '#home');
    const [text] = await page.until(() => window.files.length && window.files);
    await fresh(); await list(); await give([['lilavati-templates.json', text]]); await sleep(500);
    for (const n of was) assert.ok((await names()).includes(n), `${n} is missing: ${await names()}`);
  },
  async 'examples become templates of one’s own, and each has a picture'() {
    await fresh(); await list(); await press('Invoice', '#home .cards'); await page.until(() => document.querySelector('#home').hidden); await sleep(300);
    await list();
    assert.ok(await page.until(() => [...document.querySelectorAll('#home .doc img')].filter(i => i.naturalWidth > 100).length >= 1));
  },
  // spec: script.components
  async 'one template lends its components to another'() {
    await fresh(); await list();
    await give([['Kit.lua', 'library()\ncomponent("Stamp", { t = "" }, function(p) return text("Stamped " .. p.t) end)\n']]); await sleep(400); await list();
    await give([['User.lua', 'use("Kit")\nStamp{ t = "here" }\n']]); await sleep(700);
    assert.equal(await page.run(() => document.querySelector('#code .said').textContent), 'Works');
  },
  // spec: list.phone
  async 'on a phone nothing sticks out'() {
    await fresh({ width: 390, height: 800, phone: true }); await list();
    assert.ok(await page.run(() => document.querySelector('#home').scrollWidth <= innerWidth));
  },
};
for (const k of Object.keys(checks)) { const f = checks[k]; checks[k] = async () => { await f(); assert.deepEqual(page.errors, []); }; }
await suite('The listing page', checks, only);
await browser.stop();
place.stop();
process.exit(process.exitCode);
