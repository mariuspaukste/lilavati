# backup

Copies of everything that a server keeps, made by themselves, so that a mistake, a fault or a lost server costs a day at most.

Files: worker/{backup,copies}.js
Uses: base

## Words

A **copy** is the state of the server at one moment: a list and the parts it names. A **part** is one script, table, font, PDF or payload, known by the SHA-256 of its bytes (its **sum**).

## Making

- **backup.daily** A copy is made once a day, at three at night in the time zone of the server. The clock is set whenever the server wakes and finds none.
- **backup.moment** All scripts, texts and settings of a copy are read without a pause, so they fit together also while people write.
- **backup.holds** A copy has every document with its script, its versions that have a name, and changes that wait; its originals with their payloads and what may differ, and what was learned while it was moved over; all tables, queries and fonts.
- **backup.leaves** It never has links, passkeys, words that sign in, or the key of the server. Whoever finds a copy gets into nothing with it.
- **backup.same** If nothing is different from the newest copy, there is no other one. The newest one notes when it was last found to be true.
- **backup.whole** A copy is on the list only when each of its parts is there. Whatever stops the work before that leaves no copy, and the ones before stay as they are.
- **backup.fails** If a copy can't be made, the reason stands on the list until one is made, and the next night tries again.

## Keeping

- **backup.apart** Copies are in a database of their own. Nothing that is done to documents, tables or fonts, deleting included, changes a copy.
- **backup.once** A part that several copies have is stored once.
- **backup.keeps** The newest 7 copies stay, then the newest of each of the 4 weeks before, then the newest of each of the 6 months before.
- **backup.sweep** A part is deleted when no copy names it any more, and never before.
- **backup.checked** A part is compared with its sum when it comes in and when it goes out. One that differs is refused.

## Bringing back

- **backup.back.adds** A document that is there gets the script of the copy as a new version. What it was before stays in its history.
- **backup.back.lost** A document that is gone is made again, with its named versions, and with the changes that waited.
- **backup.back.never** Bringing back deletes nothing. Documents, tables and queries that are newer than the copy stay.
- **backup.back.same** What is the same already isn't touched, and gets no new version.
- **backup.back.some** One document can be brought back by itself.
- **backup.back.rest** If a part is damaged, all others come back, and the answer names the one that didn't.
- **backup.back.tables** A table that is there and differs is replaced as a whole. What it was before can be brought back once, as after any change.

## As a file

- **backup.file** A copy can be saved as a `.zip` that any program opens: scripts as `.lua`, tables as `.csv`, and `backup.json` with the rest.
- **backup.file.in** Such a file becomes a copy on any server, also on a new one, and is brought back like the others. It is refused if a part is missing or differs from its sum.
- **backup.file.big** Above 60 MB the PDFs of originals are left out of the file, and `backup.json` says so.

## Who may

- **backup.owner** Only the owner sees copies, makes, saves and brings them back.
- **backup.claude** Claude can list and make copies. It can't bring one back or delete one.
- **backup.programs** A program with the key gets a `.zip` of this moment from `GET /api/backup`, to keep it somewhere else.

## backup.json

```json
{ "lilavati": "backup", "version": 1, "made": "2026-12-27T01:00:00.000Z",
  "documents": [{ "name": "Offer", "script": "documents/Offer.lua", "changed": 1798333200000,
    "named": [{ "label": "As sent", "time": 1798246800000, "by": "person", "script": "versions/Offer/3.lua" }],
    "waiting": { "note": "Other words", "script": "waiting/Offer.lua" },
    "originals": [{ "name": "asha", "pdf": "originals/Offer/asha.pdf", "payload": "originals/Offer/asha.json" }],
    "may": { "tolerance": 2 }, "porting": "porting/Offer.json" }],
  "tables": [{ "name": "sales", "rows": 12, "csv": "tables/sales.csv" }],
  "queries": [{ "name": "Sales by month", "sql": "SELECT …", "documents": ["Offer"] }],
  "fonts": [{ "name": "Lato", "bold": false, "italic": false, "file": "fonts/Lato.ttf" }],
  "files": { "documents/Offer.lua": { "sum": "9f86d0…", "size": 1204 } } }
```

A reader refuses a higher `version`. It ignores fields that it doesn't know.

## Why so, and what is weak

- Copies stand in the same Cloudflare account. They help against mistakes, faults of ours and deleting, not against losing the account. For that there is the file, and `GET /api/backup` for a program elsewhere.
- Cloudflare can also turn the whole database back to any moment of the last 30 days. That needs its programming interface and takes everything back at once, so it is no answer to one lost document.
- A table comes back as its CSV has it. A text that looks like a number becomes one, as when it was first added.
