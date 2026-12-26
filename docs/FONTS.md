# Fonts

Lilavati has three families built in: `sans`, `serif` and `mono`. Others can be brought in.

## Use

```lua
page{ font = "Lato" }                       -- the whole document, its tables and charts too
text("A quote", { font = "Playfair Display" })
html[[<p style="font-family: 'Lora', serif">…</p>]]
```

A family that nobody brought is no error: the text is set in `sans` (or in the next family that
`font-family` names) and the page says which font is missing, with a button to get it.

## Bring one in

| Where | How | Who has it then |
|---|---|---|
| Page | Menu › Fonts: a file, or a name from Google Fonts | this browser, and the server if you are signed in |
| Claude | tool `fonts` with `do = "add"` and an https address | all documents of the server |
| Program | `PUT /api/fonts/Lato` with the file | all documents of the server |
| Command line | `lilavati … --font FILE` or `--font FOLDER` | that run |

Bring one file for each style: regular, bold, italic, bold italic. A style that has no file is made
from the nearest one: a slant is drawn, a bold is not.

## Where it goes

- **PDF**: only the letters that are used, embedded as a TrueType subset with a table for copying and searching.
- **Saved web page**: embedded as `@font-face`.
- **A shared link**: whoever opens it gets the fonts that the document names, and no others.
- **The document itself** holds only the name. Take the font file along when you give someone a `.lua`.

## What is accepted

TrueType outlines, as `.ttf` or `.woff`, up to 1.4 MB a file and 40 files on a server. Refused, with a
reason: `.otf` with PostScript outlines, `.woff2`, collections (`.ttc`), damaged files, and fonts whose
licence bits forbid embedding (`OS/2.fsType` = 2).

## Not there yet

- A variable font shows its default weight only.
- A letter that the font lacks isn't taken from another font.
- No scripts that need shaping (Arabic joins, Devanagari clusters).

Code: `crates/core/src/fonts.rs` (registry), `font.rs` (reading, measuring), `pdf.rs` (embedding),
`web/fonts.js` (page), `worker/space.js` (server). Tests: `fonts::` in core, `tests/fonts.mjs`,
`tests/server.mjs`, `tests/api.mjs`.
