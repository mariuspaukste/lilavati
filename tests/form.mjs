// Someone who never sees the script makes a newsletter: chooses colors and
// moods, looks up elements, fills them in, moves them and saves one for later.
//   node tests/form.mjs dist
import assert from 'node:assert/strict';
import { chrome, site, sleep, suite } from './chrome.mjs';

const [where = 'dist', ...only] = process.argv.slice(2);
const place = await site(where), browser = await chrome();
let page;
async function fresh(size) {
  await page?.close();
  const u = new URL(place.url);
  u.searchParams.set('open', 'examples/newsletter.lua');
  u.searchParams.set('customize', '');
  page = await browser.open(u.href, size);
  await page.until(() => document.documentElement.dataset.ready && document.querySelector('.slot, #mode'));
  if (size?.phone) { await sleep(500); await page.click('#fillbar'); }
  await page.until(() => document.querySelector('#props .slot'));
  await sleep(500);
}
/** Clicks the button that begins with these words, in the form or in the dialog. */
const press = async (words, within = '#props') => {
  const at = await page.until((w, q) => { const b = [...document.querySelectorAll(q + ' button')].find(b => b.offsetParent && !b.disabled && ((b.getAttribute('aria-label') ?? '') === w || b.innerText.trim().startsWith(w))); if (!b) return; b.scrollIntoView({ block: 'center' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, words, within);
  await page.click(at);
  await sleep(350);
};
const items = n => page.run(n => [...document.querySelectorAll('.slot')][n].querySelectorAll('.item').length, n);
const heads = n => page.run(n => [...[...document.querySelectorAll('.slot')][n].querySelectorAll('.head')].map(h => h.querySelector('b').textContent + ': ' + h.querySelector('small').textContent), n);
const field = async (label, words) => {
  await page.click(await page.until(l => { const e = [...document.querySelectorAll('.item.on label, #sheet label')].find(x => x.firstChild.textContent === l)?.querySelector('input, textarea'); if (!e) return; e.scrollIntoView({ block: 'center' }); const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, label), { count: 3 });
  await page.key('Control+a');
  await page.type(words);
  await page.key('Tab');
  await sleep(350);
};
const add = async (slot, find, name) => {
  await page.click(await page.run(n => { const b = [...document.querySelectorAll('.slot')][n].querySelector('.add'); b.scrollIntoView({ block: 'center' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, slot));
  await page.click('#sheet input[type=search]');
  await sleep(300);
  await page.type(find);
  await sleep(500);
  await page.until(() => document.querySelector('#sheet .part b'));
  const found = await page.run(() => [...document.querySelectorAll('#sheet .part b')].map(b => b.textContent));
  await press(name, '#sheet > :not(header)');
  return found;
};
const fits = () => page.run(() => { const p = document.querySelector('#props'); return p.scrollWidth <= p.clientWidth + 1; });

const checks = {
  // spec: app.form
  async 'an element is looked up, added, filled in, moved and removed'() {
    await fresh();
    assert.deepEqual([await items(0), await items(1)], [3, 3]);
    assert.deepEqual(await add(1, 'words people', ''), ['Quote']);
    assert.equal(await items(1), 4);
    await field('Text', 'The heating works again.');
    await field('Who', 'Jonas, "caretaker"');
    assert.equal((await heads(1))[3], 'Quote: The heating works again.');
    await press('Move up');
    await press('Move up');
    assert.equal((await heads(1))[1], 'Quote: The heating works again.');
    await press('Copy');
    assert.equal(await items(1), 5);
    await press('Remove');
    assert.equal(await items(1), 4);
    assert.ok(await fits());
  },
  // spec: app.form
  async 'no more than the author allows'() {
    await fresh();
    assert.equal(await page.run(() => document.querySelector('.slot .add').disabled), true);
    await page.run(() => document.querySelector('.slot .head').click());
    await sleep(200);
    await press('Remove');
    assert.equal(await items(0), 2);
    assert.equal(await page.run(() => document.querySelector('.slot .add').disabled), false);
  },
  async 'what was saved for later can be found and added again'() {
    await fresh();
    await page.run(() => [...document.querySelectorAll('.slot')][1].querySelectorAll('.head')[1].click());
    await sleep(200);
    await press('Save for later');
    await field('Name', 'Our best quote');
    await press('Save', '#sheet');
    assert.deepEqual(await add(1, 'best', 'Our best quote'), ['Our best quote']);
    assert.equal(await items(1), 4);
    assert.match((await heads(1))[3], /stayed all afternoon/);
  },
  // spec: app.controls
  async 'controls in the HTML of the author'() {
    await fresh();
    const at = await page.run(() => { const f = document.querySelector('#props iframe'); f.scrollIntoView({ block: 'center' }); const r = f.getBoundingClientRect(); return [r.x + r.width * .75, r.y + r.height * .7, r.height]; });
    assert.ok(at[2] > 60 && at[2] < 160, `the frame is ${at[2]} tall`);
    const title = () => page.run(() => { const c = document.getElementById('scene'), d = c.getContext('2d').getImageData(c.width / 2 | 0, 30, 1, 1).data; return [...d].slice(0, 3).join(); });
    const was = await title();
    await page.click(at.slice(0, 2));
    await sleep(500);
    assert.notEqual(await title(), was, 'the page has another look');
    await press('Look').catch(() => {});
  },
  // spec: app.controls
  async 'swatches, sliders and switches'() {
    await fresh();
    await press('#a03d4e');
    assert.equal(await page.run(() => document.querySelector('.swatches [aria-pressed=true]').getAttribute('aria-label')), '#a03d4e');
    await page.run(() => { const r = document.querySelector('#props input[type=range]'); r.value = 18; r.dispatchEvent(new Event('change')); });
    await page.run(() => document.querySelector('#props .switch').click());
    await sleep(300);
    // The setting for who greets isn't asked for any more.
    assert.equal(await page.run(() => [...document.querySelectorAll('#props label')].some(l => l.textContent.startsWith('From'))), false);
  },
  async 'a tap on an element opens it in the form'() {
    await fresh();
    await page.click([420, 640]);
    await sleep(400);
    assert.ok(await page.run(() => document.querySelector('.item.on')), 'something is open');
  },
  async 'on a phone everything has room'() {
    await fresh({ width: 390, height: 800, phone: true });
    assert.ok(await fits());
    await page.run(() => [...document.querySelectorAll('.slot')][1].querySelectorAll('.head')[0].click());
    await sleep(200);
    assert.ok(await fits());
  },
};
for (const k of Object.keys(checks)) { const f = checks[k]; checks[k] = async () => { await f(); assert.deepEqual(page.errors, []); }; }
await suite('The form for others', checks, only);
await browser.stop();
place.stop();
process.exit(process.exitCode);
