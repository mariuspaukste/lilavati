# Start here

## How a script works {start}
A document is one Lua script. It runs from top to bottom, and each call puts something on the page below the last one. Heights, page breaks, the phone layout, the PDF and the web page follow by themselves. Don't place things by hand unless you must.

An element takes its options in `{ }`, and the first value may stand without its name: `text("Hello", { bold = true })` is the same as `text{ text = "Hello", bold = true }`. Colors are written `"#1d7a66"`. Loops, `if` and functions work as in any Lua.
```lua
local color = setting("color", "#1d7a66", { label = "Brand color", group = "Branding" })
theme{ accent = color }
heading("Sales")
text("In all **" .. money(sum(sales.amount), "EUR", 0) .. "**.")
row{ kpi("Cities", #unique(sales.city)), kpi("Best", top(rows(sales), 1, "amount")[1].city) }
chart{ "sales", x = "city", y = "amount" }
```

## Short ways to write {short}
The language is Lua 5.4. These come on top of it, as in Luau, because people expect them:

`n += 1`, and in the same way `-=`, `*=`, `/=`, `//=`, `%=`, `^=` and `..=`. `continue` goes on with the next turn of a loop. `if a then b else c` can stand where a value is wanted, and then has no `end`. Between backticks, `{ }` puts in a value: the text is made once, when the script runs, while `{{ }}` in a text is worked out again when a reader filters. `!=` is the same as `~=`.
```lua
local total = 0
for i, r in ipairs(rows(sales)) do
  if r.orders < 70 then continue end
  total += r.amount
end
heading(`{money(total, "EUR", 0)} from large months`, { size = if total > 100000 then 24 else 18 })
```

## Tables of the examples {samples}
The examples in this guide use these tables. When you put an example into your document, the tables it needs come along.
```lua
data("sales", [[
city,month,amount,orders
Vilnius,2026-10,18400,212
Vilnius,2026-11,21950,248
Vilnius,2026-12,26300,291
Kaunas,2026-10,12100,160
Kaunas,2026-11,12850,171
Kaunas,2026-12,15400,195
Alytus,2026-10,4100,61
Alytus,2026-11,4650,66
Alytus,2026-12,5200,74
]])
data("people", [[
name,team,score,performance,potential,trend
Rasa,Care,63,67,79,53 56 58 63
Tomas,Finance,61,39,62,55 60 58 61
Ieva,Care,69,86,45,67 68 69 69
Jonas,Sales,47,58,28,56 53 50 47
Lina,Sales,65,30,14,51 52 62 65
Marius,Finance,73,78,84,63 68 73 73
]])
data("plan", [[
region,city,team,q1,q2,q3
North,Vilnius,Sales,120,130,125
North,Vilnius,Service,80,85,90
North,Kaunas,Sales,60,64,70
South,Alytus,Sales,30,28,31
South,Alytus,Service,22,20,25
]])
```

## Live words in texts {live}
Text, HTML and titles may hold Lua. `{{ value }}` puts a value in, and is worked out again when a reader filters or changes an input. `{% for … do %} … {% end %}` and `{% if … then %} … {% else %} … {% end %}` repeat and choose. They see every variable of the script. Lua's own `..` is worked out once, when the script runs.
```lua
text("{{ #unique(sales.city) }} cities sold for {{ money(sum(sales.amount), 'EUR', 0) }}.")
text([[{% for i, r in ipairs(top(rows(sales), 2, "amount")) do %}
{{ i }}. **{{ r.city }}**: {{ fmt(r.amount) }} in {{ r.month }}
{% end %}]])
```

# Page and look

## page
> page{ size = "A4", title = "|" }
Size, margins and language of the document. Put it near the top, because it decides how numbers and dates after it are written.
- `size` ("A4" | "A4 landscape" | "Letter" | "screen" | "web" | "square") Or give `w` and `h` in pixels. `screen` is for dashboards, `web` for websites.
- `margin` (number) Space around everything. 56 on paper. `{ 68, 76, 68, 76 }` is above, right, below and left.
- `gap` (number) Space between elements.
- `title` (text) Name of the document, for the window and the PDF.
- `color` (color) Background.
- `font` (font) Letters of everything that doesn't say its own: `sans`, `serif`, `mono`, or one that was brought in under Fonts in the menu, by the tool `fonts`, or by `PUT /api/fonts/Lato`.
- `like` ("own" | "browser" | "office") Whose lines and page ends to follow, for a report that is moved over and has to come out the same. `browser` is for PDFs that Chrome printed, `office` for those of Word and LibreOffice.
- `kerning` (flag) Pairs of letters such as To stand closer, as the font says. `false` for documents that have to look like those of a system without it.
- `flow` ("pages" | "taller" | "off") What happens when it is full: new pages, one tall page as on a website, or nothing.
- `lang` ("en" | "en-US" | "lt" | "lv" | "et" | "pl" | "de" | "fr" | "es" | "it" | "pt" | "nl" | "sv" | "nb" | "da" | "fi" | "cs" | "uk" | "ru") Language of numbers, dates and sorting. `lang = "payload.language or en"` follows the reader.
- `langs` (list) Languages the document has, the first one being the usual. See `words`.
- `columns` (number) Columns of text on a page, see `notes`.
- `apart` (number) Space between them.
- `snug` (flag) If only a few lines would be left for the last page, the spaces between things become up to 40 % smaller, so that it isn't needed. Letters stay as large as they are.
- `numbers` (flag) Numbers in front of headings: 1, 1.1, 2.
- `single` (flag) Show one page at a time, as in a website with pages.
- `w` (number) Width in pixels, instead of a size.
- `h` (number) Height in pixels.

## theme
> theme{ accent = "|" }
Colors and letters of everything after it. Usually fed by a `setting`, so that others can change the brand.
- `accent` (color) Charts, bars, links and menus.
- `color` (color) Words.
- `soft` (color) Notes and other quiet words.
- `size` (number) Size of ordinary text.
- `leading` (number) Distance of its lines, such as 1.4.
- `font` ("sans" | "serif" | "mono") Letters.
- `colors` (list) Colors of chart series, in order. Without it they are made from the accent.
```lua
theme{ accent = "#7a3e65", font = "serif" }
heading("In another voice", { level = 2 })
chart{ "sales", x = "month", y = "amount", by = "city", type = "stacked", h = 200 }
```

