# A report moved over from a program that draws

`old.py` stands for the old system: ReportLab, coordinates in points, narratives in XML, the open font Carlito. `report.lua` is the same report here: the first page is one drawing with the old coordinates, the parts after it are HTML that fills pages by itself.

`page{ like = "office", font = "Carlito" }`: ReportLab doesn't move pairs of letters together, and its lines end where the next word doesn't fit. It rounds the width of each letter, so the page is a pixel wider here.

```sh
python3 tools/compare.py --plan tests/migrate/profile/plan.json --out compared
```

All six people are `same`. Texts were written for this test. [Carlito](https://fonts.google.com/specimen/Carlito) is under the SIL Open Font License 1.1.
