# Lilavati

A template engine with a drag-and-drop editor, for reports, dashboards and websites. Design a page once, fill it with any data, and get an interactive page, a plain website or a clean PDF.

Written in Rust with **no third-party crates**, compiled to WASM, and drawn on a canvas. The page brings two JavaScript libraries for those who want them, [ECharts and D3](docs/CHARTS.md); they are fetched only by documents that use them. A third, PDF.js, draws the PDFs of other systems when you [compare them with the new ones](docs/COMPARE.md). You can edit it by hand, with Lua, through MCP, or by asking Claude on the page.

## How it works

Every element, from a box to a chart, turns itself into a handful of drawing primitives (`rect`, `ellipse`, `path`, `text`, `image`). The page and the PDF writer draw only those. So a new kind of widget works in both without extra code, including widgets you write in Lua.

| Crate | What it does |
|---|---|
| `crates/core` | Documents, columnar tables, undo, dragging and snapping, data, charts, display lists, PDF. No I/O. |
| `crates/lua` | A sandboxed interpreter for a large part of Lua 5.4. Usable on its own. |
| `crates/script` | Live expressions, custom widgets, editing scripts, the file format. |
| `crates/web` | A small C-style interface for the page in `web/`. |
| `crates/mcp` | An MCP server for Claude and other clients. |
| `crates/cli` | `lilavati`, which fills templates from the command line. |

## One script makes the document

A document is one Lua script. It runs from top to bottom, and each call puts something below the last one. Heights, page breaks, the phone layout, the PDF and the web page follow by themselves.

```lua
local color = setting("color", "#1d7a66", { label = "Brand color", group = "Branding" })
page{ size = "A4", title = "Sales" }
theme{ accent = color }
data("sales", [[
city,month,amount
Vilnius,Nov,21950
Kaunas,Nov,12850
]])
heading("Sales")
text("In all **{{ money(sum(sales.amount)) }}**.")
row{ kpi("Cities", #unique(sales.city)), kpi("Rows", #sales) }
chart{ "sales", x = "city", y = "amount" }
table{ "sales", total = true }
```

- **Script beside the page.** Choose **Script** in the mode menu. Tap an element to see the lines that make it, move the cursor to see what a line makes, and change colors, numbers and choices with the controls under the script.
- **Settings are the limited view.** Whatever goes through `setting(...)` shows up in **Customize**, and nothing else does. What people choose is kept in one line at the top, `customized{ … }`.
- **Assessments and insights.** `scales`, `gauge`, `bell`, `heatmap`, `grid`, `funnel` and `spread`. See [`talent.lua`](web/examples/talent.lua) and [`insights.lua`](web/examples/insights.lua).
- **Everything it can say** is in [`help.md`](crates/script/src/help.md), the same guide that Claude reads.

### Documentation

[docs/](docs/README.md) has a page for each part: the words of a script, file formats, imports, the form for others, MCP, HTTP with OpenAPI, and what every module is for.

### The guide

Every element, option and helper is described in one file, [guide.md](crates/script/src/guide.md), with examples. The editor shows it beside the script (**Guide**, or F1): it follows the cursor, draws each example with the real engine, and puts it into the script together with the data it needs. The suggestions while typing and Claude's `help` read the same file, and a test runs every example in it.

### Tables and pages

```lua
table{ "plan", merge = { "region", "city" }, groups = { "", "", { "2026", 3 } }, borders = true, total = true }
text("Read this with the table.", { stick = true })
```

Readers sort a table by tapping a heading, and a cell can hold a small line of numbers (`return { trend = "4 6 5 9" }`). Long words go on in another line and make the row taller: short columns stay whole, long ones share the rest (`wrap = false` cuts them instead). `merge` makes one cell of equal values, `groups` puts names over several columns, and `cell` can return `cols` and `rows` to cover more. The PDF tells screen readers about merged cells too. In HTML, `colspan` and `rowspan` work.

Rules for paper, which any element takes, with what they are called elsewhere:

