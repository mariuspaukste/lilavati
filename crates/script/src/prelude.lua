-- What a document script can say. Everything lands on the page from top to
-- bottom, unless it is given an x and a y.
local doc = { page = { w = 794, h = 1123, flow = "pages" }, data = {}, settings = {}, starts = {} }
-- Room at the left, and all four in the order of CSS: above, right, below, left.
local margin, gap, spaced = 56, 14, false
local edges = { 56, 56, 56, 56 }
local look = { size = 14, color = "#1f2430", soft = "#667085", accent = "#257de0" }
local given, count, flow = {}, 0, {}
local loose = {}
-- The shared document that runs at the moment, if it isn't this one.
local home
local langs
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
  if type(a) == "function" then fail(what .. " takes " .. (key or "options") .. ", not a function") end
  local o = merge(b or {}) if key then o[key] = a end return o
end
local function put(e, kind)
  count = count + 1
  e.kind, e._id, e._line = kind, count, _line()
  if type(e.id) == "string" then e._ref, e.id = e.id, nil end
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
      if e._in then fail("the same element can't stand in two places. Make it again, or write a function or a component that makes it") end
      e._in = true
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
  if t.margin then
    local m = t.margin
    if type(m) == "number" then m = { m, m, m, m } end
    if type(m) == "table" then m = { m.top or m[1] or 56, m.right or m[2] or m[1] or 56, m.bottom or m[3] or m[1] or 56, m.left or m[4] or m[2] or m[1] or 56 } end
    for i = 1, 4 do if type(m) ~= "table" or type(m[i]) ~= "number" then fail("page: margin is a number, or { above, right, below, left }") end end
    edges, margin, t.margin = m, m[4], nil
  end
  if t.gap then gap, spaced = t.gap, true t.gap = nil end
  if t.like == "office" and t.kerning == nil then t.kerning = false end
  if t.columns then doc.columns, t.columns = t.columns, nil end
  if t.apart then doc.apart, t.apart = t.apart, nil end
  if t.snug ~= nil then doc.snug, t.snug = t.snug, nil end
  if t.numbers ~= nil then doc.numbers, t.numbers = t.numbers, nil end
  for _, k in ipairs{ "title", "lang" } do if t[k] ~= nil then doc[k] = t[k] t[k] = nil end end
  if t.languages then doc.languages, t.languages = t.languages, nil end
  if t.langs then
    -- The first of these that someone asks for, or else the first of all.
    if type(t.langs) ~= "table" or not t.langs[1] then fail('page: langs is a list such as { "en", "lt" }') end
    local all = t.langs
    langs, t.langs = {}, nil
    -- Norwegian has two codes that mean the same.
    for i, c in ipairs(all) do langs[i] = tostring(c):gsub("^no%f[%W]", "nb") end
    -- Those that have no rules here get plain ones, so that their words can be read. languages = { … } says more.
    doc.languages = doc.languages or {}
    for _, c in ipairs(langs) do
      local there = _langname(c) ~= c
      for _, l in ipairs(doc.languages) do if l.code == c then there = true end end
      if not there then table.insert(doc.languages, { code = c, name = c, decimal = ",", group = "\u{a0}", long = "YYYY-MM-DD", short = "YYYY-MM-DD" }) end
    end
    doc.lang = "input.language or payload.language or reader or " .. langs[1] .. " of " .. table.concat(langs, " ")
  end
  for k, v in pairs(t) do doc.page[k] = v end
  if doc.lang or doc.languages then lang = _language(doc.lang or "en", doc.languages or {}) end
