-- What a document script can say. Everything lands on the page from top to
-- bottom, unless it is given an x and a y.
local doc = { page = { w = 794, h = 1123, flow = "pages" }, data = {}, settings = {}, starts = {} }
local margin, gap = 56, 14
local look = { size = 14, color = "#1f2430", soft = "#667085", accent = "#257de0" }
local given, count, flow = {}, 0, {}
local loose = {}
local function fail(m) error("\1" .. m, 0) end
local function merge(...) local o = {} for _, t in ipairs{...} do for k, v in pairs(t) do o[k] = v end end return o end
-- text("Hello", { size = 20 }), text{ "Hello", size = 20 } and text{ text = "Hello" }
local function args(what, key, a, b)
  if b ~= nil and type(b) ~= "table" then fail(what .. ": what comes after the first value goes in { }, such as { size = 20 }") end
  if type(a) == "table" then
    a = merge(a, b or {})
    if key and a[key] == nil and a[1] ~= nil then a[key] = a[1] a[1] = nil end
    return a
  end
  local o = merge(b or {}) if key then o[key] = a end return o
end
local function put(e, kind)
  count = count + 1
  e.kind, e._id, e._line = kind, count, _line()
  if e.x and e.y then loose[#loose + 1] = e else flow[#flow + 1] = e end
  return e
end
-- Elements inside a row or a card leave the page.
local function take(t, what)
  local last, out = 0, {}
  for k in pairs(t) do if type(k) == "number" and k > last then last = k end end
  for i = 1, last do
    local e = t[i] t[i] = nil
    if type(e) == "string" or type(e) == "number" then e = text(tostring(e)) end
    if type(e) == "table" and e._id then
      for k = #flow, 1, -1 do if flow[k] == e then table.remove(flow, k) break end end
      out[#out + 1] = e
    elseif e then fail(what .. " holds elements, such as " .. what .. "{ text(\"a\"), text(\"b\") }") end
  end
  return out
end

local SIZES = { A4 = { 794, 1123 }, ["A4 landscape"] = { 1123, 794 }, Letter = { 816, 1056 }, screen = { 1280, 720 }, web = { 1100, 900 }, square = { 1080, 1080 } }
function page(a, b)
  local t = args("page", "size", a, b)
  if t.size then
    local s = SIZES[t.size] or fail("page size is A4, A4 landscape, Letter, screen, web or square, or give w and h")
    doc.page.w, doc.page.h = s[1], s[2]
    if t.size == "web" then doc.page.flow = "taller" end
    t.size = nil
  end
  if t.margin then margin = t.margin t.margin = nil end
  if t.gap then gap = t.gap t.gap = nil end
  for _, k in ipairs{ "title", "lang", "languages" } do if t[k] ~= nil then doc[k] = t[k] t[k] = nil end end
  for k, v in pairs(t) do doc.page[k] = v end
  if doc.lang or doc.languages then lang = _language(doc.lang or "en", doc.languages or {}) end
end
function title(s) doc.title = tostring(s) end
function theme(t) for k, v in pairs(args("theme", nil, t)) do if look[k] == nil and k ~= "font" and k ~= "colors" then fail("theme has size, color, soft, accent, colors and font, but no " .. tostring(k)) end look[k] = v end end

-- What people may change without the script. Gives the value it has now.
function customized(t) for k, v in pairs(t) do given[k] = v end end
local places = {}
setmetatable(setting, { __call = function(_, a, b, c)
  local t
  if type(a) == "table" then t = merge(a) else t = merge(c or {}, { name = a, value = b }) end
  if type(t.name) ~= "string" then fail('a setting needs a name, such as setting("color", "#257de0")') end
  if t.value == nil then fail("the setting " .. t.name .. " needs a value to start with") end
  if not t.type then
    t.type = t.options and "choice" or type(t.value) == "number" and "number" or type(t.value) == "boolean" and "toggle"
      or tostring(t.value):match("^#%x%x%x%x%x%x$") and "color" or tostring(t.value):match("^data:image") and "image" or "text"
  end
  t.label = t.label or (t.name:gsub("_", " "):gsub("^%l", string.upper))
  if given[t.name] ~= nil then t.value = given[t.name] end
  if not places[t.name] then doc.settings[#doc.settings + 1] = t places[t.name] = #doc.settings else doc.settings[places[t.name]] = t end
  setting[t.name] = t.value
  return t.value
end })

-- data("sales", [[csv]]), data("sales", { { month = "Jan", amount = 1 } }), data{ name = "sales", lua = "..." }
getmetatable(data).__call = function(_, a, b, c)
  local t = type(a) == "table" and merge(a) or merge(c or {}, { name = a })
  if type(t.name) ~= "string" then fail('data needs a name first, such as data("sales", [[month,amount\nJan,120]])') end
  if taken[t.name] then fail('data can\'t be named "' .. t.name .. '", because a script says something else with that word') end
  if type(b) == "string" then t.csv = b elseif type(b) == "table" then t.rows = b end
  if not (t.csv or t.rows or t.lua or t.url) then fail("data " .. t.name .. " needs CSV text or rows") end
  local e = _table(t)
  if e then fail("data " .. t.name .. ": " .. e) end
  doc.data[#doc.data + 1] = t
  return data[t.name]
end
-- An example of what a program will send. Used until it does.
function sample(t) if _payload(t) then doc.payload = t end return payload end

function text(a, b) local t = args("text", "text", a, b) t.text = tostring(t.text) t.size = t.size or look.size t.fill = t.fill or t.color or look.color t.color = nil t.font = t.font or look.font if t.md == nil then t.md = true end return put(t, "text") end
local LEVEL, titled = { 30, 20, 15 }, false
function heading(a, b)
  if type(b) == "number" then b = { level = b } end
  local t = args("heading", "text", a, b)
  -- The first one is the title of it all.
  local n = t.level or (titled and 2 or 1) t.level, titled = nil, true
  t.text, t.size, t.bold, t.before = tostring(t.text), t.size or LEVEL[n] or 15, true, t.before or (#flow > 0 and 12 or nil)
  t.fill, t.color, t.font, t._stay = t.fill or t.color or look.color, nil, t.font or look.font, true
  return put(t, "text")
end
function note(a, b) return text(a, merge({ size = look.size - 2, color = look.soft }, b or {})) end
function html(a, b) return put(args("html", "html", a, b), "html") end
-- HTML that the browser shows as it is, with everything it can do.
function web(a, b) local t = args("web", "html", a, b) t.live = t.h and "always" or "fit" return put(t, "html") end
-- In {{ }} of HTML, values are only words. raw(s) puts in tags, json(v) data for scripts.
function raw(s) return { _raw = tostring(s) } end
function json(v) if type(v) == "table" and rawlen(v) == 0 and #v > 0 then v = rows(v) end return raw((_json(v):gsub("{{", "{\\u007b"):gsub("[<>&]", { ["<"] = "\\u003c", [">"] = "\\u003e", ["&"] = "\\u0026" }))) end
local plain = _esc
function _esc(v) if type(v) == "table" and v._raw then return v._raw end return (plain(v):gsub("{", "&#123;")) end
function image(a, b) return put(args("image", "src", a, b), "image") end
function video(a, b) return put(args("video", "video", a, b), "video") end
function draw(a, b) return put(args("draw", "code", a, b), "custom") end
function line(t) t = args("line", nil, t or {}) t.h = 1 t.fill = t.fill or t.color or "#d9dee8" t.color = nil return put(t, "rect") end
function box(t) t = args("box", nil, t or {}) t.fill = t.fill or t.color or look.accent t.color = nil return put(t, "rect") end
function chart(a, b)
  local t = args("chart", "data", a, b)
  -- Short names for what people say.
  if t.of then t.data = t.of t.of = nil end
  if t.xcol == nil and not (t.x and t.y and t.w) then t.xcol, t.ycols = t.x, type(t.y) == "table" and t.y or t.ycols or (t.y and { t.y }) t.x, t.y = nil, nil end
  if not t.colors then t.colors = look.colors or (#(t.ycols or {}) < 2 and not t.by and t.type ~= "pie") and { look.accent } or nil end
  return put(t, "chart")
end
setmetatable(table, { __call = function(_, a, b)
  local t = args("table", "data", a, b)
  if t[1] then t.cols = t.cols or t[1] t[1] = nil end
  t.fill = t.fill or t.color or look.accent t.color = nil
  if type(t.cell) == "string" then t.style = t.cell t.cell = nil end
  return put(t, "table")
end })
local ask = input
function control(a, b)
  local t = args("input", "input", a, b)
  if t.name then t.input = t.name t.name = nil end
  t.fill = t.fill or t.color or look.accent t.color = nil
  if t.type then t.control = t.type t.type = nil end
  if t.value ~= nil then doc.starts[#doc.starts + 1] = { t.input, t.value } t.value = nil end
  if not t.control then t.control = (t.options or t.column) and "select" or t.max and "slider" or "text" end
  return put(t, "input")
end
input = setmetatable({}, { __index = function(_, k) _asked() return ask[k] end, __call = function(_, a, b) return control(a, b) end })
local chosen = filter
filter = setmetatable({}, { __index = function(_, k) _asked() return chosen[k] end })

local function group(kind, t)
  if type(t) ~= "table" then fail(kind .. " needs { }, such as " .. kind .. "{ text(\"a\"), text(\"b\") }") end
  t = merge(t)
  local e = { items = take(t, kind) }
  for k, v in pairs(t) do e[k] = v end
  return put(e, kind)
end
function row(t) return group("row", t) end
function column(t) return group("column", t) end
function card(t) return group("card", t) end
-- A number with its name, for dashboards.
function kpi(label, value, more)
  local parts = { note(label), text(value, { size = 24, bold = true }) }
  if type(more) == "string" then parts[3] = note(more) more = nil end
  local o = merge(more or {})
  if o.change ~= nil or o.trend or o.note then
    parts[3] = _under{ change = o.change, trend = o.trend, note = o.note, better = o.better }
    o.change, o.trend, o.note, o.better = nil, nil, nil, nil
  end
  return card(merge(parts, o))
end
function space(n) return put({ h = n or 20 }, "space") end
function newpage() return put({}, "break") end
local function always(what, a, b, y)
  local t = args(what, "text", a, b)
  t = merge({ size = 11, color = look.soft, x = margin, y = y, w = doc.page.w - 2 * margin }, t) t.every = true
  return text(t)
end
function footer(a, b) return always("footer", a, b, doc.page.h - 40) end
function header(a, b) return always("header", a, b, 22) end

local OWN = { items = 1, before = 1, pad = 1, gap = 1, widths = 1, grow = 1, least = 1 }
function _finish(result)
  if result ~= nil then
    -- An older kind of file, which returns the whole document.
    if type(result) ~= "table" then fail("a script returns nothing, or a table") end
    for _, s in ipairs(type(result.settings) == "table" and result.settings or {}) do
      if given[s.name] ~= nil then s.value = given[s.name] end
    end
    return result
  end
  local nodes = {}
  local function emit(e)
    local o = {}
    for k, v in pairs(e) do if not OWN[k] and not (type(k) == "string" and k:sub(1, 1) == "_") then o[k] = v end end
    o.id, o.at = e._id, e._line
    nodes[#nodes + 1] = o
    return o
  end
  local lay
  local function stack(items, x, w) local out = {} for i, e in ipairs(items) do out[i] = lay(e, x, w) end return out end
  function lay(e, x, w)
    local k = e.kind
    if e.w and e.w < w then
      if e.place == "center" then x = x + (w - e.w) / 2 elseif e.place == "right" then x = x + w - e.w end
      w = e.w
    end
    e.place = nil
    local tree = { before = e.before, stay = e._stay, h = e.h, least = e.least }
    if k == "space" or k == "break" then tree.k = k return tree end
    if k == "column" then tree.k, tree.gap, tree.items = k, e.gap or gap, stack(e.items, x, w) return tree end
    if k == "card" then
      local pad = e.pad or 16
      emit{ kind = "rect", _id = e._id, x = x, y = 0, w = w, h = 10, fill = e.fill or e.color or "#f4f6fa", stroke = e.stroke, radius = e.radius or 10, shadow = e.shadow, link = e.link, show = e.show }
      tree.k, tree.n, tree.pad, tree.gap, tree.items = k, e._id, pad, e.gap or 4, stack(e.items, x + pad, w - 2 * pad)
      return tree
    end
    if k == "row" then
      local g, share, left = e.gap or gap, 0, w
      local parts = {}
      for i, c in ipairs(e.items) do
        parts[i] = e.widths and e.widths[i] or c.grow or 1
        if not e.widths and c.w then parts[i] = 0 left = left - c.w else share = share + parts[i] end
      end
      left = left - g * (#e.items - 1)
      if left < 0 then fail("the row is " .. math.ceil(-left) .. " too wide") end
      tree.k, tree.align, tree.gap, tree.items = k, e.align, g, {}
      for i, c in ipairs(e.items) do
        local cw = parts[i] == 0 and c.w or left * parts[i] / math.max(share, 0.001)
        tree.items[i] = lay(c, x, cw)
        x = x + cw + g
      end
      return tree
    end
    e.x, e.y, e.w, e.h = x, 0, w, e.h
    emit(e)
    tree.k, tree.n = "node", e._id
    return tree
  end
  doc.tree = { gap = gap, margin = margin, items = stack(flow, margin, doc.page.w - 2 * margin) }
  for _, e in ipairs(loose) do emit(e) if not e.every then doc.tree.free = true end end
  doc.nodes = nodes
  return doc
end

-- Words that data can't take for its name.
taken = {}
for _, w in ipairs{ "page", "title", "theme", "customized", "setting", "data", "sample", "text", "heading", "note", "html", "web", "raw", "json", "image", "video", "draw", "line", "box", "chart", "table", "control", "input", "filter", "row", "column", "card", "kpi", "space", "newpage", "footer", "header", "mix", "scales", "gauge", "bell", "heatmap", "grid", "funnel", "spread", "waterfall", "treemap", "facts",
  "sum", "avg", "min", "max", "count", "unique", "groupby", "sortby", "top", "bottom", "without", "where", "pivot", "rows", "fmt", "money", "datefmt", "today", "days", "adddays", "addmonths", "plural", "tr", "lang", "paper", "payload", "string", "math" } do taken[w] = true end