| Here | Word | CSS | What it does |
|---|---|---|---|
| `stick = true` | Keep with next | `break-after: avoid` | on one page with what follows; headings do this by themselves |
| `keep = true` | Keep lines together | `break-inside: avoid` | not divided if it fits on a page |
| `newpage = true` | Page break before | `break-before: page` | begins a page; `"left"` and `"right"` for books |
| `after = true` | | `break-after: page` | the next one begins a page |
| `orphans = 2`, `widows = 2` | Widow/Orphan control | the same | least lines of a text before and after |
| `repeat_head = false` | Repeat as header row | | headings of a table only once |

Inside `html[[…]]` the CSS names work, and the rows of a `<thead>` come again on each page. `contents("What is inside")` lists the headings after it with links and page numbers.

When they can't all be kept, `stick` gives way first, then `keep`. Rows with a merged cell stay together if they can, and otherwise the cell says its words again on the next page.

### Components and libraries

```lua
component("Trip", { name = "Place", price = 100, kind = { value = "city", options = { "city", "sea" } } }, function(p)
  return card{ text("**" .. p.name .. "**"), text(money(p.price)), p.inside }
end)
row{ Trip{ name = "Riga", price = 190 }, Trip{ name = "Nida", kind = "sea", note("Bring a book.") } }
```

The editor knows the options: it suggests them, and shows them as controls. It underlines what is spelled wrong and mends it with one press, and tells what each name holds while the script runs ([EDITOR.md](docs/EDITOR.md)). **Make reusable** turns the block at the cursor into a component. A document with `library()` at its top shares its components, theme, settings and words, and others start with `use("brand.lua")`. That is a document of the same server by its name, a file beside this one, or an address. Change the brand kit, and every document follows. See [`brand.lua`](web/examples/brand.lua) and [`trips.lua`](web/examples/trips.lua).

### Several languages

```lua
words{
  en = { hello = "Hello, {name}", days = { "{n} day", "{n} days" } },
  lt = { hello = "Labas, {name}", days = { "{n} diena", "{n} dienos", "{n} dienų" } },
}
language{ w = 180 }
text(tr("hello", { name = "Ieva" }) .. " " .. tr("days", { n = 5 }))
```

A reader sees the language of their browser, or the one they pick, or the one that `payload.language` asks for. Numbers, dates and money follow. `words(…, { edit = true })` opens the translations in **Customize**, and **Check layout** lists what is missing.

The app itself is translated by one file for each language in [`web/i18n`](web/i18n). To add one, copy `lt.json`, translate it, and name it in `index.json`.

### Web pages with Lua inside

`web[[ … ]]` holds real HTML, CSS and JavaScript, run by the browser: grid, variables, gradients, animations, media queries, canvas. Lua fills it in and sees every variable of the script.

```lua
web[[
<style>
  .crews { display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 18px }
  .crew  { border-top: 4px solid {{ color }}; padding: 20px }
</style>
<div class="crews">
  {% for i, c in ipairs(crews) do %}
  <article class="crew"><h2>{{ c.name }}</h2>{% if c.wins > 3 then %}<b>On a roll</b>{% end %}</article>
  {% end %}
</div>
<script>const crews = {{ json(crews) }}</script>
]]
```

It is as tall as its content, and what comes after it moves along. Values stay words, so data can't bring tags in, unless you say `raw(...)`. With `page{ size = "web", margin = 0 }` one such block is a whole site, and **Export web page** saves exactly that HTML. In a PDF it becomes a picture as the browser shows it at that moment; `web([[…]], { paper = [[simpler HTML]] })` gives selectable words instead. Made on the command line or by the server, where there is no browser, the PDF has a simplified drawing. See [`web.lua`](web/examples/web.lua).

## Plain documents

A file can also return a table. The editor saves documents arranged by hand like that, as plain data that diffs well. Handwritten ones can compute, like [`web/sample.lua`](web/sample.lua).