## style
> style("|classic")
How the whole document looks, by one name: letters, headings, cards, tables, paper and the colors of charts. Put it at the top. The names are `clean`, `classic`, `editorial`, `bold`, `calm`, `formal`, `compact`, `sharp` and `night`. `accent` is your brand color.
- `accent` (color) your brand color. The others follow it
- `page` (color) the paper
- `font` (font) all letters
- `size` (number) of ordinary words
- `gap` (number) between elements
- `head` (table) headings: `font`, `color`, `size` as a factor, `under`, `over` and `bar`
- `card` (table) cards: `fill`, `stroke`, `radius`, `pad`
- `table` (table) tables: `head_fill`, `zebra`, `size`
```lua
style("formal", { accent = "#7a1f3d" })
heading("Annual results")
row{ kpi("Revenue", "4.2 M"), kpi("Margin", "18 %") }
table{ "sales", cols = { "city", "amount" }, total = true }
```

## newpage
> newpage()|
Goes on with a new page. `newpage("right")` goes on with one that is on the right in a book, and `"left"` on the left.

## space
> space(|20)
Empty space of so many pixels. It is dropped where a page ends.

## footer
> footer("Page {page} of {pages}|")
Small words at the bottom of every page. `{page}` and `{pages}` are numbers of pages.
With `from = 2` it begins on the second page, below a cover for instance. `html` takes HTML instead of words, and `y` and `x` move it.
+ writing

## header
> header("|")
The same at the top of every page.
+ writing

## watermark
> watermark("DRAFT|")
Large pale words across every page, above everything so that no card hides them.
- `color` (color) Gray unless you say otherwise.
- `opacity` (number) How strong, 0.16 as usual.
- `size` (number) Height of the letters. They fill the page if you leave it out.
- `angle` (number) Degrees, from corner to corner if you leave it out.
```lua
sample{ final = false }
watermark("SAMPLE", { color = "#c5352b", show = "not payload.final" })
```

## pdf
> pdf{ | }
What the PDF says about itself, who may open it, and files that travel inside it.
- `author` (text) Who wrote it.
- `subject` (text) What it is about.
- `keywords` (list) Words to find it by.
- `title` (text) The same as in `page`.
- `password` (text) The file opens only with it. Take it from the payload, so that each reader has another: `password = payload.code`. AES with 256 bits, which all readers since 2010 know. Someone who has the script or the payload can read the password there.
- `print` (flag) `false` asks readers not to print it.
- `copy` (flag) `false` asks readers not to copy words from it. Reading aloud always works.
- `attach` (table) Files by name: words, or a table that becomes JSON.
A file with a password or such a request can't be an archive file (PDF/A). With files inside it is PDF/A-3, otherwise PDF/A-2.
```lua
sample{ code = "elm-and-oak", scores = { calm = 7 } }
pdf{ author = "Birch & Vale", subject = "Assessment", password = payload.code, attach = { ["answers.json"] = payload } }
text("For one reader only.")
```

## contents
> contents("|")
A list of the headings that come after it, with links and page numbers.
- `title` (text) Words above the list.
- `levels` (number) How deep: 2 takes large headings and their parts.
- `numbers` (flag) `false` leaves out the page numbers.
- `size` (number) Size of the words.
- `gap` (number) Space between the lines.
```lua
contents("What is inside")
heading("First part", { level = 2 })
text("Words.")
heading("Second part", { level = 2 })
text("More words.")
```

## Where pages end {paper}
Pages fill by themselves by the usual rules. A heading stays with what follows. At least two lines of a text and two rows of a table stand on each side. Headings of a table come again. Rows with a merged cell stay together if they can, a sum is never alone, and space is dropped at the end of a page. Any element, card, row, column or component can say more. When not everything is possible, the number of lines is given up first, then `keep`, then `stick`.

The rules hold for each paragraph of a text, also when several stand in one `text`. A line that ends in a colon and a line all in bold stay with what follows. What has `on = "screen"` takes no room on paper. For reports of many lengths, `page{ snug = true }` saves a last page with only a few lines.

In `html` the same rules are written in CSS: `break-before`, `break-after`, `break-inside`, `orphans`, `widows`. A non-breaking space (`\u{a0}`) keeps two words on one line.
- `stick` (flag) Stays on one page with what follows. Word calls it "keep with next". `false` lets a heading go.
- `keep` (flag) Isn't divided if it fits on a page: "keep lines together". `false` lets a column or a small table be divided.
- `newpage` (flag) Begins a page. `"left"` and `"right"` choose the side of a book.
- `after` (flag) What comes next begins a page.
```lua
text("**Before you come**", { stick = true })
card{ keep = true, text("This box is never divided between two pages, and the line above it stays with it.") }
```

# Words

## heading
> heading("|")
A title. The first one is the large title of the document, others are parts of it, and they become bookmarks of the PDF.
- `level` (number) 1, 2 or 3. Without it, the first heading is 1 and others are 2.
+ writing, anywhere, paper
```lua
heading("A large title", { level = 1 })
heading("A part of it", { level = 2 })
heading("A smaller part", { level = 3 })
```

