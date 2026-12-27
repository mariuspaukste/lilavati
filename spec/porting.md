# porting

Moves a report over from another system: it learns the template from old PDFs, payloads and narratives, makes everybody anew, and says what still differs. docs/MIGRATE.md is the guide, and the steps are in the help under `port`.

Files: crates/script/src/port/mover.rs, crates/script/src/port/mover/lively.rs, worker/porting.js
Uses: compare, data, letters, port, reading, store
Longest file: 900

## Rules

- **porting.learns** From four people of a report it makes a script that runs, with the narratives as a library, and at least as many people come out the same as tests/port.json says.
- **porting.unseen** People that it wasn't learned from are counted by themselves, since only they say something about the next one.
- **porting.honest** Someone whose words, boxes or colors differ isn't called the same, and the first places that differ are told.
- **porting.originals** On a server the originals beside the document are taken by themselves. What is given with a call is kept: PDFs and payloads among the originals, the rest with the document.
- **porting.apart** Two documents that are moved over in turn never get each other's people, narratives or rules.
- **porting.waits** In a document that was there before the chat, what comes out waits for a yes like any other change.
- **porting.fonts** The letters that came with the PDFs are there for the page and for later PDFs. If another report brought the same font, the file with more letters stays.
- **porting.goes** Deleting a document deletes what was kept for it, and with a new name it goes along.

## Why so, and what is weak

- The rules are guesses from data. With few people a wrong field fits too, so ask for the lowest and highest scores and for about twenty people.
- What tests/port.json asks for is what it reaches today, not what is wanted. The numbers may only rise.
- Two reports that use different letters of the same font can miss some of them. The whole font file helps.
- The engine keeps every font it ever met until it starts anew, 240 files at most.
- Reports of other systems than the five in tests/migrate were tried only with look-alikes.
