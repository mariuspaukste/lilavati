# Bringing documents over

`lilavati import FILE -o OUT.lua`, the MCP tool `import`, Import in the menu of the page, or a file dropped on it. The result is an ordinary script, meant to be read and changed. The command line also takes these files directly: `lilavati paper.tex -o paper.pdf`.

| From | Taken over | Left out or changed |
|---|---|---|
| Word (.docx) | Styles, headings, lists, tables with merged cells and their style, pictures, headers and footers, page breaks, columns, footnotes, fields | Fonts become the ones here. SmartArt, equations and drawn shapes. Text boxes come into the flow |
| Photoshop (.psd, .psb) | Page size, text layers as words, shapes as sharp drawings, plain areas as boxes, other layers as pictures with masks and opacity, clipping | Layer effects, adjustments and blend modes: the script lists the layers that have some. 32 bit files. Artboards all share one page |
| SVG, as Figma, Illustrator, Inkscape and Canva export it | The whole drawing, sharp, with fields in its words | Words that were turned into outlines stay outlines |
| Excel (.xlsx) | Each sheet as data and a table, or as texts if it is a narrative library | Formulas give the values they had. Charts and looks |
| Markdown (CommonMark, GitHub tables, `$` formulas, footnotes, front matter) | Headings, lists in lists, quotes and callouts, code with colors, tables as data, pictures beside the file | Raw HTML becomes an `html` element |
| Jupyter notebooks (nbformat 3 and 4) | Text, code, printed output, pictures, HTML tables, errors | Widgets. Nothing is run again |
| LaTeX | Title, abstract, columns, sections, lists, `equation`, `align`, inline formulas, `figure`, `table`, theorems and proofs, footnotes, `\ref`, `\cite`, `thebibliography` and `.bib` files, `\newcommand`, `\input` | Packages are not run. TikZ leaves a note where the drawing was. Page breaks fall elsewhere |
| Web pages | Markup and style sheets as one `web` element, pictures beside the file | Scripts of the page |
| Scripts of Lilavati (.lua) | All of it, as it is | |
| CSV | A table, and a chart if there are names and numbers | |

## A design as a template

Write fields where a program should put something, in the design itself:

| In Word, Photoshop or an SVG | Gives |
|---|---|
| `{name}`, `{person.name}` or `{{name}}` | `payload.name`. A Word mail merge field or a content control with a title does the same |
| A picture layer in Photoshop called `{photo}`, or a picture in Word with `{photo}` as its alt text | The picture of the payload, or the one in the design if it has none |

In Word there is more:

| In Word | Gives |
|---|---|
| `{#scores}` … `{/scores}` | What is between is repeated for each. Alone in a paragraph, around words, or in the first and last cell of a table row |
| `{#ready}` … `{/ready}` and `{^ready}` … `{/ready}` | Shown if there is something, or if there is nothing |
| `{say library part={name} score={score}}` | The text of the [narrative library](NARRATIVE.md) for these. `says` gives all that fit, as a list |

The library itself is a spreadsheet beside the Word file, called like it: `Offer.docx` and `Offer.texts.xlsx` or `Offer.texts.csv`, with a column for each condition and each language. On the page, drop both together. Or it is a table in the document, whose heading has languages. The script then has the library in `texts`, and an example payload made from its parts, so that the result can be seen at once.

```sh
lilavati import Offer.docx -o offer.lua
lilavati offer.lua --payload ona.json -o ona.pdf
```

A large file is easier to drop on the page: open the document that Claude made (its edit link), drop the design and its library on it, and choose Replace it. Claude then goes on with the same document.

Over MCP, `import` takes `name`, the file in `text` (Word, Photoshop and Excel files as base64), and the library as CSV in `texts`.

A label that leads nowhere becomes `??`, as in LaTeX. Pictures are looked for beside the file and become part of the script.
