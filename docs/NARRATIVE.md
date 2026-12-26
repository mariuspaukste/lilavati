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

## Why permutations are never listed

Rows add up, reports multiply. 18 scales with 5 bands are 90 rows and 5^18, about 3.8 × 10^12, reports. A library that keeps whole reports, or a test that looks at all of them, can't work. So three things are kept apart:

| | Where | Changes when |
|---|---|---|
| Which texts there are, and for whom | rows with conditions | somebody writes |
| Where a band begins and ends | `bands`, once | the norm changes |
| What goes where in the report | the script | the design changes |

```lua
texts("drivers", [==[
driver,part,score,gender,en,lt
Calm,line,high,,{name} is calm under pressure.,{name} išlieka ramus spaudimo metu.
Calm,line,high,f,,{name} išlieka rami spaudimo metu.
]==], { bands = { score = { low = "1-3", middle = "4-7", high = "8-10" } } })
```

The second row is for Lithuanian alone, which says "calm" differently of a woman. English leaves it empty, and that isn't counted as missing, because the row above says it already. Before, an English reader would have got the Lithuanian words here. The rule now: **a row counts for a language only if it is filled in for it, unless no fitting row is.** If the original is there and only the translation is missing, the check still tells of it.

### Testing them

`lilavati tryout report.lua --payload example.json` makes few people out of one example and lays their reports out in each language.

- Each score takes the middle of each band in turn, one step further from score to score. So as many people as there are bands get **every text**.
- `--pairs` adds people until each two scores have met in each two bands. Most faults that depend on a mix depend on two things, and this finds pages that break only when two long texts meet.
- If the example lacks things that the texts know, such as eleven of twelve skills, they are added to its list. Of hundreds, 40 stand in one report, and more people share the rest.
- Scores are fields within a scale of the texts, or from 0 to 100 if none fits. `--vary income,costs` names others.
- `-o DIR` keeps the payloads. Send the same ones to the old system while moving a report, and compare the PDFs.

| Report | Texts | Possible reports | People for every text | For every pair |
|---|---|---|---|---|
| `web/examples/drivers.lua` | 152 | 3^18 = 387,420,489 | 3 (0.2 s) | 23 (1.1 s) |
| `tests/migrate/bigfive`, 5 languages | 90 | 3^5 = 243, with 30 bars that go from 0 to 100 | 9 | 92 |
| `tests/migrate/profile` | 36 | 3^6 = 729 | 3 | 15 |

In the first of them, 3 people always get 10 pages. With each pair it is 8 to 13, so the pairs are worth their second.

What it can't see: whether a text is true, and fields that aren't in the example.

## Texts in the page

**Texts** in the menu has four views of the same library: **By score**, **List**, **Translate** and **Languages**. A tap on a text changes it, in all languages at once. It is changed in the script itself, so nothing else has to be saved. *Try it* takes any score and tells what would be said, best match first. A phone shows cards where a computer has a table. In the script, a tap into a table of texts offers *Open as a table*.

### One library for many reports

**Share with other reports** moves a library into a document of its own and leaves `use("Its name")` in the script. Other reports bring it in with the same line. What is written, translated or renamed there changes in all of them, and Texts in a report says where they are and leads there. For hundreds of reports that say the same things this is the way: the narratives stand once.

In the script a long table is folded to one line, such as `▸ 360 rows, 238 KB`, and *Show it here* opens it. The document has the whole of it, and so has what is copied. Find looks into it as well.

### Many languages

| | |
|---|---|
| Which are there, and how far | **Languages**: a line for each, with what is left, what to look at, and how much longer it is than the original |
| Add some | **Add languages**: tap several, or write codes. Each becomes a column |
| See the document in one | **See it**, or the button with the code (`DE ▾`) below the script. Nothing is written into the document for that, and its payload may say something else |
| PDFs | Menu › Export › **PDF in each language** gives one .zip |
| Send out and take back | **For translators** gives one file for each language, together in a .zip. **Import** takes several files at once |
| Letters of other scripts | If a font lacks a letter, it comes from another font that was brought in, see [FONTS.md](FONTS.md) |

A reader's language is found in this order: what is chosen on the page, `payload.language`, the browser, the first one. `pt-BR` finds `pt` if it isn't there itself.

**Translate** puts original and translation side by side, on a phone below each other. *To do* leaves only what is missing. Ctrl+Enter goes to the next one. A name in `{ }` that is missing is one tap away, and so is the translation of the same words elsewhere. The tables of `words[==[ … ]==]` are there too.

Below a translation stands what a second reader would ask:

| | |
|---|---|
| A name in `{ }` in only one of the two | `{name}` was forgotten |
| Different numbers | 3 became 4. 1,000 and 1.000 count as the same |
| Another ending | a question became a statement |
| Bold words, links or tags | the marks were lost |
| The same as the original | pasted and not translated |
| An unusual length | less than half or more than 1.8 times of what **this** language usually takes, so German isn't blamed for being longer |
| Said in another way elsewhere | the same original has two translations |

They are questions, and nothing is held back because of them.

## Translation

| | |
|---|---|
| **For translators** | XLIFF 1.2 with the original, what is there already, and when the text is used as a note. Names in `{ }` are protected |
| **Export CSV** | The whole table for a spreadsheet |
| **Import** | XLIFF 1.2 or 2, or CSV. Rows find each other by `id`. A new language becomes a column. It tells which originals changed meanwhile, and which `{name}` got lost |

Rows without an `id` are known by their conditions and their number among the same ones, such as `Clear goals/tip/7-10#2`. Give ids to texts whose order may change while they are being translated.

For Claude there is a short way: the tool `texts` with `do = todo, to = lt` gives only what is left, with ids; it fills in the last column and gives it back with `do = take`; `do = check` asks the questions above.

On the command line: `lilavati texts FILE.lua` reports, `--xliff lt -o drivers.lt.xlf` takes them out, `--take drivers.lt.xlf` puts them back. Claude has the same as the tool `texts`.
