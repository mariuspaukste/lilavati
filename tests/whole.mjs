// spec: server.whole
// Is every file there that a program asks for? The server is put together from
// parts of the repository, and one that is missing would only be seen at Cloudflare.
//   node tests/whole.mjs worker/index.js
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const met = new Set(), missing = [], look = f => {
  if (met.has(f)) return;
  met.add(f);
  if (!/\.m?js$/.test(f)) return;
  for (const [, to] of readFileSync(f, 'utf8').matchAll(/(?:\bfrom|^import|\bimport\()\s*['"](\.{1,2}\/[^'"]+)['"]/gm)) {
    const at = resolve(f, '..', to);
    if (existsSync(at)) look(at); else missing.push(`${f} asks for ${to}`);
  }
};
look(resolve(process.argv[2]));
console.log(missing.join('\n') || `All ${met.size} files are there`);
process.exit(missing.length ? 1 : 0);
