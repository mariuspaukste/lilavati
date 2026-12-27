# editor

The script editor. docs/EDITOR.md has all keys and what stands behind them.

Files: web/{code,names,paint,fold,guide}.js
Uses: base, charts
Longest file: 820

## Rules

- **editor.shows** What is typed shows in the document. A mistake is told with its line, and the document stays as it was last right.
- **editor.undo** Each step can be undone and done again.
- **editor.keys** Enter, Tab, Alt and Ctrl+/ do what they do in other editors.
- **editor.offers** Words, columns and fields are offered from what is really there.
- **editor.finds** Finding and replacing works for one and for all, and what is found is marked where it stands.
- **editor.both** A tap on an element shows its line, and a line shows its element.
- **editor.folds** Any block folds away, and nothing is lost by working around it.
- **editor.quick** Typing in a script of thousands of lines stays quick.
- **editor.keyboard** With the keyboard of a phone over half of the page, the line that is typed and its mistake can be seen.
- **editor.without** Values, copies and hints can be changed with taps, without the keyboard.

## Why so, and what is weak

The text field is the browser’s own, with the colors drawn under it. That keeps selection, dictation and spelling of each device, and costs a second layer that must have exactly the same lines. iPhones are played by Chrome; no real one takes part.
