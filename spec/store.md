# store

Where a server keeps things, and names for them.

Files: worker/{store,common}.js
Uses: nothing

## Rules

- **store.any** Texts and bytes of any size come back the same, in pieces of at most 1.5 MB, because a row holds 2.

## Why so, and what is weak

Everything is read whole. There is no part of a value to be had.
