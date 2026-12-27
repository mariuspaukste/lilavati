// Long tables and blocks of a script, folded away to one line while it is edited.
// The document keeps them as they are; only the field on the page is shorter,
// which also keeps typing quick. A fold is known by what is in it, so undo
// and changes by others find it again.
const LINES = 15, SIZE = 4000;
export const HEAD = /^[ \t]*(?:local\s+\w+\s*=\s*)?(texts|words|data)\b[^\n]*\[(=*)\[[ \t]*$/, MARK = /^\s*▸ .* ·([0-9a-z]+)$/;
const kept = new Map();
const id = s => { let a = 7, b = 11; for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); a = Math.imul(a ^ c, 0x01000193) >>> 0; b = Math.imul(b + c, 0x5bd1e995) >>> 0; } return a.toString(36) + b.toString(36); };
/** The line that stands for a table, or for the lines inside a block. */
export function token(body, block = false) {
  const k = id(body) + (block ? 'b' : ''), n = body.split('\n').length;
  kept.set(k, { body, n, block });
  if (block) return `${/^[ \t]*/.exec(body.split('\n').find(l => l.trim()) ?? '')[0]}▸ ${n} lines ·${k}`;
  return `▸ ${(n - 1).toLocaleString('en')} rows, ${body.length < 1e6 ? Math.ceil(body.length / 1000) + ' KB' : (body.length / 1e6).toFixed(1) + ' MB'} ·${k}`;
}
/** What is behind such a line, or nothing if it is another one. */
export const behind = line => kept.get(MARK.exec(line)?.[1]);
/** Fold what is long. What stands open in `seen` stays open: somebody is at work there. */
export function fold(text, seen = '') {
  if (text.length < 400) return text;
  const lines = text.split('\n'), out = [];
  for (let i = 0; i < lines.length; i++) {
    out.push(lines[i]);
    const h = HEAD.exec(lines[i]);
    if (!h) continue;
    const end = `]${h[2]}]`;
    let z = i + 1;
    while (z < lines.length && !lines[z].includes(end)) z++;
    // Its end stands on a line of its own.
    if (z >= lines.length || !lines[z].startsWith(end)) continue;
    const body = lines.slice(i + 1, z).join('\n');
    if ((z - i > LINES || body.length > SIZE) && !behind(body) && !(seen && seen.includes(body))) { out.push(token(body)); i = z - 1; }
  }
  return out.join('\n');
}
export const unfold = text => text.includes('▸') ? text.split('\n').map(l => behind(l)?.body ?? l).join('\n') : text;
/** Which lines of the whole script stand folded in blocks: [first, last] of each. */
export function tucked(text) { const out = []; let n = 1; if (text.includes('▸')) for (const l of text.split('\n')) { const b = behind(l); if (b?.block) out.push([n, n + b.n - 1]); n += b?.n ?? 1; } return out; }
/** Fold these lines of a whole script, which don't lie in one another. Tables outside of them fold as always. */
export function tuck(whole, spans, seen) {
  const lines = whole.split('\n');
  let out = [], at = 1;
  for (const [a, z] of [...spans].sort((x, y) => x[0] - y[0])) if (a >= at && z <= lines.length) { out.push(...lines.slice(at - 1, a - 1), token(lines.slice(a - 1, z).join('\n'), true)); at = z + 1; }
  out = [...out, ...lines.slice(at - 1)].join('\n');
  return fold(out, seen);
}
/** The same blocks folded in a script that changed elsewhere. */
export function again(whole, was) {
  const lines = whole.split('\n'), spans = [];
  for (const l of was.includes('▸') ? was.split('\n') : []) {
    const b = behind(l);
    if (!b?.block) continue;
    const i = whole.indexOf('\n' + b.body + '\n');
    if (i >= 0) { const a = whole.slice(0, i + 1).split('\n').length; if (!spans.some(s => s[0] <= a + b.n - 1 && s[1] >= a)) spans.push([a, a + b.n - 1]); }
  }
  return tuck(whole, spans, was);
}
/** Each line changed by `f`. What stands folded is changed inside; the rows of a table only with `all`. */
export const each = (text, f, all = false) => text.split('\n').map(l => { const b = behind(l); return !b ? f(l) : b.block || all ? token(b.body.split('\n').map(f).join('\n'), b.block) : l; }).join('\n');
/** Line `n` of what is shown, counted in the whole script, and the other way round. */
export function outward(text, n) { let k = 0; if (text.includes('▸')) for (const l of text.split('\n', n - 1)) k += (behind(l)?.n ?? 1) - 1; return n + k; }
export function inward(text, n) {
  if (!text.includes('▸')) return n;
  let at = 0, i = 0;
  for (const l of text.split('\n')) { i++; at += behind(l)?.n ?? 1; if (at >= n) return i; }
  return i;
}
