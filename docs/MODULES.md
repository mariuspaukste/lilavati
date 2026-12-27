# Modules

Made by `docs/make.mjs` from the first lines of each file. Change them there.

Arrows show who knows whom. Nothing below knows what stands above it.

```text
web page   worker   cli   mcp (program)
      \      |      |     /
     crates/web   crates/mcp
            \     /
         crates/script
          /         \
   crates/lua     crates/core
```

## crates/core

The engine: documents, layout, drawing, PDF. It has no script language of its own, reads no files and opens no network.

| File | What it is for |
|---|---|
| [`adopt.rs`](../crates/core/src/adopt.rs) | Taking over another state of the same document as one step that can be undone, such as what someone else, or Claude, made of it meanwhile. |
| [`archive.rs`](../crates/core/src/archive.rs) | What archives and screen readers ask of a PDF beside its pages: a description in XML (XMP, ISO 16684-1) and what its colors mean (ICC.1). With them files keep to PDF/A-2a (ISO 19005-2) and PDF/UA-1 (ISO 14289-1). |
| [`art.rs`](../crates/core/src/art.rs) | Turns nodes into drawing primitives. The screen and the PDF writer draw nothing but these, so every widget works in both. |
| [`bidi.rs`](../crates/core/src/bidi.rs) | Text that runs from right to left: the order of what stands in a line, and Arabic letters, which change their shape beside others. Marks keep words as they are read. A browser puts them in order by itself, and here `visual` does the same for measuring, for PDFs and for pictures. |
| [`breaks.rs`](../crates/core/src/breaks.rs) | Where a line of text may end: the Unicode Line Breaking Algorithm (UAX #14) in full, checked against Unicode's own test file, and on top of it a few habits of typographers that depend on the language. |
| [`breaks/classes.rs`](../crates/core/src/breaks/classes.rs) | Line breaking classes of all characters, from the Unicode Character Database. Made by a program from ICU 78 (Unicode licence, see docs/LICENCES.md). Each entry is where a stretch begins and its class: bits 0-5 index `Class`, 64 is East Asian width, 128 an opening quote or a sign not yet assigned to a picture, 256 a closing quote. |
| [`chart.rs`](../crates/core/src/chart.rs) | Charts: rows of a table grouped, put in order, and drawn. |
| [`check.rs`](../crates/core/src/check.rs) | Looks a document over as a reader would meet it: on a page, on a phone and on paper. Finds words that overlap, are hidden, cut off, tiny, faint or missing from the fonts, so that nobody has to look through every page. |
| [`color.rs`](../crates/core/src/color.rs) | A color, as `#rgb`, `#rrggbb` or `#rrggbbaa`. |
| [`column.rs`](../crates/core/src/column.rs) | Columns of a data table, stored by type. Numbers sit in plain arrays and repeated words are kept once, so large tables stay small and quick to scan. |
| [`commands.rs`](../crates/core/src/commands.rs) | The commands that the page, Lua, MCP and Claude share. |
| [`compare.rs`](../crates/core/src/compare.rs) | Whether two PDFs say the same, in the same places, in the same letters, with the same lines and fills around. The page, Claude, the server and the command line all ask here. docs/COMPARE.md says what is measured. |
| [`crypt.rs`](../crates/core/src/crypt.rs) | A password for a PDF: SHA-2 (FIPS 180-4), AES (FIPS 197) and the way in which ISO 32000-2 uses them (7.6, revision 6, AES with 256 bits). |
| [`css.rs`](../crates/core/src/css.rs) | The part of CSS that is drawn: selectors, media, variables, and values. |
| [`csv.rs`](../crates/core/src/csv.rs) | Reads CSV files the way people have them: with commas, semicolons or tabs, "1 234,50 €" or "$1,234.50", and dates such as 24.12.2026. How a column is written is decided from the whole column. If its cells disagree or could mean two things, they stay as they are. |
| [`data.rs`](../crates/core/src/data.rs) | Tables, filters and input values that widgets read. |
| [`date.rs`](../crates/core/src/date.rs) | Calendar dates as day numbers counted from 1 January 1970. |
| [`deflate.rs`](../crates/core/src/deflate.rs) | Compression for PDFs and PNG pictures (RFC 1950 and 1951). |
| [`dom.rs`](../crates/core/src/dom.rs) | HTML as a tree, read the way browsers do when something isn't closed. / Elements of one page that are read at most. |
| [`editor.rs`](../crates/core/src/editor.rs) | The editor: its state, undo, and keeping derived parts up to date. |
| [`file.rs`](../crates/core/src/file.rs) | Saving and opening documents. |
| [`flow.rs`](../crates/core/src/flow.rs) | Growing content on wide pages. While viewing, printing and exporting, text, tables and repeated blocks push down what lies below them, hidden rows close up, and whatever no longer fits goes on to new pages or makes the page taller. The document itself keeps the layout its author drew. |
| [`font.rs`](../crates/core/src/font.rs) | The built-in fonts. The same files are used to measure text, draw it on the page and embed it in PDFs, so line breaks agree everywhere. |
| [`fonts.rs`](../crates/core/src/fonts.rs) | Fonts that are brought in beside the built-in ones: read and checked here, and known by name everywhere from then on. |
| [`grid.rs`](../crates/core/src/grid.rs) | Tables: columns as wide as their content needs, cells that cover several columns or rows, and parts of long tables for one page after another. |
| [`html.rs`](../crates/core/src/html.rs) | Export as one plain web page: text stays text, links stay links, and no script or WASM is needed. Holds the wide layout and the phone one, and the browser shows whichever fits. |
| [`hyphen.rs`](../crates/core/src/hyphen.rs) | Where words may be divided, by Franklin Liang's patterns, as in TeX. They come from the hyph-utf8 collection (see patterns/README.md). |
| [`image.rs`](../crates/core/src/image.rs) | Just enough image decoding to put PNG and JPEG files into a PDF. |
| [`interact.rs`](../crates/core/src/interact.rs) | Pointer handling: select, move with snapping, resize, rotate, draw. |
| [`json.rs`](../crates/core/src/json.rs) | Minimal JSON: one value type, a strict parser and a compact writer. |
| [`kern.rs`](../crates/core/src/kern.rs) | Pairs of letters that stand closer or wider than others, such as `To` and `AV`: from the table `kern`, or from `GPOS` (OpenType, pair adjustment, feature `kern`). Nothing in a damaged table can lead outside of it. |
| [`lang.rs`](../crates/core/src/lang.rs) | How each language writes numbers, dates and the few words that Lilavati adds itself. All of it is configuration: `languages.json` comes along, and a document can change any part of it or add a language of its own. |
| [`lib.rs`](../crates/core/src/lib.rs) | Lilavati's engine: documents, editing, widgets, display lists and PDF. It has no dependencies and does no I/O, so it can sit behind any interface. |
| [`markup.rs`](../crates/core/src/markup.rs) | The still version of web content. Everyday HTML and CSS is laid out here, so it looks the same on the page and in a PDF. Anything else sets `foreign`: the web page then runs the real thing in a frame, and paper gets the best stand-in we can draw. `tests/html.mjs` holds it against Chrome. |
| [`markup/boxes.rs`](../crates/core/src/markup/boxes.rs) | Boxes side by side: flexible rows and columns, and grids. |
| [`markup/stand.rs`](../crates/core/src/markup/stand.rs) | Stand-ins for what doesn't run on a page: videos, pictures from elsewhere. |
| [`markup/style.rs`](../crates/core/src/markup/style.rs) | How an element looks: what its tag says, then what the style sheets and its own style say, in the order CSS gives them. |
| [`markup/table.rs`](../crates/core/src/markup/table.rs) | Tables, after chapter 17 of CSS 2.1 and CSS Table 3: rows, groups, columns and captions, borders that are shared or set apart, widths by content, by number or in percent, cells over several columns and rows, tables in cells. |
| [`math.rs`](../crates/core/src/math.rs) | Formulas, written the way TeX has them and set by its rules (The TeXbook, appendix G, simplified): \frac{a}{b}, x_i^2, \sum_{k=1}^n, \sqrt{x}, matrices, cases and aligned lines. |
| [`merge.rs`](../crates/core/src/merge.rs) | Comparing and merging documents by what they contain, not by lines: an element is the same element wherever it stands in the file, by its id, and a table, setting or component by its name. |
| [`model.rs`](../crates/core/src/model.rs) | The document: pages, data and a z-ordered list of nodes. |
| [`pack.rs`](../crates/core/src/pack.rs) | The packed document format, `.lila`: small, quick to read, one file. |
| [`pdf.rs`](../crates/core/src/pdf.rs) | PDF export: which pages there are and what goes on each. The parts: `draw` (what stands on a page), `tags` (what it means), `font`, `file` (everything together), `objects` (how a file is written). |
| [`pdf/draw.rs`](../crates/core/src/pdf/draw.rs) | What stands on a page, as drawing orders. |
| [`pdf/file.rs`](../crates/core/src/pdf/file.rs) | The finished file: pages, pictures, links, bookmarks and what it says about itself. |
| [`pdf/font.rs`](../crates/core/src/pdf/font.rs) | Fonts inside a PDF, with only the letters that are used. |
| [`pdf/objects.rs`](../crates/core/src/pdf/objects.rs) | The pieces that a PDF file is made of: numbered objects, streams, strings. |
| [`pdf/read.rs`](../crates/core/src/pdf/read.rs) | Reads PDFs of any maker, as far as comparing them needs it: every word with its place, size, weight and color, and the lines, fills and pictures around them. Nothing is drawn here. |
| [`pdf/read/glyphs.rs`](../crates/core/src/pdf/read/glyphs.rs) | The shapes of letters in fonts that are inside a PDF: TrueType, PostScript (CFF, Type 1) and letters that are little drawings (Type 3). All come out the same: outlines of straight lines and simple curves, in sizes of the letter, y upwards. |
| [`pdf/read/sketch.rs`](../crates/core/src/pdf/read/sketch.rs) | What was traced as SVG, small and readable: equal shapes are said once, looks are classes, words are words. And the words by themselves, as places that others can fill: which section, what kind, where, how wide. |
| [`pdf/read/trace.rs`](../crates/core/src/pdf/read/trace.rs) | Everything that is painted on the pages of a PDF, in order: outlines, words in their fonts, and pictures. Nothing is made into dots. |
| [`pdf/read/typeface.rs`](../crates/core/src/pdf/read/typeface.rs) | Font files made of the letters that a PDF holds: only those, but with the distances that the old program kept between them. So words stay words, and any browser or program can take the font (OpenType 1.9, TrueType outlines). |
| [`pdf/tags.rs`](../crates/core/src/pdf/tags.rs) | What is what, for screen readers and for copying text in order (PDF/UA). |
| [`picture.rs`](../crates/core/src/picture.rs) | Pages as pixels, without a browser: so that Claude can see what it made, and tests can compare the page with the PDF. |
| [`props.rs`](../crates/core/src/props.rs) | Element properties: reading, checking and default values. |
| [`qr.rs`](../crates/core/src/qr.rs) | QR codes, so paper can lead to what only a screen can show. Bytes only, medium error correction, up to version 20 (about 660 bytes). |
| [`reflow.rs`](../crates/core/src/reflow.rs) | Phone layout: while viewing on a narrow screen, a wide page is rearranged into one column. Wide components do the same inside. Boxes keep what lies on them, rows wrap, charts and text are laid out again at their new width instead of being shrunk. |
| [`reflow/phone.rs`](../crates/core/src/reflow/phone.rs) | Phone layout for documents made by a script. The script said which things belong together, in rows, cards and columns, so nothing has to be guessed from where they ended up on the wide page. |
| [`render.rs`](../crates/core/src/render.rs) | Display lists: flat arrays of 32-bit words that a page can draw without calling back. Numbers are f32 bits; counts, colors and codes are u32. |
| [`rich.rs`](../crates/core/src/rich.rs) | Text with styles inside it: templates, light markup and line breaking. |
| [`shape.rs`](../crates/core/src/shape.rs) | Scripts whose letters change with what stands beside them: those of India, where signs move in front of a letter and letters grow together, and Thai, whose marks are stacked. The font says how, in its tables GSUB (what takes whose place) and GPOS (what stands where). A browser does this by itself. Here it is done for measuring, for PDFs and for pictures. |
| [`svg.rs`](../crates/core/src/svg.rs) | Inline SVG as drawing marks, so icons stay sharp in a PDF. Shapes, paths, groups, transforms, gradients, words, styles, copies made with `use`, and clipping by a simple shape are drawn, also shadows, and words at an angle. Other filters, masks and patterns are not: a browser shows those, and gives a picture of them for a PDF. |
| [`weave.rs`](../crates/core/src/weave.rs) | Bringing two changed versions of one text together, line by line. |
| [`xml.rs`](../crates/core/src/xml.rs) | XML as a tree: what Word, Excel and translation programs write. Names keep their prefix, such as w:p. No entities of its own are read, so a small file can't become a huge one. |
| [`zip.rs`](../crates/core/src/zip.rs) | Reads ZIP files, which is what .docx and .xlsx are. |

## crates/lua

A Lua interpreter with limits on time and memory. It can be used by itself.

| File | What it is for |
|---|---|
| [`ast.rs`](../crates/lua/src/ast.rs) | The tree that the parser makes and the interpreter walks. |
| [`lex.rs`](../crates/lua/src/lex.rs) | From text to words: names, numbers, texts and signs, each with its line and its place. |
| [`lib.rs`](../crates/lua/src/lib.rs) | A small interpreter for a large part of Lua 5.4. |
| [`lib_string.rs`](../crates/lua/src/lib_string.rs) | The library `string`, with its patterns and `format`. |
| [`lib_utf8.rs`](../crates/lua/src/lib_utf8.rs) | The library `utf8`. |
| [`names.rs`](../crates/lua/src/names.rs) | What an editor asks about a script: which names there are, where each is used and until where it is known, what a mistake needs, and how lines should stand. |
| [`parse.rs`](../crates/lua/src/parse.rs) | From words to a tree: precedence, scopes and `goto`, and what to say about a mistake. |
| [`stdlib.rs`](../crates/lua/src/stdlib.rs) | The basic functions, `table`, `math` and `os`, without files, network or processes. |
| [`tidy.rs`](../crates/lua/src/tidy.rs) | Puts the lines of a script in order. Only spaces at their beginnings and ends change, and a script that would come out as another one is left alone. |
| [`value.rs`](../crates/lua/src/value.rs) | Values, tables and functions, and how numbers and strings turn into each other. |

## crates/script

Scripts that make documents, on top of the two above.

| File | What it is for |
|---|---|
| [`build.rs`](../crates/script/src/build.rs) | Runs a document script: Lua that says what is in the document, from top to bottom, and which settings others may change. `prelude.lua` has the words. |
| [`desk.rs`](../crates/script/src/desk.rs) | A document as people work on it: its text, and what the text makes. The text is what is kept. Files that are plain data can be changed by hand in the page as well, and then the text follows. |
| [`figures.rs`](../crates/script/src/figures.rs) | Numbers in the words of a report. One that was typed by hand and that the data doesn't give is either wrong or will be, when the data changes. |
| [`format.rs`](../crates/script/src/format.rs) | Documents are Lua files that return a table. Saved ones are plain data; handwritten ones may use loops and functions. Loading runs the file with no access to the editor, files or network. |
| [`guide.rs`](../crates/script/src/guide.rs) | The reference of scripts. Everything that explains the vocabulary reads it: Claude's help, the documentation in the editor, and its suggestions. |
| [`hook.rs`](../crates/script/src/hook.rs) | Evaluates `{{ expressions }}`, `show` conditions and custom widgets. |
| [`insights.lua`](../crates/script/src/insights.lua) | Pieces for assessments and insights: scores against a norm, places on a scale, people in a grid. Each is drawn by a few lines of Lua, so it is sharp on screen and in the PDF, and follows the width it gets. |
| [`lib.rs`](../crates/script/src/lib.rs) | Lua for Lilavati: live expressions, custom widgets, editing scripts and the document file format. |
| [`literal.rs`](../crates/script/src/literal.rs) | Reads a document that is plain data: `return { ... }` with nothing but tables, text, numbers, true and false. That is what we save. Such a file is read straight into values, without running anything, which is quicker and leaves nothing to abuse. Everything else is left to the interpreter. |
| [`narrative.rs`](../crates/script/src/narrative.rs) | Reads libraries of texts that other systems keep: JSON of any shape, XML, CSV and Excel, in one file or one for each language. Rules say where the texts are and what the way to them means; without rules they are guessed and given back, so that a person or Claude can put them right. docs/MIGRATE.md tells of them. |
| [`paper.lua`](../crates/script/src/paper.lua) | Words for papers, books and reports: formulas, numbered figures, references to them, sources, notes at the foot of a page, code and quotes. |
| [`place.rs`](../crates/script/src/place.rs) | Puts what a script made in its place: below each other, beside each other, and on pages. Which rows and lines stay together is told in docs/BREAKS.md. |
| [`port.rs`](../crates/script/src/port.rs) | Turns documents of other tools into scripts: Word, Photoshop, SVG, Excel, Markdown, Jupyter notebooks, LaTeX and web pages. What comes out is ordinary script, meant to be read and changed. |
| [`port/markdown.rs`](../crates/script/src/port/markdown.rs) | Markdown: CommonMark, tables, footnotes, formulas, and the front matter of Quarto and others. |
| [`port/mover.rs`](../crates/script/src/port/mover.rs) | Moves a report over by itself, as far as data can tell how: the first old PDF gives the shell, the narratives take their places, and payloads of several people show which field is behind each text, number, bar and color. Then everybody is made anew and held against the original, and what is left is told in words that lead to the next step. |
| [`port/mover/lively.rs`](../crates/script/src/port/mover/lively.rs) | What a person's data moves, colors, shows or hides among the drawings of a page. |
| [`port/notebook.rs`](../crates/script/src/port/notebook.rs) | Jupyter notebooks (nbformat 3 and 4): cells of Markdown, code, and what came out of it, the richest form that can be drawn. |
| [`port/page.rs`](../crates/script/src/port/page.rs) | Web pages and spreadsheets. |
| [`port/pdf.rs`](../crates/script/src/port/pdf.rs) | A PDF as a template: drawings stay sharp drawings, fonts come along, and every text is a place in a library, with its section and what it is for. So the shell looks like the original at once, and real narratives take the places later. |
| [`port/photoshop.rs`](../crates/script/src/port/photoshop.rs) | Photoshop files (.psd, .psb) as templates: words stay words, plain areas become boxes, and everything else is a picture at its place. A field in a text layer, such as {name}, is filled from the payload, and so is a picture whose layer is called {photo}. |
| [`port/places.rs`](../crates/script/src/port/places.rs) | Texts as places. `lift` takes the words out of a script that was made of a Word file and puts them into one table, as the reader of PDFs does. `fit` finds out which narrative of a library stood at which place, and lets the library speak there. |
| [`port/tex.rs`](../crates/script/src/port/tex.rs) | LaTeX: articles and reports with sections, lists, formulas, figures, tables, theorems, footnotes, references and a list of sources. Macros made with \newcommand are put in; packages that draw are not run. |
| [`port/word.rs`](../crates/script/src/port/word.rs) | Word and Excel files. A Word file becomes a template: fields to fill in, written {name}, {{ name }} or as Word's own merge fields and content controls, are taken from the payload, and {#list} … {/list} repeats what stands between, also rows of a table. |
| [`prelude.lua`](../crates/script/src/prelude.lua) | What a document script can say. Everything lands on the page from top to bottom, unless it is given an x and a y. |
| [`styles.lua`](../crates/script/src/styles.lua) | How a whole document looks: letters, headings, cards, tables, paper and chart colors, by one name. The colors of charts were checked for color blindness. One style a line, because the list of them is read from here. |
| [`styles.rs`](../crates/script/src/styles.rs) | Styles by name: which there are, and a script with another one. The styles themselves are in styles.lua. |
| [`texts.rs`](../crates/script/src/texts.rs) | Texts chosen by data: a table with one whole sentence a row, columns that say when it is used, and a column for each language. `texts` and `say` in a script read it, people look through it by score, and translators get it as CSV or XLIFF and give it back. |
| [`tips.rs`](../crates/script/src/tips.rs) | What helps while a script is written: its names and where each is used, words that nobody knows, options and fields that are spelled wrong, each with a change that mends it, and what a name holds while the script runs. |
| [`tools.rs`](../crates/script/src/tools.rs) | What Claude can do with a document. It works on the script, like a person. |
| [`trial.rs`](../crates/script/src/trial.rs) | Lays a report out for made-up people, few of them, who together get every text to see. Reports multiply with each score and nobody can look at all, but a mistake sits in one text or between two, so it is enough that every band of every score comes up once, or every pair of bands. |

## crates/mcp

The Model Context Protocol.

| File | What it is for |
|---|---|
| [`lib.rs`](../crates/mcp/src/lib.rs) | The Model Context Protocol, without saying how messages travel or where files are kept: the command line server and the one in the cloud add that. |
| [`main.rs`](../crates/mcp/src/main.rs) | MCP server for Lilavati documents, over stdin and stdout. |

## crates/cli

The program `lilavati`.

| File | What it is for |
|---|---|
| [`main.rs`](../crates/cli/src/main.rs) | Fill a template with data and write a PDF, a web page or a document. |

## crates/web

The engine for a browser or a server that runs WebAssembly.

| File | What it is for |
|---|---|
| [`lib.rs`](../crates/web/src/lib.rs) | The editor behind a small C-style interface, so the page needs no generated glue: numbers in, bytes out through one shared buffer. |

## web

The page.

| File | What it is for |
|---|---|
| [`app.js`](../web/app.js) | The page: starts the engine, passes it what hands and keys do, and shows the panels, menus and dialogs around the document. |
| [`backups.js`](../web/backups.js) | Copies of the server on the page: what there is, making one, keeping it as a file, and bringing it back. The rules are in spec/backup.md. |
| [`charts.js`](../web/charts.js) | Charts by Apache ECharts, for the page and for the server. The engine lays a chart out and asks for its drawing; this makes it as SVG, which stays sharp in a PDF. While someone looks, the same option runs as a live chart. |
| [`claude.js`](../web/claude.js) | Claude on the page, editing through the same commands as Lua and MCP. Inside claude.ai it asks as the signed-in viewer. Anywhere else it uses your own Claude API key, sent only to api.anthropic.com. |
| [`code.js`](../web/code.js) | The script of the document, beside what it makes. |
| [`device.js`](../web/device.js) | How the result is looked at: as on this screen, on a phone, a tablet, a computer, or on paper. Paper shows the sheets of the PDF, one below another. |
| [`dialogs.js`](../web/dialogs.js) | Dialogs about the whole document: data, pages, language, a command script, what a reader could stumble over, and sharing. |
| [`diff.js`](../web/diff.js) | What changed between two texts, line by line, with the words that differ. The page and the server both use it. |
| [`dom.js`](../web/dom.js) | Small helpers for building the page, and its icons. |
| [`draw.js`](../web/draw.js) | Draws the engine's display lists on a canvas. The codes match render.rs. |
| [`engine-native.js`](../web/engine-native.js) | Talks to the native engine in `devserver`, for work without a WASM build. |
| [`engine.js`](../web/engine.js) | The compiled editor. Numbers go in, bytes come out of one shared buffer. |
| [`file.js`](../web/file.js) | Files that come in and go out: choosing them, reading text in any writing, pictures of a sensible size, and saving. |
| [`fold.js`](../web/fold.js) | Long tables and blocks of a script, folded away to one line while it is edited. The document keeps them as they are; only the field on the page is shorter, which also keeps typing quick. A fold is known by what is in it, so undo and changes by others find it again. |
| [`fonts.js`](../web/fonts.js) | Fonts that people bring in: kept in this browser and, for those who are signed in, in the database of the server. The engine measures with the same files that are drawn here and put into PDFs. |
| [`form.js`](../web/form.js) | The form for people who change a document without its script: settings, with controls that the author may draw in HTML, and elements that they look up, put in, fill in, move and save for later. |
| [`guide.js`](../web/guide.js) | The documentation beside the script. All of it comes from guide.md, which Claude's help and the suggestions while writing read as well. |
| [`hands.js`](../web/hands.js) | What fingers, a mouse and a wheel do on the canvas, typing right on it, the controls of a document that is read, and the toolbar. |
| [`history.js`](../web/history.js) | What happened to a document: who changed what and when, one version beside another, and changes by Claude that wait for a yes. |
| [`home.js`](../web/home.js) | The listing page. Someone who is signed in has the templates in the database of a server, see server.js. Without that they are kept in this browser: made, opened, copied, renamed, brought in and taken out here. Changes save themselves, and a few earlier states of each are kept. |
| [`i18n.js`](../web/i18n.js) | The language of the app itself. Each is one JSON file in i18n/, with the English phrase and what it is in that language; {0} stands for what is filled in. A phrase that is missing stays English. To add a language, add a file and a line in i18n/index.json. |
| [`live.js`](../web/live.js) | Live versions of elements, above the canvas. The engine always has a still version to draw; this only takes over while something is really running, so a page that can't run frames still shows every document whole. |
| [`names.js`](../web/names.js) | What the editor knows about the names in a script: where each is used, what it holds, what is most likely misspelled, and which words fit where the cursor is. |
| [`originals.js`](../web/originals.js) | The document beside PDFs that another system made. Each person has a payload and an old PDF. For all of them at once it is told what still differs, and one can be looked at with both PDFs beside or on top of each other. Without old PDFs it makes the PDFs for a list of people. |
| [`paint.js`](../web/paint.js) | The words of a script: their places, and their colors. |
| [`panel.js`](../web/panel.js) | The panel beside the canvas: what is selected, the layers, the settings that an author exposes, and the form for those who only fill them in. |
| [`server.js`](../web/server.js) | Signing in, and the documents that are kept in the database of a server, such as the one that Claude writes to: the list, who may open them, and the owner's tables. |
| [`sheet.js`](../web/sheet.js) | Dialogs, small menus, and a word at the bottom of the page. They know nothing of the document. |
| [`texts.js`](../web/texts.js) | The narrative library of a document: every text by score, a try-out with any facts, what is missing, and the way to translators and back. |
| [`theme.js`](../web/theme.js) | How the tool itself looks: pixel art, in four seasons of light. Documents keep their own looks. Its pictures are SVG, painted here dot by dot. |
| [`together.js`](../web/together.js) | A document that lives on a server, open in several places at once. Changes travel as whole documents and are joined element by element by the engine. |
| [`zip.js`](../web/zip.js) | Several files in one, and out again: a .zip (APPNOTE 6.3), written without packing, since PDFs are packed already. |

## worker

The server on Cloudflare.

| File | What it is for |
|---|---|
| [`api.js`](../worker/api.js) | The same documents over plain HTTP, for programs that aren't Claude: send a payload, get a PDF. MCP describes its own tools; this is described by OpenAPI. |
| [`backup.js`](../worker/backup.js) | What goes into a copy of the server, how it becomes a file, and how it comes back. Where copies stand is the matter of copies.js. The rules are in spec/backup.md. |
| [`common.js`](../worker/common.js) | Small things that all parts of the server need to agree on. |
| [`copies.js`](../worker/copies.js) | Copies of the server, in a database of their own: lists of what there was, and the parts that they name, each stored once and known by its SHA-256. The rules are in spec/backup.md. |
| [`drafts.js`](../worker/drafts.js) | Changes by Claude that wait beside a document until a person says yes. |
| [`fonts.js`](../worker/fonts.js) | Fonts beside the built-in ones, for all documents of a server. |
| [`health.js`](../worker/health.js) | Which documents have stopped working, found before somebody needs one. The rules are in spec/health.md. |
| [`index.js`](../worker/index.js) | Lilavati for Claude, on Cloudflare: an MCP server and documents that open live in the page. Everything is behind a secret in the address. |
| [`library.js`](../worker/library.js) | What documents use of each other: components of one in another, and answers of queries. Whoever asks gets only what is theirs to have. |
| [`links.js`](../worker/links.js) | Who may open what. Every document has three links that follow from the secret of the server, and any number of others that are given out one by one, with an end or without. Both kinds can be cancelled. |
| [`mcp.js`](../worker/mcp.js) | What Claude talks to: the Model Context Protocol, and the tools that are about the server. Those about one document are the engine's own. |
| [`originals.js`](../worker/originals.js) | PDFs that another system made, kept with the document that has to give the same: for each person the payload and the old PDF. Whoever changes the script sees for all of them at once what still differs. |
| [`owner.js`](../worker/owner.js) | The owner signs in with a passkey: the fingerprint, face or code of a device. Until there is one, the owner's link alone opens the list, and whoever has it may add the first. After that only someone signed in can add another. |
| [`porting.js`](../worker/porting.js) | Moving a report over with the tool `port`, on a server. The old PDFs and payloads are the originals beside the document; narratives, font files and what was learned are kept here. The rules are in spec/porting.md. |
| [`queries.js`](../worker/queries.js) | What documents get of the owner's tables: answers of queries that the owner wrote, never the tables themselves. |
| [`shelf.js`](../worker/shelf.js) | What the owner's page on the list asks for: documents, links, tables and queries, and signing in. The key in the address is the owner's, and once there is a passkey, a word from it has to come along. |
| [`space.js`](../worker/space.js) | Documents that Claude and people work on together. This part knows nothing of Cloudflare: it gets the engine, a place to keep things and a way to send. It is the one door to all parts below, so none of them has to know another. |
| [`store.js`](../worker/store.js) | Where a server keeps things: strings and bytes by name, in a SQLite database. A row holds at most 2 MB, so larger ones take several. |
| [`tables.js`](../worker/tables.js) | The owner's own data, in a database apart from the documents. Reports never see it. They get the answers to queries that the owner has written, and each query says which documents may ask it. |
| [`tools.js`](../worker/tools.js) | The tools for Claude that are about the server: what each is for, and what it does. A new one is an entry in both lists; tests/mcp.mjs asks for the rest. |
| [`versions.js`](../worker/versions.js) | What happened to a document: its versions, who made them and when. |
| [`view.js`](../worker/view.js) | What Claude shows in a chat: a document and its script. This is a page of its own that runs inside the chat, by the rules of MCP Apps. It gets everything through the chat, and fetches nothing itself but the library D3. |
