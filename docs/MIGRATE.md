# Moving reports over from another system

For reports that exist elsewhere, by the dozen or by the hundred, and have to come out the same: same words, same places, same pages. Everything here works through Claude, over HTTP, on the command line and in the page.

| You have | It becomes | With |
|---|---|---|
| The narratives, in any form | `texts(…)` in the document, word for word | `narrative` |
| The JSON that the old system fills reports with | `payload`, as it is. Nothing has to be renamed | `sample` and `payload` |
| The design: Word, Photoshop, SVG, HTML, LaTeX, or only a PDF | the script | `import`, or Claude by looking at the PDF |
| PDFs that the old system made, or its address | what the new ones are held against | **Compare with originals** in the page, Claude, `lilavati compare` or HTTP, see [COMPARE.md](COMPARE.md) |

## The order that works

1. **Collect.** The narratives, five to ten payloads that differ as much as possible (lowest scores, highest, longest name, each language), and the old PDF of each.
2. **Narratives.** Bring them over by rules (below) and let the tool say what is left out. No text is typed again.
3. **Payload.** Put one of the payloads into `sample{…}` as it is.
4. **Layout.** Import the design, or build the page from the measures of the PDF. Elements with `x`, `y`, `w` stand exactly where the old ones stood; those without flow.
5. **Fonts.** Bring in the font files of the old report ([FONTS.md](FONTS.md)). With other fonts lines end elsewhere, and nothing below it can match.
6. **Compare.** Drop the old PDFs and payloads under **Menu > Compare with originals**, look at the worst page, change the script, run again, until all pairs are `same`.
7. **All of them.** The same comparison over some hundred payloads finds the rare branches: a text for a score that nobody had yet, a table with one row more.

## Five that were moved

They are in `tests/migrate`, with their old systems, payloads and old PDFs, and every push compares them again.

| Report | Old system | Narratives | Result |
|---|---|---|---|
| `bigfive`, 11 or 12 pages, five languages | HTML printed by Chrome | JSON, a file for each language | 8 of 8 the same |
| `profile`, 2 pages | ReportLab, with coordinates | XML | 6 of 6 |
| `interview`, 2 pages | Word template, LibreOffice | Excel | 5 of 5, without an edit by hand |
| `statement`, 1 page | LaTeX | JSON with keys such as `text_en_below` | 5 of 5 |
| `feedback`, 1 page, two languages | wkhtmltopdf | CSV, a column for each language and band | 5 of 5 |

What helped each time: `page{ like = "browser" }` or `"office"`, which end lines and pages as those programs do; the font files of the old report; and the list of steps in the comparison, which names the word from which everything is lower.

## Rules for narratives

Call it without rules first. It guesses them, shows every way that leads to a text, and tells what it didn't take.

```sh
lilavati narrative en.json lt.json                       # guess and show
lilavati narrative en.json lt.json --rules rules.json --into report.lua --name drivers
```

A **way** is the keys that lead to a text, with `/` between. With several files the name of the file comes first.

| In a way | Means | Example |
|---|---|---|
| `drivers` | this key | |
| `{score}` | any key, which becomes the column `score` | `{lang}/{driver}/{score}` |
| `{lang}` | a language, which becomes a column of texts | |
| `text_{lang}_{score}` | parts of a key | `text_en_7-10` |
| `{driver=title}` | the field `title` of what stands here, for lists | `{driver=title}/results/{score=band}/text` |
| `{score=min..max}` | two fields that make a range | |
| `*` and `**` | any key, and any number of keys | `**/{lang}` |

Tables are lists of rows, so a wide table is read by `{driver=Competency}/{lang} {score}` if its columns are called `EN 1-3`, `EN 4-7` and so on. In XML, attributes are `@name` and the words of a tag with attributes `#text`.