## text
> text("|")
Words, with simple marks: `**bold**`, `*italic*`, `[a link](https://example.com)`, `[to page 2](#2)`, `[colored]{#c5352b}`, and lists whose lines begin with `- ` or `1. `. A backslash before `*`, `[`, `` ` `` or `$` keeps the sign itself.
- `orphans` (number) Least lines before the end of a page. 2 unless you say otherwise.
- `widows` (number) Least lines on the next page.
- `indent` (number) How far the words of a list stand from the left. The sign stands at the edge.
- `wrap` ("pretty" | "balance" | "plain") How lines are chosen. `pretty` leaves no short word alone on the last line, `balance` makes all lines about as wide, as headings do. Neither adds a line.
+ writing, anywhere, paper
```lua
text("Some **bold** and *italic* words, [a link](https://example.com) and [a color]{#c5352b}.\n- First\n- Second")
```

## note
> note("|")
Small gray words, for what explains the thing above.
+ writing, anywhere, paper
```lua
text("41 days")
note("On average, from the first letter to the first day.")
```

## Options of words {writing}
What `text`, `heading`, `note`, `footer` and `header` have in common.
- `size` (number) Height of the letters.
- `bold` (flag) Heavy letters.
- `italic` (flag) Slanted letters.
- `color` (color) Color of the letters.
- `align` ("left" | "center" | "right" | "justify") Side the lines begin on.
- `font` (font) `sans`, `serif`, `mono`, or the name of one that was brought in, such as "Lato".
- `leading` (number) Distance of lines, such as 1.4.

## Options of any element {anywhere}
Every element takes these, besides its own.
- `w` (number) Width in pixels, instead of all there is.
- `place` ("left" | "center" | "right") Where a narrow one stands.
- `link` (text) What a tap opens: `"https://…"`, `"#2"` for page 2, or `"input.tab=costs"` to set an input.
- `on` ("screen" | "paper") Only there.
- `show` (text) A Lua condition as text. The element is there while it holds, such as `"input.more"`.
```lua
box{ h = 26, w = 180, place = "center", radius = 13, color = "#e08a3c" }
text("[Only on a screen]{#667085}", { on = "screen", align = "center" })
```

# Side by side and in boxes

## row
> row{\n  |\n}
Elements side by side. On a phone they go below each other, or in pairs when they are small.
- `widths` (list) Shares of the width: `{ 2, 1 }` makes the first twice as wide.
- `gap` (number) Space between them.
- `align` ("top" | "center" | "bottom") How shorter ones stand beside a taller one.
+ paper
```lua
row{
  chart{ "sales", x = "city", y = "amount", h = 170 },
  column{ text("**Vilnius leads.**"), note("It sells more than the others together.") },
  widths = { 3, 2 }, align = "center",
}
```

## column
> column{\n  |\n}
Elements below each other, for use inside a row. It stays on one page if it can.
- `gap` (number) Space between them.
+ paper

## card
> card{\n  |\n}
A box around what is in it.
- `fill` (color) Background.
- `stroke` (color) Line around it.
- `pad` (number) Space inside. 16 unless you say otherwise.
- `radius` (number) How round the corners are.
- `gap` (number) Space between the elements in it.
- `shadow` (number) How far a soft shadow reaches.
- `link` (text) What a tap opens.
- `w` (number) Width in pixels.
+ paper
```lua
row{
  card{ text("**Plain**"), text("With words below") },
  card{ text("**With a line**"), text("And round corners"), fill = "#ffffff", stroke = "#d9dee8", radius = 14 },
}
```

# Numbers and tables

## kpi
> kpi("|", "")
A card with one number: its name, the value, and what stands below. A third text is a small line; options show how it went.
- `change` (number) 0.12 shows an arrow and 12 %.
- `note` (text) What the change is measured against.
- `better` ("up" | "down") Which way is good, for green and red.
- `trend` (list) Numbers for a small line.
- `fill` (color) Background.
```lua
row{
  kpi("Sales", money(sum(sales.amount), "EUR", 0), "in three months"),
  kpi("Orders", "1 478", { change = 0.12, note = "than last year", trend = { 8, 9, 7, 11, 12 } }),
  kpi("Returns", "34", { change = -0.08, note = "than last year", better = "down" }),
}
```

## table
> table{ "|" }
Rows of a data table. Words too long for a cell go on in another line, columns share the width so that the table gets as short as it can, and a tap on a heading sorts.

`cell` is Lua for each cell, with `value`, `col` and `row` at hand. It returns text, or `{ text =, color =, fill =, bold =, align =, bar = 0..1, trend = "4 6 5", cols = 2, rows = 2 }`. `bar` draws a bar behind the number, `trend` a small line, and `cols` and `rows` make the cell cover more.
- `cols` (list) Columns to show, in this order.
- `heads` (list) Their names above the table.
- `total` (flag) Sums of the number columns at the bottom.
- `cell` (text) Lua for each cell, see above.
- `merge` (column) One cell for equal values below each other. A name, a list of names, or `true` for every column of words.
- `groups` (list) Names above the headings: `{ "", { "2026", 3 } }` puts one over three columns.
- `borders` (flag) Lines around every cell.
- `head_fill` (color) behind the headings
- `zebra` (color) behind every second row
- `wrap` (flag) `false` cuts long words with … instead of going on below.
- `sort` (flag) `false` keeps the order when someone taps a heading.
- `repeat_head` (flag) `false` shows the headings only once, not on every page.
- `size` (number) Height of the letters.
- `h` (number) Least height.
+ anywhere, paper
```lua
table{ "sales", heads = { "City", "Month", "Sold", "Orders" }, total = true }
```
```lua
table{ "plan", merge = { "region", "city" }, groups = { "", "", "", { "2026", 3 } }, borders = true, total = true }
```
```lua
table{ "people", cols = { "name", "score", "trend" }, heads = { "Name", "Score", "Last four rounds" }, cell = [[
  if col == "score" then return { bar = value / 100, bold = value >= 65 } end
  if col == "trend" then return { trend = value } end ]] }
