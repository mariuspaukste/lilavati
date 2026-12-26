-- A talk: one page fills the screen at a time. Use Present in the mode menu,
-- then the arrow keys. The numbers and charts stay live while you talk.
local W, H, GAP = 1280, 720, 40
local ink, pale, sun, sea = "#17212b", "#f7f3ea", "#f2a33a", "#1d6a72"
local n = {}
local function add(p) p.kind = p.kind or "text" if p.kind == "text" then p.fill = p.fill or ink end n[#n + 1] = p end
local page = 0
local function slide(title) page = page + 1 local top = (page - 1) * (H + GAP) if title then add{ x = 80, y = top + 56, w = 1100, size = 44, bold = true, text = title } end return top end

add{ x = 80, y = H - 44, w = 500, size = 15, fill = "#7b7466", text = "{{ setting.event }}", every = true }
add{ x = 1000, y = H - 44, w = 200, size = 15, fill = "#7b7466", align = "right", text = "{page} / {pages}", every = true }

local t = slide()
add{ kind = "custom", x = 640, y = t, w = 640, h = H, name = "Sun and roofs", code = [[
rect{ x = 0, y = 0, w = w, h = h, fill = "#1d6a72" }
ellipse{ x = 330, y = 90, w = 180, h = 180, fill = "#f2a33a" }
for r = 0, 5 do
  for c = 0, 7 do
    local s = 96
    local x, y = c * s - (r % 2) * 48, 330 + r * 70
    path{ closed = true, fill = ({ "#144a50", "#2b8089", "#f7f3ea22" })[(r * 3 + c) % 3 + 1], points = { { x, y + 40 }, { x + s / 2, y }, { x + s, y + 40 }, { x + s, y + 90 }, { x, y + 90 } } }
  end
end]] }
add{ x = 80, y = t + 220, w = 520, size = 60, bold = true, leading = 1.1, text = "{{ setting.title }}" }
add{ x = 80, y = t + 450, w = 500, size = 22, md = true, text = "{{ setting.speaker }}\n[Jump to the questions](#5)" }

t = slide("One roof made {{ fmt(sum(solar.kwh), 0) }} kWh")
add{ kind = "chart", x = 80, y = t + 140, w = 720, h = 480, type = "bar", data = "solar", xcol = "month", ycols = { "kwh", "used" }, title = "Made and used, kWh a month", size = 17 }
add{ x = 860, y = t + 160, w = 340, size = 24, md = true, leading = 1.45, text = "- Best month: **{{ sortby(rows(solar), 'kwh', true)[1].month }}**\n- We used [{{ fmt(100 * sum(solar.used) / sum(solar.kwh), 0) }} %]{#1d6a72} of it ourselves\n- The rest went back to the grid" }

t = slide("What if we put it on every roof?")
add{ kind = "input", x = 80, y = t + 150, w = 520, h = 80, size = 20, control = "slider", input = "roofs", label = "Roofs", min = 1, max = 60, value = 12 }
add{ kind = "input", x = 680, y = t + 150, w = 520, h = 80, size = 20, control = "slider", input = "price", label = "Price of a kWh, cents", min = 5, max = 40, value = 22 }
add{ x = 80, y = t + 300, w = 1120, size = 110, bold = true, align = "center", fill = sea, text = "{{ fmt(input.roofs * sum(solar.kwh) * input.price / 100, 0) }} €" }
add{ x = 80, y = t + 450, w = 1120, size = 26, align = "center", text = "worth of power each year" }

t = slide("How we would do it")
for i, s in ipairs{ { "Ask", "Letters to all owners, one evening to answer questions" }, { "Measure", "A roofer visits every house that says yes" }, { "Buy together", "One order, one price" }, { "Build", "Two roofs a week from April" } } do
  local x = 80 + (i - 1) * 285
  add{ kind = "rect", x = x, y = t + 180, w = 265, h = 330, radius = 14, fill = "#ffffff", shadow = 10 }
  add{ kind = "ellipse", x = x + 24, y = t + 206, w = 56, h = 56, fill = sun }
  add{ x = x + 24, y = t + 217, w = 56, size = 26, bold = true, align = "center", text = "" .. i }
  add{ x = x + 24, y = t + 290, w = 220, size = 26, bold = true, text = s[1] }
  add{ x = x + 24, y = t + 335, w = 220, size = 19, leading = 1.4, fill = "#4e5963", text = s[2] }
end

t = slide()
add{ kind = "rect", x = 0, y = t, w = W, h = H, fill = sea }
add{ x = 80, y = t + 260, w = 1120, size = 84, bold = true, align = "center", fill = pale, text = "Questions?" }
add{ x = 80, y = t + 390, w = 1120, size = 24, align = "center", fill = pale, md = true, text = "[See the numbers again](#2) or [try the slider](#3)" }

return {
  title = "Sun on our street",
  page = { w = W, h = H, color = pale, count = page, single = true, fixed = true },
  settings = {
    { name = "title", label = "Title", type = "text", value = "Sun on our street" },
    { name = "speaker", label = "Speaker", type = "text", value = "Saulė Pavyzdė, neighbour at number 7" },
    { name = "event", label = "Event", type = "text", value = "Street meeting, invented numbers" },
  },
  data = { { name = "solar", cols = { "month", "kwh", "used" }, rows = {
    { "Jan", 90, 85 }, { "Feb", 160, 120 }, { "Mar", 310, 170 }, { "Apr", 430, 190 }, { "May", 540, 200 }, { "Jun", 570, 190 },
    { "Jul", 560, 195 }, { "Aug", 480, 200 }, { "Sep", 340, 185 }, { "Oct", 200, 150 }, { "Nov", 95, 90 }, { "Dec", 60, 60 } } } },
  nodes = n,
}
