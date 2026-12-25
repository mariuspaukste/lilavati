# Bringing documents over

`lilavati import FILE -o OUT.lua`, the MCP tool `import`, Import in the menu of the page, or a file dropped on it. The result is an ordinary script, meant to be read and changed. The command line also takes these files directly: `lilavati paper.tex -o paper.pdf`.

| From | Taken over | Left out or changed |
|---|---|---|
| Markdown (CommonMark, GitHub tables, `$` formulas, footnotes, front matter) | Headings, lists in lists, quotes and callouts, code with colors, tables as data, pictures beside the file | Raw HTML becomes an `html` element |
| Jupyter notebooks (nbformat 3 and 4) | Text, code, printed output, pictures, HTML tables, errors | Widgets. Nothing is run again |
| LaTeX | Title, abstract, columns, sections, lists, `equation`, `align`, inline formulas, `figure`, `table`, theorems and proofs, footnotes, `\ref`, `\cite`, `thebibliography` and `.bib` files, `\newcommand`, `\input` | Packages are not run. TikZ leaves a note where the drawing was. Page breaks fall elsewhere |
| Web pages | Markup and style sheets as one `web` element, pictures beside the file | Scripts of the page |
| CSV | A table, and a chart if there are names and numbers | |

A label that leads nowhere becomes `??`, as in LaTeX. Pictures are looked for beside the file and become part of the script.
