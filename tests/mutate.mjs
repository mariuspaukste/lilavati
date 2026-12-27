// Do the tests of a module notice when it goes wrong? Small faults are put into
// its files, one at a time, and its tests have to fail. Those that nobody
// noticed are listed: a rule is missing, or a test looks away.
//   node tests/mutate.mjs worker/copies.js -- node tests/backup.mjs native
//   SOME=40 for no more than 40 of them, spread over the file
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';

const cut = process.argv.indexOf('--'), [file] = process.argv.slice(2, cut), run = process.argv.slice(cut + 1), src = readFileSync(file, 'utf8');
const SWAPS = [[/ === /g, ' !== '], [/ !== /g, ' === '], [/ && /g, ' || '], [/ \|\| /g, ' && '], [/ < /g, ' >= '], [/ > /g, ' <= '], [/ <= /g, ' < '], [/ >= /g, ' > '], [/ \+ (?=\d)/g, ' - '], [/ - (?=\d)/g, ' + '], [/\btrue\b/g, 'false'], [/\bfalse\b/g, 'true'], [/(?<=[(\s])!(?=[\w(])/g, ''], [/ \? /g, ' && false ? '], [/^\s+(?:await )?[\w.]+\([^\n]*\);$/gm, ''], [/\bthrow new Error\(/g, 'void ('], [/\breturn;/g, ';']];
/** Not in comments, nor in texts between quotes. */
const quiet = [...src.matchAll(/\/\*[\s\S]*?\*\/|\/\/.*$|'(?:\\.|[^'\\\n])*'/gm)].map(m => [m.index, m.index + m[0].length]);
let all = SWAPS.flatMap(([re, to]) => [...src.matchAll(re)].filter(m => !quiet.some(([a, b]) => m.index >= a && m.index < b)).map(m => ({ at: m.index, was: m[0], to }))).sort((a, b) => a.at - b.at);
const some = +process.env.SOME || Infinity; if (all.length > some) all = all.filter((_, i) => Math.floor(i * some / all.length) !== Math.floor((i - 1) * some / all.length));
const go = () => spawnSync(run[0], run.slice(1), { encoding: 'utf8', timeout: 120_000 }).status;
if (go() !== 0) { console.error('the tests fail already without a fault'); process.exit(2); }
let seen = 0; const missed = [];
try {
  for (const m of all) {
    writeFileSync(file, src.slice(0, m.at) + m.to + src.slice(m.at + m.was.length));
    if (go() !== 0) seen++; else missed.push(m);
  }
} finally { writeFileSync(file, src); }
for (const m of missed) { const n = src.slice(0, m.at).split('\n').length; console.log(`line ${n}: "${m.was.trim().slice(0, 60)}" → "${m.to.trim() || 'nothing'}"   ${src.split('\n')[n - 1].trim().slice(Math.max(0, m.at - src.lastIndexOf('\n', m.at - 1) - 60), m.at - src.lastIndexOf('\n', m.at - 1) + 50)}`); }
console.log(`${file}: ${seen} of ${all.length} faults were noticed`);
