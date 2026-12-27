# MCP tools

Made by `docs/make.mjs` from what the server answers to `tools/list`. The protocol describes its tools itself, so there is no OpenAPI for them. For programs that aren't Claude there is [HTTP](HTTP.md).

The server speaks the versions 2024-11-05 to 2025-11-25, over HTTP at `https://<your worker>/<KEY>/mcp`. The program `lilavati-mcp FOLDER` offers the same tools over stdin and stdout, for files in a folder; there every tool takes `file`, and `open` and its neighbors that keep documents on a server are left out.

A usual order: `open`, `help`, then `import` or `write_script`, `picture`, `edit_script`, `check`, `links`.

## documents

The documents in this space, newest first, and which one is open. stops tells of one that doesn't work any more: the line and the reason. templates_page is a link for the owner alone: it puts all of them on the list of templates in the page.

## open

Open a document by name. Makes an empty one if there is none with this name, unless existing is true. Everything after this is about it. With from, a new document begins as a copy: of another document here, or of an example such as drivers, talent, insights, web, website, invoice, paper, slides or board.

| Argument | Type | |
|---|---|---|
| `name` (needed) | string | name of the document |
| `existing` | boolean |  |
| `from` | string | name of a document or an example |

## show

Show a document to the person right here in the chat: its page, how it looks on a phone and on paper, and its script, which they can change there. Use it when they ask to see a document or its script, and after you finished one. You don't see it yourself; picture is for that. Where a chat can't show it, give the links instead.

| Argument | Type | |
|---|---|---|
| `name` | string | name of the document. The open one if left out |
| `view` | `changes`, `page`, `phone`, `paper`, `styles`, `script` | what to begin with. changes if some are waiting, styles to let them choose a look by tapping |

## panel_read

For the view in the chat: a part of a document.

| Argument | Type | |
|---|---|---|
| `name` (needed) | string | name of the document |
| `part` (needed) | `changes`, `page`, `phone`, `paper`, `script` |  |

## panel_save

For the view in the chat: the script that the person changed.

| Argument | Type | |
|---|---|---|
| `name` (needed) | string | name of the document |
| `script` | string |  |
| `style` | string |  |
| `rev` (needed) | integer |  |

## panel_answer

For the view in the chat: the person keeps or drops the waiting changes.

| Argument | Type | |
|---|---|---|
| `name` (needed) | string | name of the document |
| `keep` (needed) | boolean |  |
| `time` (needed) | integer |  |
| `only` | array of integers | numbers of the places to keep, if not all |

## links

Addresses of the open document: edit (script and result side by side), customize (only the settings), look, PDF, web page, and the script as a file.

## history

What happened to the open document: each version with its time, who made it, how much changed and the note that was left. With rev, or from and to: what changed there, line by line. do = keep marks a version, so that it is never thrown away. Give it a label then.

| Argument | Type | |
|---|---|---|
| `rev` | integer |  |
| `from` | integer |  |
| `to` | integer |  |
| `do` | `keep` |  |
| `label` | string |  |

## earlier

Bring back the open document as it was some changes ago, or in version rev. The last 100 are kept. This is a change like any other.

| Argument | Type | |
|---|---|---|
| `back` | integer |  |
| `rev` | integer |  |

## changes

What you changed in the open document and the person hasn't agreed to yet, line by line. Changes to a document that was there before this chat wait like that: the person sees them in the page and here, and everyone else still sees the old one. look, picture and check show the new one.

## keep_changes

Put the waiting changes into the open document. Only after the person has seen what changes and said yes to it in the chat. They can also press Keep in the page or in the view that show brings.

| Argument | Type | |
|---|---|---|
| `said` (needed) | string | what they said, in their words |

## drop_changes

Throw the waiting changes away. The document stays as it was.

## share

Links to the open document for other people. Without do: all there are. do = new makes one that can be cancelled alone and may end by itself. do = cancel takes away one by its id, or with all = true every link of this document, also those of the tool links, which are other ones from then on. Ask the person before cancelling.

| Argument | Type | |
|---|---|---|
| `do` | `list`, `new`, `cancel` |  |
| `may` | `view`, `fill`, `edit` | fill changes only the settings |
| `label` | string | for whom |
| `days` | integer | until it ends. 0 for no end |
| `id` | string |  |
| `all` | boolean |  |

## tables

The owner's private SQL tables, to look after and to work on. They are kept apart from all documents, which get only the answers of queries. Without do: names, columns and numbers of rows. do = put makes or replaces a whole table from CSV with a heading. do = add puts more rows from CSV at its end, columns found by name. do = change runs one INSERT, UPDATE or DELETE and says how many rows it touched. do = undo brings back the rows from before the last put, add or change. To look at rows, use queries with do = try. Before you delete or overwrite rows that you didn't make, say which and how many, and ask.

| Argument | Type | |
|---|---|---|
| `do` | `list`, `put`, `add`, `change`, `undo`, `remove` |  |
| `name` | string | letters, digits and _ |
| `csv` | string |  |
| `sql` | string | for change |