```lua
return {
  title = "Hello",
  page = { w = 794, h = 1123, count = 1 },
  data = { { name = "sales", cols = { "region", "amount" }, rows = { { "North", 120 }, { "South", 80 } } } },
  nodes = {
    { kind = "text", x = 48, y = 48, w = 400, size = 28, text = "Total: {{ sum(sales.amount) }}" },
    { kind = "chart", type = "bar", x = 48, y = 110, w = 400, h = 240, data = "sales", xcol = "region", ycols = { "amount" } },
    { kind = "text", x = 48, y = 380, w = 400, text = "Great month!", show = "sum(sales.amount) > 150" },
  },
}
```

- **Live text:** `{{ expression }}` in any text.
- **Conditions:** `show` hides an element, on the page and in the PDF, unless its expression is true.
- **Inputs:** a control named `region` is read as `input.region`. Give it a `column` and it filters the data too.
- **Data in expressions:** `sales.amount` is that column after filtering. Helpers: `sum avg min max count unique groupby rows fmt`.
- **Custom widgets:** Lua code with `w` and `h` that calls `rect{} ellipse{} path{} text{}`. Add `tip = "..."` for hover text.

Files, expressions and widgets have no access to disk or network, and time, memory and call depth are limited. Coroutines and `goto` aren't supported.

## One document, two forms

Every element has a **still** form that the engine draws, and some also have a **live** form that a browser runs. Paper always gets the still one. The web gets the live one where it can, and otherwise shows the still one, so a document is never broken, only quieter.

| Element | On the web | In a PDF |
|---|---|---|
| Text, charts, tables, drawings, Lua widgets | Drawn, with taps and hover text | The same drawing |
| `html` with everyday tags and CSS | Drawn | The same drawing, real text, breaks across pages |
| `html` with scripts, canvas, animation | Runs in a sandbox | A picture of it as it looks right now, or `paper = "<p>other HTML</p>"` |
| `video` (YouTube, Vimeo, a file) | Plays after a tap; nothing loads before that | The poster with a QR code to scan |
| Anything with `on = "screen"` or `on = "paper"` | Only there | Only there |

In Lua and templates `paper` is true while a PDF is made: `{% if paper then %}`, or `show = "not paper"`. Lua widgets can draw `qr{ text = "https://…", x = 0, y = 0, w = 120 }`.

Scripts inside `html` can use `lila.set(name, value)` to change an input, `lila.on(f)` to follow inputs, and `lila.still(canvas)` to choose the picture for the PDF. They run in a frame with an origin of its own, so they can't reach the editor, its storage or your API key. Values put in with `{{ }}` are escaped.

Drawn HTML covers headings, paragraphs, lists, tables with `colspan`, inline `<svg>` icons, links, `data:` pictures, `display:flex` rows, and `<style>` with plain selectors for colors, fonts, borders, padding and margins. Anything beyond that makes the element live by itself; `live = "never"` or `"always"` overrules it. See [`lesson.lua`](web/examples/lesson.lua).

## Templates

Everything below reacts to the data, on the page and in the PDF.

- **Text with loops and conditions.** `{% %}` holds Lua, `{{ }}` prints a value:

  ```
  {% for _, r in ipairs(rows(bills)) do %}
  - {{ r.what }}: {{ fmt(r.amount, 2) }} €{% if r.paid then %}, paid{% end %}

  {% end %}
  ```

- **Blocks for each row.** Draw one card as a component, then repeat it: `{ kind = "component", use = "Book", each = "rows(books)", columns = 4, gap = 20 }`. The row's values arrive as `prop.title` and so on. Phones get fewer columns, and the PDF continues on new pages. A copy grows with its words. With `only = "branch"` each copy sees just its own rows, which makes one chart per branch; give the charts the same `top` to share a scale. See [`branches.lua`](web/examples/branches.lua).
- **Content that grows.** With `flow = "pages"` on the page, whatever lies below growing text, tables or blocks moves down and continues on new pages. Headings stay with what they introduce, tables repeat their heading, and hidden parts close up. `flow = "taller"` makes one longer page instead, for websites and dashboards. The editor keeps showing the layout as drawn; View and exports show the result. See [`inspection.lua`](web/examples/inspection.lua).
  No Lua is needed for this: select the parts of a card, press **Repeat for each row of data**, and pick which column each text shows. **Insert a live value** under any text adds totals, settings, dates or a line for every row.
