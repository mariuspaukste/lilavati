-- A dashboard whose charts are drawn by Apache ECharts: echarts(option). Press
-- a city or a kind of tea, and all other charts follow. Everything is made up.
local color = setting("color", "#257de0", { label = "Brand color", group = "Branding" })
local shop = setting("shop", "Tilia Tea", { label = "Shop", group = "Branding" })
local goal = setting("goal", 2600, { label = "Goal for a year, thousand EUR", group = "Rules", min = 100, max = 6000 })

page{ size = "web", title = shop .. " 2026", margin = 40, gap = 18, color = "#f5f6f8" }
local COLORS = { color, "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2" }
theme{ accent = color, colors = COLORS }
local PALE, DARK, GRID = mix(color, "#ffffff", 0.88), mix(color, "#000000", 0.45), "#e4e7ec"

local months = { "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec" }
local cities = { { "Vilnius", 1 }, { "Kaunas", 0.62 }, { "Klaipėda", 0.48 }, { "Riga", 0.55 }, { "Tartu", 0.3 } }
local teas = {
  { "Green", { "Sencha", 9 }, { "Jasmine", 6 }, { "Matcha", 5 } },
  { "Black", { "Assam", 8 }, { "Ceylon", 7 }, { "Smoked", 2 } },
  { "Herbal", { "Linden", 10 }, { "Mint", 6 }, { "Chamomile", 4 } },
  { "Oolong", { "Light", 4 }, { "Roasted", 3 } },
}
-- Numbers that look like chance and are the same each time.
local seed = 11
local function chance() seed = (seed * 16807) % 2147483647 return seed / 2147483647 end
local sales = {}
for m, month in ipairs(months) do
  local winter = 1 + 0.45 * math.cos((m - 1) / 12 * 2 * math.pi)
  for _, c in ipairs(cities) do for _, t in ipairs(teas) do for i = 2, #t do
    sales[#sales + 1] = { month = month, city = c[1], kind = t[1], tea = t[i][1], amount = t[i][2] * c[2] * winter * (0.75 + chance() * 0.5) * (t[1] == "Green" and 1 + m / 30 or 1) }
  end end end
end

-- What people pressed. Pressing the same place again lets go of it.
local city, kind = input.city or "All", input.kind or "All"
local function sum_of(skip, f)
  local s = 0
  for _, r in ipairs(sales) do
    if (skip == "city" or city == "All" or r.city == city) and (skip == "kind" or kind == "All" or r.kind == kind or r.tea == kind) and f(r) then s = s + r.amount end
  end
  return math.floor(s * 10 + 0.5) / 10
end
local all = sum_of("", function() return true end)

row{
  column{ note("Dashboard · thousand EUR", { color = color, bold = true }), heading(shop .. " in 2026", { size = 30 }), gap = 2 },
  input{ name = "city", label = "City", options = { "All", "Vilnius", "Kaunas", "Klaipėda", "Riga", "Tartu" } },
  input{ name = "kind", label = "Tea", options = { "All", "Green", "Black", "Herbal", "Oolong" } },
  widths = { 4, 1, 1 }, align = "bottom",
}

local by_month = {} for i, m in ipairs(months) do by_month[i] = sum_of("", function(r) return r.month == m end) end
local best = 1 for i, v in ipairs(by_month) do if v > by_month[best] then best = i end end
local function panel(title, words, chart) return card{ heading(title, { size = 16, level = 3 }), note(words), chart, fill = "#ffffff", radius = 14, pad = 18, gap = 6 } end

row{
  kpi("Sales", fmt(all, 0), { fill = "#ffffff", trend = by_month }),
  kpi("Best month", months[best], { note = fmt(by_month[best], 0) .. " thousand EUR", fill = "#ffffff" }),
  kpi("Last quarter", fmt(by_month[10] + by_month[11] + by_month[12], 0), { note = "October to December", fill = "#ffffff" }),
  kpi("Of the goal", fmt(all / goal * 100, 0) .. " %", { note = "of " .. fmt(goal, 0) .. " thousand", fill = "#ffffff" }),
}

row{
  panel("Month by month", "The dashed line is the average month.", echarts({
    xAxis = { type = "category", data = months, boundaryGap = false, axisTick = { show = false }, axisLine = { lineStyle = { color = "#b9c0cc" } } },
    yAxis = { splitLine = { lineStyle = { color = GRID } } },
    series = { { type = "line", name = "Sales", data = by_month, smooth = 0.35, symbolSize = 8, lineStyle = { width = 2.5 },
      areaStyle = { color = { type = "linear", x = 0, y = 0, x2 = 0, y2 = 1, colorStops = { { offset = 0, color = mix(color, "#ffffff", 0.55) }, { offset = 1, color = "#ffffff" } } } },
      markLine = { silent = true, symbol = "none", lineStyle = { color = "#667085" }, label = { formatter = "average {c}", position = "insideMiddleTop" }, data = { { type = "average" } } } } },
  }, { h = 270, alt = "Sales of each month" })),
  panel("Where", "Press a city to see only it.", (function()
    local d = {}
    for i, c in ipairs(cities) do d[i] = { name = c[1], value = sum_of("city", function(r) return r.city == c[1] end), itemStyle = { color = (city == "All" or city == c[1]) and color or mix(color, "#ffffff", 0.65) } } end
    table.sort(d, function(a, b) return a.value < b.value end)
    local names = {} for i, r in ipairs(d) do names[i] = r.name end
    return echarts({
      xAxis = { show = false }, yAxis = { type = "category", data = names, axisTick = { show = false }, axisLine = { show = false } },
      series = { { type = "bar", data = d, barWidth = 22, itemStyle = { borderRadius = { 0, 4, 4, 0 } }, label = { show = true, position = "right", color = "#475467" } } },
    }, { h = 270, pick = "city", alt = "Sales of each city" })
  end)()),
  widths = { 3, 2 },
}

local function rings()
  local out = {}
  for i, t in ipairs(teas) do
    local kids = {}
    for k = 2, #t do kids[k - 1] = { name = t[k][1], value = sum_of("kind", function(r) return r.kind == t[1] and r.tea == t[k][1] end), itemStyle = { color = mix(COLORS[i], "#ffffff", 0.35) } } end
    out[i] = { name = t[1], children = kids, itemStyle = { color = COLORS[i] } }
  end
  return out
end
local flow, names = {}, {}
for i, t in ipairs(teas) do
  names[#names + 1] = { name = t[1], itemStyle = { color = COLORS[i] } }
  for _, c in ipairs(cities) do
    local v = sum_of("", function(r) return r.kind == t[1] and r.city == c[1] end)
    if v > 0 then flow[#flow + 1] = { source = t[1], target = c[1], value = v } end
  end
end
for _, c in ipairs(cities) do names[#names + 1] = { name = c[1], itemStyle = { color = "#98a2b3" } } end
row{
  panel("What", "Kinds inside, teas around them. Press one.", echarts({
    series = { { type = "sunburst", radius = { "16%", "96%" }, nodeClick = false, data = rings(), itemStyle = { borderColor = "#ffffff", borderWidth = 2 }, label = { rotate = "radial", minAngle = 10 } } },
  }, { h = 340, pick = "kind", alt = "Sales of each tea" })),
  panel("From tea to city", "The wider, the more was sold.", echarts({
    series = { { type = "sankey", left = 4, right = 70, top = 8, bottom = 8, nodeGap = 12, data = names, links = flow, lineStyle = { color = "gradient", opacity = 0.35 } } },
  }, { h = 340, alt = "Which teas are sold where" })),
}

-- One value for each day. Weekends are strong, summer is quiet.
local days, most = {}, 0
for i = 0, 364 do
  local d = adddays("2026-01-01", i)
  local v = (1 + 0.4 * math.cos(i / 365 * 2 * math.pi)) * ((i + 4) % 7 >= 5 and 1.6 or 1) * (0.7 + chance() * 0.6) * all / 420
  v = math.floor(v * 10 + 0.5) / 10
  days[i + 1], most = { d, v }, math.max(most, v)
end
panel("Every day", "The darker, the more was sold.", echarts({
  visualMap = { show = false, min = 0, max = most, inRange = { color = { PALE, color, DARK } } },
  calendar = { range = "2026", left = 34, right = 6, top = 24, bottom = 4, cellSize = { "auto", 18 }, yearLabel = { show = false }, dayLabel = { firstDay = 1, color = "#667085" }, monthLabel = { color = "#667085", nameMap = { "J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D" } }, itemStyle = { borderColor = "#ffffff", borderWidth = 2 }, splitLine = { show = false } },
  series = { { type = "heatmap", coordinateSystem = "calendar", data = days } },
}, { h = 160, alt = "Sales of each day of the year" }))

row{
  panel("Goal for the year", "Set it in Customize.", echarts({
    series = { { type = "gauge", startAngle = 200, endAngle = -20, max = 100, radius = "100%", center = { "50%", "62%" }, pointer = { show = false }, progress = { show = true, width = 20, roundCap = true }, axisLine = { roundCap = true, lineStyle = { width = 20, color = { { 1, PALE } } } }, axisTick = { show = false }, splitLine = { show = false }, axisLabel = { show = false },
      detail = { formatter = "{value} %", fontSize = 30, offsetCenter = { 0, "-6%" }, color = "#1f2430" }, title = { offsetCenter = { 0, "26%" }, color = "#667085" }, data = { { value = math.floor(all / goal * 100 + 0.5), name = "of " .. fmt(goal, 0) } } } },
  }, { h = 220, alt = "Share of the goal" })),
  panel("Kinds through the year", "All kinds on top of each other.", (function()
    local series = {}
    for i, t in ipairs(teas) do
      local d = {} for m, month in ipairs(months) do d[m] = sum_of("", function(r) return r.month == month and r.kind == t[1] end) end
      if kind == "All" or sum(d) > 0 then series[#series + 1] = { type = "bar", name = t[1], stack = "all", data = d, barWidth = "62%", itemStyle = { borderColor = "#ffffff", borderWidth = 1, color = COLORS[i] } } end
    end
    return echarts({ legend = { top = 0, left = 0, icon = "roundRect" }, xAxis = { type = "category", data = months, axisTick = { show = false }, axisLine = { lineStyle = { color = "#b9c0cc" } } }, yAxis = { splitLine = { lineStyle = { color = GRID } } }, series = series }, { h = 220, alt = "Sales of each kind of tea by month" })
  end)()),
  widths = { 2, 3 },
}
note("All numbers are made up. The charts are drawn by Apache ECharts.")