## queries

SQL questions (SQLite, SELECT only) to the owner's tables, each with a name. A document asks one with data("sales", { query = "Sales by month" }) and gets the answer as a table, never the SQL or what is behind it. Everyone with a link to the document can get at the whole answer, so add things up and leave out names of people who aren't shown. do = try shows the first rows. do = set keeps one for the documents in the list, or the open one. Answers follow the tables.

| Argument | Type | |
|---|---|---|
| `do` | `list`, `try`, `set`, `remove` |  |
| `name` | string |  |
| `sql` | string |  |
| `documents` | array of strings | names of documents that may ask it, or "*" for all |

## fonts

Fonts beside sans, serif and mono, for all documents. do = add brings one in from the https address of a .ttf or .woff, such as https://raw.githubusercontent.com/google/fonts/main/ofl/lato/Lato-Regular.ttf, one file for each style. Then page{ font = "Lato" } or font-family in HTML. do = remove takes a family away.

| Argument | Type | |
|---|---|---|
| `do` | `list`, `add`, `remove` |  |
| `url` | string |  |
| `name` | string | the family it will be known by, if not its own name |

## compare

The open document against PDFs that another system made, for moving reports over exactly. Each original is one person: their payload and the old PDF. The person puts them there in the page (Menu > Compare with originals), or a program over HTTP. Without name: how each one stands, compared anew where the script changed, with your changes that still wait. With name: what differs in that one, in words, with places to look for in the script. With page: a picture of that page of the original, to see how it should look. do = payload gives a person's data, to look at or to set it. do = may sets what may differ in all: words as patterns (* is anything, # a digit) in ignore, areas as [page or 0, left, top, width, height] in points, and tolerance in points, 2 as usual.

| Argument | Type | |
|---|---|---|
| `do` | `compare`, `payload`, `may` |  |
| `name` | string | of the person |
| `page` | integer |  |
| `payload` | object or array or string | with do = payload: the data to set, as JSON or as its text |
| `ignore` | array of strings |  |
| `areas` | array of arrays |  |
| `tolerance` | number |  |

## backups

Copies of the whole server: documents, tables, queries, fonts. One is made every night. Without do: all there are, and why the last one failed if it did. do = make makes one now, which is wise before a large change. Only the person can bring one back, in the page: the button Server on the list, then Backups.

| Argument | Type | |
|---|---|---|
| `do` | `list`, `make` |  |

## remove_document

Delete a document for good. Ask the person first.

| Argument | Type | |
|---|---|---|
| `name` (needed) | string | name of the document |

## help

How document scripts are written. Read it once before writing: it has every element and helper in short. With a topic, such as table, chart or paper, it gives all about it, with examples that work.

| Argument | Type | |
|---|---|---|
| `topic` | string | a word of the vocabulary, or several with commas |

## read_script

The Lua script that makes the open document, with its number of lines.

| Argument | Type | |
|---|---|---|
| `from` | integer | first line |
| `to` | integer |  |

## edit_script

Change parts of the script. Each old text must be there exactly once, or give all = true to change it everywhere. Or replace whole lines with from and to, as read_script counts them, or put new ones in with after. Everyone who has the document open sees the result at once. Answers with the mistake and its line, or with what the layout check found.

| Argument | Type | |
|---|---|---|
| `edits` (needed) | array of objects |  |
| `note` | string | for the history: what you change and why, in a few words the person understands |

## write_script

Replace the whole script. For a new document, or when most of it changes.

| Argument | Type | |
|---|---|---|
| `script` (needed) | string |  |
| `note` | string | for the history: what you change and why, in a few words the person understands |

## import

