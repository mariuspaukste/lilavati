// Holds the specifications against the program: spec/README.md tells how.
//   node tests/spec.mjs            what is wrong, and a board of all modules
//   node tests/spec.mjs backup     the rules of one module and where each is tested
import { readdirSync } from 'node:fs';
import { knots, read, sources, tracked, uses } from './imports.mjs';

const wrong = [], say = s => wrong.push(s), RULE = /^- \*\*([a-z]+(?:\.[a-z]+)+)\*\* (.+)$/, ID = /[a-z]+(?:\.[a-z]+)+/g;
const like = p => new RegExp('^' + p.trim().replace(/[.+?^$()|[\]\\]/g, '\\$&').replace(/\*\*/g, '\0').replace(/\*/g, '[^/]*').replace(/\0/g, '.*').replace(/\{([^}]*)\}/g, (_, a) => `(?:${a.split(',').join('|')})`) + '$');
/** Files may be named with braces, so only commas outside of them part. */
const listed = s => (s ?? '').split(/,(?![^{]*\})/).map(x => x.trim()).filter(x => x && x !== 'nothing');

// ---- what the specifications say
const dir = new URL('../spec/', import.meta.url), specs = new Map(), rules = new Map();
for (const f of readdirSync(dir).filter(f => f.endsWith('.md') && f !== 'README.md')) {
  const name = f.slice(0, -3), s = read('spec/' + f), field = k => new RegExp(`^${k}: (.+)$`, 'm').exec(s)?.[1];
  if (!s.startsWith(`# ${name}\n`)) say(`spec/${f} doesn't begin with "# ${name}"`);
  const m = { name, files: listed(field('Files')).map(like), uses: listed(field('Uses')), lines: +field('Longest file') || 700, rules: [] };
  for (const k of ['Files', 'Uses']) if (!field(k)) say(`spec/${f} has no "${k}:"`);
  if (!/^## Why so, and what is weak$/m.test(s)) say(`spec/${f} doesn't say what is weak`);
  for (const l of s.split('\n')) {
    if (/^- \*\*[\w.]+\*\*/.test(l) && !RULE.test(l)) say(`spec/${f}: this isn't written like a rule: ${l.slice(0, 60)}`);
    const r = RULE.exec(l); if (!r) continue;
    if (r[1].split('.')[0] !== name) say(`${r[1]} stands in spec/${f}`);
    if (rules.has(r[1])) say(`${r[1]} is there twice`);
    const no = /\(No test: (.+)\)$/.exec(r[2]);
    rules.set(r[1], { text: r[2], no: no?.[1], tests: [] }); m.rules.push(r[1]);
  }
  specs.set(name, m);
}

// ---- which tests say that they are for a rule
for (const f of tracked().filter(f => /^(tests\/.*\.(mjs|py)|worker\/test\.mjs|crates\/.*\.rs)$/.test(f) && f !== 'tests/spec.mjs')) {
  const lines = read(f).split('\n');
  lines.forEach((l, i) => {
    const mark = /^\s*(?:\/\/|#) spec: (.+)$/.exec(l)?.[1] ?? /^\s*(?:async )?'((?:[a-z]+(?:\.[a-z]+)+(?:, )?)+): /.exec(l)?.[1];
    if (!mark) return;
    for (const id of mark.match(ID) ?? []) if (rules.has(id)) rules.get(id).tests.push(`${f}:${i + 1}`); else say(`${f}:${i + 1} is for ${id}, which is no rule`);
  });
}
for (const [id, r] of rules) { if (!r.tests.length && !r.no) say(`${id} has no test`); if (r.tests.length && r.no) say(`${id} has a test, and says that it has none`); }

// ---- every file has one module, and knows only those that its module may use
const files = sources(), all = new Set(files), of = new Map(), to = new Map([...specs.keys()].map(m => [m, new Set()]));
for (const f of files) {
  const m = [...specs.values()].filter(m => m.files.some(p => p.test(f)));
  if (m.length !== 1) say(m.length ? `${f} belongs to ${m.map(x => x.name).join(' and ')}` : `${f} belongs to no module. Add it to "Files:" of one, or write a new spec`);
  if (m[0]) { of.set(f, m[0].name); m[0].has = (m[0].has ?? 0) + read(f).split('\n').length; }
  const n = read(f).split('\n').length; if (m[0] && n > m[0].lines) say(`${f} has ${n} lines, and ${m[0].name} allows ${m[0].lines}. Split it`);
}
for (const f of files) for (const g of uses(f, all)) if (of.get(f) && of.get(g) && of.get(f) !== of.get(g)) {
  to.get(of.get(f)).add(of.get(g));
  if (!specs.get(of.get(f)).uses.includes(of.get(g))) say(`${f} uses ${g}, but ${of.get(f)} may not use ${of.get(g)}`);
}
for (const m of specs.values()) for (const u of m.uses) if (!specs.has(u)) say(`${m.name} uses ${u}, which is no module`); else if (!to.get(m.name).has(u)) say(`${m.name} says that it uses ${u}, and doesn't`);
for (const g of knots([...specs.keys()], m => to.get(m))) if (g.length > 1) say(`these modules use each other in a circle: ${g.join(', ')}`);

// ---- a name that one file gives and another uses without asking for it: seen only when that line runs
const gives = new Map();
for (const f of files.filter(f => f.endsWith('.js'))) for (const [, n] of read(f).matchAll(/^export (?:async )?(?:const|let|class|function\*?) (\w+)/gm)) gives.set(n, f);
for (const f of files.filter(f => f.endsWith('.js'))) {
  const s = read(f), code = s.replace(/\/\*[\s\S]*?\*\/|^\s*\/\/.*$/gm, '').replace(/'(?:\\.|[^'\\\n])*'/g, "''"), known = new Set([...s.matchAll(/import \{([^}]*)\}/g)].flatMap(m => m[1].split(',').map(x => x.trim().split(' as ').pop())));
  for (const [n, g] of gives) if (g !== f && !known.has(n) && new RegExp(`(?<![\\w.$'"\`-])${n}\\(`).test(code) && !new RegExp(`(?:const|let|function|class|[{(,]|\\.\\.\\.)\\s*${n}\\b(?!\\()|\\b${n}\\s*(?:=[^=]|:)|^\\s*(?:async )?${n}\\([^)]*\\)\\s*\\{|(?:const|let|function) [^;]*\\b${n}\\b`, 'm').test(code)) say(`${f} calls ${n}(), which it never asked ${g} for`);
}

const [one] = process.argv.slice(2);
if (one) {
  if (!specs.has(one)) { console.error(`there is no spec/${one}.md`); process.exit(2); }
  for (const id of specs.get(one).rules) { const r = rules.get(id); console.log(`${id}\n    ${r.text}\n    ${r.tests.join('\n    ') || 'NO TEST'}`); }
  console.log(`\nused by: ${[...to].filter(([, u]) => u.has(one)).map(([m]) => m).join(', ') || 'nobody'}`);
} else {
  console.log(`${'module'.padEnd(11)} lines  rules  tested  uses`);
  for (const m of specs.values()) console.log(`${m.name.padEnd(11)} ${String(m.has ?? 0).padStart(5)}  ${String(m.rules.length).padStart(5)}  ${String(m.rules.filter(r => rules.get(r).tests.length).length).padStart(6)}  ${[...to.get(m.name)].sort().join(', ')}`);
}
console.log(wrong.length ? `\n${wrong.join('\n')}\n\nSpecifications: ${wrong.length} faults` : `\nSpecifications: ${specs.size} modules, ${rules.size} rules, all right`);
process.exit(wrong.length ? 1 : 0);
