-- A website from data: one card design, a list of books, and a header and
-- footer written once for every page. Export it as a web page, or share it live.
local ink, soft, paper, red = "#1d1a26", "#6d687c", "#ffffff", "#c8323c"
local W, H = 1160, 1180
local n = {}
local function add(kind, p) p.kind = kind n[#n + 1] = p end
local function text(x, y, w, s, p) p = p or {} p.x, p.y, p.w, p.text = x, y, w, s p.size = p.size or 16 p.fill = p.fill or ink add("text", p) end
local function top(i) return (i - 1) * (H + 40) end

-- shared by all pages
add("rect", { x = 0, y = 0, w = W, h = 72, fill = ink, every = true, name = "Header" })
text(48, 20, 260, "{{ setting.shop }}", { size = 24, bold = true, fill = "#ffffff", link = "#1", every = true })
for i, m in ipairs({ "Books", "Events", "About" }) do text(700 + i * 104, 25, 92, m, { fill = "#ffffff", align = "center", link = "#" .. i, every = true }) end
add("rect", { x = 0, y = H - 72, w = W, h = 72, fill = "#efedf5", every = true, name = "Footer" })
text(48, H - 46, 700, "{{ setting.shop }}, an invented shop. Page {page} of {pages}.", { size = 13, fill = soft, every = true })

-- 1: the catalogue
text(48, 108, 700, "{{ filter.shelf and filter.shelf .. ' books' or 'This winter\\'s books' }}", { size = 38, bold = true })
text(48, 162, 640, "{{ count(books.title) }} on the table{{ filter.shelf and '. Tap the shelf again to see all.' or '. Tap a shelf to narrow it down.' }}", { fill = soft })
for i, s in ipairs({ "Fiction", "Science", "Cooking", "Children" }) do
  local x = 48 + (i - 1) * 122
  add("rect", { x = x, y = 206, w = 112, h = 38, radius = 19, link = "input.shelf={{ filter.shelf == '" .. s .. "' and '' or '" .. s .. "' }}", bind = { fill = "filter.shelf == '" .. s .. "' and '" .. red .. "' or '#efedf5'" } })
  text(x + 4, 215, 104, s, { size = 15, align = "center", link = "input.shelf={{ filter.shelf == '" .. s .. "' and '' or '" .. s .. "' }}", bind = { fill = "filter.shelf == '" .. s .. "' and '#ffffff' or '" .. ink .. "'" } })
end
add("input", { x = 900, y = 196, w = 212, h = 52, input = "shelf", label = "Shelf", column = "shelf" })
add("component", { use = "Book", x = 48, y = 276, w = 1064, each = "rows(books)", columns = 4, gap = 20 })

-- 2: events
text(48, top(2) + 108, 700, "Events", { size = 38, bold = true })
add("component", { use = "Event", x = 48, y = top(2) + 186, w = 760, each = "sortby(rows(events), 'date')", gap = 14 })

-- 3: about
text(48, top(3) + 108, 700, "About us", { size = 38, bold = true })
text(48, top(3) + 180, 620, "{{ setting.about }}", { size = 18, md = true, leading = 1.55 })

return {
  title = "Bookshop",
  page = { w = W, h = H, color = paper, count = 3, single = true, flow = "taller" },
  settings = {
    { name = "shop", label = "Shop name", type = "text", value = "Knygų kampas", group = "Branding" },
    { name = "accent", label = "Accent color", type = "color", value = red, group = "Branding" },
    { name = "sale", label = "Winter discount, %", type = "number", value = 0, group = "Prices" },
    { name = "about", label = "About us", type = "long", group = "Words", value = "We sell **new and second-hand books** from a corner that gets the sun until noon.\n\n## Find us\nPavyzdžio g. 7, Kaunas. *Tuesday to Saturday, 10 to 18.*\n\n## Bring us books\n- Good condition, please\n- No encyclopedias, sorry\n- We pay in coffee or credit" },
  },
  components = {
    { name = "Book", w = 251, h = 390, settings = { { name = "title", type = "text", value = "A title" }, { name = "author", type = "text", value = "An author" }, { name = "price", type = "number", value = 10 }, { name = "tone", type = "color", value = "#4c6a78" }, { name = "new", type = "toggle", value = false } }, nodes = {
      { kind = "custom", x = 0, y = 0, w = 251, h = 270, code = [[
rect{ x = 0, y = 0, w = w, h = h, r = 10, fill = "#f4f2f8" }
local bw, bh = 150, 210
local x, y = (w - bw) / 2, (h - bh) / 2
rect{ x = x + 5, y = y + 6, w = bw, h = bh, r = 3, fill = "#1d1a2622" }
rect{ x = x, y = y, w = bw, h = bh, r = 3, fill = prop.tone }
rect{ x = x, y = y, w = 9, h = bh, fill = "#00000030" }
-- a pattern of its own for every title
local seed = 0
for i = 1, #prop.title do seed = (seed * 31 + prop.title:byte(i)) % 9973 end
for i = 0, 6 do
  local r = 8 + (seed * (i + 3)) % 26
  local cx = x + 9 + r + (seed * (i * 7 + 5)) % math.max(1, math.floor(bw - 9 - 2 * r))
  local cy = y + 100 + r + (seed * (i * 11 + 2)) % math.max(1, math.floor(bh - 104 - 2 * r))
  ellipse{ x = cx - r, y = cy - r, w = 2 * r, h = 2 * r, fill = i % 2 == 0 and "#ffffff40" or "#ffffff22" }
end
local line, ly = "", y + 34
local function out() text{ x = x + 22, y = ly, text = line, size = 16, bold = true, font = "serif", fill = "#ffffff" } ly = ly + 21 end
for word in prop.title:gmatch("%S+") do
  if #line > 0 and #line + #word > 13 then out() line = word else line = line == "" and word or line .. " " .. word end
end
out()]] },
      { kind = "rect", x = 176, y = 12, w = 63, h = 26, radius = 13, show = "prop.new", bind = { fill = "setting.accent" } },
      { kind = "text", x = 176, y = 17, w = 63, size = 13, bold = true, align = "center", fill = "#ffffff", text = "New", show = "prop.new" },
      { kind = "text", x = 4, y = 284, w = 243, size = 17, bold = true, fill = ink, text = "{{ prop.title }}" },
      { kind = "text", x = 4, y = 332, w = 150, size = 14, fill = soft, text = "{{ prop.author }}" },
      { kind = "text", x = 157, y = 330, w = 90, size = 17, bold = true, align = "right", text = "{{ fmt(prop.price * (1 - setting.sale / 100), 2) }} €", bind = { fill = "setting.sale > 0 and setting.accent or '#1d1a26'" } },
    } },
    { name = "Event", w = 760, h = 96, settings = { { name = "date", type = "text", value = "2027-01-01" }, { name = "title", type = "text", value = "Event" }, { name = "about", type = "text", value = "" } }, nodes = {
      { kind = "rect", x = 0, y = 0, w = 760, h = 96, radius = 12, fill = "#f4f2f8" },
      { kind = "text", x = 20, y = 16, w = 70, size = 30, bold = true, align = "center", text = "{{ datefmt(prop.date, 'D') }}", bind = { fill = "setting.accent" } },
      { kind = "text", x = 20, y = 56, w = 70, size = 14, align = "center", fill = soft, text = "{{ datefmt(prop.date, 'MMM ddd') }}" },
      { kind = "text", x = 116, y = 18, w = 620, size = 19, bold = true, fill = ink, text = "{{ prop.title }}" },
      { kind = "text", x = 116, y = 50, w = 620, size = 15, fill = soft, text = "{{ prop.about }}" },
    } },
  },
  data = {
    { name = "books", cols = { "title", "author", "shelf", "price", "tone", "new" }, rows = {
      { "The Quiet Harbour", "I. Marių", "Fiction", 14.5, "#4c6a78", true }, { "Why Bees Dance", "O. Bitė", "Science", 19, "#b07d12", false },
      { "Soup for Snow Days", "V. Puodas", "Cooking", 22, "#a8452c", true }, { "Hedgehog Moves House", "R. Spyglė", "Children", 11, "#5d7a4a", false },
      { "Letters Never Sent", "D. Paštas", "Fiction", 13, "#6b4a7e", false }, { "A Small Book of Stars", "K. Dangus", "Science", 24, "#27335e", true },
      { "Bread, Slowly", "M. Raugas", "Cooking", 26, "#8c5a3c", false }, { "The Moon Is a Button", "L. Saga", "Children", 12.5, "#37747d", false },
    } },
    { name = "events", cols = { "date", "title", "about" }, rows = {
      { "2027-01-14", "Reading aloud", "Bring a page you love. Tea is on us." }, { "2027-01-28", "Meet the author: I. Marių", "The Quiet Harbour, with questions after." },
      { "2027-01-09", "Children's morning", "Hedgehogs, paper and glue." }, { "2027-02-11", "Book swap", "Leave one, take one." },
    } },
  },
  nodes = n,
}
