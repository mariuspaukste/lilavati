// Trying styles and choosing one: by tapping in the page, and as Claude does it.
//   node tests/styles.mjs dist dist/lilavati.wasm, or http://127.0.0.1:8080/?native native
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { chrome, site, sleep, suite } from './chrome.mjs';
import { script, server, start } from './kit.mjs';

const [at = 'dist', where = 'dist/lilavati.wasm', ...only] = process.argv.slice(2), place = await site(at), browser = await chrome();
await start(where);
const SRC = 'page{ size = "A4", title = "Quarter" }\nlocal c = setting("color", "#7a1f3d")\ndata("s", [[m,n\n2026-01,500\n2026-02,700]])\nheading("Quarter")\ntext("Words that stay.")\nrow{ kpi("One", 5), kpi("Two", 7) }\nchart{ "s", x = "m", y = "n" }\ntable{ "s" }\n';
let page;
const open = async size => { await page?.close(); page = await browser.open(place.url, size); await page.until(() => document.documentElement.dataset.ready); await page.run(s => { const a = document.querySelector('#code textarea'); a.focus(); a.value = s; a.dispatchEvent(new Event('input')); a.blur(); }, SRC); await sleep(500); };
const press = async (words, within = 'body') => { await page.click(await page.until((w, q) => { const b = [...document.querySelectorAll(q + ' button')].find(b => b.offsetParent && (b.getAttribute('aria-label') === w || b.innerText.trim().toLowerCase().startsWith(w.toLowerCase()))); if (!b) return; b.scrollIntoView({ block: 'center' }); const r = b.getBoundingClientRect(); return r.width && [r.x + r.width / 2, r.y + Math.min(r.height / 2, 60)]; }, words, within)); await sleep(350); };
const text = () => page.run(() => document.querySelector('#code textarea').value), shown = () => page.until(() => { const i = [...document.querySelectorAll('.looks img')]; return i.length > 8 && i.every(x => x.naturalWidth > 100) && i.map(x => x.src).length; });
const use = async (s, name, args = {}, session = 'a') => { const r = await s.space.mcp({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }, session); return { bad: r.result.isError, all: r.result.content, text: r.result.content.map(c => c.text ?? '').join('\n') }; };
const checks = {
  async 'app.styles: on a phone, tap one, tap another, and back to how it was'() {
    await open({ width: 390, height: 844, phone: true }); await press('Menu', 'header, body'); await press('Style', '#pop'); await shown();
    if (process.env.LOOK) writeFileSync('/tmp/w/styles-phone.png', await page.picture());
    const pictures = await page.run(() => { const o = new Set(), c = document.createElement('canvas'), g = c.getContext('2d', { willReadFrequently: true }); c.width = 60; c.height = 80; for (const i of document.querySelectorAll('.looks img')) { g.drawImage(i, 0, 0, 60, 80); o.add(g.getImageData(0, 0, 60, 80).data.join()); } return o.size; }); assert.equal(pictures, 9, 'each looks otherwise');
    const wry = await page.run(() => [...document.querySelectorAll('.looks img')].map(i => { const w = i.clientWidth, h = i.clientHeight; return [i.naturalWidth, i.naturalHeight, w, h, Math.abs(w / h - i.naturalWidth / i.naturalHeight) > 0.03]; }).filter(x => x[4])); assert.deepEqual(wry, [], 'no picture is squeezed');
    await press('editorial', '.looks'); assert.match(await text(), /^style\("editorial"\)\npage/); assert.equal(await page.run(() => document.querySelector('.looks [aria-pressed=true]').dataset.name), 'editorial');
    await press('bold', '.looks'); assert.match(await text(), /^style\("bold"\)\npage/); assert.equal((await text()).match(/style\(/g).length, 1);
    assert.ok(await page.run(() => { const d = document.querySelector('#sheet'); return d.scrollWidth <= d.clientWidth + 1; }), 'nothing sticks out');
    await press('As it was', '#sheet'); assert.equal((await text()).trim(), SRC.trim()); assert.deepEqual(page.errors, []);
  },
  async 'app.styles: kept, and one step back in the script undoes it'() {
    await open({ width: 1200, height: 900 }); await press('Menu', 'header, body'); await press('Style', '#pop'); await shown(); await press('formal', '.looks'); await press('Done', '#sheet'); assert.match(await text(), /style\("formal"\)/);
    await page.click('#undo'); await sleep(300); assert.doesNotMatch(await text(), /style/); assert.match(await text(), /Words that stay/); assert.deepEqual(page.errors, []);
  },
  async 'claude.styles: a picture of all, some larger, one taken, and a draft in a document of somebody else'() {
    const s = server(); await use(s, 'open', { name: 'Q' }); await use(s, 'write_script', { script: SRC });
    const all = await use(s, 'styles'); assert.equal(all.all.filter(c => c.type === 'image').length, 1); assert.equal(all.text.match(/^- \w+: /gm).length, 9); assert.doesNotMatch(script(s.space, 'Q'), /style\(/, 'looking changes nothing');
    const two = await use(s, 'styles', { only: ['calm', 'sharp'] }); assert.equal(two.text.match(/^- /gm).length, 2); assert.ok((await use(s, 'styles', { only: ['nice'] })).bad);
    assert.match((await use(s, 'styles', { style: 'calm' })).text, /^Done/); assert.match(script(s.space, 'Q'), /^style\("calm"\)/); await use(s, 'styles', { style: 'sharp' }); assert.match(script(s.space, 'Q'), /^style\("sharp"\)\npage/);
    await use(s, 'open', { name: 'Q' }, 'b'); assert.match((await use(s, 'styles', { style: 'night' }, 'b')).text, /waits for the person/); assert.match(script(s.space, 'Q'), /sharp/);
  },
  async 'claude.round: all slips in one answer, lines replaced by number, numbers that nobody can prove'() {
    const s = server(); await use(s, 'open', { name: 'Q' });
    let r = await use(s, 'write_script', { script: SRC.replace('heading(', 'hedding(').replace('chart{ "s"', 'chart{ colour = "red", "s"').replace('kpi("Two"', 'kpy("Two"') }); for (const w of ['Did you mean heading', 'no option colour', 'Did you mean kpi']) assert.ok(r.text.includes(w), `${w}: ${r.text}`); assert.doesNotMatch(r.text, /no value s\./);
    r = await use(s, 'write_script', { script: SRC.replace('Words that stay.', 'Sales grew by 40% to 1,200, not by 31%.') }); assert.match(r.text, /typed by hand/); assert.match(r.text, /31%/); assert.doesNotMatch(r.text, /40% in|1,200 in/);
    r = await use(s, 'edit_script', { edits: [{ from: 7, to: 7, new: 'text("Up {{ fmt(40) }} %")\ntext("Two")' }, { after: 0, new: '-- first' }, { old: 'kpi("One", 5)', new: 'kpi("First", 5)' }] }); assert.match(r.text, /^Done/, r.text); const l = script(s.space, 'Q').split('\n'); assert.equal(l[0], '-- first'); assert.match(l.join('\n'), /text\("Two"\)\nrow\{ kpi\("First", 5\)/);
    assert.ok((await use(s, 'edit_script', { edits: [{ from: 90, new: 'x' }] })).bad); assert.ok((await use(s, 'edit_script', { edits: [{ from: 1, to: 3, new: 'x' }, { from: 2, to: 2, new: 'y' }] })).bad); assert.equal(script(s.space, 'Q'), l.join('\n'), 'nothing was changed');
  },
  async 'claude.overview: all pages in one picture, and what the data holds'() {
    const s = server(); await use(s, 'open', { name: 'Q' }); await use(s, 'write_script', { script: SRC + 'newpage()\ntext("a")\n'.repeat(14) }); let r = await use(s, 'picture', { view: 'all' }); assert.match(r.text, /Pages 1 to 12 of 15.*page = 13/); assert.equal(r.all.filter(c => c.type === 'image').length, 1); assert.match((await use(s, 'picture', { view: 'all', page: 13 })).text, /Pages 13 to 15 of 15/);
    assert.match((await use(s, 'look')).text, /n: 500 to 700, sum 1200, average 600/);
  },
};
await suite('Styles, and building reports with Claude', checks, only);
await browser.stop(); place.stop(); process.exit(process.exitCode);