- **Shared parts.** `every = true` shows an element on all pages, for menus and footers.
- **Links that act.** `link = "input.tab=costs"` sets an input, which makes tabs, buttons and breadcrumbs. Links may contain `{{ }}`.
- **Contents.** `{page:4}` becomes the number of the page where page 4 of the design starts after everything has grown.
- **Assessments and scorecards.** [`assessment.lua`](web/examples/assessment.lua) turns one row of scores per person into an 11-page report: bars, sentences, a style map, bell curves, interview questions and advice. [`feedback360.lua`](web/examples/feedback360.lua) sorts single ratings into strengths and blind spots, and [`factsheet.lua`](web/examples/factsheet.lua) works out returns, swings and the worst fall from monthly prices.
- **A check before you send it.** **Check layout** in the menu (`--check` on the command line, `check` over MCP) goes through the page, two phone widths and the PDF, and lists words that overlap, are hidden, cut off, tiny, faint or missing from the fonts.
- **CSV as people have it.** `1 234,50 €`, `$1,234.50`, `(500)`, `24.12.2026` and `12/24/2026` become numbers and dates, column by column. Cells that disagree or could mean two things stay as they are, and a note says how each column was read.
- **Drawings that grow.** End a Lua widget with `return height` and it takes that height, moves what is below and breaks across pages. `text{ w = 120, ... }` makes long names fit.
- **Drill-down.** `filter.country` is the current filter, so `show = "filter.country"` reveals the next level after a chart is tapped. See [`explorer.lua`](web/examples/explorer.lua).
- **Dates.** Written as `2026-12-24`. Helpers: `today days adddays addmonths datefmt min_date max_date`.

Fill a template without opening the editor:

```sh
lilavati shop.lua --data books=books.csv --set shop="My shop" -o site.html -o catalogue.pdf
lilavati letters.lua --each customer -o letters.pdf
```

An `.html` file made this way needs no script or WASM. It has a wide and a phone layout with real text and links, but its filters and inputs stay as they were when it was made.

### Payloads

Send one JSON value of any shape, and the document reads it as `payload`:

```sh
lilavati motivation.lua --payload person.json -o report.pdf
lilavati motivation.lua --payload everyone.json -o "report-{id}.pdf"   # one file for each entry of a list
```

- **Conditions.** `show = "not payload.paid"` on an element, `{% if payload.total > 1000 then %}…{% else %}…{% end %}` in text and HTML, `bind = { fill = "payload.late and '#c00' or '#080'" }` for a property. A field that is missing, null or empty text counts as nothing and is never an error. **Check layout** names fields that the payload doesn't have, in case one is misspelled.
- **Repeats.** `{% for _, r in ipairs(payload.items) do %}…{% end %}`, or a component with `each = "payload.items"`, where `prop.index` counts the copies.
- **Highest and lowest.** `top(payload.skills, 3, "score")`, `bottom(payload.skills, 5, "score")`, and `without(list, other, …)` so that nothing is in both. Entries without a score are left out, and equal scores keep their order.
- **Statements by score.** Keep sentences in a table with the columns `from`, `to` and `text`, plus any that must match, such as `trait`. `statement(rows(statements), r)` picks the first that fits and fills in `{name}`.
- **Charts and tables** read data tables. Make one with `lua = "return payload.items"`.

In the page, open a `.json` file or use **Data**, or link to `?open=doc.lua&payload=data.json`. A site can also show a document in a frame and fill it in:

```js
addEventListener('message', e => {
  if (e.source === frame.contentWindow && e.data.lilavati?.ready)
    frame.contentWindow.postMessage({ lilavati: { payload } }, 'https://mariuspaukste.github.io');
});
```

