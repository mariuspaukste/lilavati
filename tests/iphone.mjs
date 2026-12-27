// Writing on an iPhone. There is none here, so Chrome gets a screen of its size
// and a keyboard that acts as in Safari: it comes when a field is entered whose
// inputmode isn't "none", lies over the page without making it smaller, tells
// that only through visualViewport, may push the page up, and leaves it pushed.
//   node tests/iphone.mjs dist [-p FOLDER for pictures] [part of a name…]
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { chrome, site, sleep, suite } from './chrome.mjs';

const args = process.argv.slice(2), p = args.indexOf('-p'), folder = p < 0 ? '' : args.splice(p, 2)[1], [where = 'dist', ...only] = args;
const place = await site(where), browser = await chrome();
// The page in Safari with its bars, and what the keyboard with its own bar takes of it.
const SIZES = { se: [375, 553, 260], usual: [390, 664, 290], large: [430, 739, 300], side: [750, 342, 200] };
const SCRIPT = `page{ size = "A4", title = "Test" }
sample{ name = "Asha", score = 8 }
local brand = setting("brand", "#257de0", { label = "Brand color" })
heading("Your report", { color = brand })
text("Written for you.", { size = 14 })

-- What was measured
card{ gap = 8,
  text("Leadership", { size = 18 }),
  text("You decide with ease and give others a clear direction, also when there is little time to think.") }
text("The end.")
`;
let page, size, shots = 0;
async function phone(name = 'usual', script = SCRIPT, push = 0) {
  await page?.close();
  size = SIZES[name];
  page = await browser.open(place.url, { width: size[0], height: size[1], phone: true });
  await page.until(() => document.documentElement.dataset.ready);
  await page.until(() => document.querySelector('#code textarea')?.value.length > 50);
  await page.run((s, keys, push) => {
    const real = visualViewport, tell = () => ['resize', 'scroll'].forEach(e => real.dispatchEvent(new Event(e))), look = { up: false, left: 0 };
    const board = document.createElement('div');
    board.style.cssText = `position:fixed;z-index:99;left:0;right:0;bottom:0;height:${keys}px;display:none;background:repeating-linear-gradient(#cdd1d8 0 8px, #fff 8px 46px, #cdd1d8 46px 54px)`;
    document.documentElement.append(board);
    Object.defineProperty(window, 'visualViewport', { value: { get height() { return innerHeight - (look.up ? keys : look.left ? 24 : 0); }, width: innerWidth, scale: 1, get offsetTop() { return look.up ? push : look.left; }, addEventListener() {} } });
    const set = up => { if (look.up === up) return; look.left = !up && push ? 24 : 0; look.up = up; board.style.display = up ? 'block' : 'none'; board.style.bottom = up ? -push + 'px' : 0; tell(); };
    const wants = e => e?.matches?.('textarea, input:not([type=color]):not([type=checkbox]):not([type=range])') && e.inputMode !== 'none';
    document.addEventListener('focusin', e => set(wants(e.target)));
    // Also a field that is taken off the page takes the keyboard with it.
    setInterval(() => { if (!wants(document.activeElement)) set(false); }, 40);
    window.board = look;
    const a = document.querySelector('#code textarea'); a.value = s; a.dispatchEvent(new Event('input')); a.blur();
  }, script, size[2], push);
  await sleep(500);
}
const up = () => page.run(() => board.up), text = () => page.run(() => document.querySelector('#code textarea').value), picked = () => page.run(() => document.querySelector('#code').classList.contains('picked'));
/** Where these words of the script are on the screen. */
const spot = s => page.run(s => { const u = document.querySelector('#code .sheet > pre:not(.nums)'), w = document.createTreeWalker(u, NodeFilter.SHOW_TEXT), r = document.createRange(), v = document.querySelector('#code .scroll'); while (w.nextNode()) { const i = w.currentNode.data.indexOf(s); if (i >= 0) { r.setStart(w.currentNode, i); r.setEnd(w.currentNode, i + s.length); let b = r.getClientRects()[0]; const h = v.getBoundingClientRect(); if (b.top < h.top || b.bottom > h.bottom) { v.scrollTop += b.top - h.top - h.height / 2; b = r.getClientRects()[0]; } return [b.x + b.width / 2, b.y + b.height / 2]; } } throw new Error('not to be seen: ' + s); }, s);
const line = async s => { await page.touch(await spot(s)); await sleep(450); };
const press = async s => { const at = await page.until(s => { const b = [...document.querySelectorAll('#code button')].find(b => b.offsetParent && (b.innerText.trim() === s || b.ariaLabel === s)); if (!b) return; b.scrollIntoView({ block: 'nearest', inline: 'center' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, s); await page.touch(at); await sleep(450); };
const box = q => page.run(q => { const e = document.querySelector(q); if (!e || !e.getClientRects().length) return null; const r = e.getBoundingClientRect(); return { top: r.top, end: r.bottom, high: r.height, wide: r.width }; }, q);
const shot = async name => { if (folder) writeFileSync(`${folder}/iphone-${String(++shots).padStart(2, '0')}-${name}.png`, await page.picture()); };
/** Nothing that can be pressed is under the keyboard or beside the screen, and no field makes Safari enlarge the page. */
async function sound(name) {
  await shot(name);
  const wrong = await page.run((keys, push) => {
    const out = [], end = innerHeight - (board.up ? keys - push : 0);
    for (const e of document.querySelectorAll('#code button, #code input, #code textarea, #code select')) {
      if (!e.getClientRects().length) continue;
      const r = e.getBoundingClientRect(), name = (e.ariaLabel || e.innerText || e.tagName).trim().slice(0, 20);
      if (e.matches('input:not([type=color]):not([type=checkbox]), select, textarea') && !e.ariaLabel?.startsWith('Script') && parseFloat(getComputedStyle(e).fontSize) < 16) out.push('small letters: ' + name);
      if (e.closest('.scroll, .guide')) continue;
      if (r.bottom > end + 1) out.push(`covered: ${name} ${r.bottom} > ${end}`);
      if (e.tagName === 'BUTTON' && !e.closest('.grip') && r.height < 36) out.push(`low: ${name} ${r.height}`);
      if (!e.closest('.roll, .jump') && (r.right > innerWidth + 1 || r.left < -1)) out.push('beside: ' + name);
    }
    if (document.documentElement.scrollWidth > innerWidth) out.push('the page is too wide');
    return out;
  }, size[2], await page.run(() => visualViewport.offsetTop));
  assert.deepEqual(wrong, [], name);
}
const checks = {
  // spec: editor.both
  async 'a tap chooses a line without the keyboard, and shows it in the result'() {
    for (const s of Object.keys(SIZES)) {
      await phone(s); await sound(s + '-begin');
      await line('Written');
      assert.equal(await up(), false, s); assert.equal(await picked(), true, s);
      await sound(s + '-line');
      const frame = await page.run(() => document.querySelectorAll('#marks > div').length), stage = await box('#stage'), code = await box('#code .scroll');
      assert.equal(frame, 1, 'the element has a frame'); assert.ok(stage.high > 100 && code.high > 80, JSON.stringify([s, stage, code]));
    }
  },
  // spec: editor.without
  async 'numbers, lines and copies change without the keyboard'() {
    await phone(); await line('Written');
    await press('More size'); assert.match(await text(), /for you\.", \{ size = 15 \}/);
    await press('Move up'); assert.match(await text(), /size = 15 \}\)\nheading/);
    await press('Move down'); assert.match(await text(), /color = brand \}\)\ntext\("Written/);
    await press('Copy'); assert.equal((await text()).match(/Written/g).length, 2);
    await press('Delete'); assert.equal((await text()).match(/Written/g).length, 1);
    assert.equal(await up(), false);
    // A card moves as a whole, and in it only what can stand elsewhere.
    await line('Leadership'); assert.equal(await page.run(() => [...document.querySelectorAll('#code .strip button')].some(b => /^Move/.test(b.ariaLabel))), false);
    await line('gap'); await press('Move down');
    assert.match(await text(), /What was measured\ntext\("The end\."\)\ncard\{ gap = 8,[^]*to think\."\) \}\n$/);
    assert.equal(await page.run(() => document.querySelector('#code .said').textContent), 'Works');
    await press('Close'); assert.equal(await picked(), false);
  },
  // spec: editor.without
  async 'a hint is mended with one tap, and a name tells what it holds'() {
    await phone();
    await page.run(() => { const a = document.querySelector('#code textarea'); a.value = 'local total = 0\nfor i, n in ipairs{ 3, 5 } do\n  total += n\nend\nheading("Sum", { sise = 30 })\ntext(`{total}`)\n'; a.dispatchEvent(new Event('input')); }); await sleep(500);
    await line('heading'); assert.equal(await up(), false);
    await page.touch('#code .strip .tip'); await sleep(500);
    assert.match(await text(), /\{ size = 30 \}/); assert.equal(await up(), false);
    await line('total +='); assert.match(await page.run(() => document.querySelector('#code .strip').innerText.replace(/\s+/g, ' ')), /total = 3, 8/);
    await press('Rename'); await page.type('all'); await page.key('Enter'); await sleep(400);
    assert.match(await text(), /^local all = 0[^]*all \+= n[^]*`\{all\}`/);
  },
  // spec: editor.folds
  async 'a block folds with one tap, and opens with one'() {
    await phone(); const whole = 'heading("A")\ncard{ gap = 8,\n  text("one"),\n  text("two"),\n  text("three"),\n}\ntext("The end.")\n';
    await page.run(s => { const a = document.querySelector('#code textarea'); a.value = s; a.dispatchEvent(new Event('input')); }, whole); await sleep(500);
    await line('gap'); await press('Fold away'); await sleep(200);
    assert.match(await text(), /gap[^\n]*\n\s*▸ \d+ lines/); assert.equal(await up(), false); await sound('fold');
    await line('▸'); await sleep(200); assert.equal(await text(), whole); assert.equal(await up(), false);
  },
  // spec: editor.keyboard
  async 'words are typed below the result, which follows'() {
    for (const s of ['se', 'usual', 'large']) {
      await phone(s); await line('Written');
      await page.touch('#code .strip textarea'); await sleep(400);
      assert.equal(await up(), true);
      await sound(s + '-words');
      const stage = await box('#stage'), code = await box('#code');
      assert.ok(stage.high > code.high * 1.7, `${s}: result ${stage.high}, field ${code.high}`);
      await page.run(() => { const f = document.activeElement; f.setSelectionRange(f.value.length, f.value.length); }); await page.type(' And "more".'); await sleep(500);
      assert.match(await text(), /Written for you\. And \\"more\\"\."/); assert.equal(await up(), true, 'and the keyboard stays');
      await press('Done'); assert.equal(await up(), false); assert.equal(await picked(), true);
      assert.equal((await text()).match(/more/g).length, 1); await sound(s + '-after');
    }
  },
  // spec: editor.keyboard
  async 'a second tap is for typing: the script has the room, with one row of help'() {
    for (const s of Object.keys(SIZES)) {
      await phone(s); await line('Written'); await line('Written');
      assert.equal(await up(), true, s); await sound(s + '-keys');
      const code = await box('#code .scroll'), foot = await box('#code .foot'), seen = size[1] - size[2];
      assert.ok(foot.high <= 50, `${s}: ${foot.high}`); assert.ok(code.high >= Math.min(200, seen - 55), `${s}: ${code.high} of ${seen} for the script`);
      await page.run(() => { const a = document.querySelector('#code textarea'), i = a.value.indexOf('text("The end') ; a.setSelectionRange(i, i); }); await page.type('hea'); await sleep(400);
      await sound(s + '-offers'); assert.equal((await box('#code .foot')).high, foot.high, 'suggestions take no more room');
      if (s === 'side') { const c = await box('#code'), r = await box('#stage'); assert.ok(Math.abs(c.wide + r.wide - size[0]) < 2 && r.high > 120, 'the result is beside the script'); }
      const y = await spot('hea'); assert.ok(y[1] < seen - 48 && y[1] > code.top, 'the cursor is in sight');
      await page.touch('#code .strip .first'); await sleep(400); assert.match(await text(), /heading\("[^]*text\("The end/, (await text()).slice(-90)); assert.equal(await up(), true);
      await press('Done'); assert.equal(await up(), false); assert.equal(await picked(), true); await sound(s + '-done');
    }
  },
  async 'the button types at the end of the chosen line, also of one chosen in the result'() {
    await phone(); await page.touch([70, 95]); await sleep(500);
    assert.equal(await picked(), true); assert.equal(await up(), false);
    await press('Type'); assert.equal(await up(), true); await page.type('X'); await sleep(300);
    assert.match(await text(), /heading\("Your report", \{ color = brand \}\)X/);
  },
  // spec: editor.keyboard
  async 'a page that Safari pushed up is put right, and stays so afterwards'() {
    await phone('usual', SCRIPT, 80); await line('The end'); await line('The end');
    await sound('pushed'); const top = await box('body');
    assert.ok(Math.abs(top.top - 80) < 1, 'it goes with what is seen');
    await press('Done'); assert.equal((await box('body')).top, 0); await sound('pushed-after');
  },
  // spec: editor.keyboard
  async 'a mistake is told above the keyboard, and in full'() {
    await phone(); await line('The end'); await line('The end'); await page.run(() => { const a = document.querySelector('#code textarea'), i = a.value.indexOf('text("The end'); a.setSelectionRange(i, i); }); await page.type('nothing("x") '); await sleep(2100);
    await sound('mistake'); const said = await box('#code .said.bad'); assert.ok(said && said.end <= size[1] - size[2]);
  },
  async 'search and guide work with the keyboard'() {
    await phone(); await press('Find'); await page.touch('#code .find input'); await sleep(400); await page.type('direction'); await sleep(400);
    assert.equal(await up(), true); await sound('find'); assert.ok((await box('#code .scroll')).high > 60);
    await press('Close'); assert.equal(await picked(), true, 'the line that was found is chosen'); await press('Close'); await press('Guide'); await page.touch('#code .guide input'); await sleep(400); await page.type('chart'); await sleep(400);
    await sound('guide'); assert.ok((await box('#code .guide .body')).high > 250);
  },
  async 'fields of Customize and of the texts stay above the keyboard'() {
    const LONG = SCRIPT.replace('heading(', 'local who = setting("who", "Reader", { label = "For" })\nlocal by = setting("by", "", { label = "By" })\nlocal place = setting("place", "Pune", { label = "Place" })\nwords[==[\nkey,en,hi\nhello,Hello,नमस्ते\nbye,Goodbye,अलविदा\n]==]\nheading(');
    for (const s of ['se', 'usual']) {
      await phone(s, LONG);
      const menu = async (q, n) => { await page.touch(q); await sleep(300); await page.touch(await page.run(n => { const r = [...document.querySelectorAll('#pop button')].find(b => b.innerText.startsWith(n)).getBoundingClientRect(); return [r.x + 40, r.y + r.height / 2]; }, n)); await sleep(600); };
      const over = async (q, what) => { await page.touch(q); await sleep(500); await shot(`${s}-${what}`); const f = await page.run(() => { const e = document.activeElement, r = e.getBoundingClientRect(), t = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return { tag: e.tagName, top: r.top, end: r.bottom, seen: t === e || e.contains(t), letters: parseFloat(getComputedStyle(e).fontSize) }; }); assert.equal(await up(), true, what); assert.ok(f.seen && f.top >= 0 && f.end <= size[1] - size[2], JSON.stringify([s, what, f])); assert.ok(f.letters >= 16, `${what}: ${f.letters}`); };
      await menu('#mode', 'Customize'); await page.run(() => { const f = document.querySelector('#fillbar'); if (f?.offsetParent) f.click(); }); await sleep(400);
      await page.run(() => { const f = [...document.querySelectorAll('#props input')].filter(e => e.offsetParent && !/color|checkbox|range|file/.test(e.type)).at(-1); f.dataset.last = 1; });
      await over('#props [data-last]', 'customize');
      const stage = await box('#stage'), panel = await box('#props'); assert.ok(panel.top - stage.top > 50, `the result is still to be seen: ${panel.top - stage.top}`);
      await page.run(() => document.activeElement.blur()); await sleep(300);
      await menu('#menu', 'Texts'); await page.touch(await page.run(() => { const e = [...document.querySelectorAll('dialog *')].filter(e => !e.children.length && e.textContent.trim() === 'Goodbye').at(-1), r = e.getBoundingClientRect(); return [r.x + 10, r.y + r.height / 2]; })); await sleep(600);
      await page.run(() => { [...document.querySelectorAll('dialog textarea, dialog input')].filter(e => e.offsetParent && !/search|file|checkbox/.test(e.type)).at(-1).dataset.text = 1; });
      await over('dialog [data-text]', 'texts');
    }
  },
};
await suite('Writing on an iPhone', checks, only);
await browser.stop(); place.stop();
