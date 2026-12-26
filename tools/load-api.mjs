// How many reports a server makes, and how long each takes, as another
// program sees it. Makes the PDF of one document for different people.
//   KEY=… node tools/load-api.mjs https://my-server "Name of the document" people.json [how many] [at once]
// people.json: one payload, or a list of them. KEY stays in the environment.
import { readFileSync } from 'node:fs';
const [server, name, file, many = 50, at_once = 4] = process.argv.slice(2);
if (!file || !process.env.KEY) { console.error('KEY=… node tools/load-api.mjs SERVER DOCUMENT PEOPLE.json [how many] [at once]'); process.exit(2); }
const all = [JSON.parse(readFileSync(file, 'utf8'))].flat(), url = `${server.replace(/\/$/, '')}/api/documents/${encodeURIComponent(name)}/pdf`;
const took = [], bad = new Map();
let next = 0, bytes = 0;
const t0 = performance.now();
await Promise.all(Array.from({ length: +at_once }, async () => {
  while (next < +many) {
    const p = all[next++ % all.length], t = performance.now();
    const r = await fetch(url, { method: 'POST', headers: { authorization: `Bearer ${process.env.KEY}`, 'content-type': 'application/json' }, body: JSON.stringify({ payload: p }) }).catch(e => ({ ok: false, status: e.message, arrayBuffer: () => '' }));
    const b = await r.arrayBuffer();
    if (r.ok) { took.push(performance.now() - t); bytes += b.byteLength; } else bad.set(r.status, (bad.get(r.status) ?? 0) + 1);
  }
}));
const s = (performance.now() - t0) / 1000;
took.sort((a, b) => a - b);
const part = q => took.length ? Math.round(took[Math.min(took.length - 1, Math.floor(q * took.length))]) : '–';
console.log(`${took.length} PDFs in ${s.toFixed(1)} s, ${(took.length / s).toFixed(1)} a second, ${at_once} at once. Half took less than ${part(.5)} ms, 95 of 100 less than ${part(.95)} ms. ${Math.round(bytes / Math.max(1, took.length) / 1024)} KB each.`);
if (bad.size) { console.log('went wrong: ' + [...bad].map(([k, n]) => `${n} × ${k}`).join(', ')); process.exit(1); }
