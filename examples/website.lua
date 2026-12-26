-- A small website: four pages, a menu, a price calculator, drawings made in Lua.
-- The studio is invented.
local clay, dark, cream, ink, soft = "#b4532a", "#2c1b14", "#faf4ec", "#2c1b14", "#7a6458"
local W, H = 1200, 1000
local n = {}
local function add(kind, p) p.kind = kind n[#n + 1] = p end
local function text(x, y, w, s, p) p = p or {} p.x, p.y, p.w, p.text = x, y, w, s p.size = p.size or 16 p.fill = p.fill or ink add("text", p) end

-- One vase, drawn from a wavy outline. Every seed gives another.
local vase = [[
local function pot(cx, base, tall, wide, seed, fill, band)
  local a, b, c = math.sin(seed * 1.7), math.cos(seed * 2.3), math.sin(seed * 3.1)
  local left, right = {}, {}
  for i = 0, 30 do
    local t = i / 30
    local r = wide * (0.32 + 0.5 * math.sin(math.pi * (t * 0.82 + 0.1)) ^ (1.2 + a * 0.5) + 0.12 * b * math.sin(t * 6.3) + 0.10 * c * t)
    left[#left + 1] = { cx - r, base - t * tall }
    table.insert(right, 1, { cx + r, base - t * tall })
  end
  ellipse{ x = cx - wide * 0.7, y = base - 7, w = wide * 1.4, h = 14, fill = "#2c1b1422" }
  local all = {}
  for _, p in ipairs(left) do all[#all + 1] = p end
  for _, p in ipairs(right) do all[#all + 1] = p end
  path{ points = all, closed = true, fill = fill }
  for k = 1, 3 do
    local i = 8 + k * 3 + math.floor(2 * a)
    path{ points = { left[i], right[32 - i] }, stroke = band, stroke_w = k == 2 and 5 or 2 }
  end
end
]]

local menu = { { "Home", 1 }, { "Work", 2 }, { "Classes", 3 }, { "Visit", 4 } }
local function page(i)
  local y = (i - 1) * (H + 40)
  add("rect", { x = 0, y = y, w = W, h = 76, fill = cream })
  text(64, y + 22, 200, "Molio Namai", { size = 24, bold = true, font = "serif", fill = clay, link = "#1" })
  for k, m in ipairs(menu) do
    text(780 + (k - 1) * 92, y + 27, 84, m[1], { align = "center", link = "#" .. m[2], bold = m[2] == i, fill = m[2] == i and clay or ink })
  end
  return y
end
local function footer(y)
  add("rect", { x = 0, y = y + H - 80, w = W, h = 80, fill = dark })
  text(64, y + H - 52, 700, "Molio Namai is an invented studio, made to show what Lilavati can do.", { size = 14, fill = "#e4d3c4" })
end

-- home
local y = page(1)
add("rect", { x = 0, y = y + 76, w = W, h = 520, fill = "#efdfcc" })
text(64, y + 190, 520, "Pots with a bit of a wobble", { size = 60, font = "serif", bold = true })
text(64, y + 366, 460, "Thrown by hand, fired twice, and never quite the same. Come and buy one, or make your own.", { size = 19, fill = soft })
add("rect", { x = 64, y = y + 470, w = 190, h = 52, radius = 26, fill = clay, link = "#3" })
text(72, y + 484, 174, "Book a class", { size = 18, bold = true, fill = "#ffffff", align = "center", link = "#3" })
add("custom", { x = 620, y = y + 120, w = 520, h = 450, code = vase .. [[
pot(w * 0.24, h - 20, 250, 82, 3, "#d9a77f", "#8a3b1c")
pot(w * 0.80, h - 34, 210, 78, 8, "#7d8f69", "#4c5b3c")
pot(w * 0.52, h - 8, 370, 104, 5, "#b4532a", "#f3d9bf")]] })
local why = { { "Local clay", "Dug near Molėtai and wedged by hand." }, { "Food safe", "Glazes are lead free and dishwasher proof." }, { "Mended free", "Chipped it? Bring it back and we'll fix it." } }
for i, w in ipairs(why) do
  local x = 64 + (i - 1) * 364
  add("rect", { x = x, y = y + 640, w = 344, h = 150, fill = "#ffffff", stroke = "#ead9c8", radius = 12 })
  text(x + 24, y + 662, 296, w[1], { size = 21, bold = true, font = "serif", fill = clay })
  text(x + 24, y + 698, 296, w[2], { size = 16, fill = soft })
end
footer(y)

-- work
y = page(2)
text(64, y + 120, 700, "Recent work", { size = 44, font = "serif", bold = true })
text(64, y + 180, 700, "Every drawing here is Lua code, not a photo.", { fill = soft })
local names = { "Rytas", "Miglė", "Kopa", "Giria", "Lietus", "Žarija" }
local tones = { "#b4532a", "#7d8f69", "#d9a77f", "#4c6a78", "#8d9aa0", "#8a3b1c" }
for i, name in ipairs(names) do
  local x, yy = 64 + ((i - 1) % 3) * 364, y + 230 + math.floor((i - 1) / 3) * 330
  add("rect", { x = x, y = yy, w = 344, h = 306, fill = "#f3e8da", radius = 12 })
  add("custom", { x = x + 52, y = yy + 16, w = 240, h = 220, code = vase .. string.format('pot(w/2, h - 10, %d, %d, %d, "%s", "#faf4ec")', 150 + (i * 37) % 50, 62 + (i * 13) % 20, i * 4 + 1, tones[i]) })
  text(x + 24, yy + 254, 180, name, { size = 20, bold = true, font = "serif" })
  text(x + 220, yy + 258, 100, (30 + i * 9) .. " €", { align = "right", fill = soft })
end
footer(y)

-- classes
y = page(3)
text(64, y + 120, 700, "Classes", { size = 44, font = "serif", bold = true })
text(64, y + 190, 520, [[
Small groups, wheels for everyone, and aprons that have seen worse.

## What's included
- Clay, glazes and **two firings**
- Tea, and something *sweet*
- Your pots, ready after three weeks

## Good to know
Wear short sleeves. Long nails and new clay don't get along.]], { md = true, size = 17 })
add("rect", { x = 650, y = y + 130, w = 486, h = 470, fill = "#ffffff", stroke = "#ead9c8", radius = 16 })
text(682, y + 156, 420, "What will it cost?", { size = 26, bold = true, font = "serif", fill = clay })
add("input", { x = 682, y = y + 212, w = 422, h = 60, size = 15, name = "class", label = "Class", options = { "Wheel, 2 hours", "Hand building, 3 hours", "Weekend" } })
add("input", { x = 682, y = y + 292, w = 422, h = 56, size = 15, name = "people", label = "People", control = "slider", min = 1, max = 8, value = 2 })
add("input", { x = 682, y = y + 366, w = 422, h = 40, size = 15, name = "gift", label = "Wrap it as a gift, 5 €", control = "toggle" })
text(682, y + 430, 422, "{{ fmt(price.total[1], 0) }} €", { size = 52, bold = true })
text(682, y + 506, 422, "{{ fmt(price.each[1], 0) }} € a person{{ price.off[1] > 0 and ', group discount included' or '' }}", { fill = soft })
text(682, y + 550, 422, "Groups of five or more get 10 % off.", { fill = "#006c10", bold = true, show = "input.people < 5" })
footer(y)

-- visit
y = page(4)
text(64, y + 120, 700, "Visit", { size = 44, font = "serif", bold = true })
text(64, y + 190, 460, "**Molio Namai**\nPavyzdžio g. 12, Vilnius\n\nWednesday to Sunday\n11:00 to 19:00", { md = true, size = 18 })
add("rect", { x = 64, y = y + 370, w = 220, h = 50, radius = 25, fill = clay, link = "mailto:hello@example.com" })
text(74, y + 384, 200, "Write to us", { bold = true, fill = "#ffffff", align = "center", link = "mailto:hello@example.com" })
add("table", { x = 600, y = y + 130, w = 536, h = 240, data = "hours", size = 16, heads = { "Day", "Studio", "Classes" },
  style = [[if value == "closed" then return { color = "#a08f84" } end]] })
footer(y)

return {
  title = "Molio Namai",
  page = { w = W, h = H, color = cream, count = 4, single = true },
  data = {
    { name = "hours", cols = { "day", "studio", "classes" }, rows = {
      { "Monday", "closed", "closed" }, { "Tuesday", "closed", "18:00" }, { "Wednesday", "11:00–19:00", "18:00" },
      { "Thursday", "11:00–19:00", "18:00" }, { "Friday", "11:00–19:00", "closed" }, { "Saturday", "11:00–19:00", "10:00" }, { "Sunday", "11:00–19:00", "10:00" },
    } },
    { name = "price", lua = [[
local each = ({ ["Wheel, 2 hours"] = 39, ["Hand building, 3 hours"] = 45, Weekend = 160 })[input.class] or 39
local people = input.people or 1
local off = people >= 5 and 0.1 or 0
local total = each * people * (1 - off) + (input.gift and 5 or 0)
return { { total = total, each = total / people, off = off } }]] },
  },
  nodes = n,
}
