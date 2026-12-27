# help

What helps to write a script: the guide, hints while writing, and the tools that Claude has for it.

Files: crates/script/src/{guide,tips,tools}.rs
Uses: data, lua, script

## Rules

- **help.slips** A word that isn’t known is told with the one that was probably meant, and a press puts it in.
- **help.quiet** A script without mistakes has no hints.
- **help.holds** A name tells what it holds.
- **help.places** Places in a script are counted as the browser counts them, also after letters outside of the basic plane.
- **help.half** A script that is half written never stops the editor.

## Why so, and what is weak

Hints know types only as far as the last run showed them. A branch that didn’t run is not looked into.
