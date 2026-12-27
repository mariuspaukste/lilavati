// Charts by Apache ECharts, for the page and for the server. The engine lays a
// chart out and asks for its drawing; this makes it as SVG, which stays sharp
// in a PDF. While someone looks, the same option runs as a live chart.
let lib = null, coming = null;
/** Fetch the library. It is large, so only when a document has such a chart. */
export const load = () => coming ??= import('./lib/echarts.js').then(m => { lib = m; }, e => { coming = null; throw e; });

export const ready = () => !!lib;

const KINDS = new Set('line bar pie scatter effectScatter radar tree treemap sunburst boxplot candlestick heatmap map parallel lines graph sankey funnel gauge pictorialBar themeRiver custom chord'.split(' '));
const plain = v => v && typeof v === 'object' && !Array.isArray(v);
const list = v => v === undefined ? [] : Array.isArray(v) ? v : [v];
/** For a script that has such charts. */
export const loadFor = async s => { if (typeof s === 'string' && /\becharts\b/.test(s)) await load().catch(() => {}); };
/** An option without what could reach the page around the chart: HTML, and links that aren't links. */
export function clean(o) {
  if (Array.isArray(o)) return o.map(clean);
  if (!plain(o)) return o;
  const out = {};
  for (const [k, v] of Object.entries(o)) {
    if (/^(sub)?link$/.test(k) && typeof v === 'string' && !/^https?:\/\//i.test(v)) continue;
    if (k === '__proto__' || k === 'extraCssText' || k === 'dataView') continue;
    out[k] = k === 'tooltip' && plain(v) ? { ...clean(v), renderMode: 'richText', confine: true } : clean(v);
  }
  return out;
}
/** Room around the axes for what is there, and no more. */
function snug(o) {
  if (!o.xAxis || !o.yAxis || o.grid) return o;
  const legend = list(o.legend).find(l => l.show !== false), high = legend && (legend.top !== undefined && legend.top !== 'bottom');
  return { ...o, grid: { left: 4, right: 14, top: (o.title ? 44 : 12) + (high ? 28 : 0), bottom: legend && !high && legend.orient !== 'vertical' ? 34 : 4, outerBoundsMode: 'same', outerBoundsContain: 'all' } };
}
/** What a reader would only see as a chart without its series. */
function mistake(o) {
  const all = list(o.series);
  if (!all.length && !o.graphic && !o.baseOption && !o.timeline) return 'the option has no series';
  for (const s of all) if (!KINDS.has(s?.type)) return s?.type ? `there is no series of type "${s.type}"` : 'each of the series needs a type, such as "bar"';
  if (all.some(s => s.type === 'map')) return 'maps need shapes of countries, which aren’t here. Draw one with svg';
  if (all.some(s => s.type === 'custom')) return 'a custom series needs JavaScript. Use web, or svg';
  return null;
}
/** One drawing. For paper nothing moves, and there is nothing to press. */
function draw(spec, width, height) {
  const o = snug(clean(JSON.parse(spec).option)), no = mistake(o);
  if (no) throw new Error(no);
  const c = lib.init(null, null, { renderer: 'svg', ssr: true, width, height });
  try {
    c.setOption({ ...o, animation: false, toolbox: undefined, dataZoom: o.dataZoom && list(o.dataZoom).map(z => ({ ...z, show: false })) });
    return c.renderToSVGString();
  } finally { c.dispose(); }
}
/** [what, width, height] becomes [what, width, height, svg or null, why not]. */
export const one = ([spec, w, h]) => { try { return [spec, w, h, draw(spec, w, h), null]; } catch (e) { return [spec, w, h, null, e.message]; } };
/** Draw what the engine waits for. Whether there was anything. */
export function settle(E) {
  let any = false;
  // A drawing can move others, which then have another width.
  for (let i = 0; lib && i < 4; i++) {
    const all = E.call('@charts');
    if (!all.length) break;
    any = true;
    E.text('@drawn', JSON.stringify(all.map(one)));
  }
  return any;
}
/** What only gives an answer can be asked again, once the charts in it are there. */
const AGAIN = new Set(['@pdf', '@html', '@part', '@sketch', '@cover', '@filled', '@sheets', '@layer', '@beside', '@shot']);
export function charted(E) {
  const twice = f => (name, arg) => { const r = f(name, arg); return AGAIN.has(name) && settle(E) ? f(name, arg) : r; };
  return { ...E, bytes: twice(E.bytes), text: twice(E.text) };
}

/** A live chart in `box`. pick(name, value): someone chose a part of it. pan(dx, dy): it has no use for scrolling. */
export function mount(box, { pick, pan }) {
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const c = lib.init(box, null, { renderer: 'svg' });
  let now = {}, greedy = false;
  c.on('click', e => {
    if (!now.pick) return;
    const v = now.field ? (plain(e.data) ? e.data[now.field] : undefined) ?? e[now.field] : e.name;
    if (['string', 'number', 'boolean'].includes(typeof v)) pick(now.pick, v);
  });
  box.addEventListener('wheel', e => { if (!greedy && !e.ctrlKey) pan(-e.deltaX, -e.deltaY); }, { passive: true });
  let at = null;
  const spot = e => [e.touches[0].screenX, e.touches[0].screenY];
  box.addEventListener('touchstart', e => { at = !greedy && e.touches.length === 1 ? spot(e) : null; }, { passive: true });
  box.addEventListener('touchmove', e => { if (!at) return; const p = spot(e); pan(p[0] - at[0], p[1] - at[1]); at = p; }, { passive: true });
  return {
    show(spec) {
      now = JSON.parse(spec);
      const o = snug(clean(now.option));
      greedy = list(o.dataZoom).some(z => z.type === 'inside') || list(o.series).some(s => s?.roam);
      // As on paper. Tooltips don't need to be asked for here.
      c.setOption({ tooltip: { renderMode: 'richText', confine: true, trigger: o.xAxis && list(o.series).every(s => ['line', 'bar'].includes(s?.type)) ? 'axis' : 'item' }, ...o, ...(still && { animation: false }) }, { notMerge: true });
    },
    resize: () => c.resize(),
    gone: () => c.dispose(),
  };
}
