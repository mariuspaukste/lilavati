// The engine is built from Rust by the repository's own workflow, which leaves it
// on the branch `dist`. Elsewhere, wait for the build of this very commit.
import { copyFileSync, existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
const here = f => new URL(f, import.meta.url), git = (...a) => execFileSync('git', a, { maxBuffer: 1e8, stdio: ['ignore', 'pipe', 'inherit'] });
if (!existsSync(here('./lilavati.wasm'))) {
  const want = (process.env.WORKERS_CI_COMMIT_SHA ?? git('rev-parse', 'HEAD').toString()).trim().slice(0, 7);
  for (let i = 0; ; i++) {
    git('fetch', '--depth', '1', '--force', 'https://github.com/mariuspaukste/lilavati', 'dist');
    const has = git('log', '-1', '--format=%s', 'FETCH_HEAD').toString().trim();
    if (has.endsWith(want)) { console.log(`Using: ${has}`); break; }
    // Its tests failed, or are still running. The server stays as it is.
    if (i === 75) throw new Error(`There is no tested engine of ${want}, only: ${has}`);
    console.log(`Waiting for the engine of ${want}. There is: ${has}`);
    await new Promise(r => setTimeout(r, 12000));
  }
  writeFileSync(here('./lilavati.wasm'), git('show', 'FETCH_HEAD:lilavati.wasm'));
}
for (const f of ['engine.js', 'charts.js', 'lib/echarts.js']) if (!existsSync(here('./' + f))) { mkdirSync(here('./lib'), { recursive: true }); copyFileSync(here('../web/' + f), here('./' + f)); }