[`motivation.lua`](web/examples/motivation.lua), [`leadership.lua`](web/examples/leadership.lua) and [`workstyle.lua`](web/examples/workstyle.lua) are built this way.

### Languages

```lua
return {
  lang = "payload.language or en",
  languages = { { code = "lt", short = "YYYY.MM.DD" } },
  -- text: "{{ datefmt(payload.date) }}  {{ money(total, 'EUR') }}  {{ n }} {{ plural(n, 'diena', 'dienos', 'dienų') }}  {{ tr('thanks') }}"
}
```

The same template prints `24 December 2026`, `€1 234.50` for one reader and `2026 m. gruodžio 24 d.`, `1 234,50 €` for another. Numbers, dates, axes, totals, sorting by the alphabet, and the language noted in the PDF and web page all follow. `tr` looks words up in a data table named `words`; Check layout names those without a translation.

62 languages come along, as configuration and not code: [`languages.json`](crates/core/languages.json). A document can change any rule or add a language. They were compared with the Unicode data that Node carries (`crates/core/examples/langs.mjs`).

### One document, three file forms

| | For | |
|---|---|---|
| `.lua` | people and git | An element or row a line, stable ids, only what differs from the defaults |
| `.lila` | size and speed | One checked binary file: text and pictures stored once, tables as columns |
| `.json` | other programs | The same as the Lua form, described by `lilavati schema` for editors and validation |

All three hold the same document and turn into each other without loss: `lilavati a.lila -o a.lua -o a.json`. You can also write a `.lua` by hand, with loops and functions. Saving that writes out what the loops made, so keep the original.

- **Opening a saved file runs no code.** It is read as plain data. Only handwritten files go through the interpreter, which has no access to files or the network and stops after a few seconds.
- **Nothing is lost between versions.** Properties and elements that a version doesn't know are kept in the file, named when opening, and written back. A file asks for the oldest version that can read it.
- **Merging understands documents.** `lilavati diff` and `lilavati merge` go by element, not by line. Two people can add elements in the same place, or change different properties of one element. In git:

  ```sh
  git config merge.lilavati.driver "lilavati merge %O %A %B"
  git config diff.lilavati.textconv "lilavati show"
  echo '*.lua merge=lilavati
  *.lila merge=lilavati diff=lilavati' >> .gitattributes
  ```
- **Large data stays outside.** `lilavati big.lila -o report/doc.lua --split` puts tables into CSV files beside the document, and they load with it.

A table of 200,000 rows opens in about a quarter of a second as Lua and a tenth as `.lila`, which is about a quarter of the size of the CSV. The details are in [`docs/FORMAT.md`](docs/FORMAT.md).

### Computed tables, styled tables, rich text

- **Computed tables:** `{ name = "byregion", lua = [[return pivot(sales, "region", "month", "amount")]] }` recomputes when data, filters or inputs change. Helpers: `pivot groupby rows where sortby top unique`.
- **Live tables:** `{ name = "sales", url = "https://…/data.csv", every = 60 }` reloads CSV or JSON while the page is open.
- **Styled cells:** a table's `style` is Lua that sees `value`, `col` and `row` and returns text, or `{ text=, color=, fill=, bold=, bar= }`.
- **Rich text:** with `md = true`, text reads `**bold**`, `*italic*`, `` `code` ``, `# headings`, `- bullets`, `[links](https://…)` and `[colors and sizes]{#c5352b 20}`.
- **Page numbers:** `{page}` and `{pages}` in any text.

## Authors and everyone else

The menu at the top right also shows the result as on a **Phone**, a **Tablet**, a **Computer**, or on **Paper**, with the sheets of the PDF one below another. Beside the script it follows what is typed.

The full editor is for whoever builds a document. Others get **Customize**, which shows the finished document and a form with only what the author exposed.

