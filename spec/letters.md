# letters

Letters: fonts, how they join, how wide they are, in which order they stand, and where a line may end.

Files: crates/core/src/{font,fonts,shape,bidi,kern,breaks,hyphen}.rs, crates/core/src/breaks/classes.rs
Uses: nothing

## Rules

- **letters.breaks** Lines may end where UAX #14 says. All cases of Unicode’s own file are right.
- **letters.habits** On top of it stand the habits of a language, such as no short word alone at the end of a line in Czech or Polish.
- **letters.order** Text from right to left, also mixed with the other kind, stands on paper in the order of the Unicode algorithm.
- **letters.join** Letters of Arabic, of the scripts of India and of Thai join and stand as in Chrome with the same font.
- **letters.whole** A syllable is never divided between two lines.
- **letters.any** Whatever is written, nothing breaks.
- **letters.brought** A font that somebody brings in is known by its name and style. A damaged one is refused.
- **letters.missing** A letter that a font lacks comes from another one.

## Why so, and what is weak

Four files know each other here, because widths need shapes and shapes need fonts. `.otf` with CFF outlines, `.woff2` and variable fonts aren’t read. Arabic vowel marks are not placed as a font’s tables say. More in docs/FONTS.md and docs/BREAKS.md.
