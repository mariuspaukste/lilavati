# reading

What an old PDF holds: words with their places and letters, and everything painted, as drawings that stay sharp and fonts that browsers take.

Files: crates/core/src/pdf/read.rs, crates/core/src/pdf/read/*.rs
Uses: letters, packing, pdf

## Rules

- **reading.any** Damaged files get an answer or a mistake, and never stop the program.
- **reading.drawn** The pages as SVG, drawn by a browser, look like the PDF drawn by poppler.
- **reading.fonts** Fonts made from the letters in a PDF are taken by our own reader and give the words the width they had.

## Why so, and what is weak

- PDFs with a password are read only if none is needed to open them.
- Scanned pages are pictures and stay pictures. Nothing recognizes letters in them.
- Letters whose meaning the PDF doesn't tell are drawn as shapes, and can't be changed as words.