```

## chart
> chart{ "|", x = "", y = "" }
Draws a data table. Months and days such as `2026-03` come in order with short names. A tap on a bar filters everything else that has the same column.
- `x` (column) What goes along the bottom.
- `y` (column) The number. A list of columns makes a series of each.
- `type` ("bar" | "hbar" | "stacked" | "line" | "area" | "pie" | "radar" | "scatter") Kind of chart.
- `by` (column) Splits the numbers into series.
- `agg` ("sum" | "avg" | "count" | "min" | "max") How rows with the same `x` go together.
- `sort` ("none" | "value" | "label") Order of the bars.
- `limit` (number) Only the first so many.
- `goal` (number) A dashed line.
- `unit` (text) Comes after each number, such as `" €"`.
- `title` (text) Words above it.
- `names` (list) Names of the series.
- `colors` (list) Colors of the series.
- `top` (number) End of the scale, instead of what fits.
- `size` (number) Height of the letters.
- `h` (number) Height.
+ anywhere, paper
```lua
chart{ "sales", x = "month", y = "amount", by = "city", type = "stacked", title = "By month", h = 220 }
```
```lua
row{
  chart{ "sales", x = "city", y = "amount", type = "hbar", sort = "value", h = 180 },
  chart{ "sales", x = "city", y = "orders", type = "pie", h = 180 },
}
```
```lua
chart{ "sales", x = "month", y = "orders", by = "city", type = "line", goal = 200, h = 200 }
```

## spread
> spread{ "|", x = "", bins = 10 }
How many got which score.
- `x` (column) The scores.
- `bins` (number) How many bars.
- `min` (number) Beginning of the scale.
- `max` (number) End of it.
- `mark` (number) A line, such as the score to pass.
- `name` (text) Name of that line.
- `title` (text) Words above it.
- `h` (number) Height.
- `color` (color) Color of the bars.
```lua
spread{ "people", x = "score", bins = 6, min = 40, max = 80, mark = 60, name = "Pass", h = 170 }
```

## funnel
> funnel{ { "|", 100 }, { "", 40 } }
Steps from many to few, with the share that got from one to the next.
- `color` (color) Color of the steps.
```lua
funnel{ { "Invited", 260 }, { "Interviewed", 41 }, { "Offered", 9 } }
```

## waterfall
> waterfall{ { "|", 100 }, { "More", 40 }, { "Less", -15 }, { "Now", total = true } }
What steps made of a number.
- `unit` (text) Comes after each number.
- `digits` (number) Decimals.
- `up` (color) Color of steps up.
- `down` (color) Color of steps down.
- `color` (color) Color of the first and the total.
- `h` (number) Height.
```lua
waterfall{ { "2025", 120 }, { "New", 45 }, { "Left", -18 }, { "2026", total = true }, h = 200 }
```

## treemap
> treemap{ "|", name = "", value = "" }
Parts of a whole, each as large as its number.
- `name` (column) Name of each part.
- `value` (column) Its number.
- `limit` (number) The smallest go together after so many.
- `unit` (text) Comes after each number.
- `digits` (number) Decimals.
- `h` (number) Height.
- `color` (color) Darkest color.
```lua
treemap{ "sales", name = "city", value = "amount", h = 180 }
```

## facts
> facts("|", { by = "", value = "" })
Finds what stands out, for sentences and numbers. It draws nothing. It gives `best` and `worst` (each with `name`, `value`, `share`), `first`, `last`, `total`, `average`, `change` (last against the one before), `since_first` and `items`.
- `by` (column) What to compare.
- `value` (column) The number.
- `agg` ("sum" | "avg") How rows go together.
```lua
local f = facts("sales", { by = "city", value = "amount" })
text("**" .. f.best.name .. "** made " .. fmt(f.best.share * 100, 0) .. " % of all sales. **" .. f.worst.name .. "** made the least.")
```

# People and scores

## scales
> scales{ { name = "|", value = 7 }, { name = "", value = 5 }, norm = { 4, 7 } }
Scores below each other, against where most people are. Each row has `name` and `value`, and may have `note`, `target` (what is asked for), `other` (a second score) and `color`. With `left` and `right` instead of a name, it is a profile between two poles.
- `rows` (list) The rows, when they come from a program.
- `data` (table) Or a data table with these columns.
- `min` (number) Beginning of the scale. 1 unless you say otherwise.
- `max` (number) End of it. 10 unless you say otherwise.
- `norm` (list) From and to of the band where most people are.
- `ends` (list) Names of low, middle and high.
- `other` (text) Name of the second score.
- `unit` (text) Comes after each number.
- `color` (color) Color of the dots.
```lua
scales{
  { name = "Listening", note = "a strength", value = 8, target = 7 },
  { name = "Deciding", value = 4, target = 7, color = "#c26a2d" },
  norm = { 4, 7 },
}
```
```lua
scales{
  { left = "Reserved", right = "Outgoing", value = 6 },
  { left = "Likes the known", right = "Looks for the new", value = 3 },
  norm = { 4, 7 },
}
```

## gauge
> gauge{ |70, unit = " %", bands = { { to = 40, label = "Low" }, { to = 70, label = "Fair" }, { to = 100, label = "High" } } }
One number on a half circle.
- `min` (number) Beginning of the scale.
- `max` (number) End of it.
- `unit` (text) Comes after the number.
- `label` (text) Words below the number.
- `bands` (list) Parts of the scale with their names.
- `color` (color) Color of the part it is in.
- `r` (number) Size of the half circle.
+ anywhere
```lua
gauge{ 78, unit = " %", bands = { { to = 40, label = "Low" }, { to = 70, label = "Fair" }, { to = 100, label = "High" } }, w = 260, place = "center" }
```

## bell
> bell(|72, { group = "Everyone" })
Where a percentile lies among all others.
- `label` (text) Name above the line.
- `group` (text) Who the others are.
- `h` (number) Height.
- `color` (color) Color of the part below.
+ anywhere
```lua
bell(72, { label = "Ieva", group = "1200 managers", w = 360, place = "center" })
```

## heatmap
> heatmap{ "|", x = "", y = "", value = "" }
Averages in a field of colors, light for low and dark for high.
- `x` (column) Goes along the top.
- `y` (column) Goes down the side.
- `value` (column) The number.
- `low` (color) Color of the least.
- `mid` (color) Color of the middle.
- `high` (color) Color of the most.
- `min` (number) What counts as the least.
- `max` (number) What counts as the most.
- `digits` (number) Decimals.
- `row_h` (number) Height of a row.
```lua
heatmap{ "sales", x = "month", y = "city", value = "orders" }
```

## grid
> grid{ "|", x = "", y = "", label = "name" }
Places people in a nine-box grid, or in four boxes.
- `x` (column) Number that goes to the right.
- `y` (column) Number that goes up.
- `label` (column) Name beside each dot.
- `names` (list) Names of the boxes from the bottom left. Nine of them, or four for a grid of four.
- `n` (number) Boxes on each side.
- `min` (number) Beginning of both scales.
- `max` (number) End of both.
- `xname` (text) Words below.
- `yname` (text) Words at the side.
- `h` (number) Height.
- `color` (color) Color of the dots and boxes.
```lua
grid{ "people", x = "performance", y = "potential", xname = "Performance now", yname = "Potential", h = 300,
  names = { "Find the reason", "Steady", "Expert", "Support", "Core", "Strong", "New in the role", "Growing", "Ready for more" } }
```

# Pictures, drawings and the web

## image
> image("|", { h = 60 })
A picture from `https://` or as `data:`.
- `h` (number) Height.
+ anywhere, paper

## video
> video("https://|")
A video from YouTube, Vimeo or an address ending in .mp4. On paper it is a link.
- `title` (text) Words on paper.
+ anywhere

## line
> line()|
A thin line from side to side.
- `color` (color) Its color.
```lua
text("Above")
line()
text("Below")
```

## box
> box{ h = |40 }
A plain rectangle.
- `h` (number) Height.
- `color` (color) Its color.
- `radius` (number) How round the corners are.
+ anywhere, paper
```lua
box{ h = 10, color = "#e08a3c", radius = 5 }
```

## html
> html([[\n<p>|</p>\n]])
Everyday HTML and CSS. It is drawn, so it looks the same on a screen and in the PDF, where its words can be selected. The rows of a `<thead>` come again on each page. With a `<script>` it runs as a web page instead, like `web`.
- `h` (number) A fixed height.
- `paper` (text) Other HTML for the PDF.
+ anywhere, paper
```lua
html[[<style>.tile { padding: 14px; border-radius: 10px; background: #eef3f8 }</style>
<div style="display:flex;gap:12px">
{% for _, r in ipairs(top(rows(sales), 3, "amount")) do %}<div class="tile"><b>{{ r.city }}</b><br>{{ fmt(r.amount) }}</div>{% end %}
</div>]]
```

## web
> web[[\n<style>\n  |\n</style>\n<div>\n</div>\n]]
A real web page inside the document, with everything browsers can do: grid, variables, gradients, `@media`, animations, fonts, SVG, canvas and modules. It is as tall as its content, and its styles are kept apart from the rest. In a PDF it becomes a picture. If all it shows is one SVG drawing, that goes into the PDF as it is, sharp and with words to select.

