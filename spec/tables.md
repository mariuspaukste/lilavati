# tables

Private tables, and queries that documents may ask.

Files: worker/{tables,queries}.js
Uses: store

## Rules

- **tables.reads** A query only reads, and reaches nothing but the tables.
- **tables.csv** A table comes back from CSV as it went out.
- **tables.private** A document gets the answer of a query that is allowed to it, and nothing else. For others there is no such query.
- **tables.follow** Answers follow the tables, also in open pages.
- **tables.back** Each change to a table can be taken back once.

## Why so, and what is weak

A query is let through by reading its words, not by a right of the database, because this one has none. So the rule for what is a query is strict: one `SELECT` or `WITH`, no comments, nothing recursive.
