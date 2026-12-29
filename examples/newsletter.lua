-- A newsletter that people without the script put together themselves. The
-- author makes the components, chooses what may change and how its controls
-- look. In Customize everybody else searches for an element, adds it, fills
-- it in, moves it and saves it for the next issue.
local color = setting("color", "#1f6f5c", { label = "Color", group = "Look", as = "swatches", options = { "#1f6f5c", "#2f4b8f", "#a03d4e", "#8a5a14", "#4a4a55" } })
local mood = setting("mood", "calm", { label = "Mood", group = "Look", html = [[
<style>
  .moods { display: flex; gap: 8px }
  .moods button { flex: 1; padding: 10px 4px; border: 2px solid #ccd; border-radius: 12px; background: #fff; font: inherit; cursor: pointer }
  .moods button[aria-pressed=true] { border-color: var(--accent); background: #eef6f3; font-weight: bold }
  .moods svg { display: block; margin: 0 auto 4px }
</style>
<p>Mood</p>
<div class="moods">
  <button data-set="calm"><svg width="46" height="22"><rect width="46" height="22" rx="4" fill="#eef1ee"/><rect x="6" y="9" width="24" height="4" fill="#667"/></svg>Calm</button>
  <button data-set="bold"><svg width="46" height="22"><rect width="46" height="22" rx="4" fill="#334"/><rect x="6" y="7" width="34" height="8" fill="#fff"/></svg>Bold</button>
</div>]] })
local size = setting("size", 15, { label = "Size of words", group = "Look", min = 13, max = 18, step = 1 })
local issue = setting("issue", "Winter 2026", { label = "Issue", group = "Issue" })
local place = setting("team", "Harbour library", { label = "Team", group = "Issue" })
local signed = setting("signed", true, { label = "Close with greetings", group = "Issue", as = "switch" })
local by = signed and setting("by", "Rasa and the team", { label = "From", group = "Issue" })

page{ size = "A4", title = place .. ", " .. issue }
theme{ accent = color, size = size }
local bold = mood == "bold"

component("Story", { title = "What happened", text = { value = "Tell it in a few sentences.", type = "long" }, picture = { value = "", type = "image" } }, function(p)
  local words = column{ heading{ p.title, level = 2 }, text(p.text), gap = 6 }
  if p.picture ~= "" then return row{ words, image(p.picture, { h = 150 }), widths = { 3, 2 }, gap = 20 } end
  return words
end, { about = "A heading and a few paragraphs, with a picture beside them if you like", tags = { "news", "article", "text", "picture" }, sample = { title = "New shelves by the window", text = "The reading corner has moved to the south side, where the light is." } })

component("Quote", { text = { value = "Say something worth remembering.", type = "long" }, who = "" }, function(p)
  return card{ text("“" .. p.text .. "”", { size = size + 5, italic = true, color = color }), p.who ~= "" and note(p.who) or nil, color = "#f4f6f5", pad = 20 }
end, { about = "What somebody said, in large words", tags = { "people", "words" }, sample = { text = "I came for one book and stayed all afternoon.", who = "A visitor in November" } })

component("Number", { value = 0, unit = "", what = "What it counts" }, function(p)
  return card{ text(fmt(p.value) .. p.unit, { size = 40, bold = true, color = bold and "#ffffff" or color }), text(p.what, { color = bold and "#ffffff" or "#556070" }), color = bold and color or "#f4f6f5", pad = 18 }
end, { about = "One figure that people should see", tags = { "figure", "result", "kpi" }, sample = { value = 1840, what = "books lent in November" } })

component("Dates", { title = "Coming up", list = { value = "3 January | Story hour\n12 January | Book exchange", type = "long", label = "A date and what happens, one a line" } }, function(p)
  local out = { heading{ p.title, level = 3 }, gap = 4 }
  for line in (p.list .. "\n"):gmatch("(.-)\n") do
    local day, what = line:match("^%s*(.-)%s*|%s*(.-)%s*$")
    if day then out[#out + 1] = row{ text("**" .. day .. "**", { color = color }), text(what), widths = { 1, 3 } } end
  end
  return column(out)
end, { about = "Days and what happens on them", tags = { "calendar", "events", "list" } })

if bold then
  box{ x = 0, y = 0, w = 794, h = 170, color = color }
  text(place, { x = 56, y = 44, w = 680, size = 40, bold = true, color = "#ffffff" })
  text(issue, { x = 56, y = 102, w = 680, size = 18, color = "#ffffff" })
  space(130)
else
  text(issue, { color = color, bold = true })
  heading(place, { size = 34 })
  line()
end

slot("numbers", { label = "Figures at the top", accept = { "Number" }, most = 3, side = true, group = "Content", start = {
  { "Number", value = 1840, what = "books lent" }, { "Number", value = 212, what = "new readers" }, { "Number", value = 9, what = "evenings together" } } })
slot("stories", { label = "Stories", accept = { "Story", "Quote", "Dates" }, group = "Content", help = "They stand in the order that you give them.", start = {
  { "Story", title = "New shelves by the window", text = "The reading corner has moved to the south side, where the light is. There are six more chairs, and a table for people who write." },
  { "Quote", text = "I came for one book and stayed all afternoon.", who = "A visitor in November" },
  { "Dates" } } })

if signed then text("Until next time\n**" .. by .. "**", { before = 16 }) end
