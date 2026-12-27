# app

The page around it all: canvas, panels, forms for those who only fill in, and the talk with Claude.

Files: web/{app,claude,form,fonts}.js
Uses: base, changes, charts, compare, editor, list, sharing, texts
Longest file: 1520

## Rules

- **app.form** Someone who fills in changes only what the author allows.
- **app.controls** Controls that an author drew in HTML change the setting they are for.
- **app.settings** Settings change the document, not the script.

## Why so, and what is weak

`app.js` is far too long: canvas, panels, files and starting up share their variables. New things go into files of their own, and the limit below may only shrink. Drawing by hand on the canvas has no test in a browser, since the script is the way now.
