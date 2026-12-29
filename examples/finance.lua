-- A quarterly report: cover, summary, results and every transaction.
-- All numbers are generated, so it is sample data.
local navy, ink, soft, pale = "#14213d", "#1d1d22", "#64646f", "#f3f5f9"
local W, H, STEP = 794, 1123, 1163
local n = {}
local function add(kind, p) p.kind = kind n[#n + 1] = p end
local function text(x, y, w, s, p) p = p or {} p.x, p.y, p.w, p.text = x, y, w, s p.size = p.size or 13 p.fill = p.fill or ink add("text", p) end
local function page(i) return (i - 1) * STEP end

math.randomseed(7)
local months = { "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec" }
local units = { { "Software", 52, 0.31 }, { "Services", 34, 0.62 }, { "Hardware", 21, 0.78 } }
local rows = {}
for m, month in ipairs(months) do
  for u, unit in ipairs(units) do
    local grow = 1 + (m - 6) * (0.035 - u * 0.012)
    local rev = math.floor(unit[2] * grow * (0.92 + math.random() * 0.16) * 1000)
    local plan = math.floor(unit[2] * 1.02 * (1 + (m - 6) * 0.01) * 1000)
    rows[#rows + 1] = { month, "Q" .. math.ceil(m / 3), unit[1], rev, plan, math.floor(rev * unit[3] * (0.95 + math.random() * 0.1)) }
  end
end

-- cover
add("rect", { x = 0, y = 0, w = W, h = H, fill = navy })
add("custom", { x = 0, y = 380, w = W, h = 460, code = [[
for i = 0, 26 do
  local pts = {}
  for x = 0, w, 14 do
    pts[#pts + 1] = { x, h - i * 13 - 70 - 60 * math.sin(x / 120 + i / 5) * (i / 26) - x * 0.12 }
  end
  path{ points = pts, stroke = i % 6 == 0 and "#fca311" or "#4b6090", stroke_w = i % 6 == 0 and 2 or 1 }
end]] })
text(72, 110, 650, "Annual results", { size = 58, bold = true, fill = "#ffffff" })
text(72, 194, 560, "Lentvaris Group, 2026\nSample report with generated numbers", { size = 18, fill = "#c4cde0" })
text(72, 1010, 300, "Contents: 2 Summary", { fill = "#ffffff", link = "#2" })
text(72, 1032, 300, "3 Results by unit", { fill = "#ffffff", link = "#3" })
text(72, 1054, 300, "4 Monthly detail", { fill = "#ffffff", link = "#4" })

local function header(i, title)
  local y = page(i)
  text(72, y + 40, 300, "Lentvaris Group", { size = 11, fill = soft, ["repeat"] = true })
  text(422, y + 40, 300, "Annual results 2026", { size = 11, fill = soft, align = "right", ["repeat"] = true })
  add("line", { x = 72, y = y + 62, w = 650, h = 0, stroke = "#d5d9e3", stroke_w = 1, ["repeat"] = true })
  text(72, y + 84, 650, title, { size = 28, bold = true, fill = navy })
  text(72, y + 1072, 650, "{page} / {pages}", { size = 11, fill = soft, align = "center", ["repeat"] = true })
end

-- summary
header(2, "Summary")
text(72, page(2) + 136, 650, [[
Revenue was **{{ fmt(sum(book.revenue) / 1000, 0) }} thousand €**, {{ fmt(math.abs(100 * (sum(book.revenue) / sum(book.plan) - 1)), 1) }} % {{ sum(book.revenue) >= sum(book.plan) and "above" or "below" }} plan. Costs took {{ fmt(100 * sum(book.cost) / sum(book.revenue), 0) }} % of it.

## What moved
- **{{ byunit.unit[1] }}** brought in the most, with {{ fmt(byunit.revenue[1] / 1000, 0) }} thousand €.
- The strongest month was *{{ best.month[1] }}*, the weakest *{{ best.month[#best.month] }}*.
- {{ count(late.month) }} of 36 unit-months missed plan by more than 5 %.]], { md = true, size = 14 })
local kpi = { { "Revenue", "sum(book.revenue)" }, { "Plan", "sum(book.plan)" }, { "Profit", "sum(book.revenue) - sum(book.cost)" } }
for i, k in ipairs(kpi) do
  local x = 72 + (i - 1) * 222
  add("rect", { x = x, y = page(2) + 372, w = 206, h = 92, fill = pale, radius = 8 })
  text(x + 16, page(2) + 386, 174, k[1], { fill = soft })
  text(x + 16, page(2) + 408, 174, "{{ fmt((" .. k[2] .. ") / 1000, 0) }} k€", { size = 26, bold = true, fill = navy })
end
add("chart", { x = 72, y = page(2) + 500, w = 650, h = 260, type = "stacked", data = "book", xcol = "month", ycols = { "revenue" }, by = "unit", title = "Revenue by month and unit", unit = " €" })
add("chart", { x = 72, y = page(2) + 794, w = 312, h = 236, type = "line", data = "book", xcol = "month", ycols = { "revenue", "plan" }, title = "Revenue against plan" })
add("chart", { x = 410, y = page(2) + 794, w = 312, h = 236, type = "pie", data = "book", xcol = "unit", ycols = { "revenue" }, title = "Share of revenue" })

-- results
header(3, "Results by unit")
text(72, page(3) + 136, 650, "Thousand €. The difference is revenue against plan.", { fill = soft })
add("table", { x = 72, y = page(3) + 168, w = 650, h = 130, data = "byunit", total = false, size = 13,
  cols = { "unit", "revenue", "plan", "diff", "margin" }, heads = { "Unit", "Revenue", "Plan", "Difference", "Margin" },
  style = [[
if col == "diff" then return { text = (value > 0 and "+" or "") .. fmt(value, 1) .. " %", color = value < 0 and "#b3261e" or "#006c10", bold = true } end
if col == "margin" then return { text = fmt(value, 0) .. " %", bar = value / 100 } end
if col ~= "unit" then return fmt(value / 1000, 0) end]] })
text(72, page(3) + 320, 650, "Revenue by quarter", { size = 18, bold = true, fill = navy })
add("table", { x = 72, y = page(3) + 356, w = 650, h = 130, data = "quarters", size = 13, total = true, heads = { "Unit", "Q1", "Q2", "Q3", "Q4", "Year" },
  style = [[
if col == "total" then return { bold = true } end
if col ~= "unit" then local part = (value - 50000) / 250000 return { fill = part > 0.45 and "#cfe0f7" or part > 0.2 and "#e6effa" or nil } end]] })
add("chart", { x = 72, y = page(3) + 530, w = 312, h = 260, type = "bar", data = "byunit", xcol = "unit", ycols = { "revenue", "plan" }, title = "Revenue and plan" })
add("chart", { x = 410, y = page(3) + 530, w = 312, h = 260, type = "scatter", data = "book", xcol = "revenue", ycols = { "cost" }, by = "unit", title = "Cost against revenue, by month" })
add("chart", { x = 72, y = page(3) + 826, w = 650, h = 200, type = "hbar", data = "best", xcol = "month", ycols = { "revenue" }, sort = "value", limit = 6, title = "Six best months", unit = " €" })

-- detail
header(4, "Monthly detail")
add("table", { x = 72, y = page(4) + 140, w = 650, h = 900, data = "book", total = true, size = 12, cols = { "month", "unit", "revenue", "plan", "cost" }, heads = { "Month", "Unit", "Revenue", "Plan", "Cost" },
  style = [[if col == "revenue" and value < row.plan * 0.95 then return { color = "#b3261e", bold = true } end]] })

return {
  title = "Annual results 2026",
  page = { w = W, h = H, count = 4 },
  data = {
    { name = "book", cols = { "month", "quarter", "unit", "revenue", "plan", "cost" }, rows = rows },
    { name = "byunit", lua = [[
local rev, plan, cost = groupby(book.unit, book.revenue), groupby(book.unit, book.plan), groupby(book.unit, book.cost)
local out = {}
for unit, r in pairs(rev) do
  out[#out + 1] = { unit = unit, revenue = r, plan = plan[unit], diff = 100 * (r / plan[unit] - 1), margin = 100 * (1 - cost[unit] / r) }
end
return sortby(out, "revenue", true)]] },
    { name = "quarters", lua = [[return pivot(book, "unit", "quarter", "revenue")]] },
    { name = "best", lua = [[
local out = {}
for month, r in pairs(groupby(book.month, book.revenue)) do out[#out + 1] = { month = month, revenue = r } end
return sortby(out, "revenue", true)]] },
    { name = "late", lua = [[return where(rows(book), function(r) return r.revenue < r.plan * 0.95 end)]] },
  },
  nodes = n,
}
