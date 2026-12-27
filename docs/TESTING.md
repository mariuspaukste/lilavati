# Tests

```sh
node tests/all.mjs               # all that this computer can run, with a scoreboard
node tests/all.mjs editor pdf    # only these
node tests/all.mjs --fast        # without what takes minutes
```

Every push runs all of them on GitHub. Only what passed gets to the page and to the server.

| Part | What is held against what |
|---|---|
| `engine` | Unit tests in Rust. Among them the 19,346 cases of Unicode's line breaking, JSONTestSuite, CommonMark, PNG files, the examples of FIPS 180-4 and 197, every example of the guide, and reports for hundreds of made-up people whose page ends have to keep to the rules |
| `names` in `engine` | Names, their places and values, 14 common mistakes that have to be mended to a script without mistakes. All examples of the guide and of the page must have no hints, and make the same script when tidied twice |
| `html` | Pages of HTML drawn here and by Chrome: each word has to stand within 1.5 pixels. The cases come from the CSS specifications and WeasyPrint. `tests/html/known.json` lists where another result is meant, with the reason |
| `pdf` | Every example as a PDF, read by qpdf, poppler, pikepdf and veraPDF: PDF/A, PDF/UA, letters that can be copied, tags, and a picture against our own drawing |
| `langs` | Names, dates, numbers and plurals of 62 languages beside the Unicode data in Node |
| `shape` | Words in the scripts of India and Thai, laid over what Chrome draws with the same font |
| `compare` | The PDF comparer, with changes made on purpose |
| `moved` | Whole reports of other systems, made anew here and held against the old PDFs ([MIGRATE.md](MIGRATE.md)) |
| `editor` `form` `home` `texts` `fonts` `charts` | The page in Chrome, with clicks and keys, also at the size of a phone |
| `originals` | Old PDFs of three systems dropped into the page, compared, shown on top of each other, and a list of people made into PDFs |
| `iphone` | The same on iPhones of four sizes, with a keyboard that covers half of the page as Safari's does. Chrome plays the phone; no real one is asked |
| `spec` | The [specifications](../spec/README.md) against the code: every rule has a test, every file a module, no module uses one that it may not |
| `styles` | A style tried and chosen by tapping and by Claude; and what makes building a report with Claude quick: all slips at once, numbers typed by hand, all pages in one picture |
| `backup` `health` `copies` | Backups with every step made to fail once, a year of nights, damaged files; documents that stopped; both on the page |
| `port` | Reports learned from four people and tried on others: as many the same as `tests/port.json` says or more. On a server from the originals. Old PDFs as SVG in Chrome beside poppler |
| `names` | Every name that a program uses is given by somebody, read with the parser inside Node |
| `canvas` | Arranging by hand: adding, dragging, typing, panel, dialogs, two fingers |
| `mcp` `api` `app` | What Claude and programs talk to. The API is held against its own OpenAPI description: an operation that isn't tested is a fault |
| `together` `server` `private` `login` | Several people at once, documents of a server, who may see what, signing in |

## When you change something

- **A fault** gets a test first, which fails, and then the repair.
- **A layout rule** needs a source: a paragraph of a specification, or what Chrome does in `html`.
- **A test that fails now and then** is a fault too. Find out why. The last one turned out to be a dialog that moved under the pointer while its pictures loaded.
- **Test the test** of a new module: `node tests/mutate.mjs worker/health.js -- node tests/health.mjs native` puts small faults into it and lists those that nobody noticed.
- **Never change what is expected** to make a test pass, unless the expectation was wrong. Then say in the commit why.
- **A report that someone moved over** goes into `tests/migrate/NAME` with its payloads and old PDFs: `plan.json` is all that the test needs.

`tests/all.mjs` leaves out the parts that need the engine as WebAssembly unless `dist/lilavati.wasm` is there, and says so. `tests/api.mjs`, `tests/mcp.mjs`, `tests/server.mjs` and `worker/local.mjs` also take `native` instead of a file: then the engine of `cargo build --examples` answers.

`ROUNDS=1500 cargo test --release --test compare` reads some twelve thousand damaged PDFs.
