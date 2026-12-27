# document

The document itself: elements, their drawing, tables, charts, pages, and changing them with undo.

Files: crates/core/src/{art,model,rich,math,markup,props,grid,flow,reflow,chart,interact,editor,svg}.rs, crates/core/src/{markup,reflow}/*.rs, crates/core/src/lib.rs
Uses: data, letters, packing, web
Longest file: 1000
More: docs/FORMAT.md, docs/BREAKS.md, docs/TABLES.md, docs/CHARTS.md

## Rules

- **document.undo** Undo and redo bring back exactly what was, after any changes in any order.
- **document.step** What one script changes is one step of undo.
- **document.alone** A widget can’t reach another one, and one that never ends is stopped.
- **document.live** Text, filters and conditions follow the data at once, and computed tables follow them.
- **document.settings** What is tied to a setting follows it and can’t be moved away by hand.
- **document.components** Each use of a component has values of its own. One can be repeated for rows, and then sees only its own.
- **document.grows** What grows moves everything below it.
- **document.rich** Marks in texts, links and colors work with any letters.
- **document.pages** Pages end by the rules of docs/BREAKS.md: a heading stays with what follows, no line stands alone, no footer is written over.
- **document.complete** Every word of a text or table that goes over pages is there once, and in order.
- **document.tables** Cells can be merged and nested, repeat their heading, and long words stay in their column. docs/TABLES.md has the rules.
- **document.contents** Page numbers in a table of contents are those that the pages have in the end.
- **document.html** Web content is drawn within 1.5 pixels of Chrome for the cases in tests/html, and any HTML at all is survived.
- **document.svg** SVG keeps its gradients, turned words, copies and clipping, and stays lines on paper.
- **document.phone** On a phone sections stay whole and in order, one below the other.
- **document.repaint** Dragging repaints only the part that changed.

## Why so, and what is weak

Thirteen files still know each other in a circle: drawing needs the model, the model keeps its drawing, tables draw texts and texts hold tables. It was 25. The next cut would be to keep drawings out of `model.rs`. Known differences from Chrome are in tests/html/known.json.
