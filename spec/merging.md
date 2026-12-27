# merging

Two changed versions of one text or document become one.

Files: crates/core/src/{weave,merge}.rs
Uses: data

## Rules

- **merging.lines** Changes in different places of a text both stay. Where both changed the same, one stays and the other is told.
- **merging.elements** Of two changed documents, everything that only one of them changed is kept, element by element and field by field.
- **merging.nothing** Nothing is lost, whatever the two did. 3,000 random pairs show it.

## Why so, and what is weak

Texts are compared line by line. Two people in the same long line are a clash even if they changed different words.
