// The script editor in a real browser, with a real keyboard and mouse.
//   node tests/editor.mjs dist
//   node tests/editor.mjs 'http://127.0.0.1:8080/?native' [part of a name…]
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { chrome, site, sleep, suite } from './chrome.mjs';

const [where = 'dist', ...only] = process.argv.slice(2);
const place = await site(where), browser = await chrome();
const at = q => { const u = new URL(place.url); for (const [k, v] of Object.entries(q)) u.searchParams.set(k, v); return u.href; };
const SCRIPT = `page{ size = "A4", title = "Test" }
local brand = setting("brand", "#257de0", { label = "Brand color" })
data("sales", "city,amount\\nVilnius,120\\nKaunas,80\\n")
heading("Sales", { color = brand })
text("Two cities.")
chart{ "sales", x = "city", y = "amount", type = "bar" }
`;
let page;
/** A fresh page with a script in the editor. */
async function fresh(script = SCRIPT, size) {
  await page?.close();
  page = await browser.open(at({}), size);
  await page.until(() => document.documentElement.dataset.ready);
  await page.until(() => document.querySelector('#code textarea')?.value.length > 50);
  await set(script);
}
const set = async s => { await page.run(s => { const a = document.querySelector('#code textarea'); a.focus(); a.value = s; a.setSelectionRange(s.length, s.length); a.dispatchEvent(new Event('input')); }, s); await settled(); };
const settled = () => sleep(330);
const text = () => page.run(() => document.querySelector('#code textarea').value);
const said = () => page.run(() => document.querySelector('#code .said').textContent);
/** Puts the cursor after these words, or around them. */
const cursor = (s, all) => page.run((s, all) => { const a = document.querySelector('#code textarea'), i = a.value.indexOf(s); if (i < 0) throw new Error('no ' + s); a.focus(); a.setSelectionRange(all ? i : i + s.length, i + s.length); }, s, all).then(settled);
const chips = () => page.run(() => [...document.querySelectorAll('#code .asks:not([hidden]) > *, #code .strip > *')].map(e => e.innerText.replace(/\s+/g, ' ').trim()));
const chip = s => page.click(`#code .strip [data-x="${s}"]`);
/** Chooses how to look at the document, from the menu at the top. */
const mode = async n => { await page.click('#mode'); await page.run(n => [...document.querySelectorAll('#pop button')].find(b => b.innerText.startsWith(n)).click(), n); await settled(); };
const tap = name => page.run(n => { const b = [...document.querySelectorAll('#code button')].find(b => b.offsetParent && b.innerText.replace(/\s+/g, ' ').trim().startsWith(n)); if (!b) throw new Error('no button ' + n); b.scrollIntoView({ block: 'nearest', inline: 'nearest' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, name).then(p => page.click(p)).then(settled);
/** Colors on the canvas: how many dots of this one there are. */
const dots = hex => page.run(hex => { const c = document.getElementById('scene'), d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data, [r, g, b] = hex.match(/\w\w/g).map(h => parseInt(h, 16)); let n = 0; for (let i = 0; i < d.length; i += 4) n += Math.abs(d[i] - r) + Math.abs(d[i + 1] - g) + Math.abs(d[i + 2] - b) < 12; return n; }, hex);

const folder = process.env.LOOK, shot = async n => { if (folder) writeFileSync(`${folder}/ed-${n}.png`, await page.picture()); };
/** One key after the other, as a person types. */
const letters = async s => { for (const c of s) await page.type(c); };
const checks = {
  // spec: editor.shows
  async 'what is typed shows in the document'() {
    await fresh();
    assert.equal(await said(), 'Works');
    assert.equal(await dots('ff00aa'), 0);
    await page.type('box{ h = 60, color = "#ff00aa" }');
    await settled();
    assert.ok(await dots('ff00aa') > 1000, `${await dots('ff00aa')} dots`);
  },
  // spec: editor.shows
  async 'a mistake is told with its line, and the document stays'() {
    await fresh();
    const before = await dots('257de0');
    await page.type('nothing("x")\n');
    await settled();
    assert.match(await said(), /^Line 7: .*nothing/);
    assert.ok(await dots('257de0') >= before * .9);
    await page.key('Control+z');
    await settled();
    assert.equal(await said(), 'Works');
  },
  // spec: editor.undo
  async 'undo and redo, step by step'() {
    await fresh();
    await page.type('text("a")'); await sleep(800);
    await page.type('\ntext("b")'); await sleep(800);
    await page.key('Control+z'); await settled();
    assert.equal(await text(), SCRIPT + 'text("a")');
    await page.key('Control+z'); await settled();
    assert.equal(await text(), SCRIPT);
    await page.key('Control+Shift+z'); await settled();
    await page.key('Control+y'); await settled();
    assert.equal(await text(), SCRIPT + 'text("a")\ntext("b")');
  },
  // spec: editor.keys
  async 'Enter goes in after an opening, Tab moves lines, Ctrl+/ makes comments'() {
    await fresh('');
    await page.type('for i = 1, 2 do'); await page.key('Enter');
    assert.equal(await text(), 'for i = 1, 2 do\n  \nend');
    await page.type('text(i)'); await page.key('Enter');
    assert.equal(await text(), 'for i = 1, 2 do\n  text(i)\n  \nend');
    await fresh('text("a")\ntext("b")\n');
    await cursor('text("a")\ntext("b")', true);
    await page.key('Tab');
    assert.equal(await text(), '  text("a")\n  text("b")\n');
    await page.key('Shift+Tab');
    assert.equal(await text(), 'text("a")\ntext("b")\n');
    await page.key('Control+/');
    assert.equal(await text(), '-- text("a")\n-- text("b")\n');
    await page.key('Control+/');
    assert.equal(await text(), 'text("a")\ntext("b")\n');
  },
  // spec: editor.offers
  async 'words are offered, and Tab takes the first'() {
    await fresh();
    await page.type('cha'); await settled();
    assert.match((await chips())[0], /^chart/);
    await page.key('Tab'); await settled();
    assert.match(await text(), /chart\{ "/);
    await fresh();
    await cursor('type = "'); await page.key('Backspace'); await page.type('"li'); await settled();
    assert.ok((await chips()).some(c => /^line/.test(c)), (await chips()).join());
  },
  // spec: editor.offers
  async 'columns of the data are offered after x ='() {
    await fresh(SCRIPT.replace('x = "city"', 'x = ""'));
    await cursor('x = "'); await page.type('c'); await settled();
    assert.ok((await chips()).some(c => /^city/.test(c)), (await chips()).join());
  },
  async 'values of a line are changed without typing'() {
    await fresh();
    await cursor('text("Two');
    const p = await page.run(() => { const i = [...document.querySelectorAll('#code .strip input')].find(i => i.value === 'Two cities.'); i.value = 'Two "towns".'; i.dispatchEvent(new Event('change')); return 1; });
    assert.ok(p); await settled();
    assert.match(await text(), /text\("Two \\"towns\\"\."\)/);
    assert.equal(await said(), 'Works');
  },
  // spec: editor.finds
  async 'find, step, replace one and all'() {
    await fresh();
    await page.key('Control+f'); await settled();
    await page.run(() => document.querySelector('#code .find input').focus());
    await page.type('amount'); await settled();
    assert.match(await page.run(() => document.querySelector('#code .find small').textContent), /1 of 2/);
    await page.key('Enter'); await settled();
    assert.match(await page.run(() => document.querySelector('#code .find small').textContent), /2 of 2/);
    await page.run(() => { const i = document.querySelectorAll('#code .find input')[1]; i.focus(); });
    await page.type('money');
    await tap('All');
    assert.ok(!(await text()).includes('amount'));
    assert.equal((await text()).split('money').length, 3);
    assert.equal(await said(), 'Works');
    await page.key('Escape'); await settled();
    assert.equal(await page.run(() => document.querySelector('#code .find').hidden), true);
  },
  // spec: editor.finds
  async 'find lists the parts of the script'() {
    await fresh();
    await page.key('Control+f'); await settled();
    const parts = await page.run(() => [...document.querySelectorAll('#code .jump button')].map(b => b.innerText.replace(/\s+/g, ' ')));
    for (const p of [/^Page\s*size/, /^Brand color\s*setting/, /^sales\s*data/, /^Sales\s*heading/]) assert.ok(parts.some(x => p.test(x)), `${p} in ${parts}`);
  },
  async 'the guide opens at the word, and its examples work'() {
    await fresh();
    await cursor('chart{ "sales", x');
    await page.key('F1'); await settled();
    assert.equal(await page.run(() => document.querySelector('#code .guide h2')?.textContent.trim()), 'chart');
    await page.until(() => document.querySelectorAll('#code .guide img').length);
  },
  // spec: editor.both
  async 'a tap on an element shows its line, and the line shows the element'() {
    await fresh();
    await page.run(() => document.activeElement.blur());
    const [x, y] = await page.run(() => { const r = document.getElementById('overlay').getBoundingClientRect(); return [r.x, r.y]; });
    // Find the heading by its color, then tap there.
    const spot = await page.run(() => { const c = document.getElementById('scene'), w = c.width, d = c.getContext('2d').getImageData(0, 0, w, c.height).data; for (let i = 0; i < d.length; i += 4) if (Math.abs(d[i] - 0x25) + Math.abs(d[i + 1] - 0x7d) + Math.abs(d[i + 2] - 0xe0) < 9) return [i / 4 % w, Math.floor(i / 4 / w)]; });
    await page.click([x + spot[0] + 2, y + spot[1] + 6]); await settled();
    assert.equal(await page.run(() => document.querySelector('#code .nums u')?.textContent), '4');
    assert.ok((await chips()).some(c => /^Brand color/.test(c)), (await chips()).join());
  },
  async 'Make reusable turns a statement into a component'() {
    await fresh(SCRIPT + 'card{\n  heading("Ann"),\n  text("Rows", { color = "#aa0000" }),\n}\n');
    await cursor('card{'); await tap('Make reusable');
    assert.match(await text(), /component\("Block", \{ title = "Ann", text = "Rows", color = "#aa0000" \}/);
    assert.match(await text(), /\nBlock\{ title = "Ann", text = "Rows" \}/);
    assert.equal(await said(), 'Works');
  },
  // spec: app.settings
  async 'settings change the document, not the script'() {
    await fresh();
    await mode('Customize');
    const c = await page.run(() => { const i = [...document.querySelectorAll('input[type=color], input')].find(i => /^#257de0$/i.test(i.value)); if (!i) return; i.value = '#008000'; i.dispatchEvent(new Event('input', { bubbles: true })); i.dispatchEvent(new Event('change', { bubbles: true })); return 1; });
    assert.ok(c, 'a field for the brand color'); await settled();
    assert.ok(await dots('008000') > 50);
    await mode('Script');
    assert.ok((await text()).endsWith(SCRIPT), 'the script stays as it was');
    assert.match(await text(), /^customized\{ brand = "#008000" \}/);
  },
  // spec: help.slips
  async 'a slip is underlined, told, and mended with one press'() {
    await fresh('local total = 4\nheading("Sum", { sise = 30 })\ntext("It is " .. totl)\n');
    assert.equal(await said(), 'Line 3: there is no value totl. Did you mean total?');
    assert.deepEqual(await page.run(() => [...document.querySelectorAll('#code .tips b:is(.bad, .odd)')].map(b => b.className)), ['bad', 'odd']);
    await cursor('.. tot');
    assert.match((await chips())[0], /^total there is no value totl\. Did you mean total\?/);
    await shot('slip');
    await page.key('Control+.'); await settled();
    assert.match(await text(), /\.\. total\)/); assert.equal(await said(), 'Works · 1 hint');
    await page.key('F8'); await settled();
    await page.key('Control+.'); await settled();
    assert.match(await text(), /\{ size = 30 \}/); assert.equal(await said(), 'Works');
  },
  async 'what is missing at the end is put where it belongs'() {
    await fresh('for i = 1, 3 do\n  if i > 1 then\n    text(i)\nend\nheading("After")\n');
    assert.equal(await said(), "Line 2: this if has no 'end'");
    await cursor('i > 1'); assert.match((await chips())[0], /^Put end/); await page.key('Control+.'); await settled();
    assert.equal(await text(), 'for i = 1, 3 do\n  if i > 1 then\n    text(i)\n  end\nend\nheading("After")\n');
    await fresh('text("Hello)\nheading("After")\n'); await cursor('Hello'); await page.key('Control+.'); await settled();
    assert.equal(await text(), 'text("Hello")\nheading("After")\n');
  },
  // spec: help.holds
  async 'a name tells what it holds, where it is used, and takes another name'() {
    await fresh('local sum = 0\nfor i, r in ipairs{ 3, 5, 8 } do\n  sum += r\nend\nlocal function twice(sum) return sum * 2 end\ntext(`{sum} and {twice(sum)}`)\n');
    await cursor('  su');
    assert.equal(await page.run(() => document.querySelectorAll('#code .tips .use').length), 4);
    let c = await chips(); assert.ok(c.some(c => /^sum = 3, 8, 16$/.test(c)) && !c.some(c => /Adds up/.test(c)), c.join(' | '));
    await cursor('+= r'); c = await chips(); assert.ok(c.some(c => /^r = 3, 5, 8$/.test(c)), c.join(' | ')); await shot('holds');
    await cursor('{su'); await page.key('F12'); await settled();
    assert.equal(await page.run(() => document.querySelector('#code textarea').selectionStart), 6);
    await page.key('F2'); await sleep(100); await page.type('total'); await page.key('Enter'); await settled();
    assert.equal(await text(), 'local total = 0\nfor i, r in ipairs{ 3, 5, 8 } do\n  total += r\nend\nlocal function twice(sum) return sum * 2 end\ntext(`{total} and {twice(total)}`)\n');
    await page.key('Control+z'); await settled(); assert.match(await text(), /^local sum = 0/);
    // One that is there already isn't taken.
    await cursor('ipairs{ 3, 5, 8 } do\n  sum += r'); await page.key('F2'); await sleep(100); await page.type('i'); await page.key('Enter'); await sleep(100);
    assert.match(await page.run(() => document.querySelector('#code .strip').innerText), /taken/); await page.key('Escape');
  },
  // spec: editor.offers
  async 'fields are offered from what is there, and arrows choose'() {
    await fresh('sample{ customer = { name = "Asha", city = "Pune" } }\nlocal sales = data("sales", "month,units\\nJan,3\\n")\nfor i, r in ipairs(rows(sales)) do\n  \nend\n');
    await cursor('do\n  '); await letters('text(r.'); await settled();
    assert.deepEqual((await chips()).slice(0, 2), ['month "Jan"', 'units 3']); await shot('fields');
    await page.key('ArrowDown'); await page.key('ArrowDown'); await page.key('Enter'); await settled();
    assert.match(await text(), /text\(r\.units\)/);
    await cursor('units)'); await letters(' text(payload.cu'); await page.key('Tab'); await letters('.ci'); await settled();
    assert.match((await chips())[0], /^city "Pune"/); await page.key('Tab');
    assert.match(await text(), /payload\.customer\.city\)/);
    await cursor('city)'); await letters(' text("Hi {{ payload.customer.na'); await settled();
    assert.match((await chips())[0], /^name "Asha"/); await page.key('Escape');
    assert.equal(await page.run(() => document.querySelector('#code .asks').hidden), true);
  },
  // spec: editor.keys
  async 'Enter gives a block its end, and Tidy up puts lines in order'() {
    await fresh('text("a")\n');
    await letters('for i = 1, 2 do'); await page.key('Enter'); await letters('text(i)'); await settled();
    assert.equal(await text(), 'text("a")\nfor i = 1, 2 do\n  text(i)\nend'); assert.equal(await said(), 'Works');
    await fresh('text("a")\n'); await letters('local t = {'); await page.key('Enter'); await letters('1');
    assert.equal(await text(), 'text("a")\nlocal t = {\n  1\n}');
    await fresh('for i = 1, 2 do\nif i > 1 then\n      text(i)\nend\nend\n'); await cursor('text(i)');
    await page.key('Shift+Alt+F'); await settled();
    assert.equal(await text(), 'for i = 1, 2 do\n  if i > 1 then\n    text(i)\n  end\nend\n');
  },
  async 'the mouse shows what is under it'() {
    await fresh('local city = "Pune"\ntext("In " .. city)\nheading("x", { sise = 3 })\n');
    const over = async s => { const [x, y] = await page.run(s => { const w = document.createTreeWalker(document.querySelector('#code .sheet > pre:not(.nums)'), NodeFilter.SHOW_TEXT); while (w.nextNode()) { const i = w.currentNode.data.indexOf(s); if (i >= 0) { const r = document.createRange(); r.setStart(w.currentNode, i + 1); r.setEnd(w.currentNode, i + 2); const b = r.getBoundingClientRect(); return [b.x + 3, b.y + 8]; } } }, s); await page.move(x, y); return page.until(() => { const c = document.querySelector('#code .card-tip'); return !c.hidden && c.innerText; }); };
    assert.match(await over('city)'), /city = "Pune"/); await shot('hover');
    await page.move(5, 5); await sleep(200);
    assert.match(await over('sise'), /no option sise/);
  },
  // spec: editor.folds
  async 'any block folds away, and nothing gets lost in it'() {
    const whole = 'local total = 0\nfor i = 1, 3 do\n  if i > 1 then\n    total += i\n    text(`{total}`)\n  end\n  text("x")\nend\ncard{\n  text("one"),\n  text("two", { sise = 9 }),\n}\ntext(`All {total}`)\n';
    const copied = () => page.run(() => { let s; const d = new DataTransfer(), a = document.querySelector('#code textarea'), at = [a.selectionStart, a.selectionEnd]; a.select(); a.dispatchEvent(new ClipboardEvent('copy', { clipboardData: d, bubbles: true, cancelable: true })); s = d.getData('text/plain') || a.value; a.setSelectionRange(...at); return s; });
    const nums = () => page.run(() => document.querySelector('#code .nums').innerText.replace(/[^\d\n]/g, ''));
    await fresh(whole); assert.equal(await said(), 'Works · 1 hint');
    // The arrow beside the line, and the keys.
    await page.click('#code .nums [data-n="2"]'); await settled();
    assert.match(await text(), /^local total = 0\nfor i = 1, 3 do\n  ▸ 5 lines ·\w+\nend\ncard/); assert.equal(await copied(), whole); assert.equal(await said(), 'Works · 1 hint');
    assert.match(await nums(), /^1\n2\n3\n8\n9\n/); await shot('fold');
    await cursor('text("one'); await page.key('Control+Shift+['); await settled(); assert.match(await text(), /card\{\n  ▸ 2 lines ·\w+\n\}/); assert.equal(await copied(), whole);
    // What is written elsewhere leaves the folds alone, and lines are counted in the whole script.
    await cursor('All {total}`)\n'); await page.type('nothing("x")'); await settled(); assert.match(await said(), /^Line 14: /); assert.match(await text(), /▸ 5 lines[^]*▸ 2 lines/);
    await page.key('Control+z'); await settled(); assert.equal(await copied(), whole);
    // A hint opens the fold that it is in.
    await page.key('F8'); await settled(); assert.match(await text(), /sise/); assert.match(await text(), /▸ 5 lines/);
    await page.key('Control+.'); await settled(); assert.match(await text(), /size = 9/);
    // A name changes in folds as well.
    await cursor('local tot'); await page.key('F2'); await sleep(200); await page.type('sum'); await page.key('Enter'); await settled();
    const now = whole.replaceAll('total', 'sum').replace('sise', 'size'); assert.equal(await copied(), now); assert.equal(await said(), 'Works');
    // Lines with a fold among them move in and become comments as a whole.
    await page.click('#code .nums [data-n="2"]'); await settled(); await cursor(await text(), true);
    await page.key('Control+/'); await settled(); assert.equal(await copied(), now.trimEnd().split('\n').map(l => '-- ' + l).join('\n') + '\n');
    await page.key('Control+/'); await settled(); assert.equal(await copied(), now);
    await cursor(await text(), true); await page.key('Tab'); await page.key('Shift+Tab'); await settled(); assert.equal(await copied(), now);
    await page.key('Shift+Alt+F'); await settled(); assert.equal(await copied(), now);
    // All at once, and the search looks into them.
    await page.key('Control+f'); await settled(); if ((await page.run(() => document.querySelector('#code .jump').innerText)).includes('Open all')) { await tap('Open all'); await settled(); }
    assert.equal(await text(), now); await tap('Fold all'); await settled(); assert.equal((await text()).match(/▸/g).length, 2); assert.equal(await copied(), now);
    await page.run(() => { const i = document.querySelector('#code .find input'); i.value = 'two'; i.dispatchEvent(new Event('input')); }); await sleep(100); await tap('card{'); await settled();
    assert.match(await text(), /text\("two"/); assert.equal(await page.run(() => document.querySelectorAll('#code .hits .on').length), 1);
    await tap('Find'); await cursor('▸ 5'); await page.key('Enter'); await settled(); assert.equal(await text(), now);
  },
  // spec: editor.quick
  async 'long scripts stay quick'() {
    await fresh(SCRIPT + Array.from({ length: 4000 }, (_, i) => `-- line ${i}`).join('\n') + '\n');
    const t = await page.run(() => { const a = document.querySelector('#code textarea'), t = performance.now(); for (let i = 0; i < 10; i++) { a.setRangeText('x'); a.dispatchEvent(new Event('input')); } return (performance.now() - t) / 10; });
    assert.ok(t < 120, `${t.toFixed(0)} ms for a letter`);
  },
  async 'signs that belong together, and plain quotes from a phone'() {
    await fresh('');
    await letters('text("a")');
    assert.equal(await text(), 'text("a")', 'what closes is typed over');
    await fresh('');
    await letters('card{ text(');
    assert.equal(await text(), 'card{ text()}');
    await page.key('Backspace');
    assert.equal(await text(), 'card{ text}', 'both go when the first goes');
    await fresh('');
    // Phones put curly quotes and long dashes in place of plain ones.
    await letters('note(\u201cHi\u201d)\n\u2014 a note');
    assert.equal(await text(), 'note("Hi")\n-- a note');
    await fresh('');
    await letters('text("\u201eLabas\u201c")');
    assert.equal(await text(), 'text("\u201eLabas\u201c")', 'quotes of a language stay in words');
  },
  async 'on a phone long lines go on below, and the keyboard leaves room'() {
    await fresh('page{ size = "A4" }\nlocal a = "' + 'long words '.repeat(12) + '"\nheading("Ends")\ntext("last")', { width: 390, height: 844, mobile: true });
    await settled();
    // The number of a line stands beside its first row.
    const off = await page.run(() => { const h = 20, pre = document.querySelector('#code .sheet > pre:not(.nums)'), box = pre.getBoundingClientRect().top + 10, walk = document.createTreeWalker(pre, NodeFilter.SHOW_TEXT); let n; while ((n = walk.nextNode()) && !n.data.includes('Ends')); const r = document.createRange(); r.setStart(n, 0); r.setEnd(n, 4); const row = Math.round((r.getBoundingClientRect().top - box) / h), nums = document.querySelector('#code .nums').textContent.split('\n'); return [row, nums.findIndex(x => x === '3')]; });
    assert.ok(off[0] > 4 && Math.abs(off[0] - off[1]) < .5, off.join());
    assert.ok(await page.run(() => document.querySelector('#code .scroll').scrollWidth <= document.querySelector('#code .scroll').clientWidth + 1), 'nothing to scroll sideways');
    await page.run(() => { Object.defineProperty(window, 'innerHeight', { value: 1200 }); visualViewport.dispatchEvent(new Event('resize')); }); await settled();
    // With room above the keys a strip of the result stays, and goes to the element of the line.
    const strip = await page.run(() => { const s = document.querySelector('#stage').getBoundingClientRect(), c = document.querySelector('#code').getBoundingClientRect(); return [s.height, c.height, c.top - s.bottom]; });
    assert.ok(strip[0] > 80 && strip[1] > strip[0] * 1.8 && strip[2] >= -1, strip.join());
    await cursor('text("last")'); await tap('{ }'); await settled();
    assert.match(await text(), /text\("last"\)\{  \}$/);
    await page.run(() => document.querySelector('#code textarea').blur()); await sleep(300);
    assert.notEqual(await page.run(() => getComputedStyle(document.querySelector('#stage')).display), 'none');
  },
  // spec: editor.finds
  async 'words stay whole in long lines, in any script, and what is found is marked where it stands'() {
    await fresh('page{ size = "A4" }\nlocal a = "' + 'यह रिपोर्ट व्यक्तित्व के बारे में है '.repeat(6) + '日本語の長い文章です。'.repeat(8) + '"\n\n  \nheading("Ends")', { width: 390, height: 844, mobile: true });
    await settled();
    const fits = () => page.run(() => { const a = document.querySelector('#code textarea'), u = document.querySelector('#code .sheet > pre:not(.nums)'), n = document.querySelector('#code .nums'); return [a.scrollHeight - u.scrollHeight, n.textContent.split('\n').length - 1 - Math.round((u.lastChild.getBoundingClientRect().bottom - u.firstChild.getBoundingClientRect().top) / 20), u.children.length - a.value.split('\n').length]; });
    assert.deepEqual(await fits(), [0, 0, 0]);
    // Lines that come, go and change are drawn one by one.
    for (const s of ['-- new\n', '\n\n', 'text("x")\n']) { await cursor('heading('); await page.run(s => { const a = document.querySelector('#code textarea'), p = a.value.indexOf('heading('); a.setRangeText(s, p, p, 'end'); a.dispatchEvent(new Event('input')); }, s); await settled(); assert.deepEqual(await fits(), [0, 0, 0], s); }
    await tap('Find');
    await page.run(() => { const w = document.querySelector('#code .find input'); w.value = 'बारे'; w.oninput(); }); await settled();
    const off = await page.run(() => { const u = document.querySelector('#code .sheet > pre:not(.nums)'), walk = document.createTreeWalker(u, NodeFilter.SHOW_TEXT), r = document.createRange(); while (walk.nextNode()) { const i = walk.currentNode.data.indexOf('बारे'); if (i >= 0) { r.setStart(walk.currentNode, i); r.setEnd(walk.currentNode, i + 4); break; } } const a = r.getBoundingClientRect(), b = document.querySelector('#code .hits b').getBoundingClientRect(); return [a.left - b.left, a.width - b.width, (a.top + a.bottom - b.top - b.bottom) / 2]; });
    assert.ok(Math.abs(off[0]) < 1.5 && Math.abs(off[1]) < 1.5 && Math.abs(off[2]) < 6, off.join());
  },
  // spec: editor.keys
  async 'Alt moves and copies lines, and says whether long ones go on below'() {
    await fresh('page{ size = "A4" }\ntext("one")\ntext("two")\ntext("three")', { width: 1200, height: 800 });
    const alt = (key, code, shiftKey = false) => page.run((key, code, shiftKey) => document.querySelector('#code textarea').dispatchEvent(new KeyboardEvent('keydown', { key, code, altKey: true, shiftKey, bubbles: true, cancelable: true })), key, code, shiftKey).then(settled);
    await cursor('text("one")'); await alt('ArrowDown', 'ArrowDown');
    assert.match(await text(), /"two"\)\ntext\("one"\)\ntext\("three"\)$/);
    await alt('ArrowDown', 'ArrowDown'); await alt('ArrowDown', 'ArrowDown');
    assert.match(await text(), /"three"\)\ntext\("one"\)$/, 'and stays at the end');
    await alt('ArrowUp', 'ArrowUp'); await alt('ArrowDown', 'ArrowDown', true);
    assert.match(await text(), /"two"\)\ntext\("one"\)\ntext\("one"\)\ntext\("three"\)$/);
    const on = () => page.run(() => document.querySelector('#code').classList.contains('wraps')), was = await on();
    await alt('z', 'KeyZ'); assert.notEqual(await on(), was); await alt('z', 'KeyZ'); assert.equal(await on(), was);
    await page.run(() => localStorage.removeItem('lilavati.wrap'));
  },
  // spec: editor.folds
  async 'a long table is one line in the editor, and whole in the document'() {
    const rows = Array.from({ length: 60 }, (_, i) => `Skill ${i},"You do ${i} well."`).join('\n'), whole = `page{ size = "A4", title = "T" }\ntexts("work", [==[\nskill,en\n${rows}\n]==])\ntext(say("work", { skill = "Skill 7" }))\ntext("end")\n`;
    await fresh();
    const paste = s => page.run(s => { const a = document.querySelector('#code textarea'); a.focus(); a.value = s; a.setSelectionRange(s.length, s.length); a.dispatchEvent(new InputEvent('input', { inputType: 'insertFromPaste' })); }, s).then(settled);
    const kept = () => page.run(() => { let s; const d = new DataTransfer(), a = document.querySelector('#code textarea'), at = [a.selectionStart, a.selectionEnd]; a.select(); a.dispatchEvent(new ClipboardEvent('copy', { clipboardData: d, bubbles: true, cancelable: true })); a.setSelectionRange(...at); return d.getData('text/plain') || a.value; });
    await paste(whole);
    assert.match(await text(), /texts\("work", \[==\[\n▸ 60 rows, \d KB ·\w+\n\]==\]\)\ntext\(say/);
    assert.equal(await said(), 'Works'); assert.equal(await kept(), whole, 'copied as a whole');
    // Lines are counted as if nothing was folded.
    assert.match(await page.run(() => document.querySelector('#code .nums').textContent), /1\n2\n3\n64\n65\n66/);
    await page.type('nothing("x")'); await settled();
    assert.match(await said(), /^Line 67: /);
    await page.key('Control+z'); await settled();
    // The line itself can't be typed into.
    await cursor('▸ 60 rows'); await page.type('zzz'); await settled();
    assert.equal(await kept(), whole);
    // Find looks into it.
    await tap('Find'); await page.run(() => { const i = document.querySelector('#code .find input'); i.value = 'you do 33'; i.dispatchEvent(new Event('input')); }); await sleep(100);
    assert.match(await page.run(() => document.querySelector('#code .jump').innerText), /work\s*1 ×/);
    await page.run(() => { const [i, by] = document.querySelectorAll('#code .find input'); i.value = 'You do'; i.dispatchEvent(new Event('input')); by.value = 'You can do'; [...document.querySelectorAll('#code .find button')].find(b => b.innerText === 'All').click(); }); await settled();
    assert.equal(await kept(), whole.replaceAll('You do', 'You can do')); assert.match(await text(), /▸ 60 rows/);
    await tap('Find');
    // Open and closed again.
    await cursor('texts("work", [==[\n'); await tap('Show it here'); await settled();
    assert.equal(await text(), whole.replaceAll('You do', 'You can do'));
    await tap('Fold away'); await settled(); assert.match(await text(), /▸ 60 rows/);
  },
  async 'on a phone: editor and document in turn, nothing sticks out'() {
    await fresh(SCRIPT, { width: 320, height: 568, phone: true });
    const out = await page.run(() => [...document.querySelectorAll('#code .bar button, #top button')].filter(b => b.offsetParent && b.getBoundingClientRect().right > 320).map(b => b.ariaLabel || b.innerText));
    assert.deepEqual(out, [], 'all buttons are in sight on the smallest phone');
    await fresh(SCRIPT, { width: 390, height: 800, phone: true });
    const wide = await page.run(() => [document.documentElement.scrollWidth, [...document.querySelectorAll('#code, #code .bar, #top')].map(e => Math.round(e.getBoundingClientRect().right))]);
    assert.ok(wide[0] <= 390 && wide[1].every(r => r <= 391), JSON.stringify(wide));
    const small = await page.run(() => [...document.querySelectorAll('#code .bar button, #top button')].filter(b => b.offsetParent).map(b => [b.innerText || b.ariaLabel, Math.round(b.getBoundingClientRect().height)]).filter(b => b[1] < 32));
    assert.deepEqual(small, [], 'buttons too small for a finger');
  },
};
const examples = JSON.parse(await (async () => { await fresh(); return page.run(async () => { const r = await fetch('app.js'); const m = [...(await r.text()).matchAll(/examples\/([a-z0-9]+)\.lua/g)].map(m => m[1]); return JSON.stringify([...new Set(m)]); }); })());
checks['every example opens without a mistake'] = async () => {
  const names = examples.length > 5 ? examples : ['script', 'talent', 'insights', 'invoice', 'finance', 'website', 'paper', 'web', 'slides', 'assessment'];
  for (const n of names) {
    await page.close();
    page = await browser.open(at({ open: `examples/${n}.lua` }));
    await page.until(() => document.documentElement.dataset.ready);
    await mode('Script');
    await page.until(() => document.querySelector('#code textarea')?.value.length > 50); await settled();
    assert.equal(await said(), 'Works', n);
    assert.deepEqual(page.errors, [], n);
  }
};
for (const [name, f] of Object.entries(checks)) checks[name] = async () => { if (page) page.errors.length = 0; await f(); assert.deepEqual(page.errors.filter(e => !/favicon|net::/.test(e)), [], 'errors of the page'); };
await suite('Script editor', checks, only);
await browser.stop();
place.stop();
