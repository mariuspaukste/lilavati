# The Lilavati document format

There are two kinds of `.lua` files.

**Scripts** say what is on the pages, from top to bottom: `heading("Sales")`, `chart{ "sales", x = "month", y = "amount" }`. This is what the page and Claude write. A script is kept exactly as it was typed. [WORDS.md](WORDS.md) has all it can say. It runs without files, network or clock (`today()` is given to it), stops after a fixed number of steps, and always gives the same document for the same payload. Four things come from outside:

| | Read as | Comes from |
|---|---|---|
| Payload | `payload.customer.name` | The program that fills it. `sample{ … }` stands in until then |
| Customized values | `setting.color`, slots | One line `customized{ … }` in the script itself, see [FORM.md](FORM.md) |
| Inputs and filters | `input.region` | Whoever looks at it. Never saved |
| Language | `lang` | The payload, an input, or the reader's browser |

**Plain documents** are what the rest of this page is about: every element with its place, as arranging by hand makes them, and as a script's result can be saved.

## Plain documents

A plain document is one value, a table of named parts. The three file forms write the same value: Lua (`return { ... }`), JSON, and the packed `.lila`.

```lua
return {
  lilavati = 2,                      -- the oldest format version that can read this
  title = "Report",
  lang = "payload.language or en",    -- a language, or where to find it
  languages = { { code = "lt", short = "YYYY.MM.DD" } },  -- only what differs
  page = { w = 794, h = 1123, count = 2, flow = "pages" },
  payload = { customer = { name = "Rasa" } },
  data = { { name = "sales", cols = {"region", "amount"}, rows = { {"North", 12} } } },
  filters = { region = "North" },
  settings = { { name = "color", label = "Main color", type = "color", value = "#257de0" } },
  components = { { name = "Card", w = 200, h = 80, settings = {}, nodes = {} } },
  nodes = { { id = 1, kind = "text", x = 40, y = 40, w = 300, text = "{{ sum(sales.amount) }}" } },
  pictures = { p1f3a9 = "data:image/png;base64,..." },
}
```

`lilavati schema` prints every property as JSON Schema.

## Languages

Everything about a language is configuration: [`languages.json`](../crates/core/languages.json) holds names of months and days, the usual dates, signs in numbers, currencies, plural rules, the alphabet and the few words that Lilavati writes itself. A document changes any part of it, or adds a language, in `languages`. An entry has a `code` and what differs. A new language takes the rest from the one named by `like`, or from English.

`lang` lists codes and places to look, with `or` between them. The first that names a known language is used. Places are `payload.…`, `input.…` and `setting.…`.

## Rules for writers

- `nodes` is in paint order, back to front. An element is known by its `id`, which never changes. Tables, settings and components are known by `name`.
- Leave out a property that has its default value.
- Leave out `h` of elements whose height follows from what they hold: text, drawn HTML, repeated components, and drawings that return a height.
- A picture longer than 200 characters goes to `pictures`, under a name made from its content, and `pic:<name>` stands where it was. A file with pictures says `lilavati = 3`.
- Keep parts, properties, values and kinds you don't know, and write them back.
- A table with `lua` has no rows; they are computed. A table with a relative `url` has none either; they are in that file, beside the document.

## Rules for readers

- Refuse a file whose `lilavati` is higher than you know. Its meaning has changed.
- Otherwise open what you can. An unknown property is set aside, an unknown kind becomes an empty box with the same place and size, and both are named to the person.
- A value of nothing (`nil`, `null`) is the same as a missing one.
- A saved Lua file is plain data: tables, text, numbers, `true` and `false`. Read it without running it. Only other Lua files need an interpreter, without any access and with limits on time and memory.
- A document may name files beside it, never outside its folder.

## Changing the format

A new property or kind needs no new version, because older programs keep it. Raise the version only when something old gets a new meaning, or older programs would lose something. Then convert old files on opening, and add an old file to the tests. Never change a default without that: files rely on it by leaving it out.

## Merging

Changes are compared with the common ancestor, part by part. Lists whose items have an `id` or a `name` are matched by it, so order and position in the file don't matter. If both sides add an element under the same number, both stay, and the second gets a new number. Rows and lines of code are merged when the changed stretches don't touch. If both sides changed the same thing, ours stays and the place is reported.

## The packed form

The layout is described at the top of [`pack.rs`](../crates/core/src/pack.rs). It starts with `LILA` and a version byte, and ends with a CRC-32 of everything before it.
