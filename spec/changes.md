# changes

What changed between two scripts, as cards that somebody can read and choose from.

Files: web/{diff,history}.js
Uses: base

## Rules

- **changes.waits** Claude’s changes to a document that was there before the chat wait until a person agrees.
- **changes.some** Some can be kept and others not. Those that need each other are kept together.
- **changes.shows** The page shows the document before and after.

## Why so, and what is weak

Which changes need each other is found by trying the script. Two that run without each other but only make sense together aren’t known as such.
