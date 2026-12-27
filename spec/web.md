# web

HTML and XML as trees, and the part of CSS that is drawn.

Files: crates/core/src/{dom,css,xml}.rs
Uses: data

## Rules

- **web.tree** HTML that isn’t closed properly is read as browsers do.
- **web.xml** XML is read with its names and texts, and one that is broken is refused.
- **web.safe** Text from data can’t become a tag.

## Why so, and what is weak

Only the CSS that `document` can draw is read. What isn’t known is passed over without a word on the page. `check` doesn’t tell of it either.
