# Texts chosen by data

Reports that write themselves need a library: hundreds of sentences, each for some scores of some scale, in several languages. `texts` holds it, `say` and `says` take from it. [WORDS.md](WORDS.md) has their options, and `web/examples/drivers.lua` is a report of eleven pages made this way.

```lua
texts("drivers", [==[
driver,part,score,en,lt
Clear goals,line,7-10,"Wants a target, and one that asks a lot of {name}.",…
Clear goals,tip,7-10,Agree on one demanding goal for each quarter,…
,line,7-10,Gets energy from it.,…
]==])
say("drivers", { driver = "Clear goals", part = "line", score = 9, name = "Ieva" })
```

## How a text is found

All rows whose conditions fit are found, and the one that asks for most wins: a row for this driver and this score goes before a general one. An empty cell asks for nothing. `7-10` takes 6.7, which rounds to 7; `>=7` doesn't. If rows tie, `says` gives all of them and `say` the first, or with `seed` one that differs from person to person and stays the same for each. If nothing fits, the check of the document says for which facts.

## Which form is best

Four forms, looked at with the library of `drivers.lua`: 152 texts for 18 drivers. It began as lists in the payload and was then turned into rows. As a table with a column for each band and language it would have 882 cells for texts in two languages, two thirds of them empty.

| | Lists inside the payload | A table with a column for each score band | One message with choices inside, as in ICU | One sentence a row, with conditions (used here) |
|---|---|---|---|---|
| Looks like | `good = { "…" }` | `driver, part, en 1-3, en 7-10, lt 1-3, …` | `{score, select, low {…} high {…}}` | `driver, part, score, en, lt` |
| Reads well by score | No | Best | No | Through the view "By score", which draws this very table |
| Another language | A second copy of everything | Doubles the columns | A second copy of the whole message | One column |
| Another condition, such as gender or role | Another level of lists | Multiplies the columns | Nested choices, hard to translate | One column, empty where it doesn't matter |
| A general text for what has none of its own | By hand in the script | No | `other`, for each message again | A row with empty conditions |
| Finds gaps by itself | No | Empty cells, also where nothing is meant to be | No | Yes: scores for which nothing fits, languages, names in `{ }` |
| Goes through a spreadsheet and a translator's program | No | Spreadsheet only | Translator's program, with care | Both |

So sentences are kept one a row, and shown as a table by score. MessageFormat 2 went the same way: whole sentences picked by several conditions at once, instead of choices nested inside a sentence.

## Texts in the page

**Texts** in the menu shows the library by score or as a list. Move the score, choose a driver, and it shows what would be said, best match first. It says for which scores there is nothing, what isn't translated, and where a language forgot a `{name}`. A tap on a text changes it. It is changed in the script itself, so nothing else has to be saved.

## Translation

| | |
|---|---|
| **For translators** | XLIFF 1.2 with the original, what is there already, and when the text is used as a note. Names in `{ }` are protected |
| **Export CSV** | The whole table for a spreadsheet |
| **Import** | XLIFF 1.2 or 2, or CSV. Rows find each other by `id`. A new language becomes a column. It tells which originals changed meanwhile, and which `{name}` got lost |

Rows without an `id` are known by their conditions and their number among the same ones, such as `Clear goals/tip/7-10#2`. Give ids to texts whose order may change while they are being translated.

On the command line: `lilavati texts FILE.lua` reports, `--xliff lt -o drivers.lt.xlf` takes them out, `--take drivers.lt.xlf` puts them back. Claude has the same as the tool `texts`.