end
function title(s) doc.title = tostring(s) end
-- What the PDF says about itself, who may open it, and files inside it.
function pdf(t)
  t = args("pdf", nil, t)
  local KNOWN = { title = 1, author = 1, subject = 1, keywords = 1, password = 1, print = 1, copy = 1, attach = 1 }
  for k in pairs(t) do if not KNOWN[k] then fail("pdf has title, author, subject, keywords, password, print, copy and attach, but no " .. tostring(k)) end end
  if t.title then doc.title, t.title = tostring(t.title), nil end
  if type(t.keywords) == "table" then t.keywords = table.concat(t.keywords, ", ") end
  if t.password ~= nil then
    t.password = tostring(t.password)
    if #t.password < 4 then fail("pdf: a password has 4 signs at least") end
  end
  if t.attach then
    local list, KINDS = {}, { json = "application/json", csv = "text/csv", xml = "text/xml", txt = "text/plain", pdf = "application/pdf", png = "image/png", jpg = "image/jpeg" }
    local names = {}
    for name in pairs(t.attach) do names[#names + 1] = tostring(name) end
    table.sort(names)
    for _, name in ipairs(names) do
      local v = t.attach[name]
      if type(name) ~= "string" or tonumber(name) then fail('pdf: attach is { ["answers.json"] = payload }, names and what is in them') end
      list[#list + 1] = { name = name, kind = KINDS[name:match("%.(%w+)$") or ""], text = type(v) == "table" and (v._raw or _json(v)) or tostring(v) }
    end
    t.attach = list
  end
  doc.pdf = merge(doc.pdf or {}, t)
end
function theme(t) for k, v in pairs(args("theme", nil, t)) do if type(look[k]) == "table" and k ~= "colors" or look[k] == nil and k ~= "font" and k ~= "colors" and k ~= "leading" then fail("theme has size, leading, color, soft, accent, colors and font, but no " .. tostring(k)) end look[k] = v end end

-- What people may change without the script. Gives the value it has now.
function customized(t) for k, v in pairs(t) do given[k] = v end end
local places = {}
local function expose(t)
  if not places[t.name] then doc.settings[#doc.settings + 1] = t places[t.name] = #doc.settings else doc.settings[places[t.name]] = t end
end
local HOW = { toggle = { box = 1, switch = 1, buttons = 1 }, choice = { list = 1, buttons = 1, swatches = 1 }, number = { box = 1, slider = 1 }, color = { box = 1, swatches = 1 } }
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
  if t.as and not (HOW[t.type] or {})[t.as] then
    local all = {} for k in pairs(HOW[t.type] or {}) do all[#all + 1] = k end table.sort(all)
    fail("setting " .. t.name .. ": as = \"" .. tostring(t.as) .. "\" isn't a way to show a " .. t.type .. (#all > 0 and ". There is " .. table.concat(all, ", ") or ""))
  end
  if t.type == "number" and type(t.value) == "number" then t.value = math.max(t.min or t.value, math.min(t.max or t.value, t.value)) end
  expose(t)
  setting[t.name] = t.value
  return t.value
end })

-- HTML of one's own in the form where people change the settings. An input
-- with the name of a setting belongs to it.
function panel(a, b)
  local t = args("panel", "html", a, b)
  if type(t.html) ~= "string" then fail("panel needs HTML, such as panel([[<label>Color <input type=\"color\" name=\"color\"></label>]])") end
  expose{ name = t.name or "panel" .. #doc.settings + 1, type = "panel", label = "", group = t.group, html = t.html }
end

-- data("sales", [[csv]]), data("sales", { { month = "Jan", amount = 1 } }), data{ name = "sales", lua = "..." }
getmetatable(data).__call = function(_, a, b, c)
  local t = type(a) == "table" and merge(a) or merge(c or {}, { name = a })
  if type(t.name) ~= "string" then fail('data needs a name first, such as data("sales", [[month,amount\nJan,120]])') end
  if t.name == "words" and (type(b) == "string" or t.csv) then return words(b or t.csv) end
  if taken[t.name] then fail('data can\'t be named "' .. t.name .. '", because a script says something else with that word') end
  -- data("sales", { url = "…" }): what it is made of, not rows.
  if type(b) == "table" and b[1] == nil and (b.query or b.url or b.lua or b.csv) then t, b = merge(b, t), nil end
  -- A query that the owner of the server has written. Only its answer comes here.
  if t.query then t.csv, t.query = _answer(tostring(t.query)), nil end
  if type(b) == "string" then t.csv = b elseif type(b) == "table" then t.rows = b end
  if not (t.csv or t.rows or t.lua or t.url) then fail("data " .. t.name .. " needs CSV text, rows, url or query") end
  local e = _table(t)
  if e then fail("data " .. t.name .. ": " .. e) end
  doc.data[#doc.data + 1] = t
  return data[t.name]
end
-- An example of what a program will send. Used until it does.
function sample(t)
  if _payload(t) then
    doc.payload = t
    -- It may say in which language it wants to be read.
    if doc.lang then lang = _language(doc.lang, doc.languages or {}) end
  end
  return payload
end

local notes_of, name, resolve, list_sources, plain
local marks = {}
function text(a, b) local t = args("text", "text", a, b) t.text = tostring(t.text):gsub("[ \n]+$", "") t.size = t.size or look.size t.fill = t.fill or t.color or look.color t.color = nil t.font, t.leading = t.font or look.font, t.leading or look.leading if t.md == nil then t.md = true end if t.md then notes_of(t) end if t.wrap == nil and doc.page.like and doc.page.like ~= "own" then t.wrap = "plain" end return put(t, "text") end
local LEVEL, titled = { 30, 20, 15 }, false
function heading(a, b)
  if type(b) == "number" then b = { level = b } end
  local t = args("heading", "text", a, b)
  -- The first one is the title of it all.
  local n = t.level or (titled and 2 or 1) t.level, titled = nil, true
  t._level = n
  if t.wrap == nil then t.wrap = doc.page.like and doc.page.like ~= "own" and "plain" or "balance" end
  -- "2.1" before the words, if the page asks for numbers.
  local id = t.id
  if doc.numbers and n > 1 and t.number ~= false then
    marks[n] = (marks[n] or 0) + 1
    for k = n + 1, 9 do marks[k] = nil end
    local s = {}
    for k = 2, n do s[#s + 1] = marks[k] or 0 end
    t._mark = table.concat(s, ".")
    t.text = t._mark .. "\u{a0}\u{a0}" .. tostring(t.text)
  end
  t.number, t.id = nil, nil
  t.text, t.size, t.bold, t.before = tostring(t.text), t.size or math.floor((LEVEL[n] or 15) * (look.head and look.head.size or 1) * (look.size / 14) ^ 0.5 + 0.5), t.bold == nil and not (look.head and look.head.bold == false and n == 1) or t.bold == true, t.before or (#flow > 0 and 12 or nil)
  local h = look.head or {}
  if n <= 2 and not t.color and not t.fill then t._line_over, t._line_under, t._bar = n == 2 and h.over or nil, n == 1 and h.under or nil, n == 1 and h.bar and look.accent or nil end
  t.fill, t.color, t.font, t._stay = t.fill or t.color or h.color or look.color, nil, t.font or h.font or look.font, true
  if t.stick ~= nil then t._stay = t.stick end
  local words = t._mark or t.text
  local e = put(t, "text")
  name(id, e, words)
  return e
end
function note(a, b) return text(a, merge({ size = look.size - 2, color = look.soft }, b or {})) end
function html(a, b) return put(args("html", "html", a, b), "html") end
-- HTML that the browser shows as it is, with everything it can do.
-- A drawing with values in it: svg([[<svg viewBox="0 0 100 20"><rect width="{{ payload.done }}" height="20"/></svg>]]).
function svg(a, b)
  local t = args("svg", "svg", a, b)
  local s = tostring(t.svg or ""):gsub("^%s*<%?xml.-%?>", ""):gsub("^%s*<!DOCTYPE.->", ""):gsub("^%s*<!%-%-.-%-%->", "")
  local tag = s:match("^%s*(<svg[^>]*>)")
  if not tag then fail("svg needs a drawing that begins with <svg, such as svg([[<svg viewBox=\"0 0 10 10\"><circle cx=\"5\" cy=\"5\" r=\"4\"/></svg>]])") end
  -- It is as wide as the place it gets, unless it says otherwise.
  local w, h = tag:match('%swidth="([%d.]+)'), tag:match('%sheight="([%d.]+)')
  local new = tag:gsub('%swidth="[^"]*"', ""):gsub('%sheight="[^"]*"', "")
  if not tag:lower():find("viewbox", 1, true) and w and h then new = new:gsub("^<svg", '<svg viewBox="0 0 ' .. w .. " " .. h .. '"') end
  new = new:gsub('%sstyle="[^"]*"', ""):gsub("^<svg", '<svg style="display:block;width:100%%"')
  t.svg, t.html = nil, new .. s:sub(#(s:match("^%s*")) + #tag + 1)
  if t.fit == nil and not t.w and w and tonumber(w) then t.w = tonumber(w) end
  t.fit = nil
  return put(t, "html")
end
function web(a, b) local t = args("web", "html", a, b) t.live = t.h and "always" or "fit" return put(t, "html") end
-- In {{ }} of HTML, values are only words. raw(s) puts in tags, json(v) data for scripts.
function raw(s) return { _raw = tostring(s) } end
function json(v) if type(v) == "table" and rawlen(v) == 0 and #v > 0 then v = rows(v) end return raw((_json(v):gsub("{{", "{\\u007b"):gsub("[<>&]", { ["<"] = "\\u003c", [">"] = "\\u003e", ["&"] = "\\u0026" }))) end
plain = _esc
function _esc(v) if type(v) == "table" and v._raw then return v._raw end return (plain(v):gsub("{", "&#123;")) end
-- A text with marks as HTML: paragraphs, lists, bold, italic and links.
function prose(s)
  local function line(l)
    l = _esc(l):gsub("\\(%p)", function(c) return "&#" .. c:byte() .. ";" end)
    l = l:gsub("%*%*(.-)%*%*", "<b>%1</b>"):gsub("%*(.-)%*", "<i>%1</i>")
    return (l:gsub("%[([^%]]*)%]%(([^)%s]*)%)", '<a href="%2">%1</a>'):gsub("\n", "<br>"))
  end
  local o = {}
  for part in (tostring(s or ""):gsub("\r\n", "\n") .. "\n\n"):gmatch("(.-)\n[ \t]*\n+") do
    if part:match("%S") then
      local words, list = {}, {}
      for l in (part .. "\n"):gmatch("(.-)\n") do
        local item = l:match("^%s*%- (.*)")
        if item then list[#list + 1] = item elseif #list > 0 then list[#list] = list[#list] .. "\n" .. l else words[#words + 1] = l end
      end
      if #words > 0 then o[#o + 1] = "<p>" .. line(table.concat(words, "\n")) .. "</p>" end
      if #list > 0 then for i, l in ipairs(list) do list[i] = "<li>" .. line(l) .. "</li>" end o[#o + 1] = "<ul>" .. table.concat(list) .. "</ul>" end
    end
  end
  return raw(table.concat(o))
end
-- A chart that Apache ECharts draws, from an option as its documentation has it.
function echarts(a, b)
  local t = type(a) == "table" and b == nil and a.option and merge(a) or merge(b or {}, { option = a })
  if type(t.option) ~= "table" then fail('echarts needs an option, such as echarts({ xAxis = { type = "category", data = { "A", "B" } }, yAxis = {}, series = { { type = "bar", data = { 3, 5 } } } }, { h = 300 })') end
  local o = merge(t.option)
  if o.color == nil then o.color = look.colors or _series(look.accent, false) end
  local serif = tostring(look.font or "") == "serif"
  o.textStyle = merge({ fontFamily = serif and "Times New Roman, Liberation Serif, serif" or "Arial, Liberation Sans, sans-serif", color = look.color }, o.textStyle or {})
  if t.pick ~= nil and not tostring(t.pick):match("^[%a_][%w_]*$") then fail('echarts: pick is the name of an input, such as pick = "city"') end
  t.h = t.h or 300
  if type(t.h) ~= "number" or t.h < 20 or t.h > 4000 then fail("echarts: h is a height in pixels, from 20 to 4000") end
  t.html = '<script type="application/json" data-chart="echarts" data-h="' .. t.h .. '">' .. _option{ option = o, pick = t.pick, field = t.field } .. "</script>"
  t.name = t.name or t.alt
  t.option, t.pick, t.field, t.alt = nil, nil, nil, nil
  return put(t, "html")
end
function image(a, b) return put(args("image", "src", a, b), "image") end
function video(a, b) return put(args("video", "video", a, b), "video") end
function draw(a, b) return put(args("draw", "code", a, b), "custom") end
function line(t) t = args("line", nil, t or {}) t.h = 1 t.fill = t.fill or t.color or look.line or "#d9dee8" t.color = nil return put(t, "rect") end
function box(t) t = args("box", nil, t or {}) t.fill = t.fill or t.color or look.accent t.color = nil return put(t, "rect") end
function chart(a, b)
  local t = args("chart", "data", a, b)
  -- Short names for what people say.
  if t.of then t.data = t.of t.of = nil end
  if t.xcol == nil and not (t.x and t.y and t.w) then t.xcol, t.ycols = t.x, type(t.y) == "table" and t.y or t.ycols or (t.y and { t.y }) t.x, t.y = nil, nil end
  if not t.colors then t.colors = look.colors or (#(t.ycols or {}) < 2 and not t.by and t.type ~= "pie") and { look.accent } or _series(look.accent, #(t.ycols or {}) == 2 and not t.by) end
  return put(t, "chart")
end
setmetatable(table, { __call = function(_, a, b)
  local t = args("table", "data", a, b)
  if t[1] then t.cols = t.cols or t[1] t[1] = nil end
  t.fill = t.fill or t.color or look.accent t.color = nil
  for k, v in pairs(look.table or {}) do if t[k] == nil then t[k] = v end end
  -- Columns to merge: true for all with words, one name, or several.
  if t.merge == true then t.merge = { "*" } elseif type(t.merge) == "string" then t.merge = { t.merge } elseif not t.merge then t.merge = nil end
  -- Names above the headings: one for each column, or { "2026", 3 } for three.
  if t.groups then
    local all = {}
    for _, g in ipairs(t.groups) do
      if type(g) == "table" then for _ = 1, g[2] or 1 do all[#all + 1] = tostring(g[1] or "") end else all[#all + 1] = tostring(g) end
    end
    t.groups = all
  end
  if type(t.cell) == "string" then t.style = t.cell t.cell = nil end
  return put(t, "table")
end })
-- All words in one place: words{ en = { hello = "Hello, {name}" }, lt = { hello = "Labas, {name}" } }
-- or CSV with a column for each language. A list holds the forms for numbers.
local book, order, spoken, counted = {}, {}, {}, 0
function words(a, b)
  local opt, sheets = b or {}, 0
  local function put_in(code, key, s)
    if s == nil or s == "" then return end
    code = code:gsub("^no%f[%W]", "nb")
    if not book[key] then book[key] = {} order[#order + 1] = key end
    book[key][code] = tostring(s)
    if not spoken[code] then spoken[code] = true spoken[#spoken + 1] = code end
  end
  if type(a) == "string" then
    local e = _table{ name = "_words" .. #order, csv = a }
    if e then fail("words: " .. e) end
    -- They stand among the texts too, for those who translate.
    counted = counted + 1
    local called = "words" .. (counted > 1 and " " .. counted or "")
    if type(_texts(called, a)) ~= "string" then
      doc.texts = doc.texts or {}
      doc.texts[#doc.texts + 1] = { name = called, line = _line(), csv = a, from = home }
    end
    local first
    for _, r in ipairs(rows(data["_words" .. #order])) do
      if r.key == nil then fail("words: the first column is called key, and the others are languages, such as key,en,lt") end
      for code, s in pairs(r) do if code ~= "key" then put_in(code, tostring(r.key), s) end end
    end
  elseif type(a) == "table" then
    for code, list in pairs(a) do
      if type(code) ~= "string" or type(list) ~= "table" then fail('words needs a list for each language, such as words{ en = { hello = "Hello" } }') end
      for key, s in pairs(list) do
        if type(s) == "table" then for i, form in ipairs(s) do put_in(code, key .. "#" .. i, form) end else put_in(code, tostring(key), s) end
      end
    end
  else fail('words needs languages, such as words{ en = { hello = "Hello" }, lt = { hello = "Labas" } }') end
  if #order == 0 then fail("words has no words") end
  if not doc.lang then page{ langs = { table.unpack(spoken) } } end
  if opt.edit then
    for _, code in ipairs(spoken) do for _, key in ipairs(order) do
      if book[key][code] or not key:find("#") then
        book[key][code] = setting{ name = "word_" .. code:gsub("%W", "_") .. "_" .. key:gsub("%W", "_"), value = book[key][code] or "", type = "text", group = _langname(code), label = book[key][langs and langs[1] or spoken[1]] or key }
      end
    end end
  end
  local all, cols, gaps = {}, { "key", table.unpack(spoken) }, {}
  for i, key in ipairs(order) do
    all[i] = { key = key }
    for _, code in ipairs(spoken) do
      all[i][code] = book[key][code] or ""
      if (book[key][code] or "") == "" and not key:find("#") then gaps[#gaps + 1] = code .. ": " .. key end
    end
  end
  doc.gaps = gaps
  local t = { name = "words", cols = cols, rows = all }
  local e = _table(t)
  if e then fail("words: " .. e) end
  for i, d in ipairs(doc.data) do if d.name == "words" then doc.data[i] = t return end end
  doc.data[#doc.data + 1] = t
end
-- Texts chosen by data: a whole sentence in each row, columns that say when it
-- is used, and a column for each language. say gives the one that fits best,
-- says all that fit equally well.
local sheets, lost = {}, {}
function texts(a, b, c)
  local t = type(a) == "table" and merge(a) or type(b) == "string" and merge(c or {}, { name = a, csv = b }) or { name = "texts", csv = a }
  if type(t.csv) ~= "string" then fail('texts needs CSV, such as texts("drivers", [[part,score,en,lt\n…]])') end
  local langs_of = _texts(t.name, t.csv, t.bands)
  if type(langs_of) == "string" then fail("texts " .. t.name .. ": " .. langs_of) end
  if not doc.lang then page{ langs = langs_of } end
  doc.texts = doc.texts or {}
  for i, s in ipairs(doc.texts) do if s.name == t.name then table.remove(doc.texts, i) break end end
  doc.texts[#doc.texts + 1] = { name = t.name, line = _line(), csv = t.csv, bands = t.bands, from = home }
  sheets[t.name], sheets.last = true, t.name
end
-- Which texts were said, for those who try a report out.
local spoke, known = {}, {}
local function speak(r)
  local k = r.of .. "\0" .. r.row
  if not known[k] then known[k] = true spoke[#spoke + 1] = { r.of, r.row } end
  return r.text
end
local function told(a, b)
  local name, facts = a, b
  if type(a) == "table" then name, facts = sheets.last, a end
  if not name or not sheets[name] then fail('say looks in a table of texts, such as say("drivers", { part = "line", score = 8 }). There is no texts("' .. tostring(name) .. '", …) above it') end
  facts = facts or {}
  local all, skipped = _say(name, facts)
  for _, id in ipairs(skipped) do lost[lang .. ": " .. id] = true end
  for _, r in ipairs(all) do r.of = name end
  for _, r in ipairs(all) do
    if not r.own then lost[lang .. ": " .. r.id] = true end
    r.text = r.text:gsub("{([%w_%.]+)}", function(k)
      local v = facts
      for part in k:gmatch("[^%.]+") do v = type(v) == "table" and v[part] or nil end
      -- What isn't told here may be in what was sent.
      if v == nil and type(payload) == "table" then
        v = payload
        for part in k:gmatch("[^%.]+") do v = type(v) == "table" and v[part] or nil end
        if type(v) == "table" then v = nil end
      end
      return v ~= nil and tostring(v) or nil
    end)
  end
  if #all == 0 and facts.quiet == nil then
    local w = {}
    for k, v in pairs(facts) do if type(v) ~= "table" then w[#w + 1] = k .. " = " .. tostring(v) end end
    table.sort(w)
    lost["nothing in " .. name .. " for " .. table.concat(w, ", ")] = true
  end
  return all, facts
end
function say(a, b)
  local all, facts = told(a, b)
  if #all == 0 then return "" end
  -- Of several that fit equally well, one for each person, always the same.
  local n = 1
  while all[n + 1] and all[n + 1].weight == all[1].weight do n = n + 1 end
  if n == 1 or facts.seed == nil then return speak(all[1]) end
  local h = 7
  for i, c in ipairs{ tostring(facts.seed):byte(1, -1) } do h = (h * 31 + c) % 1000003 end
  return speak(all[h % n + 1])
end
function says(a, b)
  -- A list may be empty: not every score has a tip.
  if type(a) == "table" then a = merge({ quiet = true }, a) else b = merge({ quiet = true }, b or {}) end
  local all, facts = told(a, b)
  local out = {}
  -- What is said for this case takes the place of what is said in general.
  for i, r in ipairs(all) do if facts.all or r.weight == all[1].weight then out[#out + 1] = speak(r) end end
  return out
end
local ask, first = input, {}
function control(a, b)
  local t = args("input", "input", a, b)
  if t.name then t.input = t.name t.name = nil end
  t.fill = t.fill or t.color or look.accent t.color = nil
  if t.type then t.control = t.type t.type = nil end
  -- Known at once, not only when the script runs again.
  if t.input then first[t.input] = t.value == nil and (type(t.options) == "table" and t.options[1] or t.min) or t.value end
  if t.value ~= nil then doc.starts[#doc.starts + 1] = { t.input, t.value } t.value = nil end
  if not t.control then t.control = (t.options or t.column) and "select" or t.max and "slider" or "text" end
  return put(t, "input")
end
input = setmetatable({}, { __index = function(_, k) _asked() local v = ask[k] if v == nil then v = first[k] end return v end, __call = function(_, a, b) return control(a, b) end })
local chosen = filter
filter = setmetatable({}, { __index = function(_, k) _asked() return chosen[k] end })

-- A menu to choose the language, for those who read on a screen.
function language(t)
  t = merge(t or {})
  local names = {}
  for i, code in ipairs(langs or fail('language needs to know which ones, such as page{ langs = { "en", "lt" } } or words{ en = { … }, lt = { … } }')) do names[i] = _langname(code) end
  -- What the menu starts with: the language there would be without it.
  local own = _language((doc.lang:gsub("input%.language or ", "")), doc.languages or {})
  lang = _language(doc.lang, doc.languages or {})
  -- A reader with en-US gets the en that there is.
  local start = names[1]
  for i, code in ipairs(langs) do if code:match("^%a+") == own:match("^%a+") then start = names[i] break end end
  for i, code in ipairs(langs) do if code == own then start = names[i] end end
  return control(merge({ name = "language", label = "", h = not t.label and 36 or nil, options = names, value = start, on = "screen" }, t))
end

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
function newpage(side)
  -- A cover may be made only of things that have a place of their own.
  if #flow == 0 then for _, e in ipairs(loose) do if not e.every then space(0) break end end end
  return put({ side = side or true }, "break")
end
-- A list of the headings that come after it, with their pages. Filled in at the end.
function contents(a, b)
  local t = args("contents", "title", a, b)
  t.items, t._contents = {}, { levels = t.levels or 2, size = t.size or look.size, title = t.title, numbers = t.numbers ~= false }
  t.levels, t.size, t.title, t.numbers, t.gap = nil, nil, nil, nil, t.gap or 7
  return put(t, "column")
end
local function always(what, a, b, y)
  local t = args(what, "text", a, b)
  t = merge({ size = 11, color = look.soft, x = margin, y = y, w = doc.page.w - margin - edges[2] }, t) t.every = true
  -- It runs from the page that it stands on.
  if t.from then t.y, t.from = t.y + (t.from - 1) * (doc.page.h + 40), nil end
  if t.html then t.size, t.color = nil, nil return html(t) end
  return text(t)
end
function footer(a, b) return always("footer", a, b, doc.page.h - 40) end
function header(a, b) return always("header", a, b, 22) end
-- Large pale words across every page. They stand above all else, so that no card covers them.
function watermark(a, b)
  local t = args("watermark", "text", a, b)
  local w, h, s = doc.page.w, doc.page.h, tostring(t.text or "")
  local size = t.size or math.min(190, 1.25 * math.sqrt(w * w + h * h) / math.max(utf8.len(s) or #s, 4))
  local x, y = w / 2, h / 2
  return html{ every = true, x = 0, y = 0, w = w, h = h, on = t.on, show = t.show,
    html = ('<svg viewBox="0 0 %g %g" width="%g" height="%g" style="display:block"><text x="%g" y="%g" text-anchor="middle" dominant-baseline="central" transform="rotate(%g %g %g)" font-size="%g" font-weight="bold" fill="%s" fill-opacity="%g">%s</text></svg>'):format(w, h, w, h, x, y, t.angle or -math.deg(math.atan(h, w)), x, y, size, t.color or "#8a94a6", t.opacity or 0.16, _esc(s)) }
end

-- Elements of one's own: component("Score", { title = "Skill", value = 5 }, function(p) return card{ … } end)
-- and from then on Score{ title = "Listening", value = 8 }. What stands in { } without a name is p.inside.
local made, makers = {}, {}
local PASS = { w = 1, place = 1, show = 1, on = 1, before = 1, grow = 1, least = 1, stick = 1, keep = 1, newpage = 1, after = 1 }
function component(name, props, make, about)
  if type(props) == "function" then props, make, about = {}, props, make end
  if type(name) ~= "string" or not name:match("^%a[%w_]*$") then fail('component needs a name of letters, such as component("Score", { value = 5 }, function(p) … end)') end
  if type(props) ~= "table" or type(make) ~= "function" then fail("component " .. name .. " needs its options and a function that makes it") end
  if taken[name] and not made[name] then fail("component can't be named " .. name .. ", because a script says something else with that word") end
  local spec, list = {}, {}
  for k, v in pairs(props) do
    if type(k) ~= "string" then fail("component " .. name .. ": options have names, such as { title = \"\" }") end
    local s = type(v) == "table" and (v.value ~= nil or v.type or v.options or v.label or v.required) and merge(v) or { value = v }
    s.name = k
    s.type = s.type or s.options and "choice" or type(s.value) == "number" and "number" or type(s.value) == "boolean" and "toggle" or type(s.value) == "table" and "list"
      or tostring(s.value):match("^#%x%x%x%x%x%x$") and "color" or "text"
    spec[k], list[#list + 1] = s, s
  end
  -- They stay in the order in which they are written.
  local from = home
  about = type(about) == "string" and { about = about } or about or {}
  if type(about) ~= "table" then fail("component " .. name .. ": what comes last tells about it, such as { about = \"A score with its bar\", tags = { \"score\" } }") end
  made[name] = { name = name, line = _line(), from = from, props = list, title = about.title, about = about.about, tags = about.tags, group = about.group, sample = about.sample, html = about.html, w = about.w, hidden = about.hidden }
  makers[name] = function(a, b)
    local t = args(name, nil, type(a) == "table" and a or { a }, b)
    if type(a) == "table" and a._id then t = merge({ a }, b or {}) end
    local p, own, start = {}, {}, #flow
    local inside = take(t, name)
    for _, e in ipairs(inside) do e._in = nil end
    for k, s in pairs(spec) do
      local v = t[k]
      if v == nil then v = s.value end
      if v == nil and s.required then fail(name .. " needs " .. k) end
      if v ~= nil and s.type == "number" and type(v) ~= "number" then v = tonumber(v) or fail(name .. ": " .. k .. " is a number, not " .. tostring(v)) end
      if v ~= nil and s.type == "choice" and s.options then
        local ok = false
        for _, o in ipairs(s.options) do ok = ok or o == v end
        if not ok then fail(name .. ": " .. k .. " is one of " .. table.concat(s.options, ", ") .. ", not " .. tostring(v)) end
      end
      p[k] = v
    end
    for k, v in pairs(t) do
      if not spec[k] then
        if not PASS[k] then
          local all = {}
          for i, s in ipairs(list) do all[i] = s.name end
          fail(name .. " has no " .. tostring(k) .. (#all > 0 and ". It takes " .. table.concat(all, ", ") or ""))
        end
        own[k] = v
      end
    end
    start = #flow
    p.children = inside
    if #inside > 0 then p.inside = column(inside) end
    local e = from and _within(from, make, p) or not from and make(p)
    -- Everything it made and didn't put anywhere is part of it.
    local new = {}
    for i = start + 1, #flow do new[#new + 1] = flow[i] end
    if type(e) == "string" or type(e) == "number" then e = text(tostring(e)) new[#new + 1] = e end
    if #new == 0 then return nil end
    e = #new == 1 and new[1] or column(new)
    for k, v in pairs(own) do e[k] = v end
    return e
  end
  _define(name, makers[name])
end
-- A place where people put elements themselves, from the components they may
-- use: slot("notes", { accept = { "Quote", "Score" }, start = { { "Quote", text = "…" } } }).
local slots = {}
function slot(a, b)
  local t = args("slot", "name", a, b)
  if type(t.name) ~= "string" or not t.name:match("^%a[%w_]*$") then fail('slot needs a name of letters, such as slot("extras", { accept = { "Quote" } })') end
  local accept, ok, all, items, here = t.accept, {}, {}, {}, {}
  if not accept then accept = {} for n, m in pairs(made) do if not m.hidden then accept[#accept + 1] = n end end table.sort(accept) end
  for _, n in ipairs(accept) do
    if not made[n] then fail("slot " .. t.name .. ": there is no component " .. tostring(n) .. " above it") end
    ok[n] = true
  end
  for _, it in ipairs(given[t.name] or t.start or {}) do
    local n = type(it) == "table" and (it[1] or it["1"])
    if t.most and #items >= t.most then break end
    if ok[n] then
      items[#items + 1] = it
      local p = merge(it) p[1], p["1"] = nil, nil
      local e = makers[n](p)
      if e then here[#here + 1] = e slots[#slots + 1] = { e, t.name, #items } end
    end
  end
  for i, it in ipairs(items) do all[i] = merge(it) all[i]["1"], all[i][1] = it[1] or it["1"], nil end
  expose{ name = t.name, type = "slot", label = t.label or (t.name:gsub("_", " "):gsub("^%l", string.upper)), group = t.group, help = t.help, items = all, accept = accept, most = t.most }
  doc.saved = given.saved
  if #here == 0 then return nil end
  here.gap, here.w, here.place = t.gap, t.w, t.place
  if t.side then return row(here) end
  return column(here)
end
-- Marks a document whose components others may use.
function library(t) if not home then doc.library = true end end
-- The components, theme, settings and words of another document, without its pages.
local used = {}
function use(name)
  if type(name) ~= "string" then fail('use needs the name of a document, such as use("Brand parts")') end
  if used[name] then return end
  used[name] = true
  local was = { flow, loose, doc.title, doc.page, margin, gap, home, titled, doc.starts, doc.lang, edges }
  flow, loose, doc.page, doc.starts, home = {}, {}, merge(doc.page), {}, name
  _run(name)
  flow, loose, doc.title, doc.page, margin, gap, home, titled, doc.starts, doc.lang, edges = table.unpack(was, 1, 11)
end

local OWN = { wide = 1, items = 1, before = 1, pad = 1, gap = 1, widths = 1, grow = 1, least = 1, stick = 1, keep = 1, newpage = 1, after = 1, orphans = 1, widows = 1 }
function _finish(result)
  if result ~= nil then
    -- An older kind of file, which returns the whole document.
    if type(result) ~= "table" then fail("a script returns nothing, or a table") end
    for _, s in ipairs(type(result.settings) == "table" and result.settings or {}) do
      if given[s.name] ~= nil then s.value = given[s.name] end
    end
    return result
  end
  local function each(items, f) for _, e in ipairs(items) do f(e) if e.items then each(e.items, f) end end end
  each(flow, function(e) if e._sources then list_sources(e) end end)
  -- What can be led to is an element that is drawn: of a group, its first.
  each(flow, function(e) local d = e while d.items and d.kind ~= "card" and d.items[1] do d = d.items[1] end e._at = d._id end)
  resolve(flow)
  resolve(loose)
  -- Which headings follow each list of contents.
  local lists = {}
  local function walk(items)
    for _, e in ipairs(items) do
      if e._level then for _, l in ipairs(lists) do if e._level <= l._contents.levels then l.found[#l.found + 1] = e end end end
      if e._contents then lists[#lists + 1] = e e.found = {} elseif e.items then walk(e.items) end
    end
  end
  walk(flow)
  for _, l in ipairs(lists) do
    local o, own, top = l._contents, flow, 9
    flow = {}
    for _, h in ipairs(l.found) do top = math.min(top, h._level) end
    if o.title then text(o.title, { size = 20, bold = true }) end
    for _, h in ipairs(l.found) do
      -- The page is known once everything has its place.
      local link = "#" .. 1000000 + h._id
      local name = text(("\u{a0}"):rep(5 * (h._level - top)) .. h.text, { size = o.size, bold = h._level == top, link = link })
      if o.numbers then row{ name, text("\u{e000}" .. h._id, { size = o.size, align = "right", link = link }), widths = { 12, 1 } } end
    end
    l.items, l.found, flow = flow, nil, own
  end
  local nodes = {}
  doc.heads = {}
  local function emit(e)
    local o = {}
    for k, v in pairs(e) do if not OWN[k] and not (type(k) == "string" and k:sub(1, 1) == "_") then o[k] = v end end
    o.id, o.at = e._id, e._line
    if e._level then doc.heads[#doc.heads + 1] = { e._id, e._level } end
    nodes[#nodes + 1] = o
    return o
  end
  local lay
  -- Lines that a style puts at its headings. They belong to the heading, wherever that goes.
  local function dressed(items)
    local o = {}
    for _, e in ipairs(items) do
      local function add(fill, h, w) count = count + 1 o[#o + 1] = { kind = "rect", _id = count, _line = e._line, h = h, w = w, fill = fill, _stay = true } return o[#o] end
      if e._line_over then add(e._line_over, 1).before = e.before e.before = nil end
      o[#o + 1] = e
      if e._line_under then add(e._line_under, 1) end
      if e._bar then add(e._bar, 5, 64) end
    end
    return o
  end
  local function stack(items, x, w) items = dressed(items) local out = {} for i, e in ipairs(items) do out[i] = lay(e, x, w) end return out end
  function lay(e, x, w)
    local k = e.kind
    if e.w and e.w < w then
      if e.place == "center" then x = x + (w - e.w) / 2 elseif e.place == "right" then x = x + w - e.w end
      w = e.w
    end
    e.place = nil
    local tree = { before = e.before, h = e.h, least = e.least, side = e.side, keep = e.keep, newpage = e.newpage, after = e.after, orphans = e.orphans, widows = e.widows }
    tree.stay = e.stick if tree.stay == nil then tree.stay = e._stay end
    if k == "space" or k == "break" then tree.k = k return tree end
    if k == "column" then tree.k, tree.gap, tree.items = k, e.gap or gap, stack(e.items, x, w) return tree end
    if k == "card" then
      local c = look.card or {}
      if e.fill or e.color then c = { radius = c.radius, pad = c.pad } end
      local pad = e.pad or c.pad or 16
      emit{ kind = "rect", _id = e._id, x = x, y = 0, w = w, h = 10, fill = e.fill or e.color or c.fill or "#f4f6fa", stroke = e.stroke or c.stroke, radius = e.radius or c.radius or 10, shadow = e.shadow, link = e.link, show = e.show }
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
  local room, cols = doc.page.w - margin - edges[2], doc.columns or 1
  local part = (room - (cols - 1) * (doc.apart or 24)) / cols
  local all, feet = {}, {}
  flow = dressed(flow)
  for i, e in ipairs(flow) do
    all[i] = lay(e, margin, e.wide and room or part)
    all[i].wide = e.wide and cols > 1 or nil
    each({ e }, function(e)
      for _, f in ipairs(e._feet or {}) do
        feet[#feet + 1] = lay(f, margin, part)
        feet[#feet].x = margin
        all[i].feet = all[i].feet or {}
        table.insert(all[i].feet, #feet)
      end
    end)
  end
  doc.tree = { gap = gap, margin = edges[1], below = edges[3], sides = edges[2] + edges[4], items = all, columns = doc.columns, apart = doc.apart, snug = doc.snug, feet = #feet > 0 and feet or nil }
  doc.columns, doc.apart, doc.numbers, doc.snug = nil, nil, nil, nil
  for _, e in ipairs(loose) do emit(e) if not e.every then doc.tree.free = true end end
  doc.nodes = nodes
  doc.library = nil
  doc.parts = {}
  if next(lost) then
    doc.gaps = doc.gaps or {}
    for k in pairs(lost) do doc.gaps[#doc.gaps + 1] = k end
  end
  doc.said = { said = spoke, langs = langs }
  doc.placed = {}
  for _, s in ipairs(slots) do each({ s[1] }, function(e) doc.placed[#doc.placed + 1] = { e._id, s[2], s[3] } end) end
  for _, m in pairs(made) do doc.parts[#doc.parts + 1] = m end
  table.sort(doc.parts, function(a, b) return a.name < b.name end)
  return doc
end

-- Words that data can't take for its name.
taken = {}
for _, w in ipairs{ "page", "title", "theme", "style", "customized", "setting", "panel", "slot", "data", "sample", "text", "heading", "note", "words", "texts", "say", "says", "language", "component", "library", "use", "html", "web", "svg", "echarts", "raw", "json", "image", "video", "draw", "line", "box", "chart", "table", "control", "input", "filter", "row", "column", "card", "kpi", "space", "newpage", "footer", "header", "contents", "mix", "scales", "gauge", "bell", "heatmap", "grid", "funnel", "spread", "waterfall", "treemap", "facts", "formula", "figure", "ref", "cite", "sources", "code", "quote",
  "sum", "avg", "min", "max", "count", "unique", "groupby", "sortby", "top", "bottom", "without", "where", "map", "grouped", "pivot", "rows", "fmt", "money", "percent", "datefmt", "today", "days", "adddays", "addmonths", "plural", "tr", "lang", "paper", "payload", "string", "math" } do taken[w] = true end
