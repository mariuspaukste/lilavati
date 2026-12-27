# Comparing PDFs

Does the new PDF say the same as the old one, in the same places and the same letters? This is for moving reports over ([MIGRATE.md](MIGRATE.md)) and for making sure that a change to a template changed only what it should. The PDFs may come from any program.

| Where | How |
|---|---|
| In the page | **Menu > Compare with originals**, then drop the old PDFs and their data |
| Claude | The tool `compare` of the open document |
| Command line | `lilavati compare old/ new/` |
| Other programs | `/api/documents/{name}/originals` |
| With a picture of each page | `tools/compare.py`, see [below](#by-pictures-as-well) |

The first four are one piece of Rust, `crates/core/src/compare.rs`, so they never disagree.

## In the page

1. Open the document and choose **Compare with originals** in the menu.
2. Drop the files. `rita.pdf` and `rita.json` belong together: the PDF that the old system made, and the payload it was made from. A `.json` with a list is one person for each entry, named by its `id` or `name`.
3. Each person gets a badge: Same, Close, Different or Failed. Tap one to see old and new **side by side** or **on top** of each other, old in red and new in blue, with a list of what differs.
4. **May differ** beside a word takes it out for everybody, such as a date. **What may differ** has the whole list, places on a page, and the tolerance.

When the script changes, all are compared again. **PDFs for all** makes a `.zip` with a PDF for each payload, whether it has an old PDF or not.

For a document in your browser the originals stay in that browser. For one on your server they are kept there, and whoever can edit the document sees them. They are deleted with the document.

## With Claude

Claude can ask for the list, for one person in words, for a picture of an old page, and may set what may differ. Changes that still wait for your yes are compared too, so you can see that they are right before you agree. Claude can't open a PDF from the chat for this: put them in through the page, or over HTTP. Pictures are made in the page, of the first five originals and their first 12 pages.

## On the command line

```sh
lilavati compare old.pdf new.pdf
lilavati compare old/ new/ --tolerance 2 --ignore '20##-##-##'   # files of the same name
lilavati compare old/ new/ --json > results.json
```

It ends with 1 unless all are the same.

## Over HTTP

```sh
A=https://lilavati.example.workers.dev/api/documents/Feedback
curl -X PUT $A/originals/rita/payload -H "Authorization: Bearer $KEY" --data-binary @rita.json
curl -X PUT $A/originals/rita/pdf     -H "Authorization: Bearer $KEY" --data-binary @rita.pdf
curl -X POST $A/originals             -H "Authorization: Bearer $KEY"     # compares for up to 15 seconds
curl -X POST $A/originals/rita        -H "Authorization: Bearer $KEY"     # one, with all that differs
```

If `left` isn't 0 in the answer, ask again: what is known already is kept until the script changes. [HTTP.md](HTTP.md) has the rest.

## The verdict

| It is | If |
|---|---|
| `same` | Pages and their size agree, no word is missing or added, 99 % stand within the tolerance (2 points as usual) and 99 % have the same size, weight and color |
| `close` | As many pages, 99 % of words alike, 90 % in place |
| `different` | Anything else |
| `failed` | One of them couldn't be made or read. The reason is told |

Lines, fills and pictures are compared by place, size and color. What is missing is listed, but it doesn't change the verdict, because programs build the same look from different parts: one draws a border as a line, another as a thin fill. So look at the page itself once.

**What may differ** is a word with `*` for anything and `#` for one digit (`20##-##-##`, `Ref-*`), or a place: page (0 for all), left, top, width and height in points.

## Which PDFs can be read

Those of any maker, up to PDF 2.0, also with compressed objects, damaged tables of contents, and protection that opens without a password (RC4, AES-128, AES-256). A PDF with a password is refused. Scans have no words: they come out as Different. On 260 PDFs from tests of other programs, 252 gave word for word what pdfplumber reads, and the other eight differ in a few words.

## By pictures as well

`tools/compare.py` draws both and compares what can be seen, too. It is slower, and is what our own tests use.

```sh
python3 tools/compare.py old.pdf new.pdf --out compared
python3 tools/compare.py old/ new/ --out compared             # files of the same name
python3 tools/compare.py --plan plan.json --out compared      # makes both, for each payload
```

It needs Python with numpy, OpenCV and pdfplumber, and poppler's programs. `compared/index.html` shows all pairs, the worst first, with both pages side by side and what differs in boxes. `compared/results.json` has the same for programs. It ends with 1 unless all pairs are the same.

### What it measures

| | How |
|---|---|
| **Words alike** | Every word of one that the other has too. Ligatures and soft hyphens don't count, and words that are cut in pieces differently on the same line don't either |
| **In place** | Words on the same page whose left, right and foot are off by no more than the tolerance, 2 points as usual |
| **Same letters** | Words of the same size (0.4 points), weight and color |
| **Looks alike** | Share of what is drawn that is also drawn in the other, within three quarters of the tolerance, at 72 dots per inch. It sees colors, lines, charts and pictures |
| **From where on** | The word at which everything below begins to stand higher or lower. That is where to look in the script |
| Also | Number and size of pages, fonts, words that went to another page, size of the file, how long each took |

The verdict is as above, and for `same` the pages must also look alike to 97 %.

### A plan for hundreds

```json
{
  "payloads": "people/*.json",
  "old": { "url": "https://reports.example.com/v1/render", "headers": { "Authorization": "Bearer $OLD_TOKEN" }, "body": { "template": "motivation", "data": "$payload" } },
  "new": { "template": "motivation.lua" },
  "tolerance": 2,
  "ignore": ["^\\d{4}-\\d\\d-\\d\\d$"],
  "areas": [[1, 400, 20, 150, 30]],
  "workers": 8
}
```

A side is a `folder` with PDFs named like the payloads, a `template` that the `lilavati` program fills, or an address that is asked. `{field}` in an address is a field of the payload. `$NAMES` in headers are taken from the environment, so no key stands in the plan. To compare against a server of Lilavati, give its address: `"url": "https://…workers.dev/api/documents/Motivation/pdf"`, `"body": { "payload": "$payload" }`.

`ignore` are words that may differ, here as regular expressions, and `areas` are places that may: page (0 for all), left, top, width and height in points.

## Many at once

`tools/load.py` makes hundreds of people out of a few payloads and has a PDF made for each, by the program or by a server:

```sh
python3 tools/load.py tests/migrate/bigfive/report.lua tests/migrate/bigfive/people 1000
python3 tools/load.py https://…/api/documents/Report/pdf people 200 --header "Authorization: Bearer $KEY" --workers 4
```

On two processor cores, in December 2026:

| Report | PDFs a second | Memory |
|---|---|---|
| 11 pages, five languages (`bigfive`) | 54 | 37 MB |
| 2 pages from Word (`interview`) | 166 | 40 MB |
| 1 page (`feedback`) | 287 | 38 MB |
