// How the tool itself looks: pixel art, in four seasons of light. Documents
// keep their own looks. Its pictures are SVG, painted here dot by dot.

/** An SVG, w by h dots. `paint` gets a function that fills a box, and later boxes cover earlier ones. */
const draw = (w, h, paint) => {
  const dots = Array(w * h).fill('');
  paint((x, y, a, b, color) => { for (let j = Math.max(0, y | 0); j < Math.min(h, (y | 0) + (b | 0)); j++) for (let i = Math.max(0, x | 0); i < Math.min(w, (x | 0) + (a | 0)); i++) dots[j * w + i] = color; });
  // One path for each color, made of boxes as large as they can be.
  const paths = new Map();
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const c = dots[y * w + x];
    if (!c) continue;
    let a = 1, b = 1;
    while (x + a < w && dots[y * w + x + a] === c) a++;
    while (y + b < h && dots.slice((y + b) * w + x, (y + b) * w + x + a).every(d => d === c)) b++;
    for (let j = y; j < y + b; j++) dots.fill('', j * w + x, j * w + x + a);
    paths.set(c, (paths.get(c) ?? '') + `M${x} ${y}h${a}v${b}h-${a}z`);
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" shape-rendering="crispEdges">${[...paths].map(([c, d]) => `<path fill="${c}" d="${d}"/>`).join('')}</svg>`;
};
const url = svg => `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;
/** The same numbers each time, so the hills stay where they are. */
const chance = seed => n => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return (seed >> 8) % n; };
const W = 320, H = 72;

/** A ridge that comes back to where it began, so that copies of it join. */
const ridge = (base, tall, ...waves) => x => Math.round(base - tall * waves.reduce((s, [n, at]) => s + Math.sin((x / W * n + at) * 2 * Math.PI) / waves.length, 0));
const hills = (dot, line, body, top) => { for (let x = 0; x < W; x++) { const y = line(x); dot(x, y, 1, H - y, body); dot(x, y, 1, 2, top); } };
function pine(dot, x, y, n, leaf, snow) {
  dot(x, y - 2, 1, 3, '#5b4030');
  for (let i = 0; i < n; i++) { const w = 1 + i % 3 + (i / 3 | 0); dot(x - w, y - 3 - n + i, 2 * w + 1, 1, i % 3 === 0 && snow ? snow : leaf); }
}
function cloud(dot, x, y, c, shade) { dot(x + 4, y, 8, 3, c); dot(x + 1, y + 2, 16, 3, c); dot(x, y + 4, 19, 2, c); dot(x, y + 6, 19, 1, shade); }

const SCENES = {
  light: () => draw(W, H, dot => {
    const r = chance(7);
    cloud(dot, 30, 6, '#ffffff', '#d5ebf5'); cloud(dot, 150, 14, '#ffffff', '#d5ebf5'); cloud(dot, 246, 3, '#ffffff', '#d5ebf5');
    hills(dot, ridge(42, 9, [2, .1], [5, .4]), '#9cc9a0', '#acd6ae');
    const front = ridge(57, 6, [3, .6], [7, .2]);
    hills(dot, front, '#6fae72', '#86c583');
    for (let i = 0; i < 9; i++) { const x = r(W - 12) + 6; pine(dot, x, front(x), 7 + r(5), '#3f7d50'); }
    for (let i = 0; i < 40; i++) { const x = r(W); dot(x, front(x) + 4 + r(12), 1, 1, ['#f6d860', '#ffffff', '#e98a8a'][r(3)]); }
  }),
  dark: () => draw(W, H, dot => {
    const r = chance(3);
    for (let i = 0; i < 46; i++) dot(r(W), r(40), 1, 1, r(3) ? '#5f6b96' : '#d8def5');
    dot(262, 8, 8, 12, '#f1e6b8'); dot(260, 10, 12, 8, '#f1e6b8'); dot(266, 8, 6, 9, '#12162a'); dot(268, 10, 4, 9, '#12162a');
    hills(dot, ridge(44, 9, [2, .1], [5, .4]), '#1b2140', '#232b52');
    const front = ridge(58, 6, [3, .6], [7, .2]);
    hills(dot, front, '#222a4d', '#2c3663');
    for (let i = 0; i < 9; i++) { const x = r(W - 12) + 6; pine(dot, x, front(x), 7 + r(5), '#171d38'); }
    dot(98, front(98) - 9, 14, 9, '#0f142a'); dot(96, front(98) - 11, 18, 2, '#2f3a6b'); dot(101, front(98) - 6, 3, 3, '#ffcf6b'); dot(107, front(98) - 6, 3, 3, '#ffcf6b');
  }),
  winter: () => draw(W, H, dot => {
    const r = chance(11);
    hills(dot, ridge(38, 12, [2, .3], [5, .1]), '#c3d6e8', '#f4f9fe');
    const front = ridge(57, 5, [3, .2], [7, .7]);
    hills(dot, front, '#eef5fc', '#ffffff');
    for (let i = 0; i < 15; i++) { const x = r(W - 12) + 6; pine(dot, x, front(x) + 1, 8 + r(7), '#3f6a72', '#ffffff'); }
    const y = front(204);
    dot(200, y - 5, 8, 6, '#ffffff'); dot(201, y - 10, 6, 5, '#ffffff'); dot(202, y - 9, 1, 1, '#24324a'); dot(205, y - 9, 1, 1, '#24324a'); dot(203, y - 8, 3, 1, '#ee8a3c'); dot(200, y - 6, 8, 1, '#c8433f'); dot(201, y - 13, 6, 3, '#33415e');
  }),
  summer: () => draw(W, H, dot => {
    const r = chance(5);
    dot(243, 7, 18, 10, '#ffe08a'); dot(247, 3, 10, 18, '#ffe08a'); dot(245, 5, 14, 14, '#fff0b8');
    dot(0, 34, W, 24, '#38a9b4'); dot(0, 34, W, 1, '#8fdde0');
    for (let i = 0; i < 60; i++) dot(r(W), 36 + r(16), 3 + r(5), 1, r(2) ? '#5fc3ca' : '#2b95a2');
    dot(120, 33, 18, 3, '#ffffff'); dot(123, 36, 12, 1, '#d9e6ea'); dot(129, 18, 1, 15, '#7a5a3c'); for (let i = 0; i < 11; i++) dot(131, 20 + i, i, 1, '#f26d50');
    const sand = ridge(55, 3, [2, .1], [5, .5]);
    hills(dot, sand, '#f3d392', '#fbe6b6');
    for (let i = 0; i < 40; i++) { const x = r(W); dot(x, sand(x) + 4 + r(12), 2, 1, '#e2bd76'); }
    const x = 40, y = sand(40);
    for (let i = 0; i < 24; i++) dot(x + Math.sin(i / 9) * 5, y - i, 2, 1, i % 3 ? '#8a6240' : '#6d4b30');
    for (const [a, b] of [[-1, 0], [1, 0], [-1, -4], [1, -4]]) for (let i = 0; i < 13; i++) dot(x + 3 + a * i, y - 25 + b + Math.round(i * i / 17), 2, 2, i % 2 ? '#3f9a5a' : '#2f7d48');
    dot(222, sand(224) - 14, 1, 15, '#8a6240'); for (let i = 0; i < 7; i++) for (let k = -i - 3; k <= i + 3; k++) dot(222 + k, sand(224) - 20 + i, 1, 1, (k + 40) % 8 < 4 ? '#e2574c' : '#ffffff');
  }),
};
/** What hangs from the bar at the top. */
const FRINGE = {
  light: ['#3f7d50', '#5d9c60', [2, 1, 3, 1, 2, 4, 1, 2, 3, 1, 1, 3, 2, 1, 4, 2]], dark: ['#0b0e1c', '#0b0e1c', [1, 1, 2, 2, 1, 1, 2, 2, 1, 1, 2, 2, 1, 1, 2, 2]],
  winter: ['#ffffff', '#d3e6f6', [3, 5, 3, 2, 2, 4, 2, 2, 3, 6, 3, 2, 2, 3, 4, 2]], summer: ['#f6c95c', '#f6c95c', [1, 2, 3, 4, 4, 3, 2, 1, 1, 2, 3, 4, 4, 3, 2, 1]],
};
const fringe = n => { const [a, b, all] = FRINGE[n]; return draw(all.length, 6, dot => all.forEach((h, x) => { dot(x, 0, 1, h, a); dot(x, h - 1, 1, 1, b); })); };
const snow = () => draw(96, 96, dot => { const r = chance(9); for (let i = 0; i < 26; i++) { const n = r(4) ? 1 : 2; dot(r(94), r(94), n, n, '#ffffff'); } });

/** The picture of a theme by itself. */
export const scene = n => SCENES[n]();
export const THEMES = [['auto', 'Automatic'], ['light', 'Light'], ['dark', 'Dark'], ['winter', 'Winter'], ['summer', 'Summer']];
const night = matchMedia('(prefers-color-scheme: dark)');
let chosen = 'auto';
try { const s = localStorage.getItem('lilavati.theme'); if (THEMES.some(t => t[0] === s)) chosen = s; } catch { /* storage is off */ }
const told = [];
const show = () => {
  const n = chosen === 'auto' ? night.matches ? 'dark' : 'light' : chosen, root = document.documentElement;
  root.dataset.theme = n;
  for (const [k, v] of [['--scene', url(SCENES[n]())], ['--fringe', url(fringe(n))], ['--snow', n === 'winter' ? url(snow()) : 'none']]) root.style.setProperty(k, v);
  told.forEach(f => f(n));
};
night.addEventListener('change', show);
show();
export const theme = {
  get chosen() { return chosen; },
  get dark() { return document.documentElement.dataset.theme === 'dark'; },
  choose(n) { chosen = n; try { localStorage.setItem('lilavati.theme', n); } catch { /* storage is off */ } show(); },
  /** Call f now and whenever the look changes. */
  follow(f) { told.push(f); f(); },
};
// The letters come as a file of ours. Until they are here, the usual ones do.
fetch('pixel.ttf').then(r => r.ok ? r.arrayBuffer() : Promise.reject(new Error('no letters'))).then(b => new FontFace('Lila Pixel', b).load()).then(f => document.fonts.add(f)).catch(() => {});

/** An icon drawn with lines, set in dots. */
const drawn = new Map(), DOTS = 16;
export function dots(d) {
  if (!drawn.has(d)) {
    const c = document.createElement('canvas'), g = c.getContext('2d', { willReadFrequently: true });
    c.width = c.height = DOTS;
    g.scale(DOTS / 24, DOTS / 24);
    g.lineWidth = 2; g.lineCap = 'square'; g.lineJoin = 'miter';
    g.stroke(new Path2D(d));
    const a = g.getImageData(0, 0, DOTS, DOTS).data;
    let out = '';
    for (let y = 0; y < DOTS; y++) for (let x = 0; x < DOTS; x++) {
      let n = 0;
      while (x + n < DOTS && a[(y * DOTS + x + n) * 4 + 3] > 110) n++;
      if (n) { out += `M${x} ${y}h${n}v1h-${n}z`; x += n; }
    }
    drawn.set(d, out);
  }
  return drawn.get(d);
}