`<script src="d3"></script>` brings the library D3, for drawings of your own kind: `d3.select("svg").selectAll("circle").data({{ json(rows(sales)) }})`. `lila.still(node)` says which SVG or canvas to print. A PDF that is made by the server and not on the page has no browser, and says so in its place.

`{{ raw(html) }}` puts in tags, and `{{ json(sales) }}` hands data to JavaScript. In its scripts, `lila.set("region", "North")` sets an input of the document and `lila.on(inputs => …)` hears changes. One `web` with `page{ size = "web", margin = 0 }` makes a whole website.
- `h` (number) A fixed height.
- `paper` (text) Simpler HTML for the PDF, with words that can be selected.
+ anywhere

## svg
> svg([[<svg viewBox="0 0 200 40">\n  |\n</svg>]])
A drawing of your own as SVG, with values in it from data, settings and the payload: `{{ }}` stands for any value, also inside attributes, and `{% for %}` repeats. It stays sharp at any size, on screen and in the PDF. Shapes, words, gradients, styles, copies with `use` and simple clips are drawn as they are. What only a browser can draw, such as filters and masks, goes into the PDF as a picture that the page takes of it. Make a `component` of a drawing to use it with other values.
- `w` (number) How wide it is. Otherwise as wide as the place it stands in, or as its own `width` says.
```lua
component("Thermometer", { value = 0.5, label = "" }, function(p)
  return svg([[<svg viewBox="0 0 220 44"><defs><linearGradient id="heat"><stop offset="0" stop-color="#2f7fc1"/><stop offset="1" stop-color="#d9483b"/></linearGradient></defs>
    <rect y="22" width="220" height="16" rx="8" fill="#e8ebf1"/>
    <rect y="22" width="{{ 16 + p.value * 204 }}" height="16" rx="8" fill="url(#heat)"/>
    <text y="13" font-size="12" fill="#333333">{{ p.label }}</text>
    <text x="220" y="13" font-size="12" font-weight="bold" text-anchor="end">{{ fmt(p.value * 100) }} %</text></svg>]])
end)
row{ Thermometer{ label = "Vilnius", value = 0.8 }, Thermometer{ label = "Alytus", value = 0.35 } }
```

## echarts
> echarts({\n  xAxis = { type = "category", data = sales.city },\n  yAxis = {},\n  series = { { type = "bar", data = sales.amount } },\n}, { h = 300 })
Any chart of Apache ECharts: sankey, sunburst, calendar, radar, gauge, boxplot, candlestick, graph, tree, themeRiver and all others. The first value is its option, written as a Lua table the way its documentation at echarts.apache.org/en/option.html has it in JavaScript. For everyday charts `chart` is shorter.

On the page it is alive, with tooltips, legends to press and zooming. In a PDF the same chart is drawn with lines and words, so it stays sharp and its words can be selected. Functions can't go into an option: a formatter is text such as `"{b}: {c}"`, and everything else is worked out in Lua before. Colors and letters come from `theme` unless the option has its own.
- `h` (number) Height in pixels. 300 unless said.
- `pick` (text) Name of an input that gets the name of what someone presses, such as a city. Other elements can use it as `input.city`.
- `field` (text) What to put into that input instead of the name: a field of the item, such as `"value"`.
- `alt` (text) What the chart shows, for people who can't see it.
```lua
echarts({
  series = { { type = "sankey", lineStyle = { color = "gradient" },
    data = { { name = "Applied" }, { name = "Interview" }, { name = "Offer" }, { name = "Left" } },
    links = {
      { source = "Applied", target = "Interview", value = 60 },
      { source = "Applied", target = "Left", value = 140 },
      { source = "Interview", target = "Offer", value = 22 },
      { source = "Interview", target = "Left", value = 38 },
    } } },
}, { h = 240, alt = "How many people went on, and how many left" })
```

## raw
> raw(|)
Inside `{{ }}` of HTML, values are only words. `raw(text)` lets the tags in it work.

## prose
> prose(|)
Inside `{{ }}`, a text with marks as HTML: paragraphs, lists, bold, italic and links, each in its own tag for a style sheet.
```lua
local words = "First **things** first.\n\nThen:\n- one\n- two"
html[[<style>p { margin: 0 0 6px; color: #1d2433 } ul { margin: 0 }</style>{{ prose(words) }}]]
```

## json
> json(|)
Inside `{{ }}`, writes a value or a table for JavaScript.

## draw
> draw([[\n  |\n  return 40\n]])
Your own drawing, with `w` for the width. It says how tall it is with `return`. Shapes: `rect{ x=, y=, w=, h=, r=, fill=, stroke=, tip= }`, `ellipse{ x=, y=, w=, h= }`, `path{ points = { {0, 0}, {10, 10} }, stroke=, stroke_w=, closed= }`, `text{ x=, y=, text=, size=, fill=, align= }` and `qr{ text=, x=, y=, w= }`.
+ anywhere
```lua
draw([[
  for i = 0, 11 do
    local h = 20 + 40 * math.abs(math.sin(i / 2))
    rect{ x = i * w / 12, y = 70 - h, w = w / 12 - 4, h = h, r = 3, fill = "#5a7fd6", tip = "Bar " .. i + 1 }
  end
  return 70 ]])
```

## mix
> mix("|", "#ffffff", 0.8)
A color between two others: `mix("#0b5c7a", "#ffffff", 0.8)` is a lighter one.
```lua
local c = "#0b5c7a"
row{ box{ h = 30, color = c }, box{ h = 30, color = mix(c, "#ffffff", 0.4) }, box{ h = 30, color = mix(c, "#ffffff", 0.8) }, gap = 4 }
```

# Papers and books

## formula
> formula[[|]]
A formula as TeX has it, by itself on a line: `\frac`, `\sqrt`, `\sum`, `\int`, `\left( … \right)`, matrices, `cases`, `aligned`, Greek letters and about 200 signs. Inside a text it stands between dollar signs: `"where $a^2 + b^2 = c^2$"`. `\$` is a dollar sign.
- `id` (text) A name for `ref`. The formula gets a number then.
- `number` (flag) `true` gives it a number, `false` none. Or the words themselves.
- `size` (number) Height of the letters.
- `color` (color) Its color.
+ anywhere, paper
```lua
text([[The roots of $ax^2 + bx + c = 0$ are]])
formula([[x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}]], { id = "roots" })
text("and " .. ref("roots") .. " gives both of them.")
```

## figure
> figure{ |, caption = "" }
An element with a number and words below it, kept on one page: "Figure 1. Sales by month". Words of a table stand above.
- `caption` (text) What it shows.
- `id` (text) A name for `ref`.
- `kind` (text) What to call it instead of Figure or Table. Each kind is counted by itself.
- `above` (flag) Words above or below.
+ anywhere, paper
```lua
figure{ chart{ "sales", x = "city", y = "amount", h = 180 }, caption = "Sales by city.", id = "cities" }
text("As " .. ref("cities") .. " shows, Vilnius sells most.")
```

