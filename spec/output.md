# output

What goes in and out of a document: files, web pages, pictures, commands, and a look for faults.

Files: crates/core/src/{html,render,picture,check,commands,file,adopt}.rs
Uses: data, document, letters, packing, web

## Rules

- **output.same** A document that is saved and opened is the same, with any texts in it.
- **output.bad** A file that can’t be read changes nothing in the open document.
- **output.newer** What this version doesn’t know stays in the file as it was.
- **output.check** The look for faults finds words that overlap, are hidden, cut off, tiny, faint or beside the page.
- **output.together** Two people who add elements never give two of them the same number, and adopting each other’s changes ends in the same document.
- **output.commands** Each command has a schema, and a mistake in one is told in words.

## Why so, and what is weak

The check sees geometry, not sense: a page can pass it and still be ugly.
