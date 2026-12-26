-- One panel for each branch: the panel is a component drawn once per row, and
-- only = "branch" gives every copy its own rows. All share one scale.
math.randomseed(5)
local names = { "Senamiestis", "Žvėrynas", "Antakalnis", "Fabijoniškės", "Šnipiškės", "Naujamiestis", "Pilaitė", "Lazdynai" }
local rows = {}
for b, name in ipairs(names) do
  local base, trend = 40 + (b * 37) % 60, ((b * 7) % 5 - 1.6) * 0.9
  for w = 1, 26 do rows[#rows + 1] = { name, w, math.floor(base + trend * w + math.random() * 14), math.floor(6 + (b * 5) % 9 + math.random() * 5) } end
end
return {
  title = "Library branches",
  page = { w = 1240, h = 800, color = "#f3f1ec", flow = "taller" },
  settings = { { name = "slow", label = "Mark waits longer than, minutes", type = "number", value = 14 } },
  components = { { name = "Branch", w = 280, h = 290, settings = { { name = "branch", type = "text", value = "Senamiestis" }, { name = "peak", type = "number", value = 100 }, { name = "wait", type = "number", value = 10 } }, nodes = {
    { kind = "rect", x = 0, y = 0, w = 280, h = 290, radius = 12, fill = "#ffffff", bind = { stroke = "prop.wait > setting.slow and '#d2552c' or '#ddd8cc'", stroke_w = "prop.wait > setting.slow and 2 or 1" }, stroke = "#ddd8cc", stroke_w = 1 },
    { kind = "text", x = 18, y = 16, w = 244, size = 17, bold = true, fill = "#23303b", text = "{{ prop.branch }}" },
    { kind = "text", x = 18, y = 42, w = 244, size = 13, md = true, fill = "#5e6a73", text = "**{{ fmt(sum(visits.people), 0) }}** visits, {% if prop.wait > setting.slow then %}[{{ fmt(prop.wait, 1) }} min wait]{#b8431c}{% else %}{{ fmt(prop.wait, 1) }} min wait{% end %}" },
    { kind = "chart", x = 14, y = 72, w = 252, h = 130, type = "area", data = "visits", xcol = "week", ycols = { "people" }, size = 10, bind = { top = "prop.peak" } },
    { kind = "text", x = 18, y = 214, w = 244, size = 13, leading = 1.4, fill = "#23303b", text = "{% local p = visits.people local a, b = 0, 0 for i, v in ipairs(p) do if i <= 13 then a = a + v else b = b + v end end local d = 100 * (b - a) / math.max(a, 1) %}{% if d > 5 then %}Growing: {{ fmt(d, 0) }} % more people in the second quarter.{% elseif d < -5 then %}Falling: {{ fmt(-d, 0) }} % fewer people in the second quarter.{% else %}Steady all through the half-year.{% end %}" },
  } } },
  data = {
    { name = "visits", cols = { "branch", "week", "people", "wait" }, rows = rows },
    { name = "branches", lua = [[
local out, peak = {}, max(visits.people)
for i, b in ipairs(unique(visits.branch)) do
  local mine = where(rows(visits), function(r) return r.branch == b end)
  local total, wait = 0, 0
  for _, r in ipairs(mine) do total = total + r.people wait = wait + r.wait end
  out[i] = { branch = b, peak = peak, total = total, wait = wait / #mine }
end
return sortby(out, input.order == "Longest wait" and "wait" or "total", true)]] },
  },
  nodes = {
    { kind = "text", x = 40, y = 30, w = 760, size = 30, bold = true, fill = "#23303b", text = "Library branches, first half-year" },
    { kind = "text", x = 40, y = 74, w = 860, size = 15, fill = "#5e6a73", text = "{{ #branches.branch }} branches, {{ fmt(sum(branches.total), 0) }} visits. All charts share one scale. Sample data." },
    { kind = "input", x = 980, y = 34, w = 220, h = 54, input = "order", label = "Order by", options = { "Most visits", "Longest wait" } },
    { kind = "component", use = "Branch", x = 40, y = 122, w = 1160, each = "rows(branches)", only = "branch", columns = 4, gap = 13 },
  },
}
