# health

Tells which documents have stopped working, before somebody needs one. A document can stop without being touched: another one that it uses changes, a query fails, or the language gets a new word.

Files: worker/health.js
Uses: documents
Used by: server, page

## Rules

- **health.save** Whenever a document is kept, it is known from then on whether its script runs.
- **health.others** When a document changes, those that use its components are looked at again. So are those that ask a query whose answer changed.
- **health.engine** After a new version of the server, every document is looked at again.
- **health.says** For one that stopped, the line and the reason stand on the list in the page, in what Claude gets from `documents`, and in `GET /api/documents`.
- **health.clears** Once it runs again, nothing is said any more.
- **health.quiet** Looking changes nothing: no version, no time, no message to those who have it open, no document that Claude has open.
- **health.waiting** Changes that wait for a yes don't count. What everybody sees is what is looked at.
- **health.budget** One go takes a second and a half at most and goes on where the last one ended. A document that wasn't looked at yet is told as unknown, never as fine.

## Why so, and what is weak

- Only what stops the script is told. A page that looks wrong is for `check`.
- A document is looked at with its own sample. One that stops only with some payloads is found by `tryout`.
