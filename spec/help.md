# help

What helps to write a script: the guide, hints while writing, and the tools that Claude has for it.

Files: crates/script/src/{guide,tips,tools,figures}.rs
Uses: data, document, lua, packing, port, script

## Rules

- **help.slips** A word that isn’t known is told with the one that was probably meant, and a press puts it in.
- **help.quiet** A script without mistakes has no hints.
- **help.holds** A name tells what it holds.
- **help.places** Places in a script are counted as the browser counts them, also after letters outside of the basic plane.
- **help.typed** A number in a text that nothing in the data gives is pointed out. Those that the data gives, and small ones, are left alone.
- **help.half** A script that is half written never stops the editor.

## Why so, and what is weak

Numbers typed by hand are only pointed out: a target or a year may well stand in no table. Only simple ways from the data are tried (sums, averages, shares, changes to the one before), as with more ways every number would be right by chance.

Hints know types only as far as the last run showed them. A branch that didn’t run is not looked into.
