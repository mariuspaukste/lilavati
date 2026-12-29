-- The document the editor opens with. Files are Lua, so they can compute things.
local regions = { "North", "South", "East", "West" }
local months = { "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec" }
local weight = { North = 1.3, South = 0.8, East = 1.05, West = 0.6 }

local rows = {}
for m, month in ipairs(months) do
  for r, region in ipairs(regions) do
    local wave = 1 + 0.35 * math.sin(m / 12 * 2 * math.pi + r)
    local amount = math.floor(9000 * weight[region] * wave)
    rows[#rows + 1] = { month, region, amount, math.floor(amount * (0.58 + 0.03 * r)) }
  end
end

local ink, soft, blue = "#191919", "#666666", "#257de0"
local nodes = {}
local function add(kind, p) p.kind = kind nodes[#nodes + 1] = p end

add("text", { x = 48, y = 44, w = 440, text = "Sales report", size = 34, bold = true, fill = ink })
add("text", { x = 48, y = 92, w = 440, size = 14, fill = soft,
  text = "{{ input.region == '' and 'All regions' or input.region }}, sample data" })
add("input", { x = 566, y = 44, w = 180, h = 54, name = "region", label = "Region", column = "region" })

local cards = {
  { "Revenue", "{{ fmt(sum(sales.amount), 0) }} €" },
  { "Costs", "{{ fmt(sum(sales.cost), 0) }} €" },
  { "Margin", "{{ fmt(100 * (1 - sum(sales.cost) / math.max(1, sum(sales.amount))), 1) }} %" },
}
for i, c in ipairs(cards) do
  local x = 48 + (i - 1) * 238
  add("rect", { x = x, y = 134, w = 222, h = 88, radius = 10, fill = "#f1f5fb" })
  add("text", { x = x + 16, y = 146, w = 190, size = 13, fill = soft, text = c[1] })
  add("text", { x = x + 16, y = 168, w = 190, size = 28, bold = true, fill = ink, text = c[2] })
end

add("chart", { x = 48, y = 252, w = 698, h = 280, type = "area", title = "Revenue by month",
  data = "sales", xcol = "month", ycols = { "amount" } })
add("chart", { x = 48, y = 566, w = 338, h = 250, type = "bar", title = "Revenue and costs by region",
  data = "sales", xcol = "region", ycols = { "amount", "cost" } })
add("custom", { x = 418, y = 566, w = 328, h = 200, code = [[
-- A widget of your own: progress towards a goal.
local got, goal = sum(sales.amount), input.goal * 1000
local part = math.min(1, got / goal)
text{ x=0, y=15, text="Yearly goal", size=14.4, bold=true }
rect{ x=0, y=40, w=w, h=26, r=13, fill="#e9eef5" }
rect{ x=0, y=40, w=math.max(26, w*part), h=26, r=13, fill="#257de0", tip=fmt(got, 0) .. " € so far" }
text{ x=0, y=92, text=fmt(100 * got / goal, 0) .. " % of " .. fmt(goal, 0) .. " €", size=14, fill="#666666" }
]] })
add("input", { x = 418, y = 684, w = 328, h = 46, control = "slider", name = "goal", label = "Goal, thousand €", min = 100, max = 600, value = 400 })
add("text", { x = 418, y = 750, w = 328, size = 14, fill = "#006c10", bold = true,
  text = "Goal reached.", show = "sum(sales.amount) >= input.goal * 1000" })
add("table", { x = 48, y = 850, w = 698, h = 230, data = "sales", total = true })

return {
  title = "Sales report",
  page = { w = 794, h = 1123, color = "#ffffff", count = 1 },
  data = { { name = "sales", cols = { "month", "region", "amount", "cost" }, rows = rows } },
  nodes = nodes,
}
