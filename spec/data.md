# data

Values and tables: how they are read, kept by column, and written in each language.

Files: crates/core/src/{data,column,csv,lang,date,json,color}.rs
Uses: nothing

## Rules

- **data.csv** CSV is read as people have it: commas, semicolons or tabs, quotes, "1 234,50 €" and dates of many kinds. A column that could mean two things stays as it is written.
- **data.json** JSON is accepted and refused as JSONTestSuite asks.
- **data.dates** A date is a day number. Every day goes there and back unchanged.
- **data.languages** What a language does with numbers, dates and plurals is configuration, and agrees with the Unicode data in Node for 62 languages.
- **data.empty** What isn’t there reads as a dash, not as a mistake.

## Why so, and what is weak

Numbers are floating point with 64 bits: whole numbers are exact up to 2^53, and sums of money can be off in the last digit before they are rounded.
