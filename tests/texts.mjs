// The library of texts in the page: try facts, change a text, send it to a
// translator and take it back.
//   node tests/texts.mjs dist
import assert from 'node:assert/strict';
import { chrome, site, sleep, suite } from './chrome.mjs';
const [where = 'dist', ...only] = process.argv.slice(2);
const place = await site(where), browser = await chrome();
const SCRIPT = `page{ size = "A4", title = "T" }
texts("skills", [==[
skill,part,score,en,lt
Listening,line,7-10,"{name} hears, and asks.","{name} girdi ir klausia."
Listening,line,1-3,{name} talks first.,
,line,,{name} does this like most.,{name} tai daro kaip dauguma.
Listening,tip,1-3,Count to three.,
]==])
for _, s in ipairs{ 9, 5, 2 } do text(say("skills", { skill = "Listening", part = "line", score = s, name = "Rasa" })) end
`;
let page;
async function fresh(size, script = SCRIPT) {
  await page?.close();
  page = await browser.open(place.url, size);
  await page.until(() => document.documentElement.dataset.ready);
  await page.run(() => { window.files = []; const make = URL.createObjectURL; URL.createObjectURL = b => { if (b.type !== 'image/png') b.text().then(t => window.files.push(t)); return make(b); }; });
  await page.run(s => { const a = document.querySelector('#code textarea'); a.focus(); a.value = s; a.dispatchEvent(new Event('input')); }, script);
  await sleep(500);
  await page.click('#menu'); await sleep(200);
  await page.run(() => [...document.querySelectorAll('#pop button')].find(b => b.textContent.startsWith('Texts')).click());
  await page.until(() => document.querySelector('.texts .pick'));
}
const press = async w => { await page.click(await page.until(w => { const b = [...document.querySelectorAll('#sheet button')].find(b => b.offsetParent && b.innerText.trim().startsWith(w)); if (!b) return; b.scrollIntoView({ block: 'center' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, w)); await sleep(350); };
const put = async (key, v) => { await page.run((k, v) => { const e = document.querySelector(`[data-key="texts-${k}"]`); e.value = v; e.dispatchEvent(new Event(e.type === 'range' ? 'input' : 'change')); }, key, v); await sleep(150); };
const tab = n => page.run(n => [...document.querySelectorAll('.texts [role=tab]')].find(b => b.textContent === n).click(), n).then(() => sleep(200));
const said = () => page.run(() => [...document.querySelectorAll('.texts .said .first')].map(p => p.textContent));
const script = () => page.run(() => document.querySelector('#code textarea').value);
const checks = {
  // spec: texts.exact
  async 'facts are tried, and the most exact text comes'() {
    await fresh();
    await put('skill', 'Listening'); await put('part', 'line'); await put('try-score', 9);
    assert.deepEqual(await said(), ['{name} hears, and asks.']);
    await put('try-score', 5); assert.deepEqual(await said(), ['{name} does this like most.']);
    await put('Language', 'lt'); assert.deepEqual(await said(), ['{name} tai daro kaip dauguma.']);
    assert.match(await page.run(() => document.querySelector('.texts .warn').textContent), /Lietuvių: 2/);
  },
  // spec: texts.script
  async 'a text is changed in the script itself, whatever is in it'() {
    await fresh();
    await press('{name} talks first.');
    await page.run(() => { document.querySelectorAll('#sheet textarea')[0].value = 'He said: "no, ]] me"\nand {name} went'; });
    await press('Save');
    assert.match(await script(), /"He said: ""no, \]\] me""\nand \{name\} went"/);
    assert.equal(await page.run(() => document.querySelector('#code .said').textContent), 'Works');
    await press('Add a text');
    await page.run(() => { const i = document.querySelectorAll('#sheet input, #sheet textarea'); i[0].value = 'Order'; i[1].value = 'line'; i[3].value = 'Tidy.'; });
    await press('Save');
    assert.match(await script(), /Order,line,,Tidy\.,\n\]==\]/);
  },
  // spec: texts.translator
  async 'out to a translator and back'() {
    await fresh();
    await tab('Languages'); await press('For translators'); await page.run(() => { document.querySelectorAll('#sheet select')[1].value = 'lt'; }); await press('Save the file');
    const [x] = await page.until(() => window.files.length && window.files);
    assert.match(x, /<trans-unit id="Listening\/line\/1-3#1"/); assert.match(x, /<ph id="1">\{name\}<\/ph>/);
    const back = x.replace('<source>Count to three.</source>', '<source>Count to three.</source><target>Suskaičiuokite iki trijų.</target>');
    await page.run(back => { const f = document.querySelector('#file'); f.click = () => { const d = new DataTransfer(); d.items.add(new File([back], 'skills.lt.xlf')); f.files = d.files; f.onchange(); }; }, back);
    await press('Import'); await sleep(300);
    assert.match(await script(), /Count to three\.,Suskaičiuokite iki trijų\./);
    // Another language as a new column.
    await page.run(() => { const f = document.querySelector('#file'); f.click = () => { const d = new DataTransfer(); d.items.add(new File(['id,de\nListening/tip/1-3#1,Bis drei zählen.\n'], 'x.csv')); f.files = d.files; f.onchange(); }; });
    await press('Import'); await sleep(300);
    assert.match(await script(), /skill,part,score,en,lt,de/);
  },
  async 'texts of another system come over'() {
    await fresh();
    await page.run(() => { const f = document.querySelector('#file'); f.click = () => { const d = new DataTransfer(); for (const [l, w] of [['en', 'Begin with one drawer.'], ['lt', 'Pradėkite nuo vieno stalčiaus.']]) d.items.add(new File([JSON.stringify({ Order: { '1-3': w, '4-10': w + ' ' + w } })], l + '.json')); f.files = d.files; f.onchange(); }; });
    await press('Import'); await page.until(() => document.querySelector('#sheet pre')?.textContent.includes('drawer'));
    await page.run(() => { document.querySelectorAll('#sheet .fields input')[0].value = 'tips'; });
    await press('Take them over'); await sleep(300);
    assert.match(await script(), /texts\("tips", \[==\[\n\w+,score,en,lt\nOrder,1-3,Begin with one drawer\.,Pradėkite nuo vieno stalčiaus\./);
    assert.match(await script(), /texts\("skills"/, 'the others stay');
  },
  // spec: texts.left
  async 'a translator goes through what is left'() {
    await fresh({ width: 390, height: 800, phone: true });
    await tab('Translate');
    assert.equal(await page.run(() => document.querySelector('.side output').textContent), '50 %');
    await press('To do 2');
    assert.equal(await page.run(() => document.querySelectorAll('.side .pair').length), 2);
    const write = (n, v) => page.run((n, v) => { const t = document.querySelectorAll('.side textarea')[n]; t.focus(); t.value = v; t.dispatchEvent(new Event('change')); }, n, v);
    await write(0, 'Pirmas kalba.');
    assert.match(await page.run(() => document.querySelector('.side .pair .bad').textContent), /Only one of the two has \{name\}/);
    // The name that was forgotten is one tap away.
    await page.run(() => { const t = document.querySelector('.side textarea'); t.focus(); t.setSelectionRange(0, 0); });
    await press('{name}'); await page.run(() => { const t = document.querySelector('.side textarea'); t.dispatchEvent(new Event('change')); });
    assert.equal(await page.run(() => document.querySelectorAll('.side .pair .bad').length), 0);
    await write(1, 'Suskaičiuokite iki trijų.');
    assert.equal(await page.run(() => document.querySelector('.side output').textContent), '100 %');
    assert.match(await script(), /talks first\.,\{name\} Pirmas kalba\./);
    assert.ok(await page.run(() => { const s = document.querySelector('#sheet'); return s.scrollWidth <= s.clientWidth + 1; }));
  },
  // spec: texts.languages
  async 'several languages at once'() {
    await fresh();
    await tab('Languages'); await press('Add languages');
    await page.run(() => { document.querySelector('#sheet input').value = 'klingon'; }); await press('Add');
    assert.match(await page.run(() => document.querySelector('#toast')?.textContent ?? document.body.innerText), /no code of a language/);
    await page.run(() => { document.querySelector('#sheet input').value = 'ro'; }); await press('Deutsch'); await press('日本語'); await press('Add');
    assert.match(await script(), /skill,part,score,en,lt,de,ja,ro\n/);
    assert.deepEqual(await page.run(() => [...document.querySelectorAll('.langs b')].map(b => b.textContent)), ['English', 'Lietuvių', 'Deutsch', '日本語', 'Română']);
    // All of them for translators, in one archive.
    await press('For translators'); await press('Save the file');
    assert.equal(await page.until(() => window.files.length && window.files[0].match(/target-language="\w+"/g).length), 4);
  },
  async 'the document is seen in each language, and saved in all'() {
    await fresh();
    await tab('Languages');
    await page.run(() => [...document.querySelectorAll('.langs section')][1].querySelector('.acts button:last-child').click()); await sleep(400);
    assert.equal(await page.run(() => [...document.querySelectorAll('#code .bar button')].find(b => /▾/.test(b.textContent)).textContent), 'LT ▾');
    assert.match(await page.run(() => document.querySelector('#toast')?.textContent ?? document.body.innerText), /Lietuvių/);
    assert.doesNotMatch(await script(), /language/, 'nothing is written for it');
    await page.click('#menu'); await sleep(200);
    const tap = n => page.run(n => [...document.querySelectorAll('#pop button')].find(b => b.textContent.startsWith(n)).click(), n);
    await tap('Export …'); await sleep(200); await tap('PDF in each language');
    const z = await page.until(() => window.files.find(f => f.includes('.lt.pdf')));
    assert.ok(z.startsWith('PK') && z.includes('.en.pdf'));
  },
  async 'from the script to the table, and out again without scrolling'() {
    await fresh({ width: 390, height: 800, phone: true });
    await page.click(await page.run(() => { const r = document.querySelector('#sheet > header button').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })); await sleep(200);
    assert.equal(await page.run(() => document.querySelector('#sheet').open), false);
    await page.run(() => { const a = document.querySelector('#code textarea'); a.focus(); const i = a.value.indexOf('talks first'); a.setSelectionRange(i, i); a.dispatchEvent(new Event('input')); }); await sleep(300);
    await page.run(() => [...document.querySelectorAll('#code .strip button')].find(b => b.textContent.startsWith('Open as a table')).click()); await sleep(300);
    assert.ok(await page.run(() => document.querySelector('.texts .pick')));
  },
  // spec: texts.people
  async 'a few made-up people get every text'() {
    await fresh(undefined, SCRIPT.replace('texts("skills"', 'sample{ listening = 5 }\ntexts("skills"').replace('ipairs{ 9, 5, 2 }', 'ipairs{ payload.listening }'));
    await press('Try with made-up people'); await press('Try');
    const said = await page.until(() => { const b = document.querySelector('#sheet p b'); return b && document.querySelector('#sheet').innerText; });
    assert.match(said, /3 of 4 texts were said/); assert.match(said, /Never said\s+skills: Listening\/tip/);
    await press('The longest');
    assert.match(await page.run(() => document.querySelector('#toast')?.textContent ?? document.body.innerText), /made-up people/);
  },
  async 'one library for several reports'() {
    await fresh();
    await press('Share with other reports');
    await page.run(() => { document.querySelector('#sheet input').value = 'Our texts'; }); await press('Move them'); await sleep(300);
    assert.match(await script(), /use\("Our texts"\)/); assert.doesNotMatch(await script(), /hears, and asks/);
    assert.equal(await page.run(() => document.querySelector('#code .said').textContent), 'Works');
    await press('Change them there'); await sleep(500);
    assert.match(await script(), /library\(\)[\s\S]*hears, and asks/);
    assert.equal(await page.run(() => document.querySelector('#title').value), 'Our texts');
  },
  async 'on a phone it has room'() { await fresh({ width: 390, height: 800, phone: true }); assert.ok(await page.run(() => { const s = document.querySelector('#sheet'); return s.scrollWidth <= s.clientWidth + 1; })); },
};
for (const k of Object.keys(checks)) { const f = checks[k]; checks[k] = async () => { await f(); assert.deepEqual(page.errors, []); }; }
await suite('The library of texts', checks, only);
await browser.stop(); place.stop(); process.exit(process.exitCode);
