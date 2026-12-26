// What changed between two texts, line by line, with the words that differ.
// The page and the server both use it.

/** Longest common part of two lists, as pairs of places. After Myers, "An O(ND) Difference Algorithm" (1986). */
function common(a, b) {
  let from = 0, x = a.length, y = b.length;
  while (from < x && from < y && a[from] === b[from]) from++;
  while (x > from && y > from && a[x - 1] === b[y - 1]) { x--; y--; }
  const pairs = [];
  for (let i = 0; i < from; i++) pairs.push([i, i]);
  const A = a.slice(from, x), B = b.slice(from, y), n = A.length, m = B.length, most = Math.min(n + m, 4000), v = new Map([[1, 0]]), past = [];
  let end = -1;
  search: for (let d = 0; n && m && d <= most; d++) {
    past.push(new Map(v));
    for (let k = -d; k <= d; k += 2) {
      let i = k === -d || k !== d && (v.get(k - 1) ?? -1) < (v.get(k + 1) ?? -1) ? v.get(k + 1) ?? 0 : (v.get(k - 1) ?? -1) + 1;
      while (i < n && i - k < m && A[i] === B[i - k]) i++;
      v.set(k, i);
      if (i >= n && i - k >= m) { end = d; break search; }
    }
  }
  const middle = [];
  let i = n, j = m;
  for (let d = end; d >= 0; d--) {
    const v = past[d], k = i - j, down = k === -d || k !== d && (v.get(k - 1) ?? -1) < (v.get(k + 1) ?? -1), pk = down ? k + 1 : k - 1, pi = d ? v.get(pk) ?? 0 : 0, pj = d ? pi - pk : 0;
    while (i > pi && j > pj && A[i - 1] === B[j - 1]) { i--; j--; middle.push([i + from, j + from]); }
    [i, j] = [pi, pj];
  }
  pairs.push(...middle.reverse());
  for (let i = 0; x + i < a.length; i++) pairs.push([x + i, y + i]);
  return pairs;
}

/** A line in pieces: [text, whether it is only on this side]. */
const words = s => s.match(/[\p{L}\p{N}_]+|\s+|[^\p{L}\p{N}_\s]/gu) ?? [];
function pieces(old, now) {
  const a = words(old), b = words(now), same = common(a, b), kept = same.reduce((n, [i]) => n + a[i].trim().length, 0);
  // Two lines with little in common are better shown whole.
  if (kept * 3 < Math.max(old.trim().length, now.trim().length)) return [[[old, true]], [[now, true]]];
  const cut = (list, side) => { const own = new Set(same.map(p => p[side])), out = []; list.forEach((w, i) => { const d = !own.has(i); if (out.at(-1)?.[1] === d) out.at(-1)[0] += w; else out.push([w, d]); }); return out; };
  return [cut(a, 0), cut(b, 1)];
}

/**
 * The changes with some lines around them: a list of places, each a list of
 * { k: ' ', '-' or '+', n: line number, pieces: [[text, changed]] }.
 */
export function diff(old, now, around = 2) {
  const cut = s => s.replace(/\n$/, '').split('\n'), a = cut(old), b = cut(now);
  if (old === now) return { places: [], added: 0, removed: 0 };
  const all = [];
  let i = 0, j = 0;
  for (const [x, y] of [...common(a, b), [a.length, b.length]]) {
    const gone = a.slice(i, x), news = b.slice(j, y), pairs = gone.map((g, n) => n < news.length ? pieces(g, news[n]) : [[[g, true]]]);
    gone.forEach((_, n) => all.push({ k: '-', n: i + n + 1, pieces: pairs[n][0] }));
    news.forEach((g, n) => all.push({ k: '+', n: j + n + 1, pieces: pairs[n]?.[1] ?? [[g, true]] }));
    if (x < a.length) all.push({ k: ' ', n: y + 1, pieces: [[a[x], false]] });
    [i, j] = [x + 1, y + 1];
  }
  const near = all.map((_, i) => all.slice(Math.max(0, i - around), i + around + 1).some(l => l.k !== ' ')), places = [];
  all.forEach((l, i) => { if (near[i]) { if (!near[i - 1]) places.push([]); places.at(-1).push(l); } });
  return { places, added: all.filter(l => l.k === '+').length, removed: all.filter(l => l.k === '-').length };
}
/** The same as text, for those who read no colors. Long lines are cut around what changed. */
export function told({ places }, most = 120) {
  const line = l => { const s = l.pieces.map(p => p[0]).join(''); if (s.length <= 240) return s; let at = 0; for (const p of l.pieces) { if (p[1]) break; at += p[0].length; } const from = Math.max(0, Math.min(at, s.length) - 60); return `${from ? '…' : ''}${s.slice(from, from + 220)}…`; };
  const all = places.flatMap((p, i) => [...i ? ['…'] : [], ...p.map(l => `${l.k}${String(l.n).padStart(4)}  ${line(l)}`)]);
  return all.length > most ? [...all.slice(0, most), `… and ${all.length - most} more lines`].join('\n') : all.join('\n');
}
