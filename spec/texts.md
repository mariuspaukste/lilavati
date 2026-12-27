# texts

Libraries of texts: which one fits a score, a language, a person, and how translators work on them. docs/NARRATIVE.md is the guide.

Files: crates/script/src/texts.rs, web/texts.js
Uses: base, data, web

## Rules

- **texts.exact** Of all texts that fit, the one with the most exact conditions is taken.
- **texts.languages** A language may lack texts, have its own, and stands beside the others in one table.
- **texts.translator** A library goes to a translator as XLIFF or a sheet and comes back without anything else changing.
- **texts.left** What is missing or was changed since it was translated is known, and can be gone through one by one.
- **texts.people** A few made-up people are found with whom every text is shown once.
- **texts.script** Changing a text on the page changes the script and nothing else in it.

## Why so, and what is weak

Two texts whose conditions are equally exact are both right, and the first one wins without a word. No native speaker has read the built-in words of most languages.
