// Moving reports over: what is learned from four people of each report in
// tests/migrate, how the others come out, and the same on a server.
//   node tests/port.mjs dist/lilavati.wasm, or native
//   node tests/port.mjs native --board     only the numbers, as tests/port.json has them
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { chrome, suite } from './chrome.mjs';
import { script, server, start } from './kit.mjs';

const args = process.argv.slice(2), board = args.includes('--board'), [where = 'dist/lilavati.wasm', ...only] = args.filter(a => a !== '--board'), root = new URL('..', import.meta.url).pathname, cli = root + 'target/release/lilavati', tmp = mkdtempSync(tmpdir() + '/port-');
const REPORTS = ['feedback', 'statement', 'profile', 'interview', 'bigfive'], from = r => `${root}tests/migrate/${r}/`;
/** Files of a report: the first four people to learn from, the others to try it on, and what all share. */
function people(r) {
  const at = from(r), all = readdirSync(at + 'old').filter(f => f.endsWith('.pdf')).sort().map(f => f.slice(0, -4)), rest = readdirSync(at).filter(f => /^narratives\.|\.ttf$/.test(f) && f !== 'narratives').map(f => at + f);
  if (existsSync(at + 'narratives') && statSync(at + 'narratives').isDirectory()) rest.push(...readdirSync(at + 'narratives').map(f => `${at}narratives/${f}`));
  return { learn: all.slice(0, 4), unseen: all.slice(4), of: n => [`${at}old/${n}.pdf`, `${at}people/${n}.json`].filter(existsSync), rest, rules: at + 'rules.json' };
}
function learned(r) {
  const p = people(r), a = `${tmp}/${r}/learn`, b = `${tmp}/${r}/unseen`; mkdirSync(a, { recursive: true }); mkdirSync(b, { recursive: true });
  for (const f of [...p.learn.flatMap(p.of), ...p.rest]) cpSync(f, `${a}/${f.split('/').pop()}`); for (const f of p.unseen.flatMap(p.of)) cpSync(f, `${b}/${f.split('/').pop()}`);
  const said = execFileSync(cli, ['port', a, '--rules', p.rules, '--unseen', b, '-o', `${tmp}/${r}.lua`], { encoding: 'utf8', maxBuffer: 1e8 }), two = said.split(/^(?=Round 2:)/m);
  const [, same, of, mean] = /^Round 1: (\d+) of (\d+) .*?average ([\d.]+)/.exec(said).map(Number), m = /Of (\d+) that the rules weren't learned from, (\d+) are/.exec(two[1]);
  return { said, same, of, mean, unseen: m ? +m[2] : 0, new: m ? +m[1] : 0 };
}
const known = {}; const once = r => known[r] ??= learned(r);
if (board) { console.log(JSON.stringify(Object.fromEntries(REPORTS.map(r => { const { said, ...n } = once(r); return [r, n]; })), null, 1)); process.exit(); }
await start(where);
const WANT = JSON.parse(readFileSync(root + 'tests/port.json')), b64 = f => readFileSync(f).toString('base64');
const use = async (s, name, args = {}, session = 'a') => { const r = await s.space.mcp({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }, session); return { bad: r.result.isError, text: r.result.content.map(c => c.text).join('\n') }; };
/** People go in as the page puts them there, narratives with the call. */
const drop = (s, doc, r, names = people(r).learn) => { for (const n of names) for (const f of people(r).of(n)) s.space.originals.put(doc, n, f.endsWith('.pdf') ? 'pdf' : 'payload', f.endsWith('.pdf') ? new Uint8Array(readFileSync(f)) : readFileSync(f, 'utf8')); };
const told = r => Object.fromEntries(people(r).rest.map(f => [f.split('/').pop(), /\.(xlsx|ttf)$/.test(f) ? b64(f) : readFileSync(f, 'utf8')])), rules = r => JSON.parse(readFileSync(people(r).rules));

