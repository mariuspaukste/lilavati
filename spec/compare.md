# compare

Holds our PDFs against those of another system. docs/COMPARE.md tells what is measured.

Files: crates/core/src/compare.rs, crates/core/src/pdf/read.rs, web/originals.js, worker/originals.js
Uses: base, data, letters, packing, pdf

## Rules

- **compare.itself** A PDF is the same as itself.
- **compare.finds** Changed words, places, letters, lines and pictures are found and named.
- **compare.any** Damaged and odd files get an answer and never stop the program.
- **compare.many** Many old PDFs with their data are compared at once, on the page, by programs and by Claude, and a change shows which it broke.
- **compare.may** What may differ is said once and holds for all.
- **compare.moved** Whole reports of three other systems were made anew and come out the same.

## Why so, and what is weak

The old PDFs in the tests are samples made for it, by other programs than ours but not by a customer. Pictures are compared by place and size, not by what is on them.
