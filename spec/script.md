# script

A script becomes a document: its words, components, data, languages, and arranging on pages. docs/WORDS.md has every word.

Files: crates/script/src/{build,place,hook,desk,trial,literal,format,styles,lib}.rs, crates/script/src/*.lua
Uses: data, document, letters, lua, merging, output, packing, porting, texts
Longest file: 800
More: docs/WORDS.md, docs/FORMAT.md

## Rules

- **script.words** Every word that scripts know is explained in the guide, and every example there runs and has nothing to complain about.
- **script.makes** The same script and data give the same document, on pages of any size.
- **script.payload** What comes in decides what is shown, repeated and said.
- **script.inputs** An input starts where the script says. A choice that is gone falls back to it.
- **script.components** Components have options with defaults, take things inside, can come from another document, and tell mistakes in plain words.
- **script.languages** A document speaks the language that was sent, chosen, or that the reader has, in this order.
- **script.empty** Tables without rows and filters that leave nothing don’t stop a script.
- **script.answers** A document gets the answer of a query as a table and learns nothing of how it was asked.
- **script.slots** What others put into a slot stands in one line of the script, whatever they write.
- **script.plain** A saved document is plain data and is read without running anything.
- **script.styles** A style changes how a whole document looks and nothing of what it says. The brand color stays, everything stays readable, and an example that had no mistakes gets none.
- **script.pairs** A tryout with few made-up rows has every pair of values once.

## Why so, and what is weak

A style is one word at the top of the script, `style("calm")`, and not a copy of colors in every element. So trying nine of them is nine runs of the same script, and taking one is a change of one line. What an element sets for itself stays as it is, so a script with colors by hand in many places changes less than one without. On dark paper such colors can become hard to read, and only the check tells it.

The words that make elements are written in Lua (`prelude.lua`), so a mistake in it is found only when a word is used. That is why every word needs an example in the guide.
