-- A fund factsheet: what it is, how it did, what is in it, how risky it is.
-- The returns, the calendar years, the swings and the worst fall are all
-- worked out from one table of monthly prices. Everything here is invented.
local ink, soft, line, navy, gold = "#1b2433", "#667085", "#d9dee7", "#16335b", "#c08a2d"
local W, H, STEP = 794, 1123, 1163
local n, page = {}, 1
local function add(p) p.kind = p.kind or "text" if p.kind == "text" or p.kind == "html" then p.fill = p.fill or ink end n[#n + 1] = p end
local function Y(y) return (page - 1) * STEP + y end
local function head(x, y, w, s)
  add{ x = x, y = Y(y), w = w, size = 15, bold = true, text = s, bind = { fill = "setting.color" } }
  add{ kind = "line", x = x, y = Y(y + 23), w = w, h = 0, stroke = navy, stroke_w = 1.5, bind = { stroke = "setting.color" } }
end
for p = 1, 2 do
  page = p
  add{ kind = "rect", x = 0, y = Y(0), w = W, h = p == 1 and 124 or 58, fill = navy, bind = { fill = "setting.color" } }
  add{ x = 48, y = Y(1084), w = 560, size = 10.5, fill = soft, text = "{{ setting.house }}. Sample document: the fund, its prices and its holdings are invented.", ["repeat"] = true }
  add{ x = 646, y = Y(1084), w = 100, size = 10.5, align = "right", fill = soft, text = "{page} / {pages}", ["repeat"] = true }
end

page = 1
add{ x = 48, y = 24, w = 520, size = 13, bold = true, fill = "#e6c27a", text = "{{ setting.house }}" }
add{ x = 48, y = 44, w = 560, size = 30, bold = true, fill = "#ffffff", text = "{{ setting.fund }}" }
add{ x = 48, y = 86, w = 560, size = 14, fill = "#d5deec", text = "Share class {{ setting.class }}, in euros" }
add{ x = 546, y = 48, w = 200, size = 13, align = "right", leading = 1.45, fill = "#d5deec", text = "Factsheet\n{{ datefmt(last.month[1], 'MMMM YYYY') }}" }

head(48, 146, 440, "What the fund does")
add{ x = 48, y = 178, w = 440, size = 13, leading = 1.5, text = "{{ setting.about }}" }
head(512, 146, 234, "Key facts")
add{ kind = "html", x = 512, y = 174, w = 234, html = [[
<style>td { padding: 5px 0; font-size: 12.5px; border-bottom: 1px solid #e6eaf0 } td.v { text-align: right }</style>
<table style="width:100%">{% for _, r in ipairs(rows(facts)) do %}<tr><td style="color:#667085">{{ r.fact }}</td><td class="v"><b>{{ r.value }}</b></td></tr>{% end %}<tr><td style="color:#667085">Price</td><td class="v"><b>{{ fmt(last.fund[1], 2) }} €</b></td></tr></table>]] }

head(48, 330, 440, "Risk")
add{ kind = "custom", x = 48, y = 364, w = 440, h = 74, name = "Risk scale", code = [[
local cw = w / 7
for i = 1, 7 do
  local on = i == setting.risk
  rect{ x = (i - 1) * cw + 2, y = on and 0 or 5, w = cw - 4, h = on and 40 or 30, r = 4, fill = on and setting.color or "#e8ecf3" }
  text{ x = (i - 0.5) * cw, y = 25, text = i, size = on and 18 or 14, bold = true, align = "center", fill = on and "#ffffff" or "#667085" }
end
text{ x = 2, y = 62, w = w / 2 - 6, text = "Lower risk, usually lower return", size = 11.5, fill = "#667085" }
text{ x = w - 2, y = 62, w = w / 2 - 6, text = "Higher risk, usually higher return", size = 11.5, align = "right", fill = "#667085" }]] }

head(48, 462, 698, "Growth of 100 €")
add{ kind = "custom", x = 48, y = 496, w = 698, h = 270, name = "Growth", code = [[
local a, b, names = prices.fund, prices.index, prices.month
local base, count = { a[1], b[1] }, #a
local hi = 0
for i = 1, count do hi = math.max(hi, a[i] / base[1], b[i] / base[2]) end
local top, lo = math.ceil(hi * 5) * 20, 80
local left, right, bottom, up = 34, w - 118, h - 24, 10
local function X(i) return left + (i - 1) / (count - 1) * (right - left) end
local function Yv(v) return bottom - (v - lo) / (top - lo) * (bottom - up) end
for v = lo, top, 20 do
  path{ points = { { left, Yv(v) }, { right, Yv(v) } }, stroke = v == 100 and "#9aa5b8" or "#e6eaf0" }
  text{ x = left - 8, y = Yv(v) + 4, text = v, size = 11, align = "right", fill = "#667085" }
end
local last = -100
for i = 1, count do if names[i]:sub(6, 7) == "12" and X(i) - last > 34 then
  last = X(i) + (i == 1 and 34 or 0)
  text{ x = X(i), y = h - 6, text = i == 1 and datefmt(names[i], "MMM YYYY") or datefmt(names[i], "YYYY"), size = 11, align = i == 1 and "left" or "center", fill = "#667085" }
end end
for s, t in ipairs{ b, a } do
  local pts, col = {}, s == 1 and "#a3adbd" or setting.color
  for i = 1, count do pts[i] = { X(i), Yv(t[i] / t[1] * 100) } end
  path{ points = pts, stroke = col, stroke_w = s == 1 and 1.8 or 2.6 }
  local e = pts[count]
  ellipse{ x = e[1] - 3.5, y = e[2] - 3.5, w = 7, h = 7, fill = col }
  text{ x = e[1] + 10, y = e[2] - 2, text = s == 1 and "Index" or "Fund", size = 12.5, bold = true, fill = s == 1 and "#667085" or col }
  text{ x = e[1] + 10, y = e[2] + 13, text = fmt(t[count] / t[1] * 100, 0) .. " €", size = 12.5, fill = "#1b2433" }
end
for i = 1, count do
  rect{ x = X(i) - 4, y = up, w = 8, h = bottom - up, fill = "#ffffff00", tip = datefmt(names[i], "MMMM YYYY") .. ": fund " .. fmt(a[i] / a[1] * 100, 1) .. ", index " .. fmt(b[i] / b[1] * 100, 1) }
end]] }

head(48, 790, 440, "Calendar years, %")
add{ kind = "chart", x = 48, y = 820, w = 440, h = 236, type = "bar", data = "years", xcol = "year", ycols = { "fund", "index" }, size = 11.5, colors = { navy, "#b4bdcb" }, bind = { colors = "setting.color .. ' #b4bdcb'" } }
head(512, 790, 234, "Return to date")
add{ kind = "html", x = 512, y = 820, w = 234, html = [[
<style>td, th { padding: 6px 0; font-size: 12.5px; border-bottom: 1px solid #e6eaf0; text-align: right } .k { text-align: left; color: #667085 }</style>
<table style="width:100%"><tr><th class="k"> </th><th>Fund</th><th>Index</th></tr>
{% for _, r in ipairs(rows(periods)) do %}<tr><td class="k">{{ r.period }}</td><td><b>{{ fmt(r.fund, 1) }} %</b></td><td>{{ fmt(r.index, 1) }} %</td></tr>{% end %}</table>
<p style="font-size:11.5px;line-height:1.45;color:#667085;margin:8px 0 0">After fees. Periods over one year are per year. The past says little about the future.</p>]] }

page = 2
add{ x = 48, y = Y(20), w = 500, size = 16, bold = true, fill = "#ffffff", text = "{{ setting.fund }}" }
add{ x = 546, y = Y(22), w = 200, size = 13, align = "right", fill = "#d5deec", text = "{{ datefmt(last.month[1], 'MMMM YYYY') }}" }
head(48, 84, 440, "Ten largest holdings")
add{ kind = "table", x = 48, y = Y(114), w = 440, h = 270, data = "holdings", size = 12.5, cols = { "company", "country", "sector", "share" }, heads = { "Company", "Country", "Sector", "Share" }, style = [[if col == "share" then return { text = fmt(value, 1) .. " %", bar = value / 8 } end]] }
add{ x = 48, y = Y(392), w = 440, size = 12, fill = soft, text = "Together {{ fmt(sum(holdings.share), 1) }} % of the fund, which owns {{ setting.count }} companies." }
head(512, 84, 234, "Where the companies are")
add{ kind = "chart", x = 512, y = Y(116), w = 234, h = 290, type = "pie", data = "regions", xcol = "region", ycols = { "share" }, size = 12, colors = { navy, "#3f6ca6", "#83a5cf", gold, "#b4bdcb" } }
head(48, 436, 340, "What they do, % of the fund")
add{ kind = "chart", x = 48, y = Y(466), w = 340, h = 270, type = "hbar", data = "sectors", xcol = "sector", ycols = { "fund", "index" }, size = 12, bind = { colors = "setting.color .. ' #b4bdcb'" } }
head(412, 436, 334, "How bumpy the ride was")
add{ kind = "html", x = 412, y = Y(466), w = 334, html = [[
<style>td, th { padding: 7px 0; font-size: 12.5px; border-bottom: 1px solid #e6eaf0; text-align: right } .k { text-align: left; color: #667085 }</style>
<table style="width:100%"><tr><th class="k">Last {{ #prices.fund - 1 }} months</th><th>Fund</th><th>Index</th></tr>
{% for _, r in ipairs(rows(risk)) do %}<tr><td class="k">{{ r.what }}</td><td><b>{{ r.fund }}</b></td><td>{{ r.index }}</td></tr>{% end %}</table>
<p style="font-size:12px;line-height:1.5;color:#667085">Swings are the usual distance of a year's return from its average. The worst fall runs from a peak to the lowest point after it.</p>]] }
head(48, 762, 698, "What moved the fund this month")
add{ x = 48, y = Y(796), w = 698, size = 13, leading = 1.55, md = true, text = "{{ setting.comment }}" }
head(48, 944, 698, "Please note")
add{ x = 48, y = Y(976), w = 698, size = 11, leading = 1.5, fill = soft, text = "This is information, not advice, and no offer to buy anything. The value of shares can fall as well as rise, and you may get back less than you put in. Returns in other currencies depend on exchange rates. Read the prospectus and the key information document before you decide, and ask an independent adviser if you are not sure. The risk level uses past swings and may change. Fees and taxes on your own account are not included." }

math.randomseed(31)
local prices, f, x = {}, 100, 100
for m = 0, 72 do
  local y, mm = 2020 + (11 + m) // 12, (11 + m) % 12 + 1
  if m > 0 then
    local market = (math.random() + math.random() + math.random() - 1.5) * 6.2 + 0.62 + (m >= 13 and m <= 21 and -2.3 or 0)
    x = x * (1 + market / 100)
    f = f * (1 + (market * 0.9 + (math.random() - 0.5) * 2.4 + 0.26) / 100)
  end
  prices[#prices + 1] = { string.format("%d-%02d-01", y, mm), math.floor(f * 100 + 0.5) / 100, math.floor(x * 100 + 0.5) / 100 }
end
return {
  title = "Fund factsheet",
  page = { w = W, h = H, count = 2, flow = "pages" },
  settings = {
    { name = "house", label = "Company", type = "text", value = "Baltos burės Asset Management", group = "Branding" },
    { name = "color", label = "Main color", type = "color", value = navy, group = "Branding" },
    { name = "fund", label = "Fund", type = "text", value = "Northern Sea Equity Fund", group = "Fund" },
    { name = "class", label = "Share class", type = "text", value = "A, accumulating", group = "Fund" },
    { name = "count", label = "Number of companies", type = "number", value = 48, group = "Fund" },
    { name = "risk", label = "Risk level, 1 to 7", type = "number", value = 4, group = "Fund" },
    { name = "about", label = "What the fund does", type = "long", group = "Words", value = "The fund buys shares of about fifty companies around the Baltic and the North Sea and keeps them for years. It looks for firms that earn more than they need, owe little and are led by people who own shares themselves. It compares itself with an index of the region, but doesn't copy it. It suits people who can leave their money alone for at least seven years." },
    { name = "comment", label = "Comment", type = "long", group = "Words", value = "**Ships and wind helped.** Vėtrungė Marine reported full order books until 2029, and Havblå Energi connected its second wind park earlier than planned.\n\n**Shops didn't.** Christmas trade started slowly, and Torgkompaniet lowered its forecast. We kept our shares, because the company has no debt and its web shop is growing.\n\nWe sold the last shares of a software company that had become too expensive for us, and began buying a maker of heat pumps." },
  },
  data = {
    { name = "facts", cols = { "fact", "value" }, rows = { { "Started", "December 2020" }, { "Size", "312 million €" }, { "Yearly fee", "1.15 %" }, { "Entry fee", "none" }, { "Trading", "every working day" }, { "Based in", "Vilnius" }, { "Managers", "L. Pavyzdė, O. Prøve" } } },
    { name = "prices", cols = { "month", "fund", "index" }, rows = prices },
    { name = "holdings", cols = { "company", "country", "sector", "share" }, rows = {
      { "Vėtrungė Marine", "Lithuania", "Industry", 6.4 }, { "Havblå Energi", "Norway", "Energy", 5.8 }, { "Fjordbank", "Denmark", "Finance", 5.1 }, { "Skog & Papir", "Sweden", "Materials", 4.7 }, { "Laine Medical", "Finland", "Health", 4.4 },
      { "Torgkompaniet", "Norway", "Shops", 3.9 }, { "Merevaik Data", "Estonia", "Technology", 3.6 }, { "Nordlys Foods", "Denmark", "Food", 3.3 }, { "Dzintars Rail", "Latvia", "Industry", 3.0 }, { "Hafen Nord", "Germany", "Industry", 2.8 } } },
    { name = "regions", cols = { "region", "share" }, rows = { { "Sweden", 29 }, { "Denmark", 23 }, { "Norway", 19 }, { "Finland", 14 }, { "Baltics and others", 15 } } },
    { name = "sectors", cols = { "sector", "fund", "index" }, rows = { { "Industry", 27, 24 }, { "Finance", 16, 22 }, { "Health", 14, 17 }, { "Technology", 12, 9 }, { "Energy", 11, 8 }, { "Food and shops", 11, 12 }, { "Materials", 9, 8 } } },
    { name = "last", lua = [[local n = #prices.month return { { month = prices.month[n], fund = prices.fund[n], index = prices.index[n] } }]] },
    { name = "years", lua = [[
local ends, out = {}, {}
for i, m in ipairs(prices.month) do if m:sub(6, 7) == "12" then ends[#ends + 1] = i end end
for k = 2, #ends do
  local a, b = ends[k - 1], ends[k]
  out[#out + 1] = { year = prices.month[b]:sub(1, 4), fund = (prices.fund[b] / prices.fund[a] - 1) * 100, index = (prices.index[b] / prices.index[a] - 1) * 100 }
end
return out]] },
    { name = "periods", lua = [[
local n, out = #prices.month, {}
local function over(t, months) local r = t[n] / t[n - months] if months > 12 then r = r ^ (12 / months) end return (r - 1) * 100 end
for _, p in ipairs{ { "3 months", 3 }, { "1 year", 12 }, { "3 years", 36 }, { "5 years", 60 }, { "Since start", n - 1 } } do
  out[#out + 1] = { period = p[1], fund = over(prices.fund, p[2]), index = over(prices.index, p[2]) }
end
return out]] },
    { name = "risk", lua = [[
local function look(t)
  local r, mean, peak, fall, good = {}, 0, t[1], 0, 0
  for i = 2, #t do
    r[#r + 1] = t[i] / t[i - 1] - 1 mean = mean + r[#r]
    peak = math.max(peak, t[i]) fall = math.min(fall, t[i] / peak - 1)
    if t[i] > t[i - 1] then good = good + 1 end
  end
  mean = mean / #r
  local s = 0 for _, v in ipairs(r) do s = s + (v - mean) ^ 2 end
  table.sort(r)
  return math.sqrt(s / (#r - 1)) * math.sqrt(12) * 100, fall * 100, r[#r] * 100, r[1] * 100, good / #r * 100
end
local a, b, out = { look(prices.fund) }, { look(prices.index) }, {}
for i, what in ipairs{ "Yearly swings", "Worst fall", "Best month", "Worst month", "Months with a gain" } do out[i] = { what = what, fund = fmt(a[i], i == 5 and 0 or 1) .. " %", index = fmt(b[i], i == 5 and 0 or 1) .. " %" } end
return out]] },
  },
  nodes = n,
}
