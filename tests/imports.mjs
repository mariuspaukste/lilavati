// Who uses whom among the source files, read from the files themselves.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, normalize } from 'node:path';

const root = new URL('..', import.meta.url).pathname;
export const read = f => readFileSync(root + f, 'utf8');
export const tracked = () => execFileSync('git', ['ls-files', '-co', '--exclude-standard'], { cwd: root, encoding: 'utf8' }).split('\n').filter(f => f && existsSync(root + f));
/** Code that somebody wrote here: no libraries, no examples, no tests. */
export const sources = () => tracked().filter(f => /^(crates\/\w+\/src|web|worker)\/.*\.(rs|js|lua)$/.test(f) && !/\/(lib|examples)\/|web\/sample\.lua/.test(f));

/** Rust: comments, texts and tests taken out, so that only code is read. */
const bare = s => s.replace(/\n#\[cfg\(test\)\]\s*\nmod \w+ \{[\s\S]*$/, '\n').replace(/\/\/.*$/gm, '').replace(/"(?:\\.|[^"\\])*"/g, '""');
/** Paths of a `use`, with everything in braces spelled out. */
function spelled(s) {
  const at = s.indexOf('{');
  if (at < 0) return [s.trim()];
  let deep = 0, from = at + 1; const out = [];
  for (let i = at; i < s.length; i++) {
    if (s[i] === '{') deep++; else if (s[i] === '}') deep--;
    if (deep === 1 && s[i] === ',' || deep === 0) { out.push(...spelled(s.slice(from, i)).filter(Boolean).map(x => s.slice(0, at).trim() + x)); from = i + 1; if (!deep) break; }
  }
  return out;
}
export function uses(f, all = new Set(sources())) {
  const s = read(f), out = new Set();
  if (f.endsWith('.js')) {
    for (const [, to] of s.matchAll(/(?:\bfrom|^import|\bimport\()\s*['"](\.{1,2}\/[^'"]+)['"]/gm)) {
      // The engine and the charts are copied beside the server when it is put together.
      const at = normalize(join(dirname(f), to)), is = all.has(at) ? at : all.has('web/' + to.replace('./', '')) ? 'web/' + to.replace('./', '') : null;
      if (is) out.add(is);
    }
  } else if (f.endsWith('.rs')) {
    const code = bare(s), src = /^crates\/\w+\/src\//.exec(f)[0], paths = [];
    for (const [, u] of code.matchAll(/\buse\s+((?:crate|super|self|lilavati_\w+)[^;]*);/g)) paths.push(...spelled(u));
    for (const [p] of code.matchAll(/\b(?:crate|super|lilavati_\w+)(?:::\w+)+/g)) paths.push(p);
    for (const p of paths) {
      const w = p.split('::').map(x => x.trim()); let dir = src;
      if (w[0].startsWith('lilavati_')) dir = `crates/${w[0].slice(9)}/src/`; else if (w[0] === 'super') { const d = f.slice(src.length).split('/'); d.pop(); dir = src + (d.length ? d.join('/') + '/' : ''); } else if (w[0] === 'self') dir = f.replace(/\.rs$/, '/').replace(/lib\/$/, '');
      // The longest way that is a file: pdf::read::trace is pdf/read/trace.rs.
      let to = null; for (let n = w.length - 1; n > 0 && !to; n--) if (all.has(`${dir}${w.slice(1, n + 1).join('/')}.rs`)) to = `${dir}${w.slice(1, n + 1).join('/')}.rs`;
      if (!to && w[0] === 'super' && dir !== src && all.has(dir.slice(0, -1) + '.rs')) to = dir.slice(0, -1) + '.rs'; if (!to && w[0].startsWith('lilavati_')) to = dir + 'lib.rs';
      if (to && to !== f && all.has(to)) out.add(to);
    }
  }
  out.delete(f);
  return out;
}
/** Groups of those that know each other in a circle, the lowest first. */
export function knots(names, to) {
  const at = new Map(), low = new Map(), stack = [], on = new Set(), out = []; let n = 0;
  const go = v => {
    at.set(v, n); low.set(v, n++); stack.push(v); on.add(v);
    for (const w of to(v)) if (!at.has(w)) { go(w); low.set(v, Math.min(low.get(v), low.get(w))); } else if (on.has(w)) low.set(v, Math.min(low.get(v), at.get(w)));
    if (low.get(v) === at.get(v)) { const g = []; let w; do { w = stack.pop(); on.delete(w); g.push(w); } while (w !== v); out.push(g); }
  };
  for (const v of names) if (!at.has(v)) go(v);
  return out;
}
