-- A project plan: tasks with dates, a Gantt chart drawn in Lua, and tabs.
local ink, soft, line, accent = "#1c1f2a", "#6b7080", "#e3e5ec", "#6a4ce2"
local n = {}
local function add(kind, p) p.kind = kind n[#n + 1] = p end
local function text(x, y, w, s, p) p = p or {} p.x, p.y, p.w, p.text = x, y, w, s p.size = p.size or 13 p.fill = p.fill or ink add("text", p) end

text(40, 30, 700, "{{ setting.project }}", { size = 28, bold = true })
text(40, 70, 700, "{{ datefmt(min_date(tasks.start), 'D MMM YYYY') }} to {{ datefmt(max_date(tasks.finish), 'D MMM YYYY') }}. {{ note.text[1] }}", { fill = soft, size = 14 })
add("input", { x = 1010, y = 28, w = 230, h = 54, input = "team", label = "Team", column = "team" })

for i, t in ipairs({ { "plan", "Timeline" }, { "list", "Task list" }, { "load", "Workload" } }) do
  local x = 40 + (i - 1) * 124
  local on = "(input.tab or 'plan') == '" .. t[1] .. "'"
  add("rect", { x = x, y = 112, w = 116, h = 36, radius = 18, link = "input.tab=" .. t[1], fill = "#f0eefb", bind = { fill = on .. " and '" .. accent .. "' or '#f0eefb'" } })
  text(x + 4, 121, 108, t[2], { align = "center", bold = true, link = "input.tab=" .. t[1], bind = { fill = on .. " and '#ffffff' or '" .. ink .. "'" } })
end

add("custom", { name = "Gantt", x = 40, y = 172, w = 1200, h = 500, show = "(input.tab or 'plan') == 'plan'", code = [[
if #tasks.task == 0 then return end
local first, last = min_date(tasks.start), max_date(tasks.finish)
first = adddays(first, -((days(first) + 3) % 7))
local span = days(first, last) + 3
local left, top = math.min(210, w * 0.36), 44
local dx, rh = (w - left) / span, 38
local bottom = top + rh * #tasks.task
for d = 0, span - 1 do
  local day = adddays(first, d)
  local wd = (days(day) + 3) % 7
  if wd >= 5 then rect{ x = left + d * dx, y = top, w = dx + 0.5, h = bottom - top, fill = "#f6f6fa" } end
  if wd == 0 then
    path{ points = { { left + d * dx, top }, { left + d * dx, bottom } }, stroke = "#e3e5ec" }
    if d // 7 % math.ceil(46 / (7 * dx)) == 0 and left + d * dx < w - 40 then text{ x = left + d * dx + 3, y = 36, text = datefmt(day, "D MMM"), size = 11, fill = "#6b7080" } end
  end
end
local colors = { Design = "#6a4ce2", Build = "#257de0", Test = "#00b894", Launch = "#f47230" }
local at = {}
for i, name in ipairs(tasks.task) do
  local y = top + (i - 1) * rh
  local a, b = left + days(first, tasks.start[i]) * dx, left + (days(first, tasks.finish[i]) + 1) * dx
  at[name] = { b, y + rh / 2 }
  path{ points = { { 0, y + rh }, { w, y + rh } }, stroke = "#eceef4" }
  text{ x = 0, y = y + rh / 2 + 5, w = left - 10, text = name, size = 13 }
  local c = colors[tasks.team[i] ] or "#888888"
  rect{ x = a, y = y + 7, w = b - a, h = rh - 14, r = 5, fill = c .. "44" }
  rect{ x = a, y = y + 7, w = math.max(4, (b - a) * tasks.done[i] / 100), h = rh - 14, r = 5, fill = c,
    tip = name .. ": " .. tasks.done[i] .. " % done, until " .. datefmt(tasks.finish[i], "D MMMM") }
  local from = at[tasks.after[i] ]
  if from then
    local my = y + 7
    path{ points = { { from[1], from[2] }, { from[1] + 5, from[2] }, { from[1] + 5, my - 4 }, { a + 6, my - 4 }, { a + 6, my } }, stroke = "#9aa0b2" }
  end
end
local now = setting.today ~= "" and setting.today or today()
if now and days(first, now) >= 0 and days(first, now) < span then
  local x = left + (days(first, now) + 0.5) * dx
  path{ points = { { x, top - 4 }, { x, bottom } }, stroke = "#dc3c3d", stroke_w = 2 }
  text{ x = x, y = 18, text = "Today", size = 12, bold = true, align = "center", fill = "#dc3c3d" }
end
return bottom + 8]] })

add("table", { name = "Tasks", x = 40, y = 172, w = 1200, h = 500, data = "status", size = 14, show = "input.tab == 'list'",
  cols = { "task", "team", "start", "finish", "done", "state" }, heads = { "Task", "Team", "Starts", "Ends", "Done", "State" }, style = [[
if col == "start" or col == "finish" then return datefmt(value, "ddd D MMM") end
if col == "done" then return { text = value .. " %", bar = value / 100 } end
if col == "state" then return { bold = value == "Late", color = ({ Late = "#b3261e", Done = "#006c10" })[value] } end]] })
add("chart", { x = 40, y = 172, w = 590, h = 480, type = "bar", data = "load", xcol = "team", ycols = { "days", "left" }, title = "Working days in all, and still to do", size = 14, show = "input.tab == 'load'" })
add("chart", { x = 650, y = 172, w = 590, h = 480, type = "pie", data = "status", xcol = "state", ycols = { "one" }, title = "Tasks by state", size = 14, show = "input.tab == 'load'" })

return {
  title = "Project plan",
  page = { flow = "taller", w = 1280, h = 720 },
  settings = {
    { name = "project", label = "Project name", type = "text", value = "New shop website" },
    { name = "today", label = "Pretend today is (empty for the real date)", type = "text", value = "2027-02-10" },
  },
  data = {
    { name = "tasks", cols = { "task", "team", "start", "finish", "done", "after" }, rows = {
      { "Talk to customers", "Design", "2027-01-11", "2027-01-15", 100, "" },
      { "Page sketches", "Design", "2027-01-18", "2027-01-27", 100, "Talk to customers" },
      { "Brand and photos", "Design", "2027-01-25", "2027-02-05", 80, "" },
      { "Product list", "Build", "2027-01-20", "2027-02-02", 100, "" },
      { "Shop pages", "Build", "2027-01-28", "2027-02-17", 55, "Page sketches" },
      { "Payments", "Build", "2027-02-08", "2027-02-19", 20, "Product list" },
      { "Try-out group", "Test", "2027-02-18", "2027-02-26", 0, "Shop pages" },
      { "Fixes", "Test", "2027-02-24", "2027-03-05", 0, "Payments" },
      { "Newsletter", "Launch", "2027-03-01", "2027-03-05", 0, "" },
      { "Go live", "Launch", "2027-03-08", "2027-03-09", 0, "Fixes" },
    } },
    { name = "status", lua = [[
local now = setting.today ~= "" and setting.today or today()
local out = {}
for i, r in ipairs(rows(tasks)) do
  r.state = r.done == 100 and "Done" or now and days(now, r.finish) < 0 and "Late" or r.done > 0 and "Under way" or "Not started"
  r.one = 1
  out[i] = r
end
return out]] },
    { name = "load", lua = [[
local all, left, out = {}, {}, {}
for _, r in ipairs(rows(tasks)) do
  local d = 0
  for k = 0, days(r.start, r.finish) do if (days(r.start) + k + 3) % 7 < 5 then d = d + 1 end end
  all[r.team] = (all[r.team] or 0) + d
  left[r.team] = (left[r.team] or 0) + d * (1 - r.done / 100)
end
for team, d in pairs(all) do out[#out + 1] = { team = team, days = d, left = left[team] } end
return out]] },
    { name = "note", lua = [[
local late = where(rows(status), function(r) return r.state == "Late" end)
return { { text = #late == 0 and "Nothing is late." or #late .. (#late == 1 and " task is" or " tasks are") .. " late: " .. late[1].task .. (#late > 1 and " and others" or "") .. "." } }]] },
  },
  nodes = n,
}
