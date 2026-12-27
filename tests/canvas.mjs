// Arranging by hand: the toolbar, the canvas, the panel beside it and the
// dialogs, with a mouse and with fingers.
//   node tests/canvas.mjs dist, or http://127.0.0.1:8080/?native
import assert from 'node:assert/strict';
import { chrome, site, sleep, suite } from './chrome.mjs';

const [at = 'dist', ...only] = process.argv.slice(2), place = await site(at), browser = await chrome();
let page;
const PLAIN = nodes => `return { lilavati = 2, page = { title = "By hand" }, nodes = { ${nodes} } }`;
/** A document without a script, open for arranging. */
async function open(nodes = '', size = { width: 1200, height: 900 }) {
  await page?.close(); page = await browser.open(place.url, size);
  await page.until(() => document.documentElement.dataset.ready);
  await page.run(s => {
    window.files = []; const make = URL.createObjectURL; URL.createObjectURL = b => { if (/lua|csv/.test(b.type)) b.text().then(t => window.files.push(t)); return make(b); };
    const d = new DataTransfer(); d.items.add(new File([s], 'hand.lua')); window.dispatchEvent(new DragEvent('drop', { dataTransfer: d, bubbles: true, cancelable: true }));
  }, PLAIN(nodes));
  await page.until(() => document.title.startsWith('By hand')); await press('Script', '#bar, header'); await press('Arrange', '#pop'); await sleep(300);
}
const press = async (words, within = 'body') => { await page.click(await page.until((w, q) => { const b = [...document.querySelectorAll(q)].flatMap(x => [...x.querySelectorAll('button')]).find(b => b.offsetParent && (b.getAttribute('aria-label') === w || b.innerText.trim().startsWith(w))); if (!b) return; b.scrollIntoView({ block: 'nearest', inline: 'nearest' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, words, within)); await sleep(200); };
/** What would be in the file. */
const saved = async () => { await page.run(() => { window.files.length = 0; }); await page.key('Control+s'); return page.until(() => window.files[0]); };
const field = (label, value) => page.run((l, v) => { const e = [...document.querySelectorAll('#props label, #sheet label')].find(x => x.innerText.trim().startsWith(l)), i = e.querySelector('input, select, textarea') ?? e.nextElementSibling.querySelector('input'); if (i.type === 'checkbox') i.checked = v; else i.value = v; for (const t of ['input', 'change']) i.dispatchEvent(new Event(t, { bubbles: true })); }, label, value);
/** Where an element is seen: its middle, in pixels of the screen. The marks of what is chosen are drawn, so its fields tell. */
const box = n => ({ x: +/\bx = (-?[\d.]+)/.exec(n)?.[1], y: +/\by = (-?[\d.]+)/.exec(n)?.[1] }), node = (s, what) => s.split('\n').find(l => l.includes(what)) ?? '';
const SQUARE = '{ id = 1, kind = "rect", x = 200, y = 200, w = 200, h = 200, fill = "#ff0000", name = "Red" }';
/** The middle of what is red on the canvas. */
const red = () => page.run(() => { const c = document.querySelector('#scene'), r = c.getBoundingClientRect(), k = c.width / r.width, d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0, x = 0, y = 0; for (let i = 0; i < d.length; i += 4) if (d[i] > 240 && d[i + 1] < 20 && d[i + 2] < 20) { n++; x += i / 4 % c.width; y += Math.floor(i / 4 / c.width); } return n && [r.x + x / n / k, r.y + y / n / k, Math.sqrt(n) / k]; });

const checks = {
  // spec: app.canvas
  async 'an element is dragged, its place undone, and it is moved with arrows'() {
    await open(SQUARE); const at = await red(); assert.ok(at);
    await page.click(at); await sleep(100); await page.drag(at, [at[0] + 90, at[1] + 60]); await sleep(250);
    const now = await red(); assert.ok(Math.abs(now[0] - at[0] - 90) < 12 && Math.abs(now[1] - at[1] - 60) < 12, JSON.stringify([at, now]));
    const moved = box(node(await saved(), 'rect')); assert.ok(moved.x > 220 && moved.y > 220, JSON.stringify(moved));
    await page.key('Control+z'); await sleep(200); assert.deepEqual(box(node(await saved(), 'rect')), { x: 200, y: 200 });
    await page.key('Control+y'); await page.key('Control+z'); await page.key('ArrowRight'); await page.key('Shift+ArrowDown'); await sleep(150); assert.deepEqual(box(node(await saved(), 'rect')), { x: 201, y: 210 });
    await page.key('Delete'); await sleep(150); assert.equal(await red(), 0);
  },
  // spec: app.canvas
  async 'the toolbar adds, and words are typed right on the page'() {
    await open(); await press('Text', '#tools'); await page.until(() => document.querySelector('#editor')); await page.type('Hello from hand'); await page.key('Escape'); await sleep(200);
    assert.match(await saved(), /text = "Hello from hand"/);
    await press('Box', '#tools'); const r = await page.run(() => { const r = document.querySelector('#overlay').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; });
    await page.drag([r[0] - 100, r[1] + 60], [r[0] + 40, r[1] + 160]); await sleep(200); assert.match(await saved(), /kind = "rect"/);
    // Dragged from the bar onto the page.
    const b = await page.run(() => { const b = [...document.querySelectorAll('#tools button')].find(b => b.innerText.trim() === 'Input').getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; });
    await page.drag(b, [r[0], r[1] - 150]); await sleep(300); assert.match(await saved(), /kind = "input"/);
    // One that is left empty is gone.
    await press('Text', '#tools'); await page.until(() => document.querySelector('#editor')); await page.run(() => { document.querySelector('#editor').value = ''; }); await page.key('Escape'); await sleep(200); assert.equal((await saved()).match(/kind = "text"/g).length, 1);
  },
  // spec: app.panel
  async 'the panel changes what is chosen, and a property becomes a setting'() {
    await open(SQUARE); await page.click(await red()); await sleep(200); await field('Width', 320); await sleep(150); assert.match(await saved(), /w = 320/);
    await press('Link Fill to a setting', '#props'); await press('Make it a setting', '#pop'); await field('Label people see', 'Brand color'); await press('Create', '#sheet');
    const s = await saved(); assert.match(s, /setting\.brand_color/); assert.match(s, /brand_color/);
    await press('Settings', '#props'); assert.match(await page.run(() => document.querySelector('#props').innerText), /Brand color/);
    await press('Layers', '#props'); assert.match(await page.run(() => document.querySelector('.layers').innerText), /Red/); await press('Lock', '.layers'); assert.match(await saved(), /locked = true/);
    await press('Settings', '#props'); await press('Try Customize', '#props'); assert.match(await page.until(() => /Customize/.test(document.querySelector('#props h2')?.innerText) && document.querySelector('#props').innerText), /Brand color/);
  },
  // spec: app.panel
  async 'a picture is replaced from the panel'() {
    const png = await (async () => { await open(); return page.run(() => { const c = document.createElement('canvas'); c.width = c.height = 4; c.getContext('2d').fillRect(0, 0, 4, 4); return c.toDataURL('image/png'); }); })();
    await open(`{ id = 1, kind = "image", x = 200, y = 200, w = 200, h = 200, src = "${png}" }`); await press('Layers', '#props'); await press('Picture', '.layers'); await press('Element', '#props');
    await page.run(() => { HTMLInputElement.prototype.click = function () { window.asks = this.accept; }; }); await press('Replace picture', '#props');
    assert.equal(await page.run(() => window.asks), 'image/png,image/jpeg');
    const was = await saved(); await page.run(async () => { const c = document.createElement('canvas'); c.width = c.height = 8; const x = c.getContext('2d'); x.fillStyle = '#ff0000'; x.fillRect(0, 0, 8, 8); const b = await new Promise(ok => c.toBlob(ok)); const f = document.querySelector('#file'), d = new DataTransfer(); d.items.add(new File([b], 'a.png', { type: 'image/png' })); f.files = d.files; f.onchange(); });
    await page.until(() => !document.querySelector('#toast') || true); await sleep(400); assert.notEqual(await saved(), was); assert.ok(await red()); assert.deepEqual(page.errors, []);
  },
  // spec: app.dialogs
  async 'data goes in, a chart reads it, and a card repeats for each row'() {
    await open('{ id = 1, kind = "text", x = 60, y = 60, w = 200, text = "place" }');
    const menu = async w => { await press('Menu', 'header, #bar, body'); await press(w, '#pop'); };
    await menu('Data'); await field('Table name', 'sales'); await page.run(() => { document.querySelector('#sheet textarea').value = 'place,amount\nVilnius,3\nRiga,5'; }); await press('Add table', '#sheet');
    assert.match(await page.until(() => /2 rows/.test(document.querySelector('#sheet').innerText) && document.querySelector('#sheet').innerText), /place, amount/); await press('Close', '#sheet');
    await press('Chart', '#tools'); await field('Data table', 'sales'); await sleep(150); assert.match(await saved(), /data = "sales"/);
    await press('Layers', '#props'); await press('place', '.layers'); await press('Repeat for each row of data', '#quick');
    assert.match(await page.run(() => document.querySelector('#sheet').innerText), /Show place/); await press('Repeat', '#sheet .row'); const s = await saved(); assert.match(s, /each = "rows\(sales\)"/); assert.match(s, /prop\.place/);
    await menu('Check layout'); assert.match(await page.until(() => document.querySelector('#sheet').innerText), /Check layout/); await press('Close', '#sheet');
    await menu('More'); await press('Pages', '#pop'); await field('Pages', 3); await press('Apply', '#sheet'); assert.match(await saved(), /count = 3/);
    await menu('More'); await press('Run a command script', '#pop'); await page.run(() => { document.querySelector('#sheet textarea').value = 'doc.add{ kind = "ellipse", x = 1, y = 2, w = 3, h = 4 }'; }); await press('Run', '#sheet'); await press('Close', '#sheet'); assert.match(await saved(), /ellipse/);
    await press('Undo', 'header, body'); assert.doesNotMatch(await saved(), /ellipse/);
    assert.deepEqual(page.errors, []);
  },
  // spec: app.canvas, app.panel
  async 'on a phone: a tap chooses, two fingers zoom, and the panel opens below'() {
    await open(SQUARE, { width: 390, height: 844, phone: true }); const at = await red(); await page.touch(at); await sleep(250);
    const fingers = (type, ...p) => page.to('Input.dispatchTouchEvent', { type, touchPoints: p.map(([x, y], id) => ({ x, y, id })) });
    await press('Edit', '#quick'); await field('Height', 100); await sleep(150); assert.match(await saved(), /h = 100/); await press('Done', '#quick'); await sleep(150);
    const was = (await red())[2]; await fingers('touchStart', [150, 400]); await fingers('touchStart', [150, 400], [240, 400]); for (const d of [10, 25, 45]) await fingers('touchMove', [150 - d, 400], [240 + d, 400]); await fingers('touchEnd'); await sleep(300);
    const now = await red(); assert.ok(!now || now[2] > was * 1.3, JSON.stringify([was, now])); assert.deepEqual(page.errors, []);
  },
};
await suite('Arranging by hand', checks, only);
await browser.stop(); place.stop();
process.exit(process.exitCode);
