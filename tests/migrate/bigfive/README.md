# A report moved over from a web service

`old.py` stands for the old system: it fills an HTML template with a payload and lets Chrome print it, 11 or 12 pages in five languages. `report.lua` is the same report here.

What was done, in the order of [docs/MIGRATE.md](../../../docs/MIGRATE.md): the narratives came over by `rules.json` (90 texts, five languages, none typed), the style sheet and the markup were taken as they were, the payload is untouched, and `page{ like = "browser" }` lets lines and pages end as Chrome ends them.

```sh
CHROME=/path/to/chrome python3 tools/compare.py --plan tests/migrate/bigfive/plan.json --out compared
```

All eight people are `same`: every word, every word in its place, pages alike to 98.5 % or more.

The texts are from [bigfive-web](https://github.com/rubynor/bigfive-web) (MIT, see `LICENSE`). The people are invented.
