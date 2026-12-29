-- One certificate for each person: use "Export PDF for each…" and pick "name".
local gold, ink = "#a8803a", "#26221a"
local n = {}
local function add(kind, p) p.kind = kind n[#n + 1] = p end
local function text(y, s, p) p.x, p.y, p.w, p.text, p.align = 120, y, 883, s, "center" p.fill = p.fill or ink add("text", p) end

add("custom", { name = "Frame", x = 0, y = 0, w = 1123, h = 794, locked = true, code = [[
local c = setting.color
rect{ x = 28, y = 28, w = w - 56, h = h - 56, stroke = c, stroke_w = 2 }
rect{ x = 38, y = 38, w = w - 76, h = h - 76, stroke = c, stroke_w = 1 }
for _, p in ipairs{ { 38, 38, 1, 1 }, { w - 38, 38, -1, 1 }, { 38, h - 38, 1, -1 }, { w - 38, h - 38, -1, -1 } } do
  for k = 0, 6 do
    local pts = {}
    for i = 0, 24 do
      local a = i / 24 * math.pi / 2
      local r = 34 + k * 9 + 5 * math.sin(a * 8)
      pts[#pts + 1] = { p[1] + p[3] * r * math.cos(a), p[2] + p[4] * r * math.sin(a) }
    end
    path{ points = pts, stroke = c, stroke_w = 0.8 }
  end
end]] })
text(120, "{{ setting.school }}", { size = 20, font = "serif", fill = "#6d6452" })
text(170, "Certificate", { size = 64, font = "serif", bold = true, bind = { fill = "setting.color" } })
text(282, "This is to say that", { size = 18, font = "serif", italic = true })
text(322, "{{ people.name[1] }}", { size = 46, font = "serif", bold = true })
text(410, "finished **{{ people.course[1] }}** on {{ datefmt(people.date[1]) }}{{ people.grade[1] >= 9 and ', *with distinction*' or '' }}.", { size = 20, font = "serif", md = true })
add("custom", { name = "Seal", x = 501, y = 490, w = 120, h = 120, show = "people.grade[1] >= 9", code = [[
local pts = {}
for i = 0, 47 do
  local a, r = i / 48 * 2 * math.pi, i % 2 == 0 and 56 or 48
  pts[#pts + 1] = { 60 + r * math.cos(a), 60 + r * math.sin(a) }
end
path{ points = pts, closed = true, fill = setting.color }
ellipse{ x = 20, y = 20, w = 80, h = 80, stroke = "#ffffff", stroke_w = 1.5 }
text{ x = 60, y = 72, text = people.grade[1], size = 34, bold = true, font = "serif", align = "center", fill = "#ffffff" }]] })
add("line", { x = 200, y = 676, w = 260, h = 0, stroke = "#8d8471", stroke_w = 1 })
add("line", { x = 663, y = 676, w = 260, h = 0, stroke = "#8d8471", stroke_w = 1 })
add("text", { x = 200, y = 684, w = 260, size = 14, font = "serif", align = "center", fill = ink, text = "{{ setting.teacher }}, teacher" })
add("text", { x = 663, y = 684, w = 260, size = 14, font = "serif", align = "center", fill = ink, text = "{{ datefmt(people.date[1], 'YYYY-MM-DD') }}" })

return {
  title = "Certificates",
  page = { w = 1123, h = 794, color = "#fffdf7", fixed = true },
  settings = {
    { name = "school", label = "School", type = "text", value = "Pavyzdžio mokykla" },
    { name = "teacher", label = "Teacher", type = "text", value = "Ona Pavyzdė" },
    { name = "color", label = "Color", type = "color", value = gold },
  },
  data = { { name = "people", cols = { "name", "course", "date", "grade" }, rows = {
    { "Rūta Žemaitytė", "Mathematics I", "2026-12-18", 10 },
    { "Jonas Šiaulys", "Mathematics I", "2026-12-18", 8 },
    { "Eglė Ąžuolaitė", "Hindi for beginners", "2026-12-21", 9 },
  } } },
  nodes = n,
}
