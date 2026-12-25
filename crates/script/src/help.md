# Lilavati scripts

A document is one Lua script. It runs from top to bottom, and each call puts something on the page below the last one. Heights, page breaks, phone layout, PDF and web page follow by themselves. Don't place things by hand unless you must.

```lua
local color = setting("color", "#1d7a66", { label = "Brand color", group = "Branding" })
page{ size = "A4", title = "Sales" }
theme{ accent = color }
data("sales", [[
city,month,amount
Vilnius,Nov,21950
Kaunas,Nov,12850
]])
heading("Sales")
text("In all **" .. money(sum(sales.amount)) .. "**.")
row{ kpi("Cities", #unique(sales.city)), kpi("Best", top(rows(sales), 1, "amount")[1].city) }
chart{ "sales", x = "city", y = "amount" }
table{ "sales" }
```

## Page
page{ size = "A4" | "A4 landscape" | "Letter" | "screen" | "web" | "square", or w, h; margin = 56, gap = 14, title, color, lang, flow = "pages" (go on to new pages) | "taller" (one tall page, for websites) | "off"; single = true shows one page at a time }
theme{ size, color, soft, accent, colors = { series colors }, font = "sans" | "serif" | "mono" }
contents("What is inside", { levels = 2 }): a list of the headings after it, with links and page numbers.
newpage(), space(20), footer("Page {page} of {pages}"), header("…") on every page.

## Elements. The first value may stand without its name
heading("Title"), heading("Part", { level = 2 }): the first is large, others smaller.
text("With **bold**, *italic*, [link](https://…), [link to page 2](#2), [colored]{#c5352b}\n- bullets", { size, bold, color, align = "center" | "right", font, leading })
note("small and gray")
kpi("Label", "value", "small line"): a card with a number. Or { change = 0.12, note = "than last month", better = "down", trend = { 4, 6, 5, 9 } }: an arrow in green or red with 12 %, and a small line of how it went.
chart{ "table", x = "column", y = "column" or { "a", "b" }, type = "bar" | "hbar" | "stacked" | "line" | "area" | "pie" | "radar" | "scatter", by = "column that splits into series", (months and days such as 2026-03 come in order, with short names, and a month without bars keeps its place), agg = "sum" | "avg" | "count" | "min" | "max", sort = "value" | "label", limit = 10, goal = 100, unit = " €", title, names = { series names }, colors, h = 260 }
table{ "table", cols = { "a", "b" }, heads = { "A", "B" }, total = true, cell = [[ Lua with value, col, row that returns text, or { text=, color=, fill=, bold=, bar=0..1 } ]] }
image("https://… or data:", { w = 200 }), video("https://…"), line(), box{ h = 8, color = "#…" }
html([[<p>Everyday HTML and CSS is drawn and is the same in the PDF. With <script> it runs as a web page</p>]], { h = 200, paper = "HTML for the PDF" })
web[[<style>…</style><section>…</section><script>…</script>]]: a real web page inside the document, with everything browsers can do: grid, flex, variables, gradients, @media, @keyframes, fonts, SVG, canvas, modules from https. It is as tall as its content. { h = 400 } fixes that. One web[[…]] with page{ size = "web", margin = 0 } makes a whole website; give page{ color } the background of its body, which fills the window below it. Each has its own styles, kept apart from the rest. In a PDF it is a picture taken by the browser; { paper = "simpler HTML" } gives words that can be selected instead.
Lua inside html, web and texts sees every variable of the script: {{ value }} puts one in (tags in it stay words), {% for i, r in ipairs(sales) do %}…{% end %}, {% if x > 3 then %}…{% else %}…{% end %}. {{ raw(html) }} puts in tags, {{ json(sales) }} hands data to JavaScript. In its scripts lila.set("region", "North") sets an input of the document, lila.on(inputs => …) hears changes. Don't put {{ in JavaScript or CSS for anything else.
draw([[ rect{ x=, y=, w=, h=, r=, fill=, tip= } ellipse{…} path{ points = {{0,0},{10,10}}, stroke=, stroke_w=, fill=, closed= } text{ x=, y=, text=, size=, fill=, align= } qr{ text=, x=, y=, w= } return height ]]) with w for the width.
input{ name = "region", label = "Region", options = { "North", "South" } } or column = "region" (filters tables with it), or max = 100 (slider), or type = "toggle" | "text". Read it as input.region: the script runs again when it changes. value = "North" is what it starts with. Without one a list starts with its first choice, and a slider with min.
Any element: w = 200 with place = "center" | "right"; link = "https://…", "#2" or "input.tab=costs"; on = "screen" | "paper"; show = "Lua condition as text"; x and y together place it freely, out of the flow.

## Assessments and insights
scales{ { name = "Planning", note = "a strength", value = 8, target = 7, other = 6 }, …, norm = { 4, 7 }, min = 1, max = 10, ends = { "Low", "Average", "High" } }: scores, one below the other, against where most people are. With { left = "Reserved", right = "Outgoing", value = 6 } it is a profile between poles. rows = list and data = "table" work too. other = "Others' rating" names the second dot.
gauge{ 78, unit = " %", bands = { { to = 40, label = "Low" }, { to = 100, label = "High" } } }, bell(72, { label = "Ieva", group = "1200 managers" }): where a percentile lies.
heatmap{ "table", x = "skill", y = "person", value = "score", low, mid, high = colors, digits = 0 }: averages, one color from light to dark.
grid{ "people", x = "performance", y = "potential", label = "name", names = { nine names from bottom left }, min = 0, max = 100 }: a nine-box grid, or four boxes with four names.
funnel{ { "Applied", 420 }, { "Offered", 9 } }, spread{ "table", x = "score", bins = 10, mark = 60, name = "Pass" }: how many got which score.
waterfall{ { "2025", 120 }, { "New", 45 }, { "Left", -18 }, { "2026", total = true }, unit = " k" }: what steps made of a number. treemap{ "costs", name = "item", value = "amount", limit = 24 }: parts of a whole.
facts("sales", { by = "month", value = "amount", agg = "avg" }) finds what stands out, for sentences and kpi: best and worst (each with name, value, share), first, last, total, average, change (last against the one before), since_first, items.
mix("#0b5c7a", "#ffffff", 0.8) is a lighter color.

