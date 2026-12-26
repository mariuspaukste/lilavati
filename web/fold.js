// Long tables inside a script, folded away to one line while it is edited.
// The document keeps them as they are; only the field on the page is shorter,
// which also keeps typing quick. A fold is known by what is in it, so undo
// and changes by others find it again.
const LINES = 15, SIZE = 4000;
const HEAD = /^[ \t]*(?:local\s+\w+\s*=\s*)?(texts|words|data)\b[^\n]*\[(=*)\[[ \t]*$/, MARK = /^▸ .* ·([0-9a-z]+)$/;
const kept = new Map();
const id = s => { let a = 7, b = 11; for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); a = Math.imul(a ^ c, 0x01000193) >>> 0; b = Math.imul(b + c, 0x5bd1e995) >>> 0; } return a.toString(36) + b.toString(36); };
/** The line that stands for a table. */
export function token(body) {
  const k = id(body), n = body.split('\n').length;
  kept.set(k, { body, n });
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
/** Line `n` of what is shown, counted in the whole script, and the other way round. */
export function outward(text, n) { let k = 0; if (text.includes('▸')) for (const l of text.split('\n', n - 1)) k += (behind(l)?.n ?? 1) - 1; return n + k; }
export function inward(text, n) {
  if (!text.includes('▸')) return n;
  let at = 0, i = 0;
  for (const l of text.split('\n')) { i++; at += behind(l)?.n ?? 1; if (at >= n) return i; }
  return i;
}
