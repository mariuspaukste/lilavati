# Comparing PDFs

`tools/compare.py` says whether two PDFs say the same, in the same places, and look the same. It is for moving reports over ([MIGRATE.md](MIGRATE.md)) and for making sure that a change to a template changed only what it should.

```sh
python3 tools/compare.py old.pdf new.pdf --out compared
python3 tools/compare.py old/ new/ --out compared             # files of the same name
python3 tools/compare.py --plan plan.json --out compared      # makes both, for each payload
```

It needs Python with numpy, OpenCV and pdfplumber, and poppler's programs. `compared/index.html` shows all pairs, the worst first, with both pages side by side and what differs in boxes. `compared/results.json` has the same for programs. It ends with 1 unless all pairs are the same.

## What is measured

| | How |
|---|---|
| **Words alike** | Every word of one that the other has too. Ligatures and soft hyphens don't count, and words that are cut in pieces differently on the same line don't either |
| **In place** | Words on the same page whose left, right and foot are off by no more than the tolerance, 2 points as usual |
| **Same letters** | Words of the same size (0.4 points), weight and color |
| **Looks alike** | Share of what is drawn that is also drawn in the other, within three quarters of the tolerance, at 72 dots per inch. It sees colors, lines, charts and pictures |
| **From where on** | The word at which everything below begins to stand higher or lower. That is where to look in the script |
| Also | Number and size of pages, fonts, words that went to another page, size of the file, how long each took |

| It is | If |
|---|---|
| `same` | Pages and their size agree, no word is missing or added, 99 % are in place and in the same letters, and pages look alike to 97 % |
| `close` | As many pages, 99 % of words alike, 90 % in place |
| `different` | Anything else |
| `failed` | One of them couldn't be made or read. The reason is told |

## A plan for hundreds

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

`ignore` are words that may differ, such as the date of today, and `areas` are places that may: page (0 for all), left, top, width and height in points.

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
