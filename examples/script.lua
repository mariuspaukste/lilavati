-- The script makes the document, from top to bottom. Change it and look.
local color = setting("color", "#1d7a66", { label = "Brand color", group = "Branding" })
local company = setting("company", "Upės krantas", { label = "Company", group = "Branding" })
local best = setting("best", 3, { label = "How many best cities to show", group = "Content" })

page{ size = "A4", title = company .. ": sales", margin = 56 }
theme{ accent = color }

data("sales", [[
city,month,amount,orders
Vilnius,Oct,18400,212
Vilnius,Nov,21950,248
Vilnius,Dec,26300,291
Kaunas,Oct,12100,160
Kaunas,Nov,12850,171
Kaunas,Dec,15400,195
Klaipėda,Oct,8300,97
Klaipėda,Nov,7900,92
Klaipėda,Dec,9650,118
Šiauliai,Oct,4100,61
Šiauliai,Nov,4650,66
Šiauliai,Dec,5200,74
]])

note(company, { color = color, bold = true })
heading("Sales this autumn")
text("Three months, four cities. **" .. money(sum(sales.amount)) .. "** in all.", { size = 16 })

row{
  kpi("Revenue", money(sum(sales.amount), "EUR", 0)),
  kpi("Orders", fmt(sum(sales.orders))),
  kpi("Average order", money(sum(sales.amount) / sum(sales.orders))),
}

row{
  chart{ "sales", x = "month", y = "amount", by = "city", type = "stacked", title = "By month", h = 250 },
  chart{ "sales", x = "city", y = "amount", type = "hbar", sort = "value", title = "By city", h = 250 },
  widths = { 3, 2 },
}

heading("The best cities")
local cities = {}
for city, amount in pairs(groupby(sales.city, sales.amount)) do cities[#cities + 1] = { city = city, amount = amount } end
for i, c in ipairs(top(cities, best, "amount")) do
  card{
    row{ text(i .. ". **" .. c.city .. "**"), text(money(c.amount), { align = "right" }) },
    stroke = "#d9dee8", fill = "#ffffff", pad = 12,
  }
end

heading("Every row")
table{ "sales", total = true }
footer(company .. ", page {page} of {pages}. All figures are made up.")