## ref
> ref("|")
Says "Figure 3", "(1)" or "2.1" for whatever has this `id`: a figure, a formula or a heading, before or after it. A tap goes there.

## cite
> cite("|")
Says `[1]`, by the order in which sources are named. `cite("ann", "bo")` names two. `sources` prints the list.

## sources
> sources{ | = "" }
The list of what `cite` named.
- `all` (flag) Those too that nobody cites.
- `title` (text) Its heading, or `false` for none.
```lua
text("Paragraphs are broken as a whole " .. cite("knuth") .. ".")
sources{ knuth = "D. Knuth, M. Plass. *Breaking paragraphs into lines.* 1981." }
```

## code
> code([[|]], { lang = "" })
What a program says, with its words in color.
- `lang` (text) Such as `"python"`, `"js"`, `"sql"`, `"rust"`, `"lua"` or `"text"`.
- `numbers` (flag) Numbers in front of the lines.
- `plain` (flag) Without a box.
- `size` (number) Height of the letters.
- `fill` (color) Color of the box.
+ anywhere, paper
```lua
code([[
def total(rows):
    return sum(r["amount"] for r in rows)
]], { lang = "python", numbers = true })
```

## quote
> quote("|", "")
Somebody's words, and who said them.
- `size` (number) Height of the letters.
```lua
quote("Read, read, read.", "A teacher")
```

## Notes and columns {notes}
`^[words]` in a text puts a small number there and the words at the foot of the page. On a phone they come at the end. `[2]{^}` puts something above the line and `[2]{_}` below it.

`page{ columns = 2 }` fills columns from top to bottom, and an element with `wide = true` goes across all of them. `page{ numbers = true }` numbers the headings: 1, 1.1, 1.2. `align = "justify"` makes both edges of a text straight, with lines broken over the whole paragraph as TeX does it, and words divided in English and Lithuanian.
```lua
text("Rivers move^[Some of them by metres a year.], and maps grow old. Water is H[2]{_}O.", { align = "justify" })
```

# What readers and others can change

## setting
> setting("|", "", { label = "", group = "Branding" })
A value that others change without seeing the script, in the limited view called Customize. It gives the present value. A line `customized{ … }` at the top of the script holds what they chose. Keep that line.
- `label` (text) What it is called.
- `group` (text) Settings with the same group stand together.
- `type` ("color" | "text" | "long" | "number" | "toggle" | "choice" | "image") Found out from the value if you leave it out.
- `options` (list) Choices.
- `as` ("box" | "switch" | "buttons" | "swatches" | "slider" | "list") How it is shown. Colors and choices may be swatches or buttons, a yes or no a switch, a number a slider.
- `min` (number) The least it can be. With `max` a number gets a slider.
- `max` (number) The most.
- `step` (number) From one value to the next.
- `help` (text) Small words below it.
- `html` (text) A control of your own, instead of the usual one. A button with `data-set="calm"` chooses that value and has `aria-pressed="true"` while it is chosen. An `<input>` without a name shows and changes the value. More under `panel`.
```lua
local color = setting("color", "#1d7a66", { label = "Brand color", group = "Branding" })
local company = setting("company", "Upės krantas", { label = "Company", group = "Branding" })
text("**" .. company .. "**", { color = color, size = 20 })
```

## panel
> panel([[|]])
HTML of your own in Customize, for one or more settings together. An input, a list or a text area with the `name` of a setting belongs to it, and that setting gets no other control. `data-set="name=value"` makes a button that sets it, `data-value="name"` shows what it is, and `data-when="name=value"` shows something only then. Scripts can use `lila.set(name, value)` and `lila.on(function (values) { … })`. The colors of the tool are `var(--accent)`, `var(--ink)`, `var(--soft)`, `var(--panel)` and `var(--edge)`. It runs in a frame of its own, so it can set these values and nothing else.
- `group` (text) Stands with the settings of this group.
```lua
local wide = setting("wide", false)
local tone = setting("tone", "warm", { options = { "warm", "cool" } })
panel([[<label><input type="checkbox" name="wide"> Wide</label>
<p>Tone <button data-set="tone=warm">Warm</button> <button data-set="tone=cool">Cool</button></p>]])
text("The tone is " .. tone .. (wide and ", and it is wide." or "."))
```

## slot
> slot("|", { accept = { "" } })
A place where others put elements themselves, without the script. In Customize they search the components that you allow, add them, fill in their options, move them, and save filled ones for later. What they do is kept in the line `customized{ … }`, as values and never as script.
- `accept` (list) Names of components that fit. All of the document's own if you leave it out.
- `start` (list) What stands there at first: `{ { "Quote", text = "Hello" } }`.
- `most` (number) No more than this many.
- `label` (text) What the place is called.
- `help` (text) Small words below the name.
- `side` (true) They stand side by side.
- `group` (text) Stands with the settings of this group.
```lua
component("Quote", { text = { value = "", type = "long" }, who = "" }, function(p)
  return card{ text("“" .. p.text .. "”", { italic = true }), note(p.who) }
end, { about = "What somebody said", tags = { "people" }, sample = { text = "I will come again.", who = "A visitor" } })
slot("voices", { accept = { "Quote" }, start = { { "Quote", text = "Quiet and light.", who = "Rasa" } } })
```

## input
> input{ name = "|", label = "", options = {  } }
A control for readers. `input.region` gives what they chose, and the script runs again when it changes. A list starts with its first choice, and a slider with `min`.
- `name` (text) How the script asks for it.
- `label` (text) Words above it.
- `options` (list) Choices of a list.
- `column` (column) Takes the choices from a data column, and filters all tables that have it.
- `type` ("select" | "toggle" | "slider" | "text") Found out from the rest if you leave it out.
- `min` (number) Beginning of a slider.
- `max` (number) End of a slider.
- `value` (text) What it starts with.
+ anywhere
```lua
row{
  input{ name = "city", label = "City", options = { "All", "Vilnius", "Kaunas", "Alytus" } },
  input{ name = "least", label = "At least", min = 0, max = 20000, value = 5000 },
}
data("some", where(rows(sales), function(r) return (input.city == "All" or r.city == input.city) and r.amount >= (tonumber(input.least) or 0) end))
chart{ "some", x = "month", y = "amount", h = 170 }
```

## filter
> filter.|
What readers chose by tapping a chart: `filter.city` is the tapped city, or nothing.

## payload
> payload.|
What a program sends to fill the document, such as `payload.customer.name`. See `sample`.

