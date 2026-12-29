-- A monthly board page. The script finds what stands out and writes it down.
-- The company and its figures are made up.
local color = setting("color", "#3b4fa8", { label = "Brand color", group = "Branding" })
local company = setting("company", "Audra Bikes", { label = "Company", group = "Branding" })
local goal = setting("goal", 95, { label = "Monthly goal, thousand", group = "Goals" })

page{ size = "screen", title = company .. ", monthly review", margin = 40, flow = "taller", gap = 16 }
theme{ accent = color, colors = { color, "#e0903a", "#4f9d86", "#b65a7f" } }

data("sales", [[
month,shop,amount
Jul,Vilnius,38
Jul,Kaunas,21
Jul,Online,19
Aug,Vilnius,41
Aug,Kaunas,24
Aug,Online,22
Sep,Vilnius,36
Sep,Kaunas,23
Sep,Online,28
Oct,Vilnius,33
Oct,Kaunas,20
Oct,Online,35
Nov,Vilnius,35
Nov,Kaunas,19
Nov,Online,44
Dec,Vilnius,39
Dec,Kaunas,18
Dec,Online,52
]])
data("costs", [[
item,amount
Parts and frames,46
Pay,31
Rent,9
Delivery,7
Advertising,5
Repairs,3
Insurance,2
Other,1.5
]])
local months = facts("sales", { by = "month", value = "amount" })
local shops = facts("sales", { by = "shop", value = "amount" })
local function series(shop) local o = {} for _, r in ipairs(where(rows(sales), function(r) return r.shop == shop end)) do o[#o + 1] = r.amount end return o end
local all = {}
for i, m in ipairs(months.items) do all[i] = m.value end
local spent = sum(costs.amount)
local function pc(v) return fmt(math.abs(v) * 100, 0) .. " %" end

row{
  column{ note(company, { color = color, bold = true }), heading("December in short", { size = 28 }), gap = 2 },
  note("Thousand euros", { align = "right" }), widths = { 3, 1 },
}
row{
  kpi("Sales", fmt(months.last.value), { change = months.change, note = "than " .. months.items[#months.items - 1].name, trend = all }),
  kpi("Online", fmt(series("Online")[6]), { change = series("Online")[6] / series("Online")[5] - 1, note = "than Nov", trend = series("Online") }),
  kpi("Kaunas", fmt(series("Kaunas")[6]), { change = series("Kaunas")[6] / series("Kaunas")[5] - 1, note = "than Nov", trend = series("Kaunas") }),
  kpi("Costs", fmt(spent, 1), { change = -0.034, better = "down", note = "than Nov", trend = { 112, 109, 111, 108, 108.2, spent } }),
}
card{
  text("**What stands out**"),
  text("- Sales " .. (months.change >= 0 and "rose" or "fell") .. " by **" .. pc(months.change) .. "** in " .. months.last.name .. " and are **" .. pc(months.since_first) .. (months.since_first >= 0 and " above" or " below") .. "** " .. months.first.name .. "."
    .. "\n- **" .. shops.best.name .. "** sold most over the half-year, " .. pc(shops.best.share) .. " of everything. " .. shops.worst.name .. " sold least."
    .. "\n- The goal of " .. goal .. " was " .. (months.last.value >= goal and "reached, with **" .. fmt(months.last.value - goal) .. "** to spare" or "missed by **" .. fmt(goal - months.last.value) .. "**") .. "."),
  fill = "#eef0f8", gap = 6,
}
row{
  chart{ "sales", x = "month", y = "amount", by = "shop", type = "stacked", goal = goal, title = "Sales by shop", h = 300 },
  column{ heading("From sales to profit", { size = 15 }), waterfall{ { "Sales", months.last.value }, { "Parts", -46 }, { "Pay", -31 }, { "The rest", -(spent - 77) }, { "Profit", total = true }, h = 270, digits = 1 } },
}
heading("Where the money goes", { size = 15 })
treemap{ "costs", name = "item", value = "amount", digits = 1, h = 220 }
note("An example with an invented company.")
