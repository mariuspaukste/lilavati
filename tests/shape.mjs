// spec: letters.join
// The scripts of India and Thai: how the engine sets words of tests/scripts,
// laid over how Chrome sets them in the same font.
//   node tests/shape.mjs                    all fonts below that this computer has
//   node tests/shape.mjs FONT.ttf deva -v   one font, one list, with pictures of what differs in /tmp
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { chrome, site } from './chrome.mjs';

const root = new URL('..', import.meta.url).pathname, args = process.argv.slice(2).filter(a => a !== '-v'), loud = process.argv.includes('-v');
const G = '/usr/share/fonts/truetype/google-fonts/', F = '/usr/share/fonts/truetype/freefont/';
const FONTS = args.length ? [[args[0], args[1]]] : [[G + 'Poppins-Regular.ttf', 'deva'], [G + 'Poppins-Bold.ttf', 'deva'], ...['deva', 'beng', 'taml', 'thai', 'guru', 'gujr', 'knda', 'mlym', 'orya'].map(s => [F + 'FreeSerif.ttf', s]), ...['deva', 'beng', 'taml', 'guru', 'mlym'].map(s => [F + 'FreeSans.ttf', s])];
const place = await site('web'), browser = await chrome(), page = await browser.open(place.url, { width: 900, height: 400 });
let bad = 0, all = 0;
for (const [font, list] of FONTS) {
  if (!existsSync(font)) { console.log(`left out: ${font}`); continue; }
  const said = execFileSync(root + 'target/release/examples/shape', [font, `${root}tests/scripts/${list}.txt`], { encoding: 'utf8', maxBuffer: 1e8 }).trim().split('\n').filter(Boolean).map(l => JSON.parse(l));
  const b64 = readFileSync(font).toString('base64'), name = 'f' + Math.random().toString(36).slice(2);
  await page.run(async (name, b64) => { const f = new FontFace(name, Uint8Array.from(atob(b64), c => c.charCodeAt(0))); await f.load(); document.fonts.add(f); }, name, b64);
  const wrong = [];
  for (const w of said) {
    const r = await page.run((name, w) => {
      const c = document.createElement('canvas'); c.width = Math.max(w.width, 50) * 1.3 + 100; c.height = 300;
      const x = c.getContext('2d', { willReadFrequently: true }), dots = () => x.getImageData(0, 0, c.width, 300).data;
      x.font = `100px ${name}`; const width = x.measureText(w.word).width;
      x.fillText(w.word, 40, 170); const a = dots(); x.clearRect(0, 0, c.width, 300);
      x.translate(40, 170); x.fill(new Path2D(w.path)); const b = dots();
      let ink = 0, off = 0; for (let i = 3; i < a.length; i += 4) { ink += a[i]; const d = Math.abs(a[i] - b[i]); if (d > 90) off += d; }
      x.fillStyle = '#e00'; x.globalAlpha = .6; x.setTransform(1, 0, 0, 1, 0, 0); x.fillText(w.word, 40, 170);
      return { width, off: off / ink, url: off / ink > .03 ? c.toDataURL().split(',')[1] : '' };
    }, name, w);
    if (r.off > .03 || Math.abs(r.width - w.width) > .6) { wrong.push(`${w.word} (${(r.off * 100).toFixed(0)} %, ${w.width.toFixed(1)} for ${r.width.toFixed(1)})${loud ? ' ' + w.glyphs : ''}`); if (loud && r.url) writeFileSync(`/tmp/shape-${wrong.length}.png`, Buffer.from(r.url, 'base64')); }
  }
  all += said.length; bad += wrong.length;
  console.log(`${wrong.length ? 'WRONG' : 'ok   '} ${font.split('/').at(-1)} ${list}: ${said.length - wrong.length} of ${said.length}${wrong.length ? '\n   ' + wrong.join('\n   ') : ''}`);
}
await browser.stop(); place.stop();
console.log(`${all - bad} of ${all} right`);
process.exit(bad ? 1 : 0);
