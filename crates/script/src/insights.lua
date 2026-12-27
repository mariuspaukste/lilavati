-- Pieces for assessments and insights: scores against a norm, places on a
-- scale, people in a grid. Each is drawn by a few lines of Lua, so it is sharp
-- on screen and in the PDF, and follows the width it gets.
local function lit(v)
  if type(v) == "table" then
    local o = {}
    for k, x in pairs(v) do if type(x) ~= "function" then o[#o + 1] = "[" .. (type(k) == "number" and tostring(k) or string.format("%q", k)) .. "]=" .. lit(x) end end
    return "{" .. table.concat(o, ",") .. "}"
  end
  return type(v) == "string" and string.format("%q", v):gsub("\\\n", "\\n") or tostring(v)
end
local function bytes(c) local r, g, b = tostring(c):match("^#(%x%x)(%x%x)(%x%x)") if not r then fail(tostring(c) .. " isn't a color such as #1d7a66") end return tonumber(r, 16), tonumber(g, 16), tonumber(b, 16) end
-- mix("#000000", "#ffffff", 0.5) is halfway between two colors.
function mix(a, b, t)
  local r, g, u = bytes(a) local x, y, z = bytes(b) t = math.max(0, math.min(1, t))
  local function f(p, q) return math.floor(p + (q - p) * t + 0.5) end
  return string.format("#%02x%02x%02x", f(r, x), f(g, y), f(u, z))
end
local function tint(c, t) return mix(c, "#ffffff", t) end
local function dark(c) local r, g, b = bytes(c) return r * 0.3 + g * 0.59 + b * 0.11 < 150 end
-- Colors for several series: the accent first, then others that can be told
-- from it. Two that belong together, such as now and before, get two shades.
function _series(accent, pair, from)
  if pair then return { accent, mix(accent, "#ffffff", 0.58) } end
  local function hue(c)
    local r, g, b = bytes(c)
    local hi, lo = math.max(r, g, b), math.min(r, g, b)
    if hi - lo < 24 then return nil end
    local h = hi == r and (g - b) / (hi - lo) or hi == g and 2 + (b - r) / (hi - lo) or 4 + (r - g) / (hi - lo)
    return h * 60 % 360
  end
  local out, own = { accent }, hue(accent)
  for _, c in ipairs(from or { "#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2", "#ec4647" }) do
    local d = own and hue(c) and math.abs(hue(c) - own) or 180
    if math.min(d, 360 - d) > (from and 45 or 24) then out[#out + 1] = c end
  end
  return out
end
local function piece(t, code)
  local d = {}
  for k, v in pairs(t) do if k ~= "w" and k ~= "x" and k ~= "y" and k ~= "show" and k ~= "on" and k ~= "link" and k ~= "place" and k ~= "least" then d[k] = v end end
  d.ink, d.soft, d.accent = d.ink or look.color, d.soft or look.soft, d.color or look.accent
  d.pale, d.band, d.font = tint(d.accent, 0.88), tint(d.accent, 0.62), look.font
  return draw{ least = t.least, code = "local d = " .. lit(d) .. "\n" .. code, w = t.w, x = t.x, y = t.y, show = t.show, on = t.on, link = t.link, place = t.place }
end
-- Rows are given in place, or come from a data table.
-- In place of a drawing whose table has no rows, such as after filtering.
local function empty(src) return #rows(src) == 0 end
local function nothing(t) return note(_none(), { w = t.w }) end
local function list(what, t)
  local out = {}
  if type(t.data) == "string" then t.rows = rows(data[t.data] or fail(what .. ": there is no data named " .. t.data)) t.data = nil end
  for i, r in ipairs(t.rows or t) do
    if type(r) ~= "table" then fail(what .. " takes rows, such as { name = \"Planning\", value = 7 }") end
    out[i] = { name = r.name or r[1], value = tonumber(r.value or r[2]) or fail(what .. ": row " .. i .. " has no value"), note = r.note, left = r.left, right = r.right, other = tonumber(r.other), target = tonumber(r.target), color = r.color }
  end
  if #out == 0 then fail(what .. " has no rows") end
  for i = #t, 1, -1 do t[i] = nil end
  t.rows = out
  return t
end

-- Scores on a scale, one below the other: { name=, value= } with a norm, or
-- { left = "Reserved", right = "Outgoing", value = 7 } between two poles.
function scales(t)
  t = list("scales", merge(t))
  t.min, t.max = t.min or 1, t.max or 10
  return piece(t, [[
local slim, y = w < 460, 0
local poles = d.rows[1].left ~= nil
local a = poles and (slim and 0 or w * 0.27) or (slim and 0 or w * 0.36)
local b = poles and (slim and w or w * 0.73) or w - 44
local n = d.max - d.min + 1
local whole = n <= 11 and n % 1 == 0
local function at(v) if whole then return a + (v - d.min + 0.5) / n * (b - a) end return a + (v - d.min) / (d.max - d.min) * (b - a) end
if d.ends and not slim then
  for i, s in ipairs(d.ends) do text{ x = a + (b - a) * (#d.ends == 1 and 0.5 or (i - 1) / (#d.ends - 1)), y = 10, text = s, size = 11, fill = d.soft, align = i == 1 and "left" or i == #d.ends and "right" or "center" } end
  y = 20
end
for i, r in ipairs(d.rows) do
  local h = slim and 52 or r.note and 46 or 34
  local m = slim and y + 34 or y + h / 2
  local c = r.color or d.accent
  if poles then
    text{ x = slim and 0 or a - 14, y = slim and y + 14 or m + 4.5, text = r.left, size = 13, fill = d.ink, align = slim and "left" or "right" }
    text{ x = slim and w or b + 14, y = slim and y + 14 or m + 4.5, text = r.right, size = 13, fill = d.ink, align = slim and "right" or "left" }
  else
    text{ x = 0, y = slim and y + 14 or r.note and m - 3 or m + 4.5, w = slim and w or a - 14, text = r.name, size = 13.5, bold = true, fill = d.ink }
    if r.note then text{ x = slim and w or 0, y = slim and y + 14 or m + 13, w = slim and w * 0.5 or a - 14, text = r.note, size = 11, fill = d.soft, align = slim and "right" or "left" } end
  end
  if whole then for v = d.min, d.max do
    local inside = d.norm and v >= d.norm[1] and v <= d.norm[2]
    rect{ x = at(v) - (b - a) / n / 2 + 1, y = m - 5, w = (b - a) / n - 2, h = 10, r = 2, fill = inside and "#d5dae4" or "#edf0f5" }
  end else
    rect{ x = a, y = m - 4, w = b - a, h = 8, r = 4, fill = "#edf0f5" }
    if d.norm then rect{ x = at(d.norm[1]), y = m - 4, w = at(d.norm[2]) - at(d.norm[1]), h = 8, fill = "#d5dae4" } end
  end
  if r.target then path{ points = { { at(r.target), m - 11 }, { at(r.target), m + 11 } }, stroke = d.ink, stroke_w = 2, tip = "Wanted: " .. fmt(r.target) } end
  if r.other then ellipse{ x = at(r.other) - 6, y = m - 6, w = 12, h = 12, fill = "#ffffff", stroke = d.soft, stroke_w = 2, tip = (d.other or "Others") .. ": " .. fmt(r.other, r.other % 1 == 0 and 0 or 1) } end
  ellipse{ x = at(r.value) - 10, y = m - 10, w = 20, h = 20, fill = c, stroke = "#ffffff", stroke_w = 2, tip = (r.name or (r.left .. " / " .. r.right)) .. ": " .. fmt(r.value, r.value % 1 == 0 and 0 or 1) }
  if poles or whole then text{ x = at(r.value), y = m + 4, text = fmt(r.value, 0), size = 11, bold = true, fill = "#ffffff", align = "center" }
  else text{ x = w, y = m + 5, text = fmt(r.value, r.value % 1 == 0 and 0 or 1) .. (d.unit or ""), size = 14, bold = true, fill = d.ink, align = "right" } end
  if not poles and whole and not slim then text{ x = w, y = m + 5, text = fmt(r.value, r.value % 1 == 0 and 0 or 1) .. (d.unit or ""), size = 14, bold = true, fill = d.ink, align = "right" } end
  y = y + h
end
if d.other and d.rows[1].other then ellipse{ x = a, y = y + 6, w = 10, h = 10, fill = "#ffffff", stroke = d.soft, stroke_w = 2 } text{ x = a + 16, y = y + 15, text = d.other, size = 11, fill = d.soft } y = y + 20 end
return y + 2]])
end

-- One number on a half circle, with bands: { { to = 40, color = "#…", label = "Low" }, … }
function gauge(a, b)
  local t = args("gauge", "value", a, b)
  t.value = tonumber(t.value) or fail("gauge needs a number")
  t.min, t.max, t.least = t.min or 0, t.max or 100, t.least or 130
  return piece(t, [[
local R = math.min(w / 2 - 4, d.r or 110)
local cx, cy = w / 2, R + 6
local function at(v, r) local f = math.max(0, math.min(1, (v - d.min) / (d.max - d.min))) local g = math.pi * (1 - f) return { cx + r * math.cos(g), cy - r * math.sin(g) } end
local function arc(from, to, c, tip)
  local p, n = {}, math.max(2, math.ceil((to - from) / (d.max - d.min) * 48))
  for i = 0, n do p[#p + 1] = at(from + (to - from) * i / n, R) end
  for i = n, 0, -1 do p[#p + 1] = at(from + (to - from) * i / n, R * 0.76) end
  path{ points = p, closed = true, fill = c, tip = tip }
end
if d.bands then
  local from, now = d.min, nil
  for i, s in ipairs(d.bands) do
    local on = d.value <= s.to and not now or i == #d.bands and not now
    if on then now = s end
    arc(from, s.to, s.color or (on and d.accent or "#e3e7ee"), s.label)
    if from > d.min then path{ points = { at(from, R + 1), at(from, R * 0.75) }, stroke = "#ffffff", stroke_w = 2 } end
    from = s.to
  end
  path{ points = { at(d.value, R * 0.7), at(d.value, R + 4) }, stroke = d.ink, stroke_w = 3 }
  d.label = d.label or now.label
else arc(d.min, d.max, "#e9ecf2") if d.value > d.min then arc(d.min, math.min(d.value, d.max), d.accent) end end
text{ x = cx, y = cy - R * 0.12, text = fmt(d.value, d.digits or (d.value % 1 == 0 or math.abs(d.value) >= 20) and 0 or 1) .. (d.unit or ""), size = R * 0.36, bold = true, fill = d.ink, align = "center" }
if d.label then text{ x = cx, y = cy + 14, text = d.label, size = 12.5, fill = d.soft, align = "center" } return cy + 20 end
return cy + 4]])
end

-- Where a percentile lies among everyone: bell(72, { label = "Ieva", group = "1200 managers" })
function bell(a, b)
  local t = args("bell", "value", a, b)
  t.value = tonumber(t.value) or fail("bell needs a percentile from 1 to 99")
  t.least = t.least or 150
  return piece(t, [[
local H, p = d.h or 110, math.max(0.5, math.min(99.5, d.value)) / 100
-- The place on the curve with this much of it to the left.
local lo, hi = -4, 4
local function part(z) local s, n = 0, 120 for i = 0, n - 1 do local x = -4 + (z + 4) * (i + 0.5) / n s = s + math.exp(-x * x / 2) end return s * (z + 4) / n / 2.5066 end
for _ = 1, 24 do local m = (lo + hi) / 2 if part(m) < p then lo = m else hi = m end end
local z = lo
local function at(x) return (x + 3.2) / 6.4 * w end
local function top(x) return 26 + (H - 26) * (1 - math.exp(-x * x / 2)) end
local function curve(from, to, c) local s = { { at(from), H } } for i = 0, 60 do local x = from + (to - from) * i / 60 s[#s + 1] = { at(x), top(x) } end s[#s + 1] = { at(to), H } path{ points = s, closed = true, fill = c } end
curve(-3.2, 3.2, "#e9ecf2")
curve(-3.2, math.max(-3.1, math.min(3.2, z)), d.band)
path{ points = { { 0, H }, { w, H } }, stroke = "#c9cfdb" }
local x = at(math.max(-3.1, math.min(3.1, z)))
path{ points = { { x, 18 }, { x, H } }, stroke = d.accent, stroke_w = 2.5 }
text{ x = math.max(40, math.min(w - 40, x)), y = 12, text = (d.label and d.label .. ": " or "") .. fmt(d.value, 0), size = 13, bold = true, fill = d.accent, align = x < 90 and "left" or x > w - 90 and "right" or "center" }
for _, k in ipairs{ { -1.2816, "10" }, { -0.6745, "25" }, { 0, "50" }, { 0.6745, "75" }, { 1.2816, "90" } } do text{ x = at(k[1]), y = H + 14, text = k[2], size = 10.5, fill = d.soft, align = "center" } end
if d.group then text{ x = w / 2, y = H + 30, text = d.group, size = 11, fill = d.soft, align = "center" } return H + 36 end
return H + 20]])
end

-- People and skills, or anything by anything: heatmap{ "scores", x = "skill", y = "person", value = "score" }
function heatmap(a, b)
  local t = args("heatmap", "data", a, b)
  local src = data[t.data] or fail("heatmap: there is no data named " .. tostring(t.data))
  if empty(src) then return nothing(t) end
  if not (t.x and t.y and t.value) then fail("heatmap needs x, y and value, the names of three columns") end
  local xs, ys, cells, lo, hi = {}, {}, {}, math.huge, -math.huge
  for _, r in ipairs(rows(src)) do
    local x, y, v = tostring(r[t.x]), tostring(r[t.y]), tonumber(r[t.value])
    if not cells[y] then cells[y] = {} ys[#ys + 1] = y end
    if not cells[1 .. x] then cells[1 .. x] = true xs[#xs + 1] = x end
    if v then cells[y][x] = cells[y][x] and { cells[y][x][1] + v, cells[y][x][2] + 1 } or { v, 1 } end
  end
  local out, whole = {}, true
  for i, y in ipairs(ys) do out[i] = {} for k, x in ipairs(xs) do local c = cells[y][x] if c then local v = c[1] / c[2] out[i][k] = v whole = whole and v % 1 == 0 lo, hi = math.min(lo, v), math.max(hi, v) end end end
  local high = t.high or t.color or look.accent
  local low = t.low or tint(high, 0.88)
  local from, to = t.min or lo, t.max or hi
  local paint = {}
  for i = 1, #ys do paint[i] = {} for k = 1, #xs do local v = out[i][k] if v then
    local f = (v - from) / math.max(to - from, 1e-9)
    local c = t.mid and (f < 0.5 and mix(low, t.mid, f * 2) or mix(t.mid, high, f * 2 - 1)) or mix(low, high, f)
    paint[i][k] = { v, c, dark(c) and "#ffffff" or look.color }
  end end end
  return piece({ xs = xs, ys = ys, cells = paint, digits = t.digits or (whole and 0 or 1), title = t.title, w = t.w, x = nil, y = nil, row_h = t.row_h, color = t.color }, [[
local left, rh = math.min(w * 0.34, 190), d.row_h or 30
local cw, y = (w - left) / #d.xs, 0
local function wide(t) return select(2, t:gsub("[^\128-\191]", "")) * 6 end
-- Names go over their columns, on several lines, or as numbers with a key below.
local lines, most, keyed = {}, 1, false
for k, x in ipairs(d.xs) do
  local l, now = {}, ""
  for word in x:gmatch("%S+") do
    if wide(word) > cw - 2 then keyed = true end
    if now ~= "" and wide(now .. " " .. word) > cw - 2 then l[#l + 1] = now now = word else now = now == "" and word or now .. " " .. word end
  end
  l[#l + 1] = now
  lines[k], most = l, math.max(most, #l)
end
if keyed then most = 1 end
local head = most * 13 + 9
for k in ipairs(d.xs) do
  local cx = left + (k - 0.5) * cw
  if keyed then text{ x = cx, y = head - 8, text = tostring(k), size = 11.5, bold = true, fill = d.soft, align = "center" }
  else for i, l in ipairs(lines[k]) do text{ x = cx, y = head - 8 - (#lines[k] - i) * 13, text = l, size = 11, fill = d.soft, align = "center" } end end
end
for i, name in ipairs(d.ys) do
  local y = head + (i - 1) * rh
  text{ x = 0, y = y + rh / 2 + 4.5, w = left - 10, text = name, size = 12.5, fill = d.ink }
  for k = 1, #d.xs do
    local c, x = d.cells[i][k], left + (k - 1) * cw
    if c then
      rect{ x = x + 1, y = y + 1, w = cw - 2, h = rh - 2, r = 3, fill = c[2], tip = name .. ", " .. d.xs[k] .. ": " .. fmt(c[1], d.digits) }
      if cw > 26 then text{ x = x + cw / 2, y = y + rh / 2 + 4, text = fmt(c[1], d.digits), size = 11.5, fill = c[3], align = "center" } end
    else rect{ x = x + 1, y = y + 1, w = cw - 2, h = rh - 2, r = 3, fill = "#f4f5f8" } end
  end
end
local y = head + #d.ys * rh + 4
if keyed then
  local x = 0
  y = y + 14
  for k, name in ipairs(d.xs) do
    local s = k .. " " .. name
    if x > 0 and x + wide(s) > w then x = 0 y = y + 15 end
    text{ x = x, y = y, text = s, size = 11, fill = d.soft }
    x = x + wide(s) + 14
  end
  y = y + 6
end
return y]])
end

-- People in a grid of nine or four: grid{ "people", x = "performance", y = "potential", label = "name" }
function grid(a, b)
  local t = args("grid", "data", a, b)
  local src = data[t.data] or fail("grid: there is no data named " .. tostring(t.data))
  if not (t.x and t.y) then fail("grid needs x and y, the names of two columns") end
  local dots, col = {}, src.cols
  for i, r in ipairs(rows(src)) do dots[i] = { tonumber(r[t.x]) or 0, tonumber(r[t.y]) or 0, tostring(r[t.label or "name"] or "") } end
  local n = t.n or (t.names and #t.names == 4 and 2) or 3
  return piece({ dots = dots, n = n, names = t.names, min = t.min or 0, max = t.max or 100, xname = t.xname or t.x, yname = t.yname or t.y, h = t.h, color = t.color, w = t.w }, [[
local L, T, B = 0, 18, 24
local W, H = w - L, d.h or math.min(w * 0.72, 420)
text{ x = 0, y = 11, text = "↑ " .. d.yname, size = 11.5, fill = d.soft }
local cw, ch = W / d.n, H / d.n
for r = 0, d.n - 1 do for c = 0, d.n - 1 do
  -- The best corner is top right.
  local s = (c + d.n - 1 - r) / (2 * d.n - 2)
  rect{ x = L + c * cw + 1.5, y = T + r * ch + 1.5, w = cw - 3, h = ch - 3, r = 5, fill = s > 0.7 and d.band or s > 0.35 and d.pale or "#f1f3f7" }
end end
local function px(v) return L + math.max(0.02, math.min(0.98, (v - d.min) / (d.max - d.min))) * W end
local function py(v) return T + H - math.max(0.02, math.min(0.98, (v - d.min) / (d.max - d.min))) * H end
local function wide(s, k) return select(2, s:gsub("[^\128-\191]", "")) * k end
-- What is taken: left, top, width, height. Dots come first, since they can't move.
local used = {}
for i, p in ipairs(d.dots) do used[i] = { px(p[1]) - 6, py(p[2]) - 6, 12, 12 } end
local function crowd(x, y, a, h)
  local n = 0
  if x < 0 or x + a > w or y < T or y + h > T + H then n = 3 end
  for _, u in ipairs(used) do if x < u[1] + u[3] and u[1] < x + a and y < u[2] + u[4] and u[2] < y + h then n = n + 1 end end
  return n
end
-- Puts words at the first of the places that is free, or else the least crowded.
local function settle(places, a, h)
  local best, least
  for _, q in ipairs(places) do
    local n = crowd(q[1], q[2], a, h)
    if not least or n < least then best, least = q, n end
    if n == 0 then break end
  end
  used[#used + 1] = { best[1], best[2], a, h }
  return best[1], best[2]
end
if d.names then for r = 0, d.n - 1 do for c = 0, d.n - 1 do
  local name = d.names[(d.n - 1 - r) * d.n + c + 1]
  if name then
    local x, y, a = L + c * cw, T + r * ch, math.min(wide(name, 6.4), cw - 16)
    local h = wide(name, 6.4) > cw - 16 and 27 or 13
    x, y = settle({ { x + 10, y + 8 }, { x + 10, y + ch - h - 8 }, { x + cw - a - 10, y + 8 }, { x + cw - a - 10, y + ch - h - 8 }, { x + 10, y + ch / 2 - 6 } }, a, h)
    text{ x = x, y = y + 10, w = cw - 16, text = name, size = 11, bold = true, fill = d.soft }
  end
end end end
for _, p in ipairs(d.dots) do
  local x, y = px(p[1]), py(p[2])
  local a = wide(p[3], 6.2)
  local tx, ty = settle({ { x + 9, y - 6 }, { x - 9 - a, y - 6 }, { x - a / 2, y + 8 }, { x - a / 2, y - 20 }, { x + 7, y + 6 }, { x + 7, y - 18 }, { x - 7 - a, y + 6 }, { x - 7 - a, y - 18 } }, a, 12)
  text{ x = tx, y = ty + 10, text = p[3], size = 11.5, fill = d.ink }
end
for _, p in ipairs(d.dots) do ellipse{ x = px(p[1]) - 6, y = py(p[2]) - 6, w = 12, h = 12, fill = d.accent, stroke = "#ffffff", stroke_w = 1.5, tip = p[3] .. ": " .. fmt(p[1], 0) .. ", " .. fmt(p[2], 0) } end
text{ x = w, y = T + H + 16, text = d.xname .. " →", size = 11.5, fill = d.soft, align = "right" }
return T + H + B]])
end

-- From many to few: funnel{ { "Applied", 420 }, { "Interview", 60 }, { "Offer", 9 } }
function funnel(t)
  t = list("funnel", merge(t))
  return piece(t, [[
local first, y = math.max(d.rows[1].value, 1e-9), 0
local left, right = math.min(w * 0.3, 170), 96
local room = w - left - right
for i, r in ipairs(d.rows) do
  local bw = math.max(3, room * r.value / first)
  rect{ x = left + (room - bw) / 2, y = y, w = bw, h = 32, r = 4, fill = r.color or (i == #d.rows and d.accent or d.band), tip = r.name .. ": " .. fmt(r.value) }
  text{ x = 0, y = y + 21, w = left - 10, text = r.name, size = 13, fill = d.ink }
  text{ x = w - 48, y = y + 21, text = fmt(r.value), size = 14, bold = true, fill = d.ink, align = "right" }
  text{ x = w, y = y + 21, text = i > 1 and fmt(r.value / math.max(d.rows[i - 1].value, 1e-9) * 100, 0) .. " %" or "", size = 11.5, fill = d.soft, align = "right" }
  y = y + 40
end
return y - 6]])
end

-- How many got which score: spread{ "scores", x = "score", bins = 10, mark = 65, name = "Pass" }
function spread(a, b)
  local t = args("spread", "data", a, b)
  if #t.data == 0 or data[t.data] and empty(data[t.data]) then return nothing(t) end
  local v = type(t.data) == "table" and t.data or (data[t.data] or fail("spread: there is no data named " .. tostring(t.data)))[t.x or "value"] or fail("spread: " .. tostring(t.data) .. " has no column " .. tostring(t.x))
  local n, lo, hi = t.bins or 10, t.min, t.max
  local nums = {}
  for _, x in ipairs(v) do nums[#nums + 1] = tonumber(x) end
  if #nums == 0 then fail("spread has no numbers") end
  lo, hi = lo or min(nums), hi or max(nums)
  if hi <= lo then hi = lo + 1 end
  local c = {}
  for i = 1, n do c[i] = 0 end
  for _, x in ipairs(nums) do local i = math.max(1, math.min(n, math.floor((x - lo) / (hi - lo) * n) + 1)) c[i] = c[i] + 1 end
  return piece({ c = c, lo = lo, hi = hi, mark = t.mark, name = t.name, title = t.title, h = t.h, color = t.color, w = t.w, unit = t.unit }, [[
local H, top, y0 = d.h or 170, 0, (d.title and 20 or 0) + (d.mark and 22 or 4)
if d.title then text{ x = 0, y = 13, text = d.title, size = 13.5, bold = true, fill = d.ink } end
for _, n in ipairs(d.c) do top = math.max(top, n) end
local bw = w / #d.c
for i, n in ipairs(d.c) do
  local h = (H - y0) * n / math.max(top, 1)
  local from, to = d.lo + (i - 1) * (d.hi - d.lo) / #d.c, d.lo + i * (d.hi - d.lo) / #d.c
  rect{ x = (i - 1) * bw + 1, y = H - h, w = bw - 2, h = h, r = 2, fill = (not d.mark or from >= d.mark - 1e-9) and d.accent or d.band, tip = fmt(from, from % 1 == 0 and 0 or 1) .. " to " .. fmt(to, to % 1 == 0 and 0 or 1) .. ": " .. n }
  if n > 0 and h > 16 and bw > 20 then text{ x = (i - 0.5) * bw, y = H - h + 13, text = tostring(n), size = 10.5, fill = (not d.mark or from >= d.mark - 1e-9) and "#ffffff" or d.ink, align = "center" } end
end
path{ points = { { 0, H }, { w, H } }, stroke = "#c9cfdb" }
for i = 0, 4 do local v = d.lo + (d.hi - d.lo) * i / 4 text{ x = w * i / 4, y = H + 15, text = fmt(v, v % 1 == 0 and 0 or 1), size = 11, fill = d.soft, align = i == 0 and "left" or i == 4 and "right" or "center" } end
if d.mark then local x = (d.mark - d.lo) / (d.hi - d.lo) * w path{ points = { { x, y0 - 16 }, { x, H } }, stroke = d.ink, stroke_w = 1.5 } text{ x = x + 5, y = y0 - 7, text = (d.name and d.name .. " " or "") .. fmt(d.mark), size = 11, fill = d.ink } end
return H + 20]])
end

-- What steps make of a number: waterfall{ { "2025", 120 }, { "New", 45 }, { "Left", -18 }, { "2026", total = true } }
function waterfall(t)
  t = merge(t)
  local out, sum = {}, 0
  for i, r in ipairs(t.rows or t) do
    if type(r) ~= "table" then fail('waterfall takes steps, such as { "New", 45 }') end
    local name, v, total = r.name or r[1], tonumber(r.value or r[2]), r.total
    if not v and not total then fail("waterfall: step " .. i .. " has no value") end
    if total then sum = v or sum out[i] = { tostring(name), 0, sum, true } elseif i == 1 then out[i] = { tostring(name), 0, v, true } sum = v else out[i] = { tostring(name), sum, sum + v } sum = sum + v end
  end
  if #out == 0 then fail("waterfall has no steps") end
  return piece({ steps = out, h = t.h or 240, unit = t.unit or "", digits = t.digits or 0, up = t.up or "#2a8c6a", down = t.down or "#c2513a", color = t.color, w = t.w }, [[
local low, high = 0, 0
for _, s in ipairs(d.steps) do low, high = math.min(low, s[2], s[3]), math.max(high, s[2], s[3]) end
if high == low then high = low + 1 end
local function num(v) return fmt(v, math.abs(v - math.floor(v + 0.5)) < 1e-9 and 0 or d.digits) end
local n, T, H = #d.steps, 20, d.h - 20 - 40
local cw = w / n
local bw = math.min(cw * 0.66, 76)
local function py(v) return T + (high - v) / (high - low) * H end
rect{ x = 0, y = py(0), w = w, h = 1, fill = "#d9dee8" }
for i, s in ipairs(d.steps) do
  local x, a, b = (i - 0.5) * cw - bw / 2, py(math.max(s[2], s[3])), py(math.min(s[2], s[3]))
  local by = s[3] - s[2]
  local words = (s[4] and "" or by > 0 and "+" or by < 0 and "\xE2\x88\x92" or "") .. num(s[4] and s[3] or math.abs(by)) .. d.unit
  rect{ x = x, y = a, w = bw, h = math.max(b - a, 1.5), r = 3, fill = s[4] and d.accent or by >= 0 and d.up or d.down, tip = s[1] .. ": " .. words }
  if i < n then rect{ x = x + bw, y = py(s[3]) - 0.5, w = cw - bw, h = 1, fill = "#a9b2c2" } end
  text{ x = x + bw / 2, y = a - 6, text = words, size = math.min(12, cw / 4.4), bold = true, fill = d.ink, align = "center" }
  text{ x = x + bw / 2, y = T + H + 18, w = cw - 4, text = s[1], size = math.min(11.5, math.max(8.5, cw / 6)), fill = d.soft, align = "center" }
end
return d.h]])
end

-- Parts of a whole as areas: treemap{ "costs", name = "item", value = "amount" }
function treemap(a, b)
  local t = args("treemap", "data", a, b)
  local src = type(t.data) == "table" and t.data or data[t.data] or fail("treemap: there is no data named " .. tostring(t.data))
  if empty(src) then return nothing(t) end
  if not (t.name and t.value) then fail("treemap needs name and value, the names of two columns") end
  local add, order = {}, {}
  for _, r in ipairs(rows(src)) do
    local k, v = tostring(r[t.name] or ""), tonumber(r[t.value]) or 0
    if v > 0 then if not add[k] then add[k] = 0 order[#order + 1] = k end add[k] = add[k] + v end
  end
  local parts = {}
  for i, k in ipairs(order) do parts[i] = { k, add[k] } end
  table.sort(parts, function(p, q) if p[2] == q[2] then return p[1] < q[1] end return p[2] > q[2] end)
  if #parts == 0 then fail("treemap: nothing in " .. t.value .. " is above 0") end
  local most = t.limit or 24
  if #parts > most then local rest = 0 for i = #parts, most, -1 do rest = rest + parts[i][2] parts[i] = nil end parts[most] = { t.rest or "…", rest } end
  local base = t.color or look.accent
  for i, p in ipairs(parts) do local f = mix(base, "#ffffff", math.min(0.78, (i - 1) / math.max(#parts - 1, 1) * 0.78)) p[3], p[4] = f, dark(f) and "#ffffff" or look.color end
  return piece({ parts = parts, h = t.h or 280, unit = t.unit or "", digits = t.digits or 0, color = t.color, w = t.w }, [[
local all = 0
for _, p in ipairs(d.parts) do all = all + p[2] end
local x, y, a, h, i, left = 0, 0, w, d.h, 1, all
while i <= #d.parts do
  -- Fill the shorter side as long as the pieces get squarer.
  local short, n, sum, was = math.min(a, h), 0, 0, 1e18
  local area = a * h / left
  while i + n <= #d.parts do
    local s = sum + d.parts[i + n][2]
    local thick, worst = s * area / short, 0
    for k = i, i + n do local len = d.parts[k][2] * area / thick worst = math.max(worst, len / thick, thick / len) end
    if worst > was then break end
    was, sum, n = worst, s, n + 1
  end
  local thick, at = sum * area / short, 0
  for k = i, i + n - 1 do
    local p = d.parts[k]
    local len = p[2] * area / thick
    local px, py, pw, ph
    if a >= h then px, py, pw, ph = x, y + at, thick, len else px, py, pw, ph = x + at, y, len, thick end
    at = at + len
    rect{ x = px + 1, y = py + 1, w = math.max(pw - 2, 0.5), h = math.max(ph - 2, 0.5), r = 3, fill = p[3], tip = p[1] .. ": " .. fmt(p[2], d.digits) .. d.unit .. ", " .. fmt(p[2] / all * 100, 0) .. " %" }
    local wide = select(2, p[1]:gsub("[^\128-\191]", "")) * 6.8
    local size = math.min(12, (pw - 14) / wide * 12)
    if ph > 22 and size >= 8.5 then text{ x = px + 9, y = py + 18, text = p[1], size = size, bold = true, fill = p[4] } end
    if ph > 40 and size >= 8.5 then text{ x = px + 9, y = py + 34, text = fmt(p[2], p[2] % 1 == 0 and 0 or d.digits) .. d.unit, size = 11.5, fill = p[4] } end
  end
  if a >= h then x, a = x + thick, a - thick else y, h = y + thick, h - thick end
  left, i = left - sum, i + n
end
return d.h]])
end

-- What stands out in a table, to write sentences with:
-- local f = facts("sales", { by = "city", value = "amount" }) then f.best.name, f.best.share, f.change
function facts(src, t)
  if type(src) == "string" then src = data[src] or fail("facts: there is no data named " .. src) end
  if type(t) ~= "table" or not (t.by and t.value) then fail('facts needs by and value, such as facts("sales", { by = "city", value = "amount" })') end
  local at, items = {}, {}
  for _, r in ipairs(rows(src)) do
    local v = tonumber(r[t.value])
    if v then
      local k = tostring(r[t.by])
      if not at[k] then items[#items + 1] = { name = k, value = 0, count = 0 } at[k] = items[#items] end
      at[k].value, at[k].count = at[k].value + v, at[k].count + 1
    end
  end
  local f = { items = items, total = 0, count = #items }
  if t.agg == "avg" then for _, i in ipairs(items) do i.value = i.value / i.count end end
  for _, i in ipairs(items) do f.total = f.total + i.value end
  for _, i in ipairs(items) do
    i.share = f.total ~= 0 and i.value / f.total or 0
    if not f.best or i.value > f.best.value then f.best = i end
    if not f.worst or i.value < f.worst.value then f.worst = i end
  end
  f.average = #items > 0 and f.total / #items or 0
  -- Sentences about nothing still can be written.
  local none = { name = "–", value = 0, share = 0, count = 0 }
  f.first, f.last, f.best, f.worst = items[1] or none, items[#items] or none, f.best or none, f.worst or none
  -- From the one before the last to the last, and from the first to the last.
  local p = items[#items - 1]
  f.change = p and p.value ~= 0 and (f.last.value - p.value) / math.abs(p.value) or 0
  f.since_first = f.first and f.first.value ~= 0 and (f.last.value - f.first.value) / math.abs(f.first.value) or 0
  return f
end

-- Under a number: how it changed, and how it went. For kpi.
function _under(t)
  local c, words = t.change, nil
  if type(c) == "number" then words = fmt(math.abs(c) * 100, math.abs(c) < 0.0995 and c ~= 0 and 1 or 0) .. " %" else words = c and tostring(c) end
  local way = type(c) == "number" and (c > 0 and 1 or c < 0 and -1 or 0) or 0
  local trend = {}
  for i, v in ipairs(t.trend or {}) do trend[i] = tonumber(v) or fail("kpi: trend is a list of numbers") end
  return piece({ least = 112, up = _dark() and "#4fd1a1" or "#1d7f5c", down = _dark() and "#ff8f7a" or "#b8432e", words = words or "", way = way, good = way * (t.better == "down" and -1 or 1), note = t.note or "", trend = trend }, [[
local y, line = 13, d.good > 0 and d.up or d.good < 0 and d.down or d.soft
local x = 0
if d.way ~= 0 then
  path{ points = d.way > 0 and { { 0, 12 }, { 9, 12 }, { 4.5, 4 } } or { { 0, 5 }, { 9, 5 }, { 4.5, 13 } }, closed = true, fill = line }
  x = 13
end
if d.words ~= "" then text{ x = x, y = y, text = d.words, size = 12, bold = true, fill = line } x = x + select(2, d.words:gsub("[^\128-\191]", "")) * 7 + 5 end
if d.note ~= "" then
  local fits = select(2, d.note:gsub("[^\128-\191]", "")) * 5.9 < w - x
  if not fits and x > 0 then x, y = 0, y + 16 end
  text{ x = x, y = y, w = w - x, text = d.note, size = 12, fill = d.soft }
end
if d.words == "" and d.note == "" then y = 0 end
local n = #d.trend
if n < 2 then return y + 4 end
local low, high = math.huge, -math.huge
for _, v in ipairs(d.trend) do low, high = math.min(low, v), math.max(high, v) end
if high == low then low, high = low - 1, high + 1 end
local top, h, pts, area = y + 9, 30, {}, {}
for i, v in ipairs(d.trend) do pts[i] = { 2 + (i - 1) / (n - 1) * (w - 6), top + (high - v) / (high - low) * h } area[i] = pts[i] end
area[n + 1], area[n + 2] = { w - 4, top + h + 3 }, { 2, top + h + 3 }
path{ points = area, closed = true, fill = d.pale }
path{ points = pts, stroke = d.accent, stroke_w = 1.8 }
ellipse{ x = pts[n][1] - 3, y = pts[n][2] - 3, w = 6, h = 6, fill = d.accent }
return top + h + 4]])
end
