# What it can't do yet

Measured or tried, not guessed. December 2026.

## In reports

| | How it is now | What would help |
|---|---|---|
| Numerals of Hindi, Marathi and Nepali (१२३) with the built-in letters | They look like 123, because the font they are from, Poppins, draws them so. Copied from a PDF they are १२३ | Bringing in Noto Sans Devanagari, whose letters then come first |
| Telugu and Sinhala, Khmer, Burmese | Telugu is joined by the same rules as the nine scripts that are compared with Chrome, but no font of it was at hand to try. The other three aren't joined in PDFs | Fonts to compare with; rules for clusters of South-East Asia |
| Thai and Lao lines | They end at spaces, and inside a word only if it is too long. Zero-width spaces between words help | A dictionary |
| Arabic vowel signs | They stand where the font puts them by itself, not where the letter below wants them | Marks by GPOS |
| `row{ … }` in documents from right to left | Its order stays from left to right. Tables in `html` turn round | A direction for the whole page |
| Calendars other than the Gregorian one (Persian, Buddhist, Hijri) | Dates are shown in the Gregorian calendar everywhere. Languages without rules of their own, beyond the 62, show `2026-12-26` | |
| Several cursors at once in the script editor | Not made: it is a text field of the browser, which has one. Rename, and Replace all, do what they are mostly used for | An editor that draws its own cursors, at the price of the phone's own selection and dictation |
| Forms that are filled in inside a PDF, and signatures | Not made | AcroForm fields, PAdES |
| Variable fonts, .otf, .woff2 | The regular weight only; the others are refused with a reason | Reading `gvar`, `CFF`, Brotli |
| HTML in columns that wrap (`flex-flow: column wrap`), `box-decoration-break` | With 28 cases of other renderers' tests in `tests/html/known.json`, each with its reason | |
| First pages that are one drawing | On a phone their words are tiny, because a drawing is only made smaller | A phone layout of its own for them |

## In work with many reports

| | How it is now | What would help |
|---|---|---|
| Size of a script over the connector | 64 KB in one call. Larger libraries come in parts with `texts` and `do = take` | |
| Editing on a server | One document is changed by one engine, one request after the other | |
| Speed over the API | 27 PDFs of 11 pages a second, 17 with a library of 1,800 texts in 7 languages, on one core and without a network (`tools/load-api.mjs`). Not measured on Cloudflare itself | Keeping the last document open between requests |
| Words that differ by a name's grammar | A column for each such condition, such as `gender`. There is no table of cases for names | Forms of a name in the payload |
| Whether a translation is true | Only names, numbers, marks, endings and lengths are looked at | A person |

## Not tried

A real iPhone (only Chrome with a phone's size and touch), a real screen reader, PDFs of more than 1,000 pages.
