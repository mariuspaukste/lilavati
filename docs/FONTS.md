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
- Hindi and other scripts whose letters change places aren't drawn rightly in PDFs.

Code: `crates/core/src/fonts.rs` (registry), `font.rs` (reading, measuring), `pdf.rs` (embedding),
`web/fonts.js` (page), `worker/space.js` (server). Tests: `fonts::` in core, `tests/fonts.mjs`,
`tests/server.mjs`, `tests/api.mjs`.

## Letters that a font lacks

A Japanese name in an English line, or a Greek translation in a font that has only Latin: letters that the chosen font lacks are taken from another font that was brought in, and from the built-in sans if none has them. The same one goes on for a whole word. Page, PDF and picture do the same, also in charts and tables. So one font for each script is enough: bring in a Noto font for Japanese, Chinese or Korean, and leave `font` as it is.

What nobody has is told of by *Check layout* as a missing letter.

## Hindi and other scripts of India, and Thai

Letters of these scripts join, and some signs stand before the letter that they are spoken after. A browser does that by itself. For PDFs and pictures the engine does it by the rules in the font (`crates/core/src/shape.rs`), and lines are measured the same way, so they end at the same word. Lines end between syllables if a word is too long, never inside one. Copied and searched for in the PDF, the text is as it was written.

Hindi, Marathi, Nepali and Sanskrit work without bringing anything: the letters are built in. For Bengali, Tamil, Gujarati, Punjabi, Kannada, Malayalam, Odia, Telugu and Thai bring in a font that has them, such as Noto Sans Bengali: Menu > Fonts gets it by its name. It needn't be named in the script. Letters that the font of the document lacks are taken from the fonts that were brought in.

`node tests/shape.mjs` lays 179 words in nine of these scripts over what Chrome draws with the same font.

## From right to left

Hebrew works with the built-in fonts. Arabic, Persian and Urdu need a font that has their letters, such as Noto Sans Arabic. If the document is shown in one of these languages, every paragraph is read from the right, and in others one whose first letter is of these scripts: it begins there, and the signs of a list stand there. Numbers and names in Latin letters run from left to right inside it, as UAX #9 says. In `html`, `dir="rtl"` or `direction: rtl` says it, and tables turn round as well.

Arabic letters get the shape that they have beside others, from the font's own tables or from the places that Unicode has for them. Copied and searched for in the PDF, they are ordinary letters.

What is missing: vowel signs stand where the font puts them by itself, `row{ … }` keeps its order from left to right, and scripts whose letters change places, such as Hindi, Bengali, Tamil or Thai with stacked marks, aren't drawn rightly in PDFs. On the page the browser does draw them.