## sample
> sample{ | }
An example of what a program will send. It is used until the real one comes, and `sample` gives whichever there is. The real one is sent by the `payload` tool of Claude, or by an address after `?payload=`.
```lua
local p = sample{ customer = { name = "Ieva" }, items = { { name = "Tea", price = 4 }, { name = "Bread", price = 3 } } }
text("Hello, **" .. p.customer.name .. "**!")
for _, i in ipairs(p.items) do text(i.name .. ": " .. money(i.price, "EUR", 2)) end
```

# Data

## data
> data("|", [[\n\n]])
A table: CSV text or a list of rows. Afterwards `sales.amount` is a list of its numbers, `for i, r in ipairs(sales) do` goes over the rows, and `#sales` says how many there are. The name can't be a word that scripts already use, such as `text`.
- `name` (text) Name of the table.
- `url` (text) Address of CSV or JSON to load instead.
- `every` (number) Loads it again after so many seconds.
- `query` (text) Name of a query on your server, such as `"Sales by month"`. The document gets its answer, never the tables behind it.
```lua
data("costs", { { item = "Rent", amount = 900 }, { item = "Food", amount = 450 } })
for _, r in ipairs(costs) do text(r.item .. ": " .. money(r.amount, "EUR", 0)) end
```

## rows
> rows(|)
The rows of a table as a list: `rows(sales)[1].city`.

## top
> top(rows(|), 3, "")
The rows with the greatest numbers, the greatest first.
```lua
for i, r in ipairs(top(rows(people), 3, "score")) do text(i .. ". **" .. r.name .. "**, " .. r.score) end
```

## bottom
> bottom(rows(|), 3, "")
The rows with the least numbers, the least first.

## without
> without(|, )
A list without the rows of another, such as `without(all, strong)`.

## where
> where(rows(|), function(r) return r. end)
The rows for which a function says yes.
```lua
local many = where(rows(people), function(r) return r.score > 62 end)
text(#many .. " of " .. #people .. " have more than 62.")
```

## map
> map(rows(|), "")
A list made from another: of a column by its name, or of what a function gives.

## grouped
> for _, g in ipairs(grouped(rows(|), "")) do\n  \nend
Rows that go together, in the order they come: a list of `{ name = …, items = { … } }`. By a column, or by what a function gives.
```lua
for _, g in ipairs(grouped(rows(people), "team")) do
  text("**" .. g.name .. "**: " .. table.concat(map(g.items, "name"), ", "))
end
```

## sortby
> sortby(rows(|), "", true)
Rows in order of a column or a function. `true` at the end puts the greatest first.

## unique
> unique(|)
Each value of a list once.

## groupby
> groupby(|, )
Sums by key: `groupby(sales.city, sales.amount).Vilnius`.

## pivot
> pivot(|, "", "", "")
Turns rows into columns: `pivot(sales, "city", "month", "amount")` gives a row for each city and a column for each month.
```lua
data("wide", pivot(sales, "city", "month", "amount"))
table{ "wide" }
```

## sum
> sum(|)
Adds up a list. `sum(table, "column")` works too.

## avg
> avg(|)
The average of a list.

## min
> min(|)
The least of a list.

## max
> max(|)
The greatest of a list.

## count
> count(|)
How many values of a list aren't empty.

# Numbers, dates and languages

## fmt
> fmt(|, 1)
A number written as is usual in the language, with so many decimals.
```lua
text(fmt(1234.567, 1) .. " · " .. money(1234.5) .. " · " .. money(99, "USD", 0) .. " · " .. datefmt("2026-12-24", "long"))
```

## money
> money(|)
An amount: `money(12.5)`, `money(12.5, "EUR", 0)`. The last one is the number of decimals.

## percent
> percent(|)
A share as percent, written as the language does: `percent(0.38)` is 38%. The second value is the number of decimals.

## datefmt
> datefmt(|)
A date in words: `datefmt("2026-12-24", "long")`. Also `"short"`, `"month"`, or a pattern such as `"D MMM YYYY"`.

## today
> today()|
The day the document is opened, such as `2026-12-24`.

## days
> days(|, )
How many days the second date is after the first.

## adddays
> adddays(|, 14)
A date so many days later.

## addmonths
> addmonths(|, 1)
A date so many months later.

## plural
> plural(|, "", "")
The form of a word that a number needs: `plural(3, "diena", "dienos", "dienų")`.

## words
> words{ en = { | }, lt = {  } }
All words of a document in several languages. `tr("hello")` takes one of them. A list holds the forms for numbers. CSV works too: `words[[key,en,lt …]]`. `words(…, { edit = true })` lets others change the translations in Customize, and the check says what isn't translated.

The language is the one chosen in the menu, or `payload.language`, or that of the reader's browser, or else the first.
```lua
words{
  en = { hello = "Hello, {name}", days = { "{n} day", "{n} days" } },
  lt = { hello = "Labas, {name}", days = { "{n} diena", "{n} dienos", "{n} dienų" } },
}
language{ w = 180 }
text(tr("hello", { name = "Ieva" }) .. " · " .. tr("days", { n = 3 }))
```

## tr
> tr("|")
Words in the language of the moment: `tr("hello", { name = "Ieva" })` from `words`, or right here: `tr{ en = "Total", lt = "Iš viso" }`.

## texts
> texts("|", [==[\npart,score,en,lt\n]==])
A library of texts chosen by data, for reports that write themselves. Each row is a whole sentence. Columns with the code of a language hold it in that language, `note` is for translators, `id` keeps a name for it (if one comes up twice, it is a condition like the others), and all others say when it is used. In them `7-10`, `<4`, `>=8`, `a|b` and `!a` are understood, and an empty cell means that it doesn't matter. `7-10` also takes 6.7, which rounds to 7.

Bands can have names, so that a limit stands in one place: `texts("skills", [==[ … ]==], { bands = { score = { low = "1-3", high = "8-10" } } })`, and then `low` in the column `score`.

A language may have texts that only it needs, such as one for women: add a column `gender`, and a row that is filled in for that language alone. Readers of the others get the more general row. A text that others have and this language lacks is told of by the check, and a more general one in the reader's language stands in for it.

`tryout` (a tool, `lilavati tryout FILE`, and Try with made-up people under Texts) lays the report out for few people who together get every text. It tells which texts are never said and what breaks.

Under Texts in the menu you see all of them by score, where nothing is said and what isn't translated, and take them out for translators as CSV or XLIFF and back in. Keep the texts between `[==[` and `]==]`, so that they can be changed there. A document with only texts and `library()` serves many reports through `use`.
```lua
texts("skills", [==[
skill,part,score,en,lt
Listening,line,7-10,"{name} hears what others leave out.","{name} išgirsta, ką kiti nutyli."
Listening,line,1-3,"{name} answers before others have finished.","{name} atsako kitiems nebaigus."
,line,,"{name} does this as well as most.","{name} tai daro kaip dauguma."
Listening,tip,1-3,Count to three before you answer.,Prieš atsakydami suskaičiuokite iki trijų.
Listening,tip,1-3,Say back what you heard.,"Pakartokite, ką išgirdote."
]==])
text(say("skills", { skill = "Listening", part = "line", score = 8, name = "Rasa" }))
```

