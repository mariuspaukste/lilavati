# The script editor

The script stands beside what it makes, and each change shows at once. The editor reads the script with the same parser that runs it, so what it says about a name is what will happen. All of it works without a network, on phones too.

## What it does

| | On a computer | On a phone |
|---|---|---|
| **Words that fit** | A list at the cursor. `Tab` takes the first; `↑` `↓` choose and `Enter` takes. Parts of a word are enough: `hmap` finds `heatmap` | The same words in the row above the keyboard |
| **Fields of your data** | After `payload.customer.` or `r.` come the fields that are really there, each with its value | The same |
| **Hints** | Underlined: red stops the script, amber is most likely a slip. The button in the row below mends it, or `Ctrl+.` | Tap the line, then the button |
| **What a name holds** | Rest the mouse on it, or put the cursor in it: `total = 3, 8, 16` says what came by, at this very place | Tap the word |
| **Where it is used** | All places are marked. `F12` goes to where it is from, `Shift+F12` to the next use | `3 ×` goes on to the next |
| **Another name** | `F2` renames it everywhere, also in `{ }` and `{{ }}`, and not where another thing has the same name | Rename |
| **Ends** | `Enter` after `do`, `then` or `function()` adds the `end` | The same |
| **Order** | `Shift+Alt+F`, or Find > Tidy up, puts lines as far in as they belong. Texts and tables stay as they are | Find > Tidy up |
| **Blocks folded away** | The arrow beside a line, `Ctrl+Shift+[` and `]`, or Find > Fold all. A fold keeps every line: copying, renaming, searching and commenting out reach into it, and a hint or a mistake opens it | Tap the line, then Fold away. A tap on the fold opens it |
| **Values** | Colors, numbers, choices and words of a line stand in the row below, to change without typing | Tap the line |
| **The guide** | `F1` opens it at the word | Guide |

The guide lists all keys.

## Hints

| Written | Told |
|---|---|
| `headng("Hi")` | there is no word headng. Did you mean heading? |
| `text(totl)` | there is no value totl. Did you mean total? |
| `heading("Hi", { sise = 40 })` | heading has no option sise. Did you mean size? |
| `payload.custmer.name` | the payload has no custmer here. Did you mean customer? |
| `if a = 1 then`, `a && b`, `else if`, `n++`, `null` | what Lua writes instead, and one press writes it |
| a missing `end`, `)`, `}` or quote | the line that it is missing on. For `end` this is found by how far lines stand in, not at the end of the script |

A field that is missing from the payload and looks like no other is not told, since fields may be left out on purpose. A local name that is never used is told only when the cursor is on its line, and doesn't count as a hint.

Claude and the command line get the same: after each change by Claude, in `check`, and in `lilavati FILE --check`.

## How a value is found

The script runs once more aside, with a look put in where the cursor is. Nothing of the document changes. It takes as long as the script itself, a few milliseconds for most. The first twelve values are kept, and how often the place was passed.

## Beside other editors

Compared in December 2026 with what the language servers for [Typst](https://github.com/Myriad-Dreamin/tinymist) and [Lua](https://github.com/LuaLS/lua-language-server), CodeMirror and Monaco offer.

| | Here |
|---|---|
| Highlighting, folding of tables and of any block, brackets and blocks that belong together | yes |
| Completion by context, mistakes while typing, quick fixes | yes |
| Hover, go to where a name is from, all uses, rename, outline, formatting | yes |
| Values while it runs | yes, for every name |
| From the result to its line and back | yes |
| Phones | made for them: a tap chooses a line, and the keyboard comes only for typing |
| Several cursors | no, see [LIMITS.md](LIMITS.md) |
| Types written by the author | no |

## For developers

`crates/lua/src/names.rs` gives names, places and mendings, `crates/script/src/tips.rs` adds what is known about words, options and the payload, and `web/names.js` shows it. The page asks the engine for `@names`, `@value` and `@tidy`.