const checks = {
  'porting.learns, porting.unseen: as many as before, or more'() {
    for (const r of REPORTS) { const now = once(r), w = WANT[r]; assert.ok(now.of === w.of && now.new === w.new && now.same >= w.same && now.unseen >= w.unseen && now.mean >= w.mean - .05, `${r}: ${JSON.stringify({ ...now, said: undefined })}, and it was ${JSON.stringify(w)}`); }
  },
  'porting.honest: what differs is said, with its place'() {
    for (const r of REPORTS) { const { said, same, of } = once(r); assert.equal((said.split(/^Round 2/m)[0].match(/^- [^:\n]+: (close|different|failed|same), words/gm) ?? []).length, of - same, r); if (same < of) assert.match(said, /^- page \d+/m); }
  },
  async 'porting.originals, porting.waits, porting.fonts: on a server, from what stands beside the document'() {
    const s = server(), { space } = s; await use(s, 'open', { name: 'Feedback' }); let r = await use(s, 'port'); assert.ok(r.bad && /Compare with originals/.test(r.text), r.text);
    drop(s, 'Feedback', 'feedback'); r = await use(s, 'port', { files: told('feedback'), rules: rules('feedback') }); assert.match(r.text, new RegExp(`^Round 1: ${once('feedback').same} of 4`), r.text.slice(0, 400));
    assert.match(script(space, 'Feedback'), /texts\("library"/); assert.ok(space.fonts().length, 'the letters came along'); assert.ok(space.fontsOf('Feedback').length, 'and the page gets them');
    // The original itself says the same as the tool did.
    const all = space.originals.judgeAll('Feedback', { ms: 60000 }).originals; assert.ok(all.every(o => o.is === 'same' || o.is === 'close'), JSON.stringify(all));
    // Someone new is counted by himself, and the narratives need not be sent again.
    drop(s, 'Feedback', 'feedback', people('feedback').unseen); r = await use(s, 'port', { do: 'check' }); assert.match(r.text, /^Round 2: .*before: \d.*Of 1 that the rules weren't learned from/, r.text.slice(0, 300));
    // Another chat gets a draft.
    const was = script(space, 'Feedback'); await use(s, 'open', { name: 'Feedback' }, 'b'); r = await use(s, 'port', { name: 'Another title' }, 'b'); assert.match(r.text, /waits for the person/); assert.equal(script(space, 'Feedback'), was);
    const tools = (await space.mcp({ jsonrpc: '2.0', id: 1, method: 'tools/list' }, 'a')).result.tools.find(t => t.name === 'port'); assert.ok(!tools.inputSchema.properties.folder && /originals beside/.test(tools.description));
  },
  async 'porting.apart, porting.goes: two reports in turn, a new name, and gone'() {
    const s = server(), { space } = s; for (const [d, r] of [['One', 'profile'], ['Two', 'statement']]) { await use(s, 'open', { name: d }); drop(s, d, r); const a = await use(s, 'port', { files: told(r), rules: rules(r) }); assert.match(a.text, new RegExp(`^Round 1: ${once(r).same} of 4`), `${d}: ${a.text.slice(0, 300)}`); }
    await use(s, 'open', { name: 'One' }); const back = await use(s, 'port', { do: 'check' }); assert.match(back.text, new RegExp(`^Round 2: ${once('profile').same} of 4`), back.text.slice(0, 300)); assert.doesNotMatch(back.text, new RegExp(people('statement').learn.join('|')));
    await space.rename('One', 'Three'); assert.ok(space.porting.kept('Three').learned.length === 4 && !s.store.get('porting:One')); space.remove('Three'); assert.equal(s.store.get('porting:Three'), null);
  },
  async 'reading.drawn, reading.fonts: drawn by a browser as poppler draws the PDF'() {
    if (spawnSync('pdftoppm', ['-v']).error) return console.log('        left out: needs poppler');
    const b = await chrome(), page = await b.open('about:blank', { width: 900, height: 1300 });
    let worst = 0;
    for (const r of REPORTS) {
      const pdf = `${from(r)}old/${people(r).learn[0]}.pdf`, to = `${tmp}/${r}-svg`; execFileSync(cli, ['svg', pdf, '-o', to]); execFileSync('pdftoppm', ['-r', '96', '-png', '-l', '3', pdf, `${tmp}/${r}`]);
      const png = readdirSync(tmp).filter(f => f.startsWith(r + '-') && f.endsWith('.png')).sort();
      for (const [i, f] of png.entries()) {
        // Seen from a little further away: poppler puts thin lines on whole pixels, a browser doesn't.
        const far = svg => page.run(async (svg, png) => { const load = s => new Promise((ok, no) => { const i = new Image(); i.onload = () => ok(i); i.onerror = no; i.src = s; }), a = await load('data:image/svg+xml;base64,' + svg), z = await load('data:image/png;base64,' + png), w = z.width >> 3, h = z.height >> 3, of = i => { let from = document.createElement('canvas'); from.width = w * 8; from.height = h * 8; let x = from.getContext('2d'); x.fillStyle = '#fff'; x.fillRect(0, 0, w * 8, h * 8); x.drawImage(i, 0, 0, w * 8, h * 8); const d = x.getImageData(0, 0, w * 8, h * 8).data, o = new Float64Array(w * h * 3); for (let y = 0; y < h * 8; y++) for (let k = 0; k < w * 8; k++) for (let c = 0; c < 3; c++) o[((y >> 3) * w + (k >> 3)) * 3 + c] += d[(y * w * 8 + k) * 4 + c] / 64; return o; }, p = of(a), q = of(z); let n = 0; for (let k = 0; k < p.length; k += 3) if (Math.abs(p[k] - q[k]) + Math.abs(p[k + 1] - q[k + 1]) + Math.abs(p[k + 2] - q[k + 2]) > 110) n++; return n / (w * h); }, Buffer.from(svg).toString('base64'), b64(`${tmp}/${f}`));
        const svg = readFileSync(`${to}/${i + 1}.svg`, 'utf8'), off = await far(svg); worst = Math.max(worst, off);
        assert.ok(off < .003, `${r}, page ${i + 1}: ${(off * 100).toFixed(2)} % of it differs`);
        // And the measure sees what it should.
        if (!i) { const none = await far(svg.replace('</style>', 'text{display:none}</style>')), aside = await far(svg.replace('viewBox="0 0', 'viewBox="6 0')); assert.ok(none > .01 && aside > .003 && aside > off * 2, `${r}, ${off}: without words ${none}, moved ${aside}`); }
      }
    }
    console.log('        at most', (worst * 100).toFixed(2), '% of a page');
    await b.stop();
  },
};
await suite('Moving reports over', checks, only);
process.exit(process.exitCode);
