# Charts by ECharts, drawings with D3

`chart`, `heatmap`, `treemap` and the like are drawn by the engine itself. For everything else there are two libraries:

| | ECharts | D3 |
|---|---|---|
| For | Any known kind of chart: sankey, sunburst, calendar, gauge, boxplot, network | Drawings that no library has |
| Written as | `echarts(option, { h = 300 })`, the option as a Lua table | JavaScript in `web`, after `<script src="d3"></script>` |
| On the page | Alive: tooltips, legends, zoom, `pick` | Whatever the script does |
| PDF from the page | Lines and words, sharp | Lines and words, if all it shows is one SVG. Otherwise a picture |
| PDF from the server, or for Claude | The same as on the page | Not possible: there is no browser. It says so in its place |
| `lilavati` on the command line | With `--charts "node web/charts.mjs"` | Not possible |
| Size | 370 KB packed, once | 93 KB packed, once |
| Licence | Apache 2.0 | ISC |

Both lie in `web/lib` with their licences. Nothing is fetched from elsewhere.

## echarts

```lua
echarts({
  xAxis = { type = "category", data = sales.city },
  yAxis = {},
  series = { { type = "bar", data = sales.amount } },
}, { h = 280, pick = "city", alt = "Sales of each city" })
text("Chosen: {{ input.city or 'none' }}")
```

The option is what the [documentation of ECharts](https://echarts.apache.org/en/option.html) describes. JavaScript's `{ a: 1, b: [2, 3] }` is `{ a = 1, b = { 2, 3 } }` in Lua.

- **No functions.** A formatter is text, such as `"{b}: {c}"`. Work out anything else in Lua before.
- **Colors and letters** come from `theme`, and the room around the axes fits what is there. What the option says itself comes first.
- **`pick`** names an input. Pressing a bar or a slice sets it to the name of the part, and everything that uses `input.city` follows.
- **Not here:** maps, which need shapes of countries, and `custom` series, which need JavaScript.
- **Safe with documents of others.** Tooltips are text and never HTML, and links must begin with http.

## How a chart gets into a PDF

1. The engine lays out the page, so it knows how wide each chart is.
2. It asks its host, a browser or the server, for drawings: `@charts` gives `[[option, width, height], …]`.
3. The host lets ECharts make SVG without a browser (`web/charts.js`) and gives it back with `@drawn`.
4. The engine reads the SVG and draws it like everything else: on the canvas, in the PDF, in pictures and in the saved web page.

In view mode the page puts the living chart on top. Nothing moves in the printed one, and sliders and tool boxes are left out.

## What the SVG reader draws itself

Shapes, paths, groups, copies, words also at an angle, all CSS color names, styles and classes, gradients along a line and around a point, see-through ones too, lines with a gradient, drop shadows, and clipping by a shape without dents. In the PDF gradients are real ones, so they have no stripes at any size. Other filters, masks and patterns need a browser: the page then puts in a picture.

## D3

```lua
web[=[<svg viewBox="0 0 400 200"></svg>
<script src="d3"></script>
<script>
const rows = {{ json(rows(sales)) }};
d3.select('svg').selectAll('circle').data(rows).join('circle')
  .attr('cx', (d, i) => 40 + i * 60).attr('cy', 100).attr('r', d => Math.sqrt(d.amount) / 8).attr('fill', '#257de0');
</script>]=]
```

JavaScript often holds `]]`, which would end a text in `[[ ]]`. Write `[=[ … ]=]` then. If there is more than one drawing, `lila.still(document.querySelector('svg'))` says which one to print.

Examples: [`teashop.lua`](../web/examples/teashop.lua), [`hiring.lua`](../web/examples/hiring.lua), [`atlas.lua`](../web/examples/atlas.lua).
