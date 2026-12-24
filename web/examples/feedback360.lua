-- 360° feedback: one person seen by themselves, their manager, colleagues and
-- team. Ratings are plain rows; averages, gaps, the four lists and the order
-- of the pages are worked out from them. Everything here is invented.
local ink, soft, line = "#1f2d2a", "#5f6e69", "#d5dedb"
local W, H, STEP = 794, 1123, 1163
local n, page = {}, 1
local function add(p) p.kind = p.kind or "text" if p.kind == "text" or p.kind == "html" then p.fill = p.fill or ink end n[#n + 1] = p end
local function Y(y) return (page - 1) * STEP + y end
local function running()
  add{ x = 56, y = Y(1086), w = 460, size = 11, fill = soft, text = "360° feedback for {{ setting.person }}, confidential", ["repeat"] = true }
  add{ x = 588, y = Y(1086), w = 150, size = 11, fill = soft, align = "right", text = "{page} / {pages}", ["repeat"] = true }
end
local function head(y, s, note)
  add{ x = 56, y = Y(y), w = 682, size = 22, bold = true, text = s, bind = { fill = "setting.color" } }
  if note then add{ x = 56, y = Y(y + 32), w = 682, size = 13, leading = 1.5, fill = soft, text = note } end
end

-- 1: overview
add{ kind = "rect", x = 0, y = 0, w = W, h = 176, bind = { fill = "setting.color" }, fill = "#1d5146" }
add{ x = 56, y = 34, w = 500, size = 14, bold = true, fill = "#f0c86a", text = "{{ setting.company }}" }
add{ x = 56, y = 60, w = 560, size = 38, bold = true, fill = "#ffffff", text = "360° feedback" }
add{ x = 56, y = 114, w = 560, size = 17, fill = "#dcebe6", text = "{{ setting.person }}, {{ setting.role }}" }
add{ x = 538, y = 114, w = 200, size = 14, align = "right", fill = "#dcebe6", text = "{{ datefmt(setting.date, 'MMMM YYYY') }}" }
running()
add{ kind = "html", x = 56, y = 200, w = 682, html = [[
<div style="display:flex;gap:14px">
<div style="flex:1;border:1px solid #d5dedb;padding:12px 16px"><b style="font-size:26px">{{ fmt(avg(comps.others), 1) }}</b><br><span style="font-size:12.5px;color:#5f6e69">average from others, out of 5</span></div>
<div style="flex:1;border:1px solid #d5dedb;padding:12px 16px"><b style="font-size:26px">{{ fmt(avg(comps.self), 1) }}</b><br><span style="font-size:12.5px;color:#5f6e69">average from {{ setting.short }}</span></div>
<div style="flex:1;border:1px solid #d5dedb;padding:12px 16px"><b style="font-size:26px">{{ sum(asked.answered) }}/{{ sum(asked.asked) }}</b><br><span style="font-size:12.5px;color:#5f6e69">people answered</span></div>
</div>]] }
add{ x = 56, y = 304, w = 682, size = 22, bold = true, text = "The picture as a whole", bind = { fill = "setting.color" } }
add{ kind = "chart", x = 56, y = 338, w = 424, h = 392, type = "radar", data = "comps", xcol = "name", ycols = { "others", "self" }, size = 12, top = 5, colors = { "#1d7a66", "#d9822b" } }
add{ kind = "html", x = 498, y = 372, w = 240, html = [[
<style>p { font-size: 13px; line-height: 1.5 } td { font-size: 12.5px; padding: 5px 0; border-bottom: 1px solid #d5dedb } td.n { text-align: right } h4 { margin: 0 0 4px }</style>
<h4>How to read it</h4>
<p style="margin-top:0">The further out, the more often people see it. Where the two shapes part, {{ setting.short }} and the others see different things. Those are the places to talk about.</p>
<h4>Who answered</h4>
<table style="width:100%">{% for _, r in ipairs(rows(asked)) do %}<tr><td>{{ r.group }}</td><td class="n">{{ r.answered }} of {{ r.asked }}</td></tr>{% end %}</table>]] }
add{ x = 56, y = 736, w = 682, size = 22, bold = true, text = "Four lists", bind = { fill = "setting.color" } }
add{ kind = "html", x = 56, y = 772, w = 682, name = "Four lists", html = [[
{% local function list(which) local out = {} for _, r in ipairs(rows(items)) do if r.place == which then out[#out + 1] = r end end table.sort(out, function(a, b) return a.weight > b.weight end) return out end %}
<style>.b { flex: 1; padding: 11px 15px; background: #eef4f2 } h4 { margin: 0 0 2px; font-size: 14.5px } .n { font-size: 12px; color: #5f6e69; margin: 0 0 6px } li { font-size: 12.5px; margin-bottom: 3px } ul { margin: 0; padding-left: 16px }</style>
<div style="display:flex;gap:12px">
<div class="b" style="border-top:4px solid #1d7a66"><h4>Known strengths</h4><p class="n">You see it, and so do others</p><ul>{% for i, r in ipairs(top(list("strength"), 3)) do %}<li>{{ r.item }}</li>{% end %}</ul></div>
<div class="b" style="border-top:4px solid #7fb8a8"><h4>Hidden strengths</h4><p class="n">Others rate this higher than you do</p><ul>{% for i, r in ipairs(top(list("hidden"), 3)) do %}<li>{{ r.item }}</li>{% end %}</ul></div>
</div>
<div style="display:flex;gap:12px;margin-top:12px">
<div class="b" style="border-top:4px solid #d9822b"><h4>Blind spots</h4><p class="n">You rate this higher than others do</p><ul>{% for i, r in ipairs(top(list("blind"), 3)) do %}<li>{{ r.item }}</li>{% end %}</ul></div>
<div class="b" style="border-top:4px solid #a3aeab"><h4>Known gaps</h4><p class="n">You both see room to grow</p><ul>{% for i, r in ipairs(top(list("gap"), 3)) do %}<li>{{ r.item }}</li>{% end %}</ul></div>
</div>]] }

-- 2: competency by competency
page = 2
head(48, "Group by group", "Each row runs from 1, never, to 5, always. The gray band shows how far apart the single answers lie: a wide band means that people disagree, and then the average says little.")
add{ kind = "custom", x = 56, y = Y(126), w = 682, h = 22, name = "Legend", code = [[
local function mark(x, y, i, tip)
  local c = ({ "#d9822b", "#1f2d2a", "#1d7a66", "#8bbdb0" })[i]
  if i == 1 then path{ points = { { x, y - 8 }, { x + 8, y }, { x, y + 8 }, { x - 8, y } }, closed = true, fill = c, tip = tip }
  elseif i == 2 then rect{ x = x - 5.5, y = y - 5.5, w = 11, h = 11, fill = c, tip = tip }
  else ellipse{ x = x - 6, y = y - 6, w = 12, h = 12, fill = c, stroke = "#ffffff", stroke_w = 1, tip = tip } end
end
local x = 0
for i, g in ipairs{ "Self", "Manager", "Colleagues", "Team" } do
  mark(x + 7, 11, i)
  text{ x = x + 20, y = 15, text = g, size = w < 500 and 11 or 12.5, fill = "#1f2d2a" }
  x = x + math.min(118, w / 4 + (i == 3 and 6 or -2))
end]] }
add{ kind = "component", use = "Competency", x = 56, y = Y(158), w = 682, each = "sortby(rows(comps), 'others', true)", gap = 12 }
running()

-- 3: statements and words
page = 3
head(48, "The largest differences", "Where {{ setting.short }}'s own rating and the average of the others are furthest apart.")
add{ kind = "html", x = 56, y = Y(116), w = 682, html = [[
<style>td, th { font-size: 12.5px; line-height: 1.35; padding: 7px 6px; border-bottom: 1px solid #d5dedb; text-align: left } .n { text-align: right } .c { color: #5f6e69 }</style>
<table style="width:100%"><tr><th>Statement</th><th>Competency</th><th class="n">Self</th><th class="n">Others</th><th class="n">Gap</th></tr>
{% for _, r in ipairs(rows(gaps)) do %}<tr><td>{{ r.item }}</td><td class="c">{{ r.name }}</td><td class="n">{{ fmt(r.self, 1) }}</td><td class="n">{{ fmt(r.others, 1) }}</td><td class="n"><b style="color:{{ r.gap > 0 and "#1d7a66" or "#b0601a" }}">{{ r.gap > 0 and "+" or "" }}{{ fmt(r.gap, 1) }}</b></td></tr>{% end %}</table>]] }
add{ x = 56, y = Y(390), w = 682, size = 22, bold = true, text = "In their own words", bind = { fill = "setting.color" } }
add{ kind = "html", x = 56, y = Y(428), w = 682, html = [[
<style>.q { border-left: 4px solid #7fb8a8; padding: 4px 0 4px 14px; margin: 0 0 11px; font-size: 13.5px; line-height: 1.45 } .o { border-left-color: #e3a866 } h4 { margin: 4px 0 10px; font-size: 15px }</style>
<h4>Please keep doing this</h4>
{% for _, r in ipairs(rows(words)) do if r.kind == "keep" then %}<div class="q">{{ r.text }}</div>{% end end %}
<h4 style="margin-top:20px">Please do this differently</h4>
{% for _, r in ipairs(rows(words)) do if r.kind == "change" then %}<div class="q o">{{ r.text }}</div>{% end end %}
<p style="font-size:12px;color:#5f6e69">Comments are shown without names and in mixed order. Groups with fewer than three answers are never shown on their own, except the manager.</p>]] }
add{ x = 56, y = Y(780), w = 682, size = 22, bold = true, text = "Three steps from here", bind = { fill = "setting.color" } }
add{ kind = "html", x = 56, y = Y(818), w = 682, html = [[
<style>td { border: 1px solid #d5dedb; padding: 10px 12px; font-size: 13px; vertical-align: top } th { border: 1px solid #d5dedb; padding: 8px 12px; font-size: 12.5px; background: #eef4f2; text-align: left }</style>
<table style="width:100%"><tr><th style="width:230px">Step</th><th>What I decided</th><th style="width:110px">By when</th></tr>
{% for _, s in ipairs{ "Thank the people who answered, and say what I heard", "Choose one blind spot, and ask someone to point it out when it happens", "Choose one strength to use more" } do %}<tr><td>{{ s }}</td><td></td><td></td></tr>{% end %}</table>]] }
running()

local comps = {
  { "Listening", { "Lets others finish speaking", "Asks what people need before suggesting something", "Remembers what was said last time" } },
  { "Clear words", { "Explains the reason behind a decision", "Says difficult things directly and kindly", "Keeps meetings short and to the point" } },
  { "Developing people", { "Gives feedback soon after something happened", "Trusts others with important tasks", "Knows what each person wants to learn" } },
  { "Deciding", { "Decides in time", "Changes a decision when the facts change", "Asks the people who are affected" } },
  { "Reliability", { "Does what was agreed", "Says early when something will be late", "Is well prepared" } },
  { "Working across teams", { "Shares information without being asked", "Settles conflicts between teams", "Speaks well of other teams" } },
  { "Looking ahead", { "Shows how today's work leads to the goal", "Tries new ways of working", "Notices changes in the market early" } },
  { "Balance", { "Stays friendly under pressure", "Admits mistakes openly", "Respects other people's free time" } },
}
-- what others think, and how much higher or lower the self rating is
local level = { { 4.3, 4.6, 3.9 }, { 3.9, 3.1, 2.7 }, { 2.8, 4.2, 3.0 }, { 4.1, 3.6, 3.3 }, { 4.7, 4.4, 4.5 }, { 3.7, 3.4, 4.1 }, { 3.2, 3.5, 3.9 }, { 4.0, 3.8, 2.6 } }
local own = { { 0, -1, 0 }, { 0, 1, 1 }, { 1, 0, 0 }, { 0, 0, 1 }, { 0, 0, -1 }, { 0, 0, -1 }, { 1, 0, -1 }, { 0, -1, 1 } }
math.randomseed(4)
local ratings = {}
local groups = { { "Manager", 1 }, { "Colleagues", 5 }, { "Team", 6 } }
for c, comp in ipairs(comps) do
  for i, item in ipairs(comp[2]) do
    local mean = level[c][i]
    ratings[#ratings + 1] = { comp[1], item, "Self", math.max(1, math.min(5, math.floor(mean + 0.5) + own[c][i])) }
    for g, group in ipairs(groups) do
      for _ = 1, group[2] do ratings[#ratings + 1] = { comp[1], item, group[1], math.max(1, math.min(5, math.floor(mean + (g == 3 and -0.2 or 0.15) + (math.random() - 0.5) * 2.1 + 0.5))) } end
    end
  end
end

return {
  title = "360° feedback",
  page = { w = W, h = H, count = 3, flow = "pages" },
  settings = {
    { name = "company", label = "Company", type = "text", value = "Upės krantas", group = "Branding" },
    { name = "color", label = "Main color", type = "color", value = "#1d5146", group = "Branding" },
    { name = "person", label = "Name", type = "text", value = "Mantas Pavyzdys", group = "Person" },
    { name = "short", label = "First name", type = "text", value = "Mantas", group = "Person" },
    { name = "role", label = "Role", type = "text", value = "Head of operations", group = "Person" },
    { name = "date", label = "Date", type = "text", value = "2026-12-01", group = "Person" },
  },
  components = { { name = "Competency", w = 682, h = 196, settings = { { name = "name", type = "text", value = "Name" }, { name = "others", type = "number", value = 3 } }, nodes = {
    { kind = "rect", x = 0, y = 0, w = 682, h = 196, fill = "#ffffff", stroke = line, stroke_w = 1, radius = 4 },
    { kind = "text", x = 18, y = 14, w = 300, size = 17, bold = true, fill = ink, text = "{{ prop.name }}" },
    { kind = "text", x = 464, y = 16, w = 200, size = 13.5, align = "right", fill = soft, md = true, text = "others **{{ fmt(prop.others, 1) }}**, self **{{ fmt(prop.self, 1) }}**" },
    { kind = "custom", x = 18, y = 46, w = 646, h = 142, code = [[
local function mark(x, y, i, tip)
  local c = ({ "#d9822b", "#1f2d2a", "#1d7a66", "#8bbdb0" })[i]
  if i == 1 then path{ points = { { x, y - 8 }, { x + 8, y }, { x, y + 8 }, { x - 8, y } }, closed = true, fill = c, tip = tip }
  elseif i == 2 then rect{ x = x - 5.5, y = y - 5.5, w = 11, h = 11, fill = c, tip = tip }
  else ellipse{ x = x - 6, y = y - 6, w = 12, h = 12, fill = c, stroke = "#ffffff", stroke_w = 1, tip = tip } end
end
-- On a phone the words go above their row.
local slim = w < 500
local left = slim and 0 or 330
local function at(v) return left + (slim and 9 or 0) + (v - 1) / 4 * (w - left - (slim and 18 or 14)) end
local mine = where(rows(items), function(r) return r.name == prop.name end)
local low = #mine * 40 + 2
for v = 1, 5 do
  path{ points = { { at(v), 6 }, { at(v), low } }, stroke = "#d5dedb" }
  text{ x = at(v), y = low + 16, text = v, size = 11.5, align = "center", fill = "#5f6e69" }
end
for i, r in ipairs(mine) do
    local y = (slim and -11 or -16) + i * 40
    text{ x = 0, w = slim and w or left - 10, y = slim and y - 13 or y + 4, text = r.item, size = 13, fill = "#1f2d2a" }
    rect{ x = at(r.least) - 6, y = y - 9, w = at(r.most) - at(r.least) + 12, h = 18, r = 9, fill = "#e9efed", tip = "Answers from " .. r.least .. " to " .. r.most }
    for k, g in ipairs{ "team", "colleagues", "manager", "self" } do if r[g] then mark(at(r[g]), y, 5 - k, r.item .. ": " .. g .. " " .. fmt(r[g], 1)) end end
end
return low + 20]] },
  } } },
  data = {
    { name = "asked", cols = { "group", "asked", "answered" }, rows = { { "Self", 1, 1 }, { "Manager", 1, 1 }, { "Colleagues", 6, 5 }, { "Team", 8, 6 } } },
    { name = "ratings", cols = { "name", "item", "who", "score" }, rows = ratings },
    { name = "items", lua = [[
local by, out = {}, {}
for _, r in ipairs(rows(ratings)) do
  local x = by[r.item]
  if not x then x = { name = r.name, item = r.item, sums = {}, counts = {}, least = 5, most = 1, total = 0, count = 0 } by[r.item] = x out[#out + 1] = x end
  local g = r.who:lower()
  x.sums[g] = (x.sums[g] or 0) + r.score
  x.counts[g] = (x.counts[g] or 0) + 1
  if g ~= "self" then
    x.total, x.count = x.total + r.score, x.count + 1
    x.least, x.most = math.min(x.least, r.score), math.max(x.most, r.score)
  end
end
for i, x in ipairs(out) do
  local r = { name = x.name, item = x.item, least = x.least, most = x.most, others = x.total / x.count }
  for _, g in ipairs{ "self", "manager", "colleagues", "team" } do r[g] = x.sums[g] / x.counts[g] end
  r.gap = r.others - r.self
  if r.gap >= 0.6 then r.place, r.weight = "hidden", r.gap
  elseif r.gap <= -0.6 then r.place, r.weight = "blind", -r.gap
  elseif r.others >= 3.6 then r.place, r.weight = "strength", r.others
  else r.place, r.weight = "gap", 5 - r.others end
  out[i] = r
end
return out]] },
    { name = "comps", lua = [[
local out = {}
for _, name in ipairs(unique(items.name)) do
  local mine = where(rows(items), function(r) return r.name == name end)
  local a, b = 0, 0
  for _, r in ipairs(mine) do a = a + r.others b = b + r.self end
  out[#out + 1] = { name = name, others = a / #mine, self = b / #mine }
end
return out]] },
    { name = "gaps", lua = [[return top(sortby(where(rows(items), function(r) r.size = math.abs(r.gap) return true end), "size", true), 8)]] },
    { name = "words", cols = { "kind", "text" }, rows = {
      { "keep", "When something goes wrong, Mantas asks first how we can fix it, and not who did it." },
      { "keep", "He is always prepared. Our meetings start with the facts on the table." },
      { "keep", "He gave me the warehouse project although I was new, and was there when I needed him." },
      { "change", "I often hear weeks later that something wasn't good. I would like to know on the same day." },
      { "change", "Messages at eleven in the evening make us feel we have to answer." },
      { "change", "Meetings could be half as long. We usually know the answer after ten minutes." },
    } },
  },
  nodes = n,
}
