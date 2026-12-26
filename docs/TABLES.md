# Tables

There are two kinds. `table{ "sales" }` shows rows of data and is the quick way: numbers line up, headings sort, equal cells can become one. A `<table>` in `html` can do everything else: cells over several columns and rows, tables in cells, a border on any side. Both look the same on the screen and on paper.

## In HTML

[`markup/table.rs`](../crates/core/src/markup/table.rs) follows chapter 17 of [CSS 2.1](https://www.w3.org/TR/CSS21/tables.html) and [CSS Table 3](https://www.w3.org/TR/css-tables-3/), and is compared with Chrome.

| What | How |
|---|---|
| Parts | `caption` above or, with `caption-side: bottom`, below; `colgroup`, `col`, `thead`, `tbody`, `tfoot`; the same by `display: table`, `table-row`, `table-cell` and so on, and `inline-table` |
| Widths | by content, in pixels or percent, of cells, columns and groups of columns; `min-width`, `max-width`; `table-layout: fixed` |
| Cells | `colspan`, `rowspan` (0 is up to the end of the group); `vertical-align`, also `baseline`; any content, tables too, up to 25 deep |
| Borders | `border-collapse: collapse` is what you get when nothing is said, other than in browsers. Of all borders that meet, the widest is drawn, then that of the cell, the row, the group, the column, the table; `hidden` wins over all. With `separate`, `border-spacing` or `cellspacing` each cell has its own |
| Colors | cell, row, group, column, in this order |
| Old attributes | `width`, `height`, `align`, `valign`, `bgcolor`, `border`, `cellpadding`, `cellspacing`, `nowrap`, as in mails and in what Word saves |
| Direction | `direction: rtl` or `dir="rtl"` puts the first column on the right |

What isn't as in a browser, on purpose:

- A table too wide for its page gets smaller letters, as when a browser prints, and doesn't stick out.
- A cell with `colspan` that would lie on a cell from the row above goes to the next place with room.

## Where pages end

| Rule | |
|---|---|
| Rows | stay whole. A row that is taller than what is left, and has 12 lines or more, is divided between lines, in tables of data and in HTML |
| Headings | `thead` comes again on each page, and at least two rows stay with it |
| The end | at least two rows go on to the next page, and a sum is never alone |
| Cells over several rows | keep their rows together if that leaves no large gap |
| Asked for | `break-before`, `break-after`, `break-inside: avoid` on rows and groups |

## How it is tested

- `tests/html/weasyprint.html` holds 65 tables of WeasyPrint's test suite. Each word has to stand where Chrome puts it. The few that differ are in `known.json`, with the reason.
- `tables_by_chance` in `crates/script/tests/pages.rs` throws tables together: spans, tables in cells, long lists, on pages of three sizes. No word may be missing, stick out or lie on another.
- `a_tall_row_goes_on` divides rows of up to 700 sentences.