```json
{
  "take": [
    "{lang}/{domain=domain}/results/{score=score}/text",
    { "from": "{lang}/{domain=domain}/description", "part": "about" }
  ],
  "skip": ["**/internal_note"],
  "values": { "score": { "low": "1-3", "neutral": "4-7", "high": "8-10" } },
  "names": { "%FIRST_NAME%": "name", "[He/She]": "he_she" },
  "main": "en"
}
```

| Rule | |
|---|---|
| `take` | Ways to the texts. The first that fits a text takes it. Other fields beside `from` are columns with that value |
| `skip` | Ways that aren't texts |
| `values` | What a value is called here, by column |
| `names` | What stands for something, and its name in the payload. `{{x}}`, `${x}`, `%x%`, `#x#`, `<<x>>`, `«x»`, `[[x]]` and `<%= x %>` are found without it |
| `html` | Turn tags into marks: `<b>` into `**`, `<br>` into a new line, `<li>` into `- `. On if there are tags anywhere. Line ends then mean nothing, as in HTML |
| `join` | Lines were ended by an editor and belong together. On if most look like it |
| `lang` | The language, if nothing in the way says it |
| `main` | The language that comes first |

What it always does: `1_3` and `1 - 3` become `1-3`, entities become signs, and `*` in a text that isn't HTML stays a star. What it never does: change a word. A test compares every text of a library in five languages with its origin.

## Instructions in words

Claude reads instructions such as "scores are stens, 1 to 3 is low; texts in the sheet Archive are not used; [X] is the first name" and writes them as rules. The rules are the record of what was agreed: keep them beside the narratives, and the next version of the library comes over by the same call.

## Which people to compare

Ten real reports leave most texts unseen. Make the people instead:

```sh
lilavati tryout report.lua --payload one-real.json --pairs -o people/
```

Send `people/*.json` to the old system, keep its PDFs in `old/`, and drop both folders' files into the page, or give the folders to `lilavati compare`. Then every text and every pair of bands was compared, with the fewest calls. [NARRATIVE.md](NARRATIVE.md) tells how they are chosen.

## Over HTTP

`POST /api/narrative` with `{ "files": { "en.json": "…" }, "rules": { … } }` answers with `csv`, `rows`, `languages`, `ways`, `notes` and the `rules` that were used. Nothing is kept. `POST /api/documents/{name}/pdf` with `{ "payload": … }` makes the PDF of one person. [HTTP.md](HTTP.md) has all of it.

## Learned from old PDFs

`lilavati port FOLDER -o report.lua --unseen OTHERS`, or the MCP tool `port`, does the first draft by itself: the shell from the PDF, the narratives in their places, the field behind each text, number, bar and color, and the labels of each language from an original in it. Then it makes everyone anew and says what differs. `--unseen` counts people that the rules weren't learned from, which is the only number that says something about the next person.

It doesn't always find: rows that depend on several fields, lists in a grid, and judgements that the old system made and the payload doesn't hold. Those are repaired by hand, with `port` and `do = "check"` after each change.

Narratives can be taken out for translators and brought back at any time (`texts` with `do = "xliff"` or `"csv"`, then `do = "take"`), for the tables `library` and `words`. Bring the whole font files first: old PDFs hold only the letters that were used.

On a server, open the document in the page and drop the old PDFs with their payloads under **Menu → Compare with originals**. Then tell Claude to port it, with the narratives. The tool takes the originals by itself, remembers what it learned from whom, and `do = "check"` can be called at any time, also in another chat. [The rules](../spec/porting.md).

What four people are enough for today, with the reports in `tests/migrate`:

| Report | Learned from four, the same | New people, the same |
|---|---|---|
| Feedback from others | 3 of 4 | 0 of 1 |
| Yearly statement (LaTeX) | 1 of 4 | 0 of 1 |
| Job profile | 4 of 4 | 1 of 2 |
| Interview guide (Word) | 3 of 4 | 0 of 1 |
| Big Five | 1 of 4 | 0 of 4 |

Give about twenty people. With more, more of the rules can be told apart.