Turn a document of another tool into the script of the open document, all of it at once: Word, Photoshop, SVG from Figma or Illustrator, Excel, Markdown, a Jupyter notebook, LaTeX, a web page or CSV. A .lua is a script of Lilavati and is taken as it is. In designs {name} is a field of the payload, {#list} … {/list} repeats, and {say library part={name} score={score}} takes a text from the narrative library. Much quicker than writing it anew. Then change the script as you like.

| Argument | Type | |
|---|---|---|
| `name` (needed) | string | file name with its ending, such as paper.tex, notes.md, model.ipynb, page.html or sales.csv |
| `text` | string | the whole file; a .docx, .psd or .xlsx as base64 |
| `texts` | string | with Word: the narrative library as CSV, such as part,score,en,lt |
| `note` | string | for the history: what you change and why, in a few words the person understands |

## port

Move a report over from another system until it is the same. Give the old PDFs (three or more people, better eight to twenty), for each the payload as .json of the same name, and the narratives in any form. It draws the shell, brings the fonts, puts the narratives in their places, finds the field behind each text, number, bar and color, makes everyone anew, and says what still differs, where, and what to do. Then work through its list: edit_script, port with do = check, and again until all are the same. Don't tell the person that it is done before check says so. What data can't show, ask the person. Steps: help with topic port. Here the old PDFs and payloads are the originals beside the open document (tool compare), so files is for narratives, fonts and more people. All is kept from call to call.

| Argument | Type | |
|---|---|---|
| `files` | object | content by file name: PDFs and Excel as base64, JSON, CSV and XML as text. Files given before are kept, so more people can follow later |
| `rules` | object | how the narratives are read, as for the tool narrative |
| `do` | `build`, `check` | build, the default, makes the script from all that is known, and writes over changes by hand. check only compares the script as it is now |
| `name` | string | title of the report |
| `note` | string | for the history: what you change and why, in a few words the person understands |

## texts

The narrative library of a document: texts(…) chosen by score and other data. Without do: every text with its conditions, where nothing is said for a score, what isn't translated. do = find tries facts such as { driver: "Goals", score: 8 }. do = todo with to = lt gives only what still needs translating, as CSV with id, note, original and an empty column to fill in; do = take puts that back, or an XLIFF or CSV of a translator. do = check asks what a second reader would: lost names, other numbers, a length that is odd. do = language with to = de adds a language. do = xliff or csv gives a file for translators. do = set changes one cell.

| Argument | Type | |
|---|---|---|
| `do` | `report`, `find`, `todo`, `check`, `csv`, `xliff`, `take`, `set`, `language` |  |
| `name` | string | which texts, if there are several |
| `facts` | object |  |
| `language` | string |  |
| `from` | string | xliff: language of the originals |
| `to` | string | xliff, todo: language to translate into |
| `file` | string | take: the XLIFF or CSV |
| `row` | integer | set: from 0; one more than there are makes a new one |
| `col` | integer | set: from 0 |
| `value` | string |  |
| `remove` | boolean | set: take the row out |

## narrative

Bring over texts that another system keeps, in whatever form: JSON, XML, CSV or Excel, one file or one for each language. Call it with files alone first: it guesses rules, shows every way to a text with an example, and says what is odd. Put the rules right as the person's instructions say, and call again with rules: then the texts stand in the document as texts(…), word for word. A way is keys with / between: {lang}/{driver}/{score}; {driver=title,score=from..to} takes fields of the thing at that place; * is any key, ** any number. More about it: help with topic migrate.

| Argument | Type | |
|---|---|---|
| `files` (needed) | object | content by file name, such as { "en.json": "…", "lt.json": "…" }. Excel as base64 |
| `rules` | object | take: ways, as text or { from, part: "tip" }; skip: ways; values: { score: { low: "1-3" } }; names: { "%FIRST%": "name" }; html, join: true or false; main, lang: a language |
| `library` | string | name of the texts in the document, library as usual |
| `do` | `look`, `put` | put without rules takes the guessed ones |
| `note` | string | for the history: what you change and why, in a few words the person understands |

## tryout

Lay the report out for a few made-up people who together get every text: each score goes through all its bands, in every language. Tells which texts are never said, what breaks on which page, and how many pages it gets. A report with 18 scores has billions of forms, and 5 people show all of its texts. With pairs, each two scores meet in all their bands. Give run to see one of them in the document.

| Argument | Type | |
|---|---|---|
| `pairs` | boolean |  |
| `vary` | array of strings | names of fields in the payload to change; those that look like scores if left out |
| `most` | integer | people at most, 200 as usual |
| `more` | boolean | go on where the last call ended |
| `run` | integer | fill the document with the payload of this run |

## look

What the script made: pages, what each column of the data holds (range, sum, values, empty ones), settings, and each element with the line it comes from, its text, place and size.

## check

What a reader would stumble over on the page, on a phone and on paper: words that overlap, are cut off, tiny or hard to see, and errors.

## customize

Set one of the document's settings, such as its brand color, without touching the rest of the script. Without a value it goes back to what the script says.

| Argument | Type | |
|---|---|---|
| `name` (needed) | string |  |
| `value` | string or number or boolean | what it becomes |
| `note` | string | for the history: what you change and why, in a few words the person understands |

## payload

Fill the document from one JSON value, instead of the script's own sample.

| Argument | Type | |
|---|---|---|
| `value` (needed) | object or array | the JSON value itself |

## picture

See the page as a picture, the way a reader does. Look at it after you made or changed something, also with view = phone: it shows what the check can't tell, such as balance, empty space and colors.

| Argument | Type | |
|---|---|---|
| `view` | `page`, `all`, `phone`, `pdf` | page is the default. all shows up to 12 pages side by side |
| `page` | integer | from 1 |
| `top` | integer | where to begin on a tall page, in pixels |

## styles

How the whole report looks, by one name: letters, headings, cards, tables, paper and chart colors. Without style: a picture of this document in all styles side by side, and what each is for. Use it when a new report is done, or when the person wants another look: name two or three that suit it, and let them choose. They see the same choice with show, view = styles. With style: takes that one. The words, the data and a brand color stay as they are.

| Argument | Type | |
|---|---|---|
| `style` | string | the one to take |
| `only` | array of strings | compare only these, larger |
| `page` | integer | which page to show, from 1 |
| `note` | string | for the history: what you change and why, in a few words the person understands |
