# Documentation

| Read this | For |
|---|---|
| [WORDS.md](WORDS.md) | Every word that a script can say, with options and examples. The same guide opens beside the script in the page |
| [EDITOR.md](EDITOR.md) | The script editor: hints that mend, what a name holds, suggestions, keys, phones |
| [FORMAT.md](FORMAT.md) | The files: scripts, plain documents, the packed form, how versions and merging work |
| [CHARTS.md](CHARTS.md) | Charts by ECharts and drawings with D3, and how they get into a PDF |
| [NARRATIVE.md](NARRATIVE.md) | Texts chosen by score, translation, and why they are kept the way they are |
| [IMPORT.md](IMPORT.md) | What becomes of Markdown, notebooks, LaTeX, web pages and CSV |
| [MIGRATE.md](MIGRATE.md) | Moving reports over from another system: narratives in any form, payloads, matching PDFs |
| [COMPARE.md](COMPARE.md) | Comparing PDFs, one pair or hundreds |
| [BREAKS.md](BREAKS.md) | Where lines and pages end: the standards, the rules, how they are tested |
| [TABLES.md](TABLES.md) | Tables of data and in HTML: widths, borders, spans, page ends |
| [FONTS.md](FONTS.md) | Bringing in fonts, where they go, what is accepted |
| [FORM.md](FORM.md) | What people without the script can change: settings, controls in your own HTML, elements they add |
| [MCP.md](MCP.md) | The tools that Claude has |
| [HTTP.md](HTTP.md) | The same documents for other programs, with [openapi.json](../web/openapi.json) |
| [SERVER.md](SERVER.md) | A server of one's own: where documents are kept, and how they get on the list in the page |
| [LICENCES.md](LICENCES.md) | What comes from others |
| [LIMITS.md](LIMITS.md) | What it can't do yet, and what would help |
| [spec](../spec/README.md) | What each module promises, rule by rule, with the tests that hold it to that, and how to add a module |
| [TESTING.md](TESTING.md) | What is tested against what, and how to add to it |
| [MODULES.md](MODULES.md) | What each file of the code is for |

`WORDS.md`, `MCP.md`, `MODULES.md` and `openapi.json` are written by `node docs/make.mjs lilavati.wasm` from the code. The tests refuse a push in which they are out of date.
