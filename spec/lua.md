# lua

The language of scripts: Lua 5.4 without what reaches the computer, and with some comforts of Luau.

Files: crates/lua/src/*.rs
Uses: nothing

## Rules

- **lua.official** The parts of Lua’s own test files that need no left out function pass.
- **lua.limits** A script that never ends, takes too much memory or calls itself without end is stopped with a mistake.
- **lua.freed** Memory of a script is freed, also when its values know each other in circles.
- **lua.comforts** `+=` and its like, `continue`, `if` as a value, text between backticks and `!=` mean what they do in Luau.
- **lua.mistakes** A mistake is told where it was made, not where the reader got lost, and common ones come with a change that makes the script right.
- **lua.names** For each place in a script it is known which names are seen there, and where each is used.
- **lua.order** Putting a script in order changes only spaces at the beginnings and ends of lines.

## Why so, and what is weak

No coroutines, `load`, `require`, `io` or `os`, on purpose. It walks a tree and is slower than the original, which so far never was what a report waited for.
