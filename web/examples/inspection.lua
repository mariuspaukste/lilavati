-- A report of any length: sections push each other down and continue on new
-- pages, because the page has flow = "pages". Try the Building control.
local ink, soft, brand = "#1f2933", "#66727f", "#0f6b5c"
local n = {}
local function add(p) p.kind = p.kind or "text" if p.kind == "text" then p.fill = p.fill or ink end n[#n + 1] = p end
local function head(y, s, show) add{ x = 56, y = y, w = 682, size = 20, bold = true, text = s, show = show, bind = { fill = "setting.color" } } end

-- running header and footer
add{ x = 56, y = 30, w = 400, size = 11, fill = soft, text = "{{ setting.company }}", ["repeat"] = true }
add{ x = 438, y = 30, w = 300, size = 11, align = "right", fill = soft, text = "Inspection of {{ datefmt(setting.date) }}", ["repeat"] = true }
add{ kind = "line", x = 56, y = 50, w = 682, h = 0, stroke = "#d5dbe1", stroke_w = 1, ["repeat"] = true }
add{ x = 56, y = 1080, w = 682, size = 11, align = "center", fill = soft, text = "Page {page} of {pages}", ["repeat"] = true }

add{ x = 56, y = 76, w = 460, size = 32, bold = true, text = "Building inspection" }
add{ kind = "input", x = 548, y = 72, w = 190, h = 52, input = "building", label = "Building", column = "building" }
add{ kind = "rect", x = 56, y = 144, w = 682, h = 84, radius = 10, fill = "#eef5f3" }
add{ x = 76, y = 160, w = 642, size = 14, leading = 1.5, md = true, text = [[
{% local bad = where(rows(findings), function(f) return f.level == "Urgent" end) %}
We checked **{{ #unique(findings.building) }}** {{ #unique(findings.building) == 1 and "building" or "buildings" }} and found **{{ #findings.what }}** things to repair, about {{ fmt(sum(findings.cost), 0) }} € in all.
{% if #bad > 0 then %}
Please deal with these first:
{% for _, f in ipairs(bad) do %}
- {{ f.building }}, {{ f.place }}: {{ f.what }}
{% end %}
{% end %}]] }
head(252, "Findings")
add{ kind = "component", use = "Finding", x = 56, y = 288, w = 682, each = "sortby(rows(findings), 'rank')", gap = 10 }
head(400, "What it will cost")
add{ kind = "chart", x = 56, y = 436, w = 682, h = 230, type = "hbar", data = "findings", xcol = "place", ycols = { "cost" }, sort = "value", unit = " €", title = "Cost by place" }
head(690, "All measurements")
add{ kind = "table", x = 56, y = 726, w = 682, h = 160, data = "readings", size = 12, cols = { "building", "room", "temp", "damp" }, heads = { "Building", "Room", "Temperature, °C", "Damp, %" },
  style = [[if col == "damp" and value > 65 then return { bold = true, color = "#b3261e" } end]] }
head(910, "Notes", "setting.notes ~= ''")
add{ x = 56, y = 944, w = 682, size = 14, leading = 1.5, md = true, text = "{{ setting.notes }}", show = "setting.notes ~= ''" }
add{ kind = "line", x = 56, y = 1030, w = 240, h = 0, stroke = ink, stroke_w = 1 }
add{ x = 56, y = 1036, w = 240, size = 12, fill = soft, text = "{{ setting.inspector }}, inspector" }

math.randomseed(11)
local readings = {}
for _, b in ipairs{ "Ąžuolų g. 4", "Liepų g. 12", "Klevų g. 9" } do
  for i = 1, 24 do readings[#readings + 1] = { b, "Room " .. (100 + i), math.floor(180 + math.random() * 50) / 10, math.floor(40 + math.random() * 32) } end
end
return {
  title = "Building inspection",
  page = { w = 794, h = 1123, flow = "pages" },
  settings = {
    { name = "company", label = "Company", type = "text", value = "Sveiki namai" },
    { name = "inspector", label = "Inspector", type = "text", value = "Jonas Pavyzdys" },
    { name = "date", label = "Date", type = "text", value = "2026-12-22" },
    { name = "color", label = "Color", type = "color", value = brand },
    { name = "notes", label = "Notes (empty hides the section)", type = "long", value = "" },
  },
  components = { { name = "Finding", w = 682, h = 92, settings = { { name = "what", type = "text", value = "What" }, { name = "building", type = "text", value = "Building" }, { name = "place", type = "text", value = "Place" }, { name = "level", type = "text", value = "Soon" }, { name = "cost", type = "number", value = 0 }, { name = "advice", type = "text", value = "" } }, nodes = {
    { kind = "rect", x = 0, y = 0, w = 682, h = 92, radius = 8, fill = "#ffffff", stroke = "#d5dbe1", stroke_w = 1 },
    { kind = "rect", x = 0, y = 0, w = 6, h = 92, radius = 3, bind = { fill = "({ Urgent = '#c5352b', Soon = '#d98a00', Later = '#5a8f3c' })[prop.level]" } },
    { kind = "text", x = 24, y = 12, w = 480, size = 16, bold = true, fill = ink, text = "{{ prop.what }}" },
    { kind = "text", x = 24, y = 37, w = 480, size = 12, fill = soft, text = "{{ prop.building }}, {{ prop.place }}" },
    { kind = "text", x = 24, y = 60, w = 520, size = 13, fill = ink, text = "{{ prop.advice }}" },
    { kind = "text", x = 542, y = 12, w = 122, size = 14, bold = true, align = "right", text = "{{ prop.level }}", bind = { fill = "({ Urgent = '#c5352b', Soon = '#a86a00', Later = '#4b7a31' })[prop.level]" } },
    { kind = "text", x = 542, y = 37, w = 122, size = 14, align = "right", fill = ink, text = "{{ fmt(prop.cost, 0) }} €" },
  } } },
  data = {
    { name = "findings", cols = { "building", "place", "what", "level", "rank", "cost", "advice" }, rows = {
      { "Ąžuolų g. 4", "Roof", "Loose tiles above the entrance", "Urgent", 1, 850, "Close the entrance on windy days until this is done." },
      { "Ąžuolų g. 4", "Cellar", "Water by the north wall", "Soon", 2, 1200, "Clear the drain first; that may be enough." },
      { "Ąžuolų g. 4", "Stairs", "Worn edge strips", "Later", 3, 240, "Replace with the next cleaning." },
      { "Liepų g. 12", "Heating", "Pressure falls overnight", "Urgent", 1, 430, "Look for the leak on the second floor." },
      { "Liepų g. 12", "Windows", "Five seals are hard", "Soon", 2, 310, "Order seals 9 mm wide." },
      { "Klevų g. 9", "Lift", "Door closes too fast", "Urgent", 1, 190, "Ask the lift company to adjust it." },
      { "Klevų g. 9", "Balcony", "Rust on the railing, 3rd floor", "Soon", 2, 560, "Sand and paint in spring." },
      { "Klevų g. 9", "Yard", "Lamp by the bins is out", "Later", 3, 60, "Use an LED lamp." },
      { "Klevų g. 9", "Facade", "Thin cracks in the plaster", "Later", 3, 1500, "Measure again in a year." },
    } },
    { name = "readings", cols = { "building", "room", "temp", "damp" }, rows = readings },
  },
  nodes = n,
}
