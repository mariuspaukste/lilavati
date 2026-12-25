// What the editor knows about the words of a script: which options each takes
// and what may stand there. Lists are choices, 'color', 'number', 'text',
// 'flag', 'table' and 'column' are kinds. Only for help while writing.
const ALIGN = ['left', 'center', 'right'], ANY = { w: 'number', place: ALIGN, link: 'text', on: ['screen', 'paper'], show: 'text', stick: 'flag', keep: 'flag', newpage: 'flag', after: 'flag' };
const PAPER = { stick: 'flag', keep: 'flag', newpage: 'flag', after: 'flag' };
const WRITING = { size: 'number', bold: 'flag', italic: 'flag', color: 'color', align: ALIGN, font: ['sans', 'serif', 'mono'], leading: 'number' };
export const OPTIONS = {
  page: { size: ['A4', 'A4 landscape', 'Letter', 'screen', 'web', 'square'], margin: 'number', gap: 'number', title: 'text', color: 'color', langs: 'list', lang: ['en', 'en-US', 'lt', 'lv', 'et', 'pl', 'de', 'fr', 'es', 'it', 'pt', 'nl', 'sv', 'nb', 'da', 'fi', 'cs', 'uk', 'ru'], flow: ['pages', 'taller', 'off'], single: 'flag' },
  theme: { accent: 'color', color: 'color', soft: 'color', size: 'number', font: ['sans', 'serif', 'mono'], colors: 'list' },
  setting: { label: 'text', group: 'text', type: ['color', 'text', 'long', 'number', 'toggle', 'choice', 'image'], options: 'list' },
  text: { ...WRITING, orphans: 'number', widows: 'number', ...ANY }, heading: { level: 'number', ...WRITING, ...ANY }, note: { ...WRITING, ...ANY }, footer: WRITING, header: WRITING,
  chart: { x: 'column', y: 'column', type: ['bar', 'hbar', 'stacked', 'line', 'area', 'pie', 'radar', 'scatter'], by: 'column', agg: ['sum', 'avg', 'count', 'min', 'max'], sort: ['none', 'value', 'label'], limit: 'number', goal: 'number', unit: 'text', title: 'text', names: 'list', colors: 'list', top: 'number', h: 'number', size: 'number', ...ANY },
  table: { cols: 'list', heads: 'list', total: 'flag', cell: 'text', merge: 'column', groups: 'list', wrap: 'flag', sort: 'flag', borders: 'flag', repeat_head: 'flag', size: 'number', h: 'number', ...ANY },
  row: { widths: 'list', gap: 'number', align: ['top', 'center', 'bottom'], ...PAPER }, column: { gap: 'number', ...PAPER },
  card: { fill: 'color', stroke: 'color', pad: 'number', radius: 'number', gap: 'number', link: 'text', shadow: 'number', w: 'number', ...PAPER },
  image: { h: 'number', ...ANY }, video: { title: 'text', ...ANY }, html: { h: 'number', paper: 'text', ...ANY }, web: { h: 'number', paper: 'text', ...ANY }, line: { color: 'color' }, box: { h: 'number', color: 'color', radius: 'number', ...ANY },
  input: { name: 'text', label: 'text', options: 'list', column: 'column', type: ['select', 'toggle', 'slider', 'text'], min: 'number', max: 'number', value: 'text', ...ANY },
  language: { w: 'number', label: 'text' }, use: {}, component: {},
  contents: { title: 'text', levels: 'number', numbers: 'flag', size: 'number', gap: 'number' },
  data: { name: 'text', url: 'text', every: 'number' },
  scales: { rows: 'list', data: 'table', min: 'number', max: 'number', norm: 'list', ends: 'list', other: 'text', color: 'color', unit: 'text' },
  gauge: { min: 'number', max: 'number', unit: 'text', label: 'text', bands: 'list', color: 'color', r: 'number', ...ANY },
  bell: { label: 'text', group: 'text', h: 'number', color: 'color', ...ANY },
  heatmap: { x: 'column', y: 'column', value: 'column', low: 'color', mid: 'color', high: 'color', min: 'number', max: 'number', digits: 'number', row_h: 'number' },
  grid: { x: 'column', y: 'column', label: 'column', names: 'list', n: 'number', min: 'number', max: 'number', xname: 'text', yname: 'text', h: 'number', color: 'color' },
  funnel: { color: 'color' }, waterfall: { unit: 'text', digits: 'number', up: 'color', down: 'color', h: 'number', color: 'color' }, treemap: { name: 'column', value: 'column', limit: 'number', unit: 'text', digits: 'number', h: 'number', color: 'color' }, facts: { by: 'column', value: 'column', agg: ['sum', 'avg'] },
  kpi: { change: 'number', note: 'text', better: ['up', 'down'], trend: 'list', fill: 'color' }, spread: { x: 'column', bins: 'number', min: 'number', max: 'number', mark: 'number', name: 'text', title: 'text', h: 'number', color: 'color' },
};
/** What is put in for a word. | is where the cursor goes. */
export const SHAPES = {
  chart: 'chart{ "|", x = "", y = "" }', table: 'table{ "|" }', row: 'row{\n  |\n}', card: 'card{\n  |\n}', column: 'column{\n  |\n}', text: 'text("|")', heading: 'heading("|")', note: 'note("|")', kpi: 'kpi("|", "")', page: 'page{ size = "A4", title = "|" }',
  theme: 'theme{ accent = "|" }', setting: 'setting("|", "", { label = "", group = "Branding" })', data: 'data("|", [[\n\n]])', image: 'image("|", { h = 60 })', input: 'input{ name = "|", label = "", options = {  } }', footer: 'footer("Page {page} of {pages}|")', html: 'html([[\n<p>|</p>\n]])',
  scales: 'scales{ { name = "|", value = 7 }, { name = "", value = 5 }, norm = { 4, 7 } }', gauge: 'gauge{ |70, unit = " %", bands = { { to = 40, label = "Low" }, { to = 70, label = "Fair" }, { to = 100, label = "High" } } }', bell: 'bell(|72, { group = "Everyone" })',
  heatmap: 'heatmap{ "|", x = "", y = "", value = "" }', grid: 'grid{ "|", x = "", y = "", label = "name" }', funnel: 'funnel{ { "|", 100 }, { "", 40 } }', spread: 'spread{ "|", x = "", bins = 10 }', waterfall: 'waterfall{ { "|", 100 }, { "More", 40 }, { "Less", -15 }, { "Now", total = true } }', treemap: 'treemap{ "|", name = "", value = "" }', facts: 'facts("|", { by = "", value = "" })',
  money: 'money(|)', fmt: 'fmt(|, 1)', sum: 'sum(|)', avg: 'avg(|)', rows: 'rows(|)', top: 'top(rows(|), 3, "")', bottom: 'bottom(rows(|), 3, "")', sortby: 'sortby(rows(|), "", true)', grouped: 'for _, g in ipairs(grouped(rows(|), "")) do\n  \nend', map: 'map(rows(|), "")', where: 'where(rows(|), function(r) return r. end)', datefmt: 'datefmt(|)', unique: 'unique(|)', tr: 'tr{ en = "|" }',
  words: 'words{ en = { | }, lt = {  } }', language: 'language{ w = 180 }|', component: 'component("|", { title = "" }, function(p)\n  return card{ text(p.title), p.inside }\nend)', use: 'use("|")', library: 'library()|',
  newpage: 'newpage()|', contents: 'contents("|")', space: 'space(|20)', line: 'line()|', theme_colors: 'colors = {  }', for: 'for i, r in ipairs(rows(|)) do\n  \nend', if: 'if | then\n  \nend', function: 'local function |()\n  \nend',
};
