# app

The page around it all: canvas, panels, forms for those who only fill in, and the talk with Claude.

Files: web/{app,panel,hands,dialogs,examples,claude,form,fonts}.js
Uses: base, changes, charts, compare, editor, list, sharing, texts
Longest file: 780

## Rules

- **app.canvas** Elements are added, moved, typed into and undone with a mouse, keys or fingers.
- **app.panel** What is chosen can be changed in the panel beside it, on a phone below it, and a property can become a setting that others fill in.
- **app.dialogs** Data, pages, repeated cards and a command script change the document, and each change can be undone.
- **app.form** Someone who fills in changes only what the author allows.
- **app.controls** Controls that an author drew in HTML change the setting they are for.
- **app.styles** A style is chosen by seeing the own document in each. A tap takes it, another tap takes another, and one press brings back how it was.
- **app.settings** Settings change the document, not the script.

## Why so, and what is weak

- The parts get the page as one object, `app`, and read from it what changes whenever they need it. A copy of `state` that somebody keeps would be old after the next change.
- That object is wide: 21 functions and 9 values. Whoever adds to it should ask first whether the part could do with less.
- `app.js` still has starting up, files, looking and sharing in one. It was 1,518 lines and is 772. The limit above may only shrink.
