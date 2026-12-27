# documents

The documents of a server: opening, keeping, versions, changes that wait, and components of others.

Files: worker/{space,library,versions,drafts,fonts}.js
Uses: backup, changes, claude, compare, health, porting, store, tables

## Rules

- **documents.apart** Many who use one server at once don’t get into each other’s documents or data.
- **documents.mistakes** A script that doesn’t run is refused over HTTP, and nothing is saved.
- **documents.versions** What is kept has a version with who, when and what changed, and an earlier one can be brought back.
- **documents.fonts** A font of the server is there for everyone who opens the document, and in its PDF.

## Why so, and what is weak

`Space` has the methods of its parts under their names, so that callers need not know the parts. That is easy to call and hard to follow: a method is found by looking into `PARTS`. The last 100 versions are kept, the named ones always.
