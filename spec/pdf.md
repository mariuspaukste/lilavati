# pdf

PDF files that archives, screen readers and other programs accept.

Files: crates/core/src/{pdf,archive,crypt}.rs, crates/core/src/pdf/{draw,file,font,objects,tags}.rs
Uses: data, document, letters, packing

## Rules

- **pdf.standard** Files keep to PDF/A-2a and PDF/UA-1. veraPDF finds no fault in any example.
- **pdf.says** They have headings to jump to, tables by row, words that can be copied, and page labels.
- **pdf.looks** Each page looks like our own drawing, seen through poppler.
- **pdf.crypt** Hashes and ciphers give the results of the examples in FIPS 180-4 and FIPS 197.
- **pdf.shut** A file with a password shows neither its words nor who made it to someone without the password.

## Why so, and what is weak

No forms to fill in and no signatures. Files are written whole, in memory. A file with a password isn’t PDF/A, since that standard forbids it.
