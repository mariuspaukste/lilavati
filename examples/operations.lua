-- A wide operations dashboard . The data is generated.
local bg, card, ink, soft = "#f2f4f8", "#ffffff", "#1b2236", "#667089"
local n = {}
local function add(kind, p) p.kind = kind n[#n + 1] = p end
local function text(x, y, w, s, p) p = p or {} p.x, p.y, p.w, p.text = x, y, w, s p.size = p.size or 13 p.fill = p.fill or ink add("text", p) end
local function panel(x, y, w, h) add("rect", { x = x, y = y, w = w, h = h, fill = card, radius = 10 }) end

math.randomseed(11)
local depots, reasons = { "Vilnius", "Kaunas", "Klaipėda", "Riga", "Tallinn" }, { "Traffic", "Weather", "Loading", "Address", "Vehicle" }
local rows = {}
for day = 1, 28 do
  for d, depot in ipairs(depots) do
    local vol = math.floor((150 - d * 14) * (day % 7 >= 5 and 0.55 or 1) * (0.85 + math.random() * 0.3))
    local late = math.floor(vol * (0.03 + 0.012 * d + (day > 17 and day < 22 and 0.07 or 0)) * (0.7 + math.random() * 0.6))
    rows[#rows + 1] = { day, depot, vol, late, reasons[math.random(#reasons)], math.floor(24 + d * 3 + math.random(14)) }
  end
end

text(32, 24, 500, "Deliveries, last 28 days", { size = 26, bold = true })
text(32, 60, 600, "{{ #trips.day == 0 and 'Nothing matches' or count(unique(trips.depot)) .. ' depots' }}, sample data", { fill = soft })
add("input", { x = 900, y = 22, w = 170, h = 54, name = "depot", label = "Depot", column = "depot" })
add("input", { x = 1086, y = 22, w = 162, h = 54, name = "target", label = "Late target, %", control = "slider", min = 2, max = 15, value = 8 })

local late = "100 * sum(trips.late) / math.max(1, sum(trips.sent))"
local cards = {
  { "Parcels sent", "{{ fmt(sum(trips.sent), 0) }}" },
  { "Late", "{{ fmt(" .. late .. ", 1) }} %" },
  { "Minutes a stop", "{{ fmt(avg(trips.minutes), 0) }}" },
  { "Worst day", "{{ worst.day[1] and 'Day ' .. worst.day[1] or '–' }}" },
}
for i, c in ipairs(cards) do
  local x = 32 + (i - 1) * 308
  panel(x, 96, 292, 96)
  text(x + 20, 110, 250, c[1], { fill = soft })
  text(x + 20, 134, 250, c[2], { size = 30, bold = true })
end
add("ellipse", { x = 600, y = 116, w = 14, h = 14, fill = "#dc3c3d", show = late .. " > input.target" })
add("ellipse", { x = 600, y = 116, w = 14, h = 14, fill = "#0aac23", show = late .. " <= input.target" })

panel(32, 208, 796, 288)
add("chart", { x = 52, y = 224, w = 756, h = 256, type = "area", data = "trips", xcol = "day", ycols = { "sent", "late" }, title = "Parcels a day" })
panel(844, 208, 404, 288)
add("custom", { x = 864, y = 224, w = 364, h = 256, code = [[
-- Heat map: late share by depot and week.
text{ x=0, y=15, text="Late share by week, %", size=14.4, bold=true }
local seen, sent, late = unique(trips.depot), {}, {}
for i, d in ipairs(trips.depot) do
  local k = d .. math.ceil(trips.day[i] / 7)
  sent[k] = (sent[k] or 0) + trips.sent[i]
  late[k] = (late[k] or 0) + trips.late[i]
end
local cw, ch = (w - 70) / 4, math.min(40, (h - 50) / math.max(1, #seen))
local shades = { "#e6effa", "#b6d5f8", "#84b9f3", "#519ced", "#2370cd", "#0f4a96" }
for r, d in ipairs(seen) do
  local y = 48 + (r - 1) * ch
  text{ x=0, y=y + ch/2 + 4, w=64, text=d, size=12, fill="#666666" }
  for wk = 1, 4 do
    local v = 100 * late[d .. wk] / math.max(1, sent[d .. wk])
    local s = math.max(1, math.min(6, math.floor(v / 3) + 1))
    rect{ x=70 + (wk-1)*cw, y=y, w=cw-2, h=ch-2, fill=shades[s], tip=d .. ", week " .. wk .. ": " .. fmt(v, 1) .. " % late" }
    text{ x=70 + (wk-0.5)*cw, y=y + ch/2 + 4, text=fmt(v, 0), size=12, align="center", fill=s > 3 and "#ffffff" or "#191919" }
  end
end
for wk = 1, 4 do text{ x=70 + (wk-0.5)*cw, y=40, text="Week " .. wk, size=12, align="center", fill="#666666" } end]] })

panel(32, 512, 390, 256)
add("chart", { x = 52, y = 528, w = 350, h = 224, type = "hbar", data = "trips", xcol = "reason", ycols = { "late" }, sort = "value", title = "Why parcels were late" })
panel(438, 512, 390, 256)
add("chart", { x = 458, y = 528, w = 350, h = 224, type = "bar", data = "depots", xcol = "depot", ycols = { "share" }, goal = 8, unit = "%", title = "Late share by depot" })
panel(844, 512, 404, 256)
add("table", { x = 854, y = 524, w = 384, h = 236, data = "worst", clip = true, size = 12, heads = { "Day", "Depot", "Sent", "Late", "Share" },
  style = [[if col == "share" then return { text = fmt(value, 1) .. " %", color = value > input.target and "#b3261e" or nil, bar = value / 40 } end]] })

return {
  title = "Deliveries",
  page = { w = 1280, h = 800, color = bg },
  data = {
    { name = "trips", cols = { "day", "depot", "sent", "late", "reason", "minutes" }, rows = rows },
    { name = "depots", lua = [[
local s, l, out = groupby(trips.depot, trips.sent), groupby(trips.depot, trips.late), {}
for d, v in pairs(s) do out[#out + 1] = { depot = d, share = 100 * l[d] / v } end
return out]] },
    { name = "worst", lua = [[
local out = {}
for i, r in ipairs(rows(trips)) do out[i] = { day = r.day, depot = r.depot, sent = r.sent, late = r.late, share = 100 * r.late / r.sent } end
return top(sortby(out, "share", true), 10)]] },
  },
  nodes = n,
}
