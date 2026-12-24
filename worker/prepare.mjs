// The engine is built from Rust by the repository's own workflow, which leaves it
// on the branch `dist`. Elsewhere, wait for the build of this very commit.
import { copyFileSync, existsSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
const here = f => new URL(f, import.meta.url), git = (...a) => execFileSync('git', a, { maxBuffer: 1e8, stdio: ['ignore', 'pipe', 'inherit'] });
if (!existsSync(here('./lilavati.wasm'))) {
  const want = (process.env.WORKERS_CI_COMMIT_SHA ?? git('rev-parse', 'HEAD').toString()).trim().slice(0, 7);
  for (let i = 0; ; i++) {
    git('fetch', '--depth', '1', '--force', 'https://github.com/mariuspaukste/lilavati', 'dist');
    const has = git('log', '-1', '--format=%s', 'FETCH_HEAD').toString().trim();
    if (has.endsWith(want) || i === 30) { console.log(`Using: ${has}`); break; }
    console.log(`Waiting for the engine of ${want}. There is: ${has}`);
    await new Promise(r => setTimeout(r, 12000));
  }
  writeFileSync(here('./lilavati.wasm'), git('show', 'FETCH_HEAD:lilavati.wasm'));
}
if (!existsSync(here('./engine.js'))) copyFileSync(here('../web/engine.js'), here('./engine.js'));