## Porting old reports {port}
> porting
Work with the tool `port`. It learns from old PDFs and data, and you repair what it couldn't learn. Always go on until `port` with `do = "check"` says that all are the same.

1. **Collect.** The old PDFs of three or more people, better eight to twenty; for each the payload with the same file name (`ada.pdf`, `ada.json`); the narratives as they were exported (Excel, CSV, JSON, XML); font files, if they can be had. Ask for people with the lowest and the highest scores, long names, short and long lists, and each language. One PDF alone gives an exact shell with a named place for each text, and the rest can follow.
2. **Shell.** `port` with the files. Drawings become SVG, letters become fonts, texts go into the table `words`, one row for each place such as `p2_7`.
3. **Narratives.** The library goes into the table `library`, a row for each text with its conditions. If the texts aren't found, the rules were guessed wrong: give `rules`, as for the tool `narrative`.
4. **Data.** The table `from` says what stands in which place: facts for a narrative, or a field of the payload. `filled` says what stands for names in braces. A rule that fits several fields is a guess. Settle it with more people, or ask.
5. **Compare and repair.** Read the list from the top: places that are wrong for the most people come first. Look at the original and the new page, change the rule with edit_script, `port` with `do = "check"`, and again. Repair rules, never a single person. What the tool leaves to you is mostly this: rows that depend on several fields, lists in a grid, texts that run over to the next page, a score that is worked out from others.
6. **Prove.** Give people that weren't used yet, with `do = "check"`: it counts them by themselves. Letters that no PDF had are named there. Ask for the font file then.
7. **Translate.** The narratives can be taken out for translators and brought back, and the report stays the same script. The tool `texts` with `name = "library"`: `do = "language", to = "de"` adds the language, `do = "xliff", to = "de"` gives a file for a translator's program (`csv` one for a spreadsheet), `do = "take", file = …` brings it back and says what looks wrong, such as a lost name in braces. Do the same with `name = "words"`, which holds headings and labels. Give the real font file to `port` before that: the letters in old PDFs are only those that were used, so ä, ß or ė may be missing, and the check names them. Then `tryout` in that language, because translated texts are longer, and compare with an original in that language if there is one.
8. **Hand over.** Say how many people were compared, how many were the same, and what stays open. Don't say that it is exact for what wasn't compared.

A finished Word file goes through `import` with places, and its texts are bound to the narratives in the same way.

## Bringing reports over {migrate}
Reports of another system come over in this order: narratives, payload, layout, fonts, comparison.
The tool `narrative`, `POST /api/narrative`, Import under Texts and `lilavati narrative FILES` read texts from JSON, XML, CSV or Excel of any shape, in one file or one for each language. Without rules they guess them and show every way that leads to a text. Then put the rules right:
- `take` (list) Ways to the texts, keys with `/` between. `{score}` is any key and becomes a column, `{lang}` a language, `{driver=title,score=from..to}` takes fields of what stands there, `text_{lang}_{score}` parts of a key, `*` any key, `**` any number. `{ from = way, part = "tip" }` adds a column.
- `skip` (list) Ways that hold no texts.
- `values` (table) New names for values, such as `{ score: { low: "1-3" } }`.
- `names` (table) What a program fills in, such as `{ "[First]": "name" }`. `{{x}}`, `%x%`, `${x}` and `«x»` are found without it.
- `html` (flag) Tags become marks. `join` puts lines together that an editor broke. `main` is the first language, `lang` the only one.
Words are never changed. Keep the rules with the narratives: the next version comes over the same way. The payload of the old system stays as it is: put one into `sample{ … }` and read `payload.person.name`. To put things exactly where they were, give elements `x`, `y` and `w`, and bring in the fonts of the old report, or else lines end elsewhere.

## say
> say("|", { part = "", score = 8 })
The text that fits these facts best, in the language of the moment. A row that asks for more wins over one that asks for less, so a row for this very driver and score goes before a general one. Names in `{ }` are filled from the facts, or else from the payload, such as `{person.first}`. If several fit equally well, the first is taken, or with `seed = payload.name` one that differs from person to person and stays the same for each.
```lua
texts("mood", [==[
score,en
7-10,Things go well.
1-6,There is room to grow.
]==])
for _, v in ipairs{ 9, 4 } do text(v .. ": " .. say("mood", { score = v })) end
```

## says
> says("|", { part = "tip", score = 2 })
All texts that fit equally well, as a list: tips, strengths, questions. The list may be empty. `all = true` adds the more general ones too.
```lua
texts("advice", [==[
part,score,en
tip,1-3,Ask for an example.
tip,1-3,Write down the answer.
]==])
for _, s in ipairs(says("advice", { part = "tip", score = 2 })) do text("- " .. s) end
```

## language
> language{ w = 180 }|
A menu to choose the language.
- `w` (number) Width.
- `label` (text) Words above it.

# Parts of your own

## component
> component("|", { title = "" }, function(p)\n  return card{ text(p.title), p.inside }\nend)
Makes an element of your own. The second value holds its options with what they are when left out. The function gets them as `p`, and `p.inside` is what stands in `{ }` without a name. An option can say more: `{ value = "small", options = { "small", "large" } }`, or `{ required = true }`.

What comes last tells others about it when they search for elements to put into a `slot`: `{ title = "Score", about = "A skill with its bar", tags = { "skill" }, group = "Results", sample = { value = 7 }, html = [[…]] }`. `sample` fills it for its picture, and `html` is a form of your own for its options, written like a `panel`.

Put what repeats into a component instead of copying it. In the editor, "Make reusable" turns a statement into one.
```lua
component("Tile", { title = "Title", value = 1, color = "#1d7a66" }, function(p)
  return card{ note(p.title), text(p.value, { size = 24, bold = true, color = p.color }), p.inside }
end)
row{ Tile{ title = "First", value = 12 }, Tile{ title = "Second", value = 34, color = "#c26a2d", text("With words inside") } }
```

## library
> library()|
At the top, it lets other documents use the components, theme, settings and words of this one. Its own pages stay out.

## use
> use("|")
Brings in what another document shares: one on the same server by name, a file beside it, or an address ending in .lua. When it changes, all that use it follow.

## customized
> customized{ | }
What others chose in Customize. The editor writes this line at the top. Keep it.

## title
> title("|")
Sets the name of the document later than `page`.