- **Settings** are named values: a brand color, a logo, a headline. In the editor, press the chain next to any property to turn it into a setting or link it to one. In Lua that is `bind = { fill = "setting.brand" }`, or `{{ setting.company }}` in text.
- **Components** are blocks used many times. Each copy can have its own values (`prop.title`) while branding stays shared.
- Share a document with `?open=<address of the .lua file>` to read it, or add `&customize` to let people fill it in. This guides people; it is not access control, since anyone with the link can get the file.

[`web/examples/template.lua`](web/examples/template.lua) shows all of it.

## Websites

Set `single = true` on the page and link elements to `#1`, `#2` and so on. On phones, wide pages are rearranged into one column by themselves: boxes keep their contents, rows wrap, sections that stood side by side follow each other whole, wide components stack their parts, locked drawings stay as backdrops, and charts are redrawn at the new width. See [`web/examples/website.lua`](web/examples/website.lua).

## Claude

**On the page, without a key:** press the speech bubble, write what you want, and press **Copy for Claude**. Paste it into any Claude chat, copy the answer, and press **Apply**. It runs as one undo step, and the layout is checked right after. This works with any plan, and on a phone.

**On the page, with a key:** enter your own [Claude API key](https://platform.claude.com) to have Claude work on the document directly. The key and your messages go only to `api.anthropic.com`. If you tick "Remember on this device", the key is kept in this browser's storage, which other pages on the same `github.io` address can also read.

There is no "Sign in with Claude" button because [Anthropic doesn't let other sites offer that login](https://code.claude.com/docs/en/legal-and-compliance).

**Through MCP, also without a key:** Claude Code and the Claude desktop app use your own subscription. The server reads and writes only inside the folder you give it.

```sh
cargo build --release -p lilavati-mcp
claude mcp add lilavati -- /path/to/lilavati/target/release/lilavati-mcp /path/to/reports
```

It edits files, not the page you have open in a browser. Open the saved `.lua` file on the page to see it.

## Development

```sh
cargo test --workspace
cargo run --release -p lilavati-core --example bench
cargo run --release -p lilavati-web --example devserver   # http://127.0.0.1:8080/?native
cargo run -p lilavati-cli -- web/sample.lua -o out.pdf

rustup target add wasm32-unknown-unknown
cargo build --release -p lilavati-web --target wasm32-unknown-unknown
node web/smoke.mjs target/wasm32-unknown-unknown/release/lilavati_web.wasm
```

### Tests

Every push runs these. They check against published specifications and programs of others, not only against ourselves.

| What | Against | Run |
|---|---|---|
| PDFs of every example and of hard cases in `tests/cases` | veraPDF for PDF/A-2a and PDF/UA-1, qpdf, pikepdf, and Poppler's picture beside ours | `python3 tests/pdf.py target/release/lilavati` |
| HTML and CSS as it is drawn on pages and in PDFs | The same HTML in Chrome, word by word: cases from the CSS specifications, and 300 pages put together by chance | `node tests/html.mjs dist` |
| The script editor | A real browser with a keyboard and a mouse | `node tests/editor.mjs dist` |
| Both MCP servers | The protocol's own JSON Schemas, and what its text asks for | `node tests/mcp.mjs target/release/lilavati-mcp`, `node tests/mcp.mjs dist/lilavati.wasm` |
| The form for people without the script | A real browser: they look elements up, fill them in, move and save them | `node tests/form.mjs dist` |
| Templates kept in the browser | A real browser, its storage, and files dropped on it | `node tests/home.mjs dist` |
| Texts chosen by data | A real browser: tried, changed, sent to a translator and taken back | `node tests/texts.mjs dist` |
| HTTP for other programs | Its own OpenAPI description | `node tests/api.mjs dist/lilavati.wasm` |
| The generated documentation | The code | `node docs/make.mjs dist/lilavati.wasm --check` |
| Lua, JSON, CSV, PNG | Lua's own tests, JSONTestSuite, csv-spectrum, PngSuite (see `tests/specs/README.md`) | `cargo test` |
| Several people and Claude at once | A simulation in which nothing may get lost | `node worker/test.mjs dist/lilavati.wasm` |

`dist` is a folder with the built page. The browser tests also take the address of the development server, `'http://127.0.0.1:8080/?native'`.

Pushing to `main` tests, builds and deploys to GitHub Pages. In the repository's Settings, under Pages, set Source to "GitHub Actions" once.

## Compared with other tools

| Idea | Best known from | Here |
|---|---|---|
| Free layout, snapping, layers | Canva, Figma | Yes |
| Click a chart to filter the rest | Metabase, Power BI, Tableau | Yes |
| Variables and show/hide rules | Grafana | Yes, as inputs and Lua conditions |
| Exact pages, headings repeated over long tables | Power BI paginated reports | Yes |
| Reports as code, in git | Evidence, Quarto | Yes, as Lua |
| Values inside text | Metabase, Evidence | Yes |
| Templates with editable branding | Canva, Retool | Yes, settings and components |
| AI that edits the report | Several | Yes, on the page and through MCP |
| Repeat a panel for each value | Grafana | Yes, a component with `each` and `only` |
| Pivot tables, conditional formatting | Power BI, Excel | Yes, in Lua |
| Tabs and several pages | Metabase, Grafana | Yes |
| One report per customer or region | Power BI paginated reports | Yes, "Export PDF for each" |
| Sections that push each other down and break across pages | Crystal Reports, Word | Yes, `flow` |
| Talks from live data | Quarto, Observable | Yes, Present shows one page at a time full screen |
| Embedded web content and videos | Notion, Power BI | Yes, each with a form for paper |
| Loops and conditions in text | Jinja, Handlebars | Yes, in Lua |
| Fill templates from a script or CI | Quarto, Typst | Yes, `lilavati` |
| Drill-down | Power BI, Metabase | Yes, with `filter.*` and links |
| Live data | All of them | CSV and JSON addresses. Databases need a server in between |
| Scheduled delivery, sharing, comments | Most of them | Needs a server, so out of scope for a static page |

### Beside TeX and Jupyter

| | TeX | Jupyter, nbconvert, Quarto | Here |
|---|---|---|---|
| Formulas | The model for all others, with hundreds of packages | MathJax, or TeX for PDF | TeX's notation and rules for the usual part: fractions, roots, sums, matrices, aligned lines. No packages |
| Line breaking | Best lines for a whole paragraph, hyphens for many languages | The browser's, or TeX's | The same method as TeX with `align = "justify"`. Hyphens for English and Lithuanian |
| Numbers and references | `\label`, `\ref`, `\cite`, BibTeX | Quarto has them, plain notebooks don't | `ref`, `cite`, `sources`, headings, figures and formulas count themselves |
| Two columns, notes at the foot | Yes, floats move to where they fit | Through TeX | Yes, but a figure stays where it is written |
| Runs code | No | Yes, any kernel. That is what it is for | Lua only, for the document itself. Bring results as data |
| Same source on paper, on a phone, and as a dashboard | Paper | Pages and slides, dashboards through Quarto | Yes, that is what it is for |
| Filled with new data by a program | With a template language around it | Papermill, Quarto parameters | A payload |
| Changed by people who don't write code | No | No | Settings and elements in a form |
| To have it ready | An installation of gigabytes, seconds a run | Python, and TeX for PDF | Nothing to install, milliseconds a run |

Use TeX for a journal that asks for its class file, and Jupyter to find things out. Both can be [brought over](docs/IMPORT.md).

## Limits

- PDF text covers Latin (including Lithuanian), Greek and Cyrillic. Other scripts show on the page but not in PDFs. Export warns when that happens.
- Pictures must be PNG, JPEG or SVG. SVG stays sharp in a PDF; other filters than shadows, masks and patterns in it need a browser, which gives a picture of them.
- Live HTML always lies above other elements. Inside a component only its still form shows. The command line has no browser, so there it can't take pictures of scripts.
- Growing layouts show at most 300 pages on screen. PDFs go up to 5000.

Fonts in `crates/core/fonts` are renamed subsets of the Liberation fonts under the SIL Open Font License.
