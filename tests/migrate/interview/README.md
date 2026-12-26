# A report moved over from Word

`make.py` writes what an office would have: a Word template with fields and a spreadsheet of texts. `old.py` stands for the old system, which fills the template and lets LibreOffice print it.

`report.lua` is written by two commands and by nobody's hand:

```sh
lilavati import template.docx -o report.lua
lilavati narrative narratives.xlsx --rules rules.json --into report.lua --name library
```

All five people are `same`. The texts were written for this test. [Carlito](https://fonts.google.com/specimen/Carlito) is under the SIL Open Font License 1.1.
