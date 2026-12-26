-- A printed report with charts by Apache ECharts: sankey, boxes, radar, a map
-- of skills and a field of people. People and scores are made by the script.
local color = setting("color", "#257de0", { label = "Brand color", group = "Branding" })
local company = setting("company", "Kryptis Assessments", { label = "Company", group = "Branding" })
local client = setting("client", "Example Bank", { label = "Client", group = "Branding" })
local pass = setting("pass", 60, { label = "Score to pass", group = "Rules", min = 30, max = 90 })

page{ size = "A4", title = "Hiring round, autumn 2026", margin = 56, gap = 14 }
local COLORS = { color, "#f47230", "#00b894", "#f2a600" }
theme{ accent = color, colors = COLORS }
local GRID, SOFT, LINE = "#e4e7ec", "#667085", "#98a2b3"

local names = { "Rasa", "Tomas", "Ieva", "Jonas", "Lina", "Marius", "Agnė", "Darius", "Eglė", "Paulius", "Rūta", "Simas", "Ugnė", "Vytas", "Milda", "Karolis", "Gabija", "Lukas", "Austėja", "Matas", "Emilija", "Nojus", "Saulė", "Dovydas" }
local roles = { "Adviser", "Analyst", "Team lead" }
local skills = { "Listening", "Deciding", "Numbers", "Planning", "Teamwork", "Pressure" }
local seed = 5
local function chance() seed = (seed * 16807) % 2147483647 return seed / 2147483647 end
-- What is usual for each role and skill.
local usual = { { 72, 55, 52, 58, 70, 60 }, { 52, 60, 76, 66, 54, 57 }, { 66, 71, 58, 70, 68, 69 } }
local people = {}
for i, n in ipairs(names) do
  local r, all, s = (i - 1) % 3 + 1, 0, {}
  local own = (chance() - 0.5) * 22
  for k = 1, #skills do s[k] = math.floor(math.max(18, math.min(97, usual[r][k] + own + (chance() - 0.5) * 30))) all = all + s[k] end
  people[i] = { name = n, role = roles[r], scores = s, score = math.floor(all / #skills + 0.5), interview = math.floor((all / #skills + (chance() - 0.5) * 26) / 20 * 10 + 0.5) / 10 }
end
local passed = where(people, function(p) return p.score >= pass end)
local ranked = sortby(people, "score", true)
local function of(role) return where(people, function(p) return p.role == role end) end
local function mean(list, k) local s = 0 for _, p in ipairs(list) do s = s + (k and p.scores[k] or p.score) end return #list > 0 and s / #list or 0 end

note(company, { color = color, bold = true })
heading("Hiring round, autumn 2026", { size = 30 })
text(client .. " · " .. #people .. " people · three roles", { color = SOFT })
space(6)
row{
  kpi("Assessed", #people, "in October and November"),
  kpi("Reached " .. pass, #passed, fmt(#passed / #people * 100, 0) .. " % of them"),
  kpi("Average score", fmt(mean(people), 1), "of 100"),
  kpi("Highest", ranked[1].score, ranked[1].name .. ", " .. ranked[1].role:lower()),
}

heading("From application to offer", { size = 18 })
text("Most people leave at the first look at their papers. Of those who sit the assessment, **" .. fmt(#passed / #people * 100, 0) .. " %** reach the score that was agreed.")
local offers = math.max(1, math.floor(#passed / 2))
echarts({
  series = { { type = "sankey", left = 0, right = 90, top = 6, bottom = 6, nodeWidth = 14, nodeGap = 14, lineStyle = { color = "gradient", opacity = 0.35 },
    label = { formatter = "{b}\n{c}", color = "#344054" },
    data = {
      { name = "Applied", itemStyle = { color = color } }, { name = "Invited", itemStyle = { color = color } }, { name = "Assessed", itemStyle = { color = color } },
      { name = "Passed", itemStyle = { color = COLORS[3] } }, { name = "Offers", itemStyle = { color = COLORS[3] } }, { name = "Left", itemStyle = { color = LINE } },
    },
    links = {
      { source = "Applied", target = "Invited", value = 41 }, { source = "Applied", target = "Left", value = 55 },
      { source = "Invited", target = "Assessed", value = #people }, { source = "Invited", target = "Left", value = 41 - #people },
      { source = "Assessed", target = "Passed", value = #passed }, { source = "Assessed", target = "Left", value = #people - #passed },
      { source = "Passed", target = "Offers", value = offers }, { source = "Passed", target = "Left", value = #passed - offers },
    } } },
}, { h = 205, alt = "People at each step of the round" })

heading("How the roles compare", { size = 18 })
row{
  column{ text("**Scores of each role.** The box holds the middle half of the people, the line in it is the middle one."), (function()
    local boxes = {}
    for i, r in ipairs(roles) do
      local s = {} for _, p in ipairs(of(r)) do s[#s + 1] = p.score end table.sort(s)
      local function at(q) local x = 1 + (#s - 1) * q local a = math.floor(x) return s[a] + ((s[a + 1] or s[a]) - s[a]) * (x - a) end
      boxes[i] = { value = { s[1], at(0.25), at(0.5), at(0.75), s[#s] }, itemStyle = { color = mix(COLORS[i], "#ffffff", 0.7), borderColor = COLORS[i], borderWidth = 1.5 } }
    end
    return echarts({
      xAxis = { type = "category", data = roles, axisTick = { show = false }, axisLine = { lineStyle = { color = LINE } } },
      yAxis = { min = 30, max = 90, splitLine = { lineStyle = { color = GRID } } },
      series = { { type = "boxplot", data = boxes, boxWidth = { 30, 54 }, markLine = { silent = true, symbol = "none", lineStyle = { color = SOFT }, label = { formatter = "pass", position = "insideStartTop" }, data = { { yAxis = pass } } } } },
    }, { h = 235, alt = "Spread of scores in each role" })
  end)() },
  column{ text("**Skills of each role.** Averages, from 30 in the middle to 85 at the edge."), (function()
    local ind, data = {}, {}
    for k, s in ipairs(skills) do ind[k] = { name = s, min = 30, max = 85 } end
    for i, r in ipairs(roles) do
      local v = {} for k = 1, #skills do v[k] = math.floor(mean(of(r), k) + 0.5) end
      data[i] = { name = r, value = v, lineStyle = { width = 2 }, areaStyle = { opacity = 0.08 } }
    end
    return echarts({ legend = { bottom = 0, icon = "roundRect" }, radar = { indicator = ind, radius = "62%", center = { "50%", "45%" }, axisName = { color = "#475467" }, splitArea = { show = false }, splitLine = { lineStyle = { color = GRID } }, axisLine = { lineStyle = { color = GRID } } }, series = { { type = "radar", symbolSize = 5, data = data } } }, { h = 235, alt = "Average skills of each role" })
  end)() },
  gap = 28,
}

newpage()
heading("Who is good at what", { size = 18 })
text("Everybody, the highest score on top. The darker a field, the stronger the skill.")
do
  local who, cells = {}, {}
  for i, p in ipairs(ranked) do
    who[i] = p.name
    for k = 1, #skills do cells[#cells + 1] = { k - 1, i - 1, p.scores[k] } end
  end
  echarts({
    grid = { left = 70, right = 4, top = 26, bottom = 4 },
    visualMap = { show = false, min = 20, max = 97, inRange = { color = { mix(color, "#ffffff", 0.93), mix(color, "#ffffff", 0.45), mix(color, "#000000", 0.25) } } },
    xAxis = { type = "category", data = skills, position = "top", axisTick = { show = false }, axisLine = { show = false }, axisLabel = { color = "#475467" } },
    yAxis = { type = "category", data = who, inverse = true, axisTick = { show = false }, axisLine = { show = false }, axisLabel = { color = "#475467" } },
    series = { { type = "heatmap", data = cells, label = { show = true, fontSize = 11 }, itemStyle = { borderColor = "#ffffff", borderWidth = 2 } } },
  }, { h = 500, alt = "Scores of each person in each skill" })
end

heading("Assessment and interview", { size = 18 })
text("The two say much the same. People in the upper right were strong in both; those far from the others deserve a second conversation.")
do
  local series = {}
  for i, r in ipairs(roles) do
    local d = {} for k, p in ipairs(of(r)) do d[k] = { name = p.name, value = { p.score, p.interview } } end
    series[i] = { type = "scatter", name = r, symbolSize = 11, data = d, itemStyle = { opacity = 0.9 }, label = { show = true, formatter = "{b}", position = "right", fontSize = 10, color = "#475467" }, labelLayout = { hideOverlap = true },
      markLine = i == 1 and { silent = true, symbol = "none", lineStyle = { color = LINE }, label = { show = false }, data = { { xAxis = pass }, { yAxis = 3 } } } or nil }
  end
  local axis = { scale = true, splitLine = { lineStyle = { color = GRID } }, axisLine = { lineStyle = { color = LINE } }, axisTick = { show = false }, nameLocation = "middle", nameTextStyle = { color = SOFT } }
  local function with(a, b) local o = {} for k, v in pairs(a) do o[k] = v end for k, v in pairs(b) do o[k] = v end return o end
  echarts({ legend = { top = 0, left = 0 }, xAxis = with(axis, { name = "Assessment, of 100", nameGap = 26 }), yAxis = with(axis, { name = "Interview, of 5", nameGap = 30 }), series = series }, { h = 290, alt = "Assessment score and interview score of each person" })
end

newpage()
heading("The strongest five", { size = 18 })
text("Suggested for a last conversation. The blue line is the person, the pale area what is usual for the role.")
for i = 1, 5 do
  local p = ranked[i]
  local best, least = 1, 1
  for k, v in ipairs(p.scores) do if v > p.scores[best] then best = k end if v < p.scores[least] then least = k end end
  local r = p.role == roles[1] and 1 or p.role == roles[2] and 2 or 3
  row{
    column{ text("**" .. i .. ". " .. p.name .. "**", { size = 16 }), note(p.role .. " · interview " .. fmt(p.interview, 1)), text("Strongest in **" .. skills[best]:lower() .. "**. Ask about " .. skills[least]:lower() .. ".") , gap = 4 },
    echarts({ series = { { type = "gauge", min = 0, max = 100, startAngle = 90, endAngle = -270, radius = "96%", pointer = { show = false }, progress = { show = true, width = 9, roundCap = true }, axisLine = { lineStyle = { width = 9, color = { { 1, GRID } } } }, axisTick = { show = false }, splitLine = { show = false }, axisLabel = { show = false }, detail = { offsetCenter = { 0, 0 }, fontSize = 20, color = "#1f2430" }, data = { { value = p.score } } } } }, { h = 92, alt = "Score of " .. p.name .. ": " .. p.score }),
    echarts({
      grid = { left = 24, right = 24, top = 8, bottom = 20 },
      xAxis = { type = "category", data = skills, boundaryGap = false, axisTick = { show = false }, axisLine = { show = false }, axisLabel = { fontSize = 9, color = SOFT, interval = 0 } },
      yAxis = { show = false, min = 25, max = 95 },
      series = { { type = "line", data = usual[r], smooth = 0.3, symbol = "none", lineStyle = { width = 0 }, areaStyle = { color = "#eef1f5" } }, { type = "line", data = p.scores, smooth = 0.3, symbolSize = 6, lineStyle = { width = 2.2 }, itemStyle = { color = color } } },
    }, { h = 92, alt = "Skills of " .. p.name }),
    widths = { 5, 2, 6 }, align = "center", gap = 18,
  }
  line{ color = GRID }
end
note("All people and numbers here are made up. A score says how someone did on one day; decide with the whole person in mind. Charts are drawn by Apache ECharts.")
footer(client .. " · hiring round · {page} of {pages}")
