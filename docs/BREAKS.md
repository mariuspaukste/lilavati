# Where lines and pages end

How Lilavati divides text into lines and pages, which standard each rule comes from, and how it is tested. The words for scripts are in [WORDS.md](WORDS.md#where-pages-end).

## Lines: where one may end

[`breaks.rs`](../crates/core/src/breaks.rs) follows Unicode's Line Breaking Algorithm ([UAX #14](https://www.unicode.org/reports/tr14/)), rules LB1 to LB31, and passes all 19,346 cases of Unicode's own test. So a line may end between Chinese or Japanese characters but not before a full stop, not between a number and its unit sign, not inside `“quotes”`, and not at a non-breaking space.

UAX #14 leaves room for habits. Text written in scripts adds these; HTML doesn't, so that it stays as in browsers:

| Habit | Example |
|---|---|
| A dash between words ends a line, it doesn't begin one | `word –` |
| A number stays with its sign, also over a space | `5 %`, `20 €` |
| One or two letters before a hyphen, and endings after a number, stay whole | `e-mail`, `2026-ųjų` |
| A word of one letter doesn't end a line, in Polish, Czech, Slovak, Ukrainian, Russian, Belarusian, Slovene and Croatian | `w Warszawie` |

A word wider than its line is divided at a syllable (English and Lithuanian have patterns), and only where no pattern is known, anywhere.

## Lines: where one does end

| `wrap` or `align` | How | As in |
|---|---|---|
| `plain` | as much on a line as fits | browsers, word processors; HTML here too |
| `pretty`, the usual | the same, but if the last line is a short word, the last four lines are divided anew | CSS `text-wrap: pretty` |
| `balance`, usual for headings | all lines about as wide | CSS `text-wrap: balance` |
| `align = "justify"` | the whole paragraph at once: least stretched spaces; a price for hyphens, more for two in a row, for one in the last line but one, and for a very short last line | Knuth and Plass, *Breaking Paragraphs into Lines* (1981) |

`pretty` and `balance` never change the number of lines, so nothing below moves.

## Pages

The model is that of [CSS Fragmentation](https://www.w3.org/TR/css-break-3/), which is also that of word processors:

| Rule | Script | CSS | Word |
|---|---|---|---|
| New page before, after | `newpage`, `after` | `break-before`, `break-after` | Page break before |
| New left or right page | `newpage = "right"` | `break-before: right` | Odd page section |
| In one piece | `keep` | `break-inside: avoid` | Keep lines together |
| With what follows | `stick`; headings by themselves | `break-after: avoid` | Keep with next |
| Lines left behind, lines that go over | `orphans`, `widows`; 2 and 2 | the same | Widow/Orphan control |

Pages are filled from top to bottom. If a rule can't be kept, because something is taller than a page, the lines left behind and going over are given up first, then `keep`, then `stick`. Nothing is ever lost or drawn over the edge because of a rule.

On top of the standards:

- The rules hold for every paragraph inside one text, not only for the text as a whole.
- A line that ends in a colon, or is all bold, isn't left alone at the end of a page.
- What is only for the screen (`on = "screen"`) takes no room on paper, and the other way round: a script is laid out twice if it has such things.
- `page{ snug = true }`: a last page that would be less than a fifth full is saved, if spaces between things at 60 to 90 % of their size are enough for that. This is a small part of what TeX does with glue. Choosing all page ends of a document at once (Plass 1981, Mittelbach 2016) isn't done: it makes a change on page 9 move things on page 2, and with stretchable space only between elements it gains little.

## How it is tested

[`crates/script/tests/pages.rs`](../crates/script/tests/pages.rs) lays out the example [narrative.lua](../web/examples/narrative.lua), a report whose sentences are chosen by six scores, for people with scores by chance, in two languages, on pages of six kinds (A4, Letter, small, very low, two columns) with three margins and a very long name. For each it checks that

- no single line of a paragraph is left behind or goes over,
- no heading is last on a page or in a column,
- nothing reaches below the margin and no lines lie on each other,
- every chosen sentence is there, in order.

`SOME=1500 cargo test --release -p lilavati-script --test pages` runs more of them. With the rules switched off on purpose, the same test finds hundreds of faults.
