// The branch `dist` has the built engine in this folder. Elsewhere, get it from there.
import { existsSync, copyFileSync, writeFileSync } from 'node:fs';
const here = f => new URL(f, import.meta.url);
if (!existsSync(here('./lilavati.wasm'))) {
  const r = await fetch('https://raw.githubusercontent.com/mariuspaukste/lilavati/dist/lilavati.wasm');
  if (!r.ok) throw new Error('no engine: ' + r.status);
  writeFileSync(here('./lilavati.wasm'), new Uint8Array(await r.arrayBuffer()));
}
if (!existsSync(here('./engine.js'))) copyFileSync(here('../web/engine.js'), here('./engine.js'));
