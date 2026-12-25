-- Words for papers, books and reports: formulas, numbered figures, references
-- to them, sources, notes at the foot of a page, code and quotes.
local WORDS = { en = { figure = "Figure", table = "Table", sources = "References" }, lt = { figure = "Pav.", table = "Lentelė", sources = "Šaltiniai" }, de = { figure = "Abbildung", table = "Tabelle", sources = "Literatur" } }
local function say(w) local l = type(lang) == "table" and lang.code or tostring(doc.lang or "en") return (WORDS[tostring(l):sub(1, 2)] or WORDS.en)[w] or w end
local tally, named, cited, order = {}, {}, {}, {}
local function next_of(what) tally[what] = (tally[what] or 0) + 1 return tally[what] end
-- Something that a reference leads to.
function name(id, e, words)
  if id == nil then return end
  if named[id] then fail('there are two with the id "' .. tostring(id) .. '"') end
  named[id] = { e = e, words = words }
end
-- "see " .. ref("growth") says "see Figure 3", wherever that comes.
function ref(id) if type(id) ~= "string" then fail('ref needs an id, such as ref("growth")') end return "\u{e001}" .. id .. "\u{e002}" end
-- A formula by itself, as in TeX. With an id it gets a number.
function formula(a, b)
  local t = args("formula", "tex", a, b)
  if type(t.tex) ~= "string" then fail("formula needs TeX, such as formula[[\\frac{a}{b}]]") end
  local n, id = t.number, t.id
  if n == true or n == nil and id then n = "(" .. next_of("formula") .. ")" end
  local tex = t.tex:gsub("^%s+", ""):gsub("%s+$", ""):gsub("%s*\n%s*", " "):gsub("{{", "{ {"):gsub("{%%", "{ %%")
  t.tex, t.number, t.id = nil, nil, nil
  local e = text(merge(t, { text = "$$" .. tex .. "$$" .. (n and " " .. n or "") }))
  name(id, e, n)
  e.name = t.name or "formula"
  return e