Merged cells in table{ }: merge = "region" or { "region", "city" } makes one cell of equal values below each other, merge = true does so in every column of words. groups = { "", { "2026", 3 } } puts names above the headings, here one over the last three columns. cell = [[ … return { text = "Closed", cols = 3, rows = 2, align = "center" } ]] covers three columns and two rows. borders = true draws lines around every cell. A cell can return { trend = { 4, 6, 5 } or "4 6 5" } for a small line of how it went, alone or beside text. Readers sort by tapping a heading, unless there are merged cells or sort = false. Words too long for a cell go on in another line; wrap = false cuts them with … instead. In html and web, colspan and rowspan work as usual.

## Where pages end
Pages fill by themselves by the usual rules: a heading stays with what follows, at least two lines of a text and two rows of a table stand on each side, headings of a table come again, rows with a merged cell stay together if they can, a sum is never alone, space is dropped at the end of a page. Any element, card, row, column or component also takes:
stick = true (stays with the next one; false lets a heading go), keep = true (not divided; false lets a column or a small table be divided), newpage = true | "left" | "right" (begins a page, or one on that side of a book), after = true | "left" | "right" (the next one begins a page). Texts: orphans = 3, widows = 3 (least lines before and after). Tables: repeat_head = false. newpage("right") works too. In html the same rules are written in CSS: break-before, break-after, break-inside, orphans, widows; the rows of a <thead> come again on each page. A non-breaking space (\u{a0}) keeps two words on one line.

## Groups
row{ a, b, c, widths = { 2, 1 }, gap, align = "center" | "bottom" } side by side.
card{ a, b, fill, stroke, pad = 16, radius, link } a box around what is in it. column{ a, b } stacks inside a row.
Loops, if and functions of your own work as in any Lua: for _, r in ipairs(rows(sales)) do card{ text(r.city) } end

## Components: elements of your own
component("Tile", { title = "Title", value = 5, color = "#1d7a66", size = { value = "small", options = { "small", "large" } }, id = { required = true } }, function(p)
  return card{ note(p.title), text(p.value, { color = p.color }), p.inside }
end)
Then Tile{ title = "Sales", value = 12, id = 1, w = 200, text("inside") } anywhere, also in rows and loops. What is left out has its default, a wrong name or kind is told. p.inside holds the elements given without a name. It may make several elements. Put what repeats into components instead of copying it.
library() at the top lets other documents use a document's components, theme, settings and words; its own pages stay out. use("Brand kit") at the top of the other one brings them in (a document on the same server by name, a file beside it, or an address ending in .lua). When the library changes, all that use it follow.

## Languages
words{ en = { hello = "Hello, {name}", days = { "{n} day", "{n} days" } }, lt = { hello = "Labas, {name}", days = { "{n} diena", "{n} dienos", "{n} dienų" } } } holds all words. tr("hello", { name = "Ieva" }) and tr("days", { n = 5 }) give them in the language of the moment, with the form that the number needs. Or CSV: words[[key,en,lt …]].
The language is the one chosen in the menu, or payload.language, or that of the reader's browser, or else the first. page{ langs = { "en", "lt" } } says which there are and which is first. language{ w = 180 } is the menu. words(…, { edit = true }) lets people change the translations in the limited view. The check lists what isn't translated.

## Settings: what others change without seeing the script
setting("name", value, { label, group, type = "color" | "text" | "long" | "number" | "toggle" | "choice" | "image", options = { … } }) gives its present value. Expose brand color, logo, company name, texts and switches. A line customized{ … } at the top holds what they chose. Keep that line.

## Data
data("name", [[CSV]]) or data("name", { { a = 1 }, … }), also data{ name=, url = "https://….csv", every = 60 }. Then name.column is a list, and for i, r in ipairs(name) goes over the rows, #name says how many. The name can't be a word that scripts use, such as days or text.
sample{ customer = { name = "…" } } is an example of what a program will send. Read payload.customer.name. The real one replaces it.
Live text: {{ sum(sales.amount) }} inside a text is worked out again when someone filters by tapping a chart. Plain Lua (..) is worked out when the script runs.

## Helpers
sum avg min max count(list), unique(list), groupby(keys, values) → map, sortby(rows, "key" or function(r), true for descending), top(rows, 3, "key"), bottom(rows, 5, "key"), without(list, other), where(rows, function), map(rows, "key" or function) → list, grouped(rows, "key" or function) → { { name = value, items = rows }, … } in order, pivot(table, "row", "col", "value")
fmt(n, 2), money(n, "EUR", 0), datefmt("2026-12-24", "long" | "short" | "month" | "D MMM"), today(), days(a, b), adddays(d, n), addmonths(d, n), plural(n, "diena", "dienos", "dienų"), tr{ en = "Total", lt = "Iš viso" }
page{ lang = "lt" } sets numbers, dates, tr{ } and sorting for what comes after it, so put page{ } near the top. lang = "payload.language or en" follows the reader.
