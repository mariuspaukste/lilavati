# Lilavati

A drag-and-drop editor for reports and dashboards. One document is an interactive page on the web and a clean PDF on paper.

Written in Rust with **no third-party crates**, compiled to WASM, and drawn on a canvas. You can edit it by hand, with Lua, through MCP, or by asking Claude on the page.

## How it works

Every element, from a box to a chart, turns itself into a handful of drawing primitives (`rect`, `ellipse`, `path`, `text`, `image`). The page and the PDF writer draw only those. So a new kind of widget works in both without extra code, including widgets you write in Lua.

| Crate | What it does |
|---|---|
| `crates/core` | Documents, undo, dragging and snapping, data, charts, display lists, PDF. No I/O. |
| `crates/lua` | A sandboxed interpreter for a large part of Lua 5.4. Usable on its own. |
| `crates/script` | Live expressions, custom widgets, editing scripts, the file format. |
| `crates/web` | A small C-style interface for the page in `web/`. |
| `crates/mcp` | An MCP server for Claude and other clients. |

## Documents are Lua

A file returns a table. Saved files are plain data that diffs well. Handwritten ones can compute, like [`web/sample.lua`](web/sample.lua).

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

## Claude

**On the page:** press the speech bubble and enter your own [Claude API key](https://platform.claude.com). The key and your messages go only to `api.anthropic.com`. If you tick "Remember on this device", the key is kept in this browser's storage, which other pages on the same `github.io` address can also read.

**Through MCP:** the server reads and writes only inside the folder you give it.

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
cargo run -p lilavati-script --example topdf -- web/sample.lua out.pdf

rustup target add wasm32-unknown-unknown
cargo build --release -p lilavati-web --target wasm32-unknown-unknown
node web/smoke.mjs target/wasm32-unknown-unknown/release/lilavati_web.wasm
```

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
| AI that edits the report | Several | Yes, on the page and through MCP |
| Repeat a panel for each value | Grafana | Not yet. A Lua file or script can loop |
| Drill-down, tabs, pivot tables | Power BI, Metabase | Not yet |
| Live database connections | All of them | Not yet. CSV and JSON for now |
| Scheduled delivery, sharing, comments | Most of them | Needs a server, so out of scope for a static page |

## Limits

- PDF text covers Latin (including Lithuanian), Greek and Cyrillic. Other scripts show on the page but not in PDFs. Export warns when that happens.
- Text styling is per box, not per word.
- Pictures must be PNG or JPEG.

Fonts in `crates/core/fonts` are renamed subsets of the Liberation fonts under the SIL Open Font License.