end
-- An element with a number and words below it: figure{ image(…), caption = "Growth", id = "growth" }
function figure(t)
  if type(t) ~= "table" then fail('figure holds an element, such as figure{ image("…"), caption = "Growth", id = "growth" }') end
  t = merge(t)
  local caption, id, kind, above = t.caption, t.id, t.kind, t.above
  t.caption, t.id, t.kind, t.above = nil, nil, nil, nil
  local first = t[1]
  local is_table = kind == "table" or not kind and type(first) == "table" and first.kind == "table"
  local label = kind and WORDS.en[kind] == nil and kind or say(is_table and "table" or "figure")
  local n = next_of(label)
  local words = is_table and label == "Lentelė" and n .. " lentelė" or label == "Pav." and n .. " pav." or label .. " " .. n
  local c = note("**" .. words .. "**" .. (caption and ". " .. caption or ""), { align = t.align or "center" })
  t.align = nil
  if above == nil then above = is_table end
  if above then table.insert(t, 1, c) c._stay = true else t[#t + 1] = c end
  t.gap = t.gap or 8
  if t.keep == nil and not is_table then t.keep = true end
  local e = column(t)
  name(id, e, words)
  return e
end
-- Where something comes from. The first one that is named becomes [1].
function cite(...)
  local out = {}
  for _, k in ipairs{ ... } do
    if not cited[k] then order[#order + 1] = k cited[k] = #order end
    out[#out + 1] = "\u{e003}" .. k .. "\u{e002}"
  end
  return "[" .. table.concat(out, ", ") .. "]"
end
-- The list of them: sources{ knuth = "D. Knuth, …", … }, in the order they were named.
function sources(t)
  if type(t) ~= "table" then fail('sources needs a list such as { knuth = "D. Knuth, The TeXbook, 1984" }') end
  local e = column{ gap = t.gap or 6 }
  e._sources = t
  return e
end
function list_sources(e)
  local own, t = flow, e._sources
  flow = {}
  if t.title ~= false then heading(t.title or say("sources"), { level = t.level or 2, number = false }) end
  local rest = {}
  for k, v in pairs(t) do if type(k) == "string" and not ({ title = 1, all = 1, gap = 1, size = 1, level = 1 })[k] and not cited[k] and t.all then rest[#rest + 1] = k end end
  table.sort(rest)
  for _, k in ipairs(rest) do order[#order + 1] = k cited[k] = #order end
  for i, k in ipairs(order) do
    row{ text("[" .. i .. "]", { size = t.size or look.size - 1 }), text(tostring(t[k] or fail('sources says nothing about "' .. k .. '"')), { size = t.size or look.size - 1 }), widths = { 1, 14 }, gap = 6 }
    named["\0" .. k] = flow[#flow]
  end
  e.items, flow = flow, own
end
-- What a program says, with its words in color.
local KEYS = {}
for w in ("and as async await break case catch class const continue def default del do else elif end enum except export extends false False finally fn for from func function global if impl import in instanceof interface is lambda let local loop match mod mut new nil None nonlocal not null or package pass pub raise return self static struct super switch then this throw trait true True try type typeof undefined until use using var void where while with yield select SELECT FROM WHERE GROUP ORDER BY INSERT INTO UPDATE SET DELETE CREATE TABLE JOIN LEFT ON AS AND OR NOT NULL LIMIT HAVING library"):gmatch("%S+") do KEYS[w] = true end
local HASH = { python = 1, py = 1, r = 1, ruby = 1, sh = 1, bash = 1, yaml = 1, toml = 1, julia = 1, perl = 1 }
local DASH = { lua = 1, sql = 1, haskell = 1, ada = 1 }
local function painted(s, lang)
  local out, i, n = {}, 1, #s
  local function add(t, color) t = plain(t):gsub("{", "&#123;") out[#out + 1] = color and '<span style="color:' .. color .. '">' .. t .. "</span>" or t end
  local comment = HASH[lang] and "^#[^\n]*" or DASH[lang] and "^%-%-[^\n]*" or "^//[^\n]*"
  while i <= n do
    local m = s:match(comment, i) or not HASH[lang] and not DASH[lang] and s:match("^/%*.-%*/", i)
    if m and lang ~= "text" then add(m, "#69707e") i = i + #m
    else
      m = s:match('^"""."-"""', i) or s:match("^'''.-'''", i) or s:match('^"[^"\n]*"', i) or s:match("^'[^'\n]*'", i)
      if m and lang ~= "text" then add(m, "#1c7c54") i = i + #m
      else
        m = s:match("^[%a_][%w_]*", i)
        if m then add(m, lang ~= "text" and KEYS[m] and "#8a3ffc" or lang ~= "text" and s:match("^%s*%(", i + #m) and "#0f62ab" or nil) i = i + #m
        else
          m = s:match("^%d[%w_.]*", i)
          if m then add(m, lang ~= "text" and "#b3541e" or nil) i = i + #m else m = s:match("^[^%w_\"'#/%-]+", i) or s:sub(i, i) add(m) i = i + #m end
        end
      end
    end
  end
  return table.concat(out)
end
-- code([[print("hi")]], { lang = "python" })
function code(a, b)
  local t = args("code", "text", a, b)
  local s, size = tostring(t.text or ""):gsub("\t", "    "):gsub("%s+$", ""), t.size or look.size - 2
  s = s:gsub("^\n", "")
  local body = painted(s, tostring(t.lang or "text"):lower())
  if t.numbers then
    local k = 0
    body = ("\n" .. body):gsub("\n", function() k = k + 1 return "\n" .. ('<span style="color:#737b8c">%3d  </span>'):format(k) end):sub(2)
  end
  local plain_ = t.plain
  t.text, t.lang, t.size, t.numbers, t.plain = nil, nil, nil, nil, nil
  return html(merge(t, { html = ('<pre style="margin:0;padding:%s;font-size:%spx;line-height:1.45;border-radius:6px;background:%s;color:%s;white-space:pre-wrap">%s</pre>'):format(plain_ and "0 12px" or "10px 12px", size, plain_ and "transparent" or t.fill or "#f5f6f8", t.color or look.color, body) }))
end
-- Somebody's words: quote("…", "Their name")
function quote(a, b)
  local t = type(a) == "table" and merge(a) or { text = a, by = b }
  local c = '<div style="font-family:' .. (look.font or "sans") .. ';border-left:3px solid ' .. look.accent .. ';padding:2px 0 2px 16px">' .. '<div style="font-size:' .. (t.size or look.size + 1) .. 'px;font-style:italic">' .. plain(tostring(t.text)):gsub("\n", "<br>") .. "</div>" .. (t.by and '<div style="margin-top:6px;font-size:' .. look.size - 1 .. "px;color:" .. look.soft .. '">' .. plain(tostring(t.by)) .. "</div>" or "") .. "</div>"
  return html(c)
end

-- "words^[a note]" puts a number there and the note at the foot of the page.
function notes_of(t)
  if type(t.text) ~= "string" or not t.text:find("^[", 1, true) then return end
  local found = {}
  t.text = t.text:gsub("%^(%b[])", function(m)
    local n = next_of("note")
    local own = flow
    flow = {}
    found[#found + 1] = text(("[%d]{^}  %s"):format(n, m:sub(2, -2)), { size = look.size - 3, color = look.soft })
    flow = own
    return ("[%d]{^}"):format(n)
  end)
  if #found > 0 then t._feet = found end
end
-- Puts names and numbers where ref and cite stand. Called when everything is there.
function resolve(items)
  for _, e in ipairs(items) do
    for _, k in ipairs{ "text", "html" } do
      local s = e[k]
      if type(s) == "string" and s:find("\u{e001}", 1, true) then
        e[k] = s:gsub("\u{e001}(.-)\u{e002}", function(id)
          local r = named[id] or fail('ref("' .. id .. '"): nothing has this id')
          return k == "text" and ("[%s](#%d)"):format(r.words or r.e.text or id, 1000000 + r.e._at) or r.words or id
        end)
        s = e[k]
      end
      if type(s) == "string" and s:find("\u{e003}", 1, true) then
        e[k] = s:gsub("\u{e003}(.-)\u{e002}", function(id) return tostring(cited[id]) end)
      end
    end
    if e.items then resolve(e.items) end
    if e._feet then resolve(e._feet) end
  end
end
