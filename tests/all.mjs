// Everything that is tested here, one after the other, with a scoreboard.
//   node tests/all.mjs                      all that this computer can run
//   node tests/all.mjs editor pdf           only these
//   node tests/all.mjs --fast               without what takes more than a minute
// It starts the development server by itself. docs/TESTING.md tells what each part is for.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';

const root = new URL('..', import.meta.url).pathname, args = process.argv.slice(2), only = args.filter(a => !a.startsWith('-')), fast = args.includes('--fast');
const URL_ = 'http://127.0.0.1:8080/?native', wasm = existsSync(root + 'dist/lilavati.wasm') ? root + 'dist/lilavati.wasm' : 'native', cli = root + 'target/release/lilavati';
const has = c => spawnSync(c, ['--version']).error === undefined;
const page = n => ({ run: ['node', `tests/${n}.mjs`, URL_], needs: 'server' });
const PARTS = {
  spec: { run: ['node', 'tests/spec.mjs'] }, names: { run: ['node', '--expose-internals', 'tests/names.cjs'] },
  engine: { run: ['cargo', 'test', '--release', '--workspace'], slow: true },
  html: page('html'), editor: page('editor'), iphone: page('iphone'), form: page('form'), canvas: page('canvas'), home: page('home'), originals: page('originals'), texts: page('texts'), fonts: page('fonts'), charts: { run: ['node', 'tests/charts.mjs', 'dist', wasm], needs: 'wasm' },
  langs: { run: ['sh', '-c', 'cargo run --release -q -p lilavati-core --example langs -- zebra ördög þing apple | node crates/core/examples/langs.mjs'] },
  shape: { run: ['node', 'tests/shape.mjs'] },
  pdf: { run: ['python3', 'tests/pdf.py', cli], slow: true },
  compare: { run: ['python3', 'tests/compare.py'] },
  moved: { run: ['python3', 'tests/migrate/all.py'] },
  mcp: { run: ['node', 'tests/mcp.mjs', wasm] }, api: { run: ['node', 'tests/api.mjs', wasm] }, app: { run: ['node', 'tests/app.mjs', wasm], needs: 'wasm' },
  backup: { run: ['node', 'tests/backup.mjs', wasm] }, health: { run: ['node', 'tests/health.mjs', wasm] }, copies: { run: ['node', 'tests/copies.mjs', wasm === 'native' ? URL_ : 'dist', wasm], needs: 'server' },
  styles: { run: ['node', 'tests/styles.mjs', wasm === 'native' ? URL_ : 'dist', wasm], needs: 'server' }, port: { run: ['node', 'tests/port.mjs', wasm] },
  together: { run: ['node', 'worker/test.mjs', wasm] }, server: { run: ['node', 'tests/server.mjs', wasm === 'native' ? URL_ : 'dist', wasm], needs: 'server' }, private: { run: ['node', 'tests/private.mjs', 'dist', wasm], needs: 'wasm' }, login: { run: ['node', 'tests/login.mjs', 'dist', wasm], needs: 'wasm' },
};
for (const o of only) if (!PARTS[o]) { console.error(`there is no part ${o}. There are ${Object.keys(PARTS).join(', ')}`); process.exit(2); }
const todo = Object.entries(PARTS).filter(([n, p]) => only.length ? only.includes(n) : !(fast && p.slow));

console.log('building …');
const built = spawnSync('cargo', ['build', '--release', '--bins', '--examples'], { cwd: root, encoding: 'utf8' });
if (built.status) { console.error(built.stderr.slice(-3000)); process.exit(1); }
const answers = async () => { try { return (await fetch(URL_)).ok; } catch { return false; } };
let server;
if (todo.some(([, p]) => p.needs === 'server') && !await answers()) {
  server = spawn(root + 'target/release/examples/devserver', [], { cwd: root, stdio: 'ignore' });
  for (let i = 0; i < 100 && !await answers(); i++) await new Promise(ok => setTimeout(ok, 100));
}
const board = [];
for (const [name, p] of todo) {
  if (p.needs === 'wasm' && !existsSync(wasm)) { board.push([name, 'left out', 'needs dist/lilavati.wasm', 0]); continue; }
  if (!has(p.run[0])) { board.push([name, 'left out', `needs ${p.run[0]}`, 0]); continue; }
  const t = Date.now(), [out, code] = await new Promise(ok => { let s = ''; const c = spawn(p.run[0], p.run.slice(1), { cwd: root }); c.stdout.on('data', d => { s += d; }); c.stderr.on('data', d => { s += d; }); c.on('close', code => ok([s, code])); });
  const last = out.trim().split('\n').filter(l => /right|faults|same|passed|ok|known/.test(l)).at(-1) ?? '';
  board.push([name, code ? 'WRONG' : 'right', last.trim().slice(0, 90), (Date.now() - t) / 1000]);
  if (code) console.log(`---- ${name}\n${out.split('\n').filter(l => !/^\s+ok |^test .* ok$/.test(l)).slice(-40).join('\n')}`);
}
server?.kill();
console.log('\n' + board.map(([n, is, what, s]) => `${n.padEnd(10)} ${is.padEnd(9)} ${s ? s.toFixed(1).padStart(6) + ' s' : '        '}  ${what}`).join('\n'));
const bad = board.filter(b => b[1] === 'WRONG').length;
console.log(bad ? `\n${bad} parts are wrong` : '\nAll right');
process.exit(bad ? 1 : 0);
