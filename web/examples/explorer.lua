-- Drill-down: tap a country, then a city, and the page goes one level deeper.
local ink, soft, card = "#132029", "#5d6b75", "#ffffff"
local n = {}
local function add(kind, p) p.kind = kind n[#n + 1] = p end
local function text(x, y, w, s, p) p = p or {} p.x, p.y, p.w, p.text = x, y, w, s p.size = p.size or 14 p.fill = p.fill or ink add("text", p) end

math.randomseed(3)
local places = { Lithuania = { "Vilnius", "Kaunas", "Klaipėda" }, Latvia = { "Riga", "Liepāja" }, Estonia = { "Tallinn", "Tartu", "Pärnu" }, Poland = { "Warszawa", "Kraków", "Gdańsk", "Łódź" } }
local order, goods = { "Lithuania", "Latvia", "Estonia", "Poland" }, { "Coffee", "Tea", "Cakes", "Sandwiches", "Gifts" }
local rows = {}
for _, country in ipairs(order) do
  for c, city in ipairs(places[country]) do
    for m = 1, 12 do
      for g, good in ipairs(goods) do
        local v = (900 - c * 160) * (country == "Poland" and 1.6 or 1) / (g * 0.6 + 0.5) * (1 + 0.25 * math.sin(m / 2 + g)) * (0.8 + math.random() * 0.4)
        rows[#rows + 1] = { country, city, string.format("2026-%02d-01", m), good, math.floor(v) }
      end
    end
  end
end

text(40, 32, 800, "Café sales 2026", { size = 30, bold = true })
-- breadcrumbs: each step back is a link that clears a level
add("text", { x = 40, y = 78, w = 130, size = 15, text = "All countries", bold = true, fill = "#257de0", link = "input.country=&city=" })
text(160, 78, 200, "›  {{ filter.country }}", { size = 15, bold = true, show = "filter.country", link = "input.city=", fill = "#257de0" })
text(330, 78, 260, "›  {{ filter.city }}", { size = 15, bold = true, show = "filter.city" })
text(40, 104, 900, "{{ filter.city and 'Tap a product to see only that.' or filter.country and 'Tap a city to go deeper.' or 'Tap a country to go deeper.' }} Sample data.", { fill = soft })
add("input", { x = 700, y = 36, w = 160, h = 54, input = "country", label = "Country", column = "country" })
add("input", { x = 880, y = 36, w = 160, h = 54, input = "city", label = "City", column = "city", show = "filter.country" })

local function panel(x, y, w, h) add("rect", { x = x, y = y, w = w, h = h, fill = card, radius = 12, shadow = 8 }) end
panel(40, 150, 490, 330)
add("chart", { x = 62, y = 170, w = 446, h = 292, type = "hbar", data = "sales", xcol = "country", ycols = { "amount" }, sort = "value", title = "By country", size = 13, unit = " €", show = "not filter.country" })
add("chart", { x = 62, y = 170, w = 446, h = 292, type = "hbar", data = "sales", xcol = "city", ycols = { "amount" }, sort = "value", title = "By city", size = 13, unit = " €", show = "filter.country and not filter.city" })
add("chart", { x = 62, y = 170, w = 446, h = 292, type = "hbar", data = "sales", xcol = "product", ycols = { "amount" }, sort = "value", title = "By product", size = 13, unit = " €", show = "filter.city" })
panel(550, 150, 490, 330)
add("chart", { x = 572, y = 170, w = 446, h = 292, type = "line", data = "bymonth", xcol = "month", ycols = { "amount" }, title = "By month", size = 13, unit = " €" })
panel(40, 500, 1000, 200)
add("table", { x = 54, y = 512, w = 972, h = 180, data = "grid", size = 13, clip = true, style = [[
if col == "product" then return end
local top = 0
for k, v in pairs(row) do if k ~= "product" and k ~= "total" and v > top then top = v end end
if col == "total" then return { text = fmt(value, 0), bold = true } end
return { text = fmt(value, 0), fill = value > 0.92 * top and "#cfe0f7" or nil }]] })

return {
  title = "Café explorer",
  page = { w = 1080, h = 730, color = "#eef2f5" },
  data = {
    { name = "sales", cols = { "country", "city", "date", "product", "amount" }, rows = rows },
    { name = "bymonth", lua = [[
local out, sums = {}, groupby(sales.date, sales.amount)
for d, v in pairs(sums) do out[#out + 1] = { date = d, month = datefmt(d, "MMM"), amount = v } end
return sortby(out, "date")]] },
    { name = "grid", lua = [[
local key = filter.country and sales.city or sales.country
return sortby(pivot({ product = sales.product, place = key, amount = sales.amount }, "product", "place", "amount"), "total", true)]] },
  },
  nodes = n,
}
