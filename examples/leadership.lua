-- A report on leadership style, filled by one payload: for four parts of a
-- leader's work, how much someone runs things and how much they change them.
-- Every page follows from those eight scores: the place on the grid, the name
-- of the style, where it works and where it's hard. All texts are original.
local ink, soft, line, main, warm = "#20243a", "#676d88", "#dcdfec", "#2f3c8f", "#ee6c4d"
local W, H, STEP = 794, 1123, 1163
local n, page = {}, 1
local function add(p) p.kind = p.kind or "text" if p.kind == "text" or p.kind == "html" then p.fill = p.fill or ink end n[#n + 1] = p end
local function Y(y) return (page - 1) * STEP + y end
for p = 1, 2 do
  page = p
  add{ x = 56, y = Y(1086), w = 500, size = 11, fill = soft, text = "Leadership style, {{ payload.person.name }}", ["repeat"] = true }
  add{ x = 588, y = Y(1086), w = 150, size = 11, fill = soft, align = "right", text = "{page} / {pages}", ["repeat"] = true }
end
-- Nine squares. A dot for every area, and a ring for all of them together.
local grid = [[
local names = { { "Specialist", "Organizer", "Steady hand" }, { "Questioner", "All-rounder", "Driver" }, { "Explorer", "Pathfinder", "Builder" } }
local left, side = 26, math.min(w - 26, 390)
local cell = side / 3
local function at(run, renew) return left + (run - 0.5) / 10 * side, side - (renew - 0.5) / 10 * side end
local mine = {}
for _, a in ipairs(dots) do mine[band(a.renew) .. band(a.run)] = true end
-- A name moves to the foot of its square when a dot sits on it.
local function near(cx, cy) local d = 99 for _, a in ipairs(dots) do local x, y = at(a.run, a.renew) if math.abs(x - cx) < cell * 0.5 then d = math.min(d, math.abs(y - cy)) end end return d end
for r = 1, 3 do for c = 1, 3 do
  local on = mine[r .. c]
  rect{ x = left + (c - 1) * cell + 1.5, y = side - r * cell + 1.5, w = cell - 3, h = cell - 3, r = 4, fill = on and mix("#ffffff", setting.color, 0.17) or "#f3f4f9" }
  text{ x = left + (c - 0.5) * cell, y = side - r * cell + ((near(left + (c - 0.5) * cell, side - r * cell + 16) > 20 or near(left + (c - 0.5) * cell, side - r * cell + 16) > near(left + (c - 0.5) * cell, side - r * cell + cell - 12)) and (small and 14 or 20) or cell - (small and 5 or 8)), w = cell - 10, text = names[r][c], size = small and 10.5 or 13, bold = on, align = "center", fill = on and "#20243a" or "#676d88" }
end end
for i, a in ipairs(dots) do
  local x, y = at(a.run, a.renew)
  if a.all then ellipse{ x = x - 13, y = y - 13, w = 26, h = 26, stroke = "#ee6c4d", stroke_w = 3.5, tip = "All four together" }
  else
    local d = small and 7 or 10
    ellipse{ x = x - d, y = y - d, w = 2 * d, h = 2 * d, fill = setting.color, stroke = "#ffffff", stroke_w = 1.5, tip = a.area }
    if a.mark then text{ x = x, y = y + 4, text = a.mark, size = 11, bold = true, align = "center", fill = "#ffffff" } end
  end
end
text{ x = left, y = side + 18, text = "runs things: less", size = small and 10 or 12, fill = "#676d88" }
text{ x = left + side, y = side + 18, text = "more", size = small and 10 or 12, align = "right", fill = "#676d88" }
text{ x = 10, y = side - 4, text = "less", size = small and 10 or 12, fill = "#676d88", align = "center" }
text{ x = 10, y = 12, text = "more", size = small and 10 or 12, fill = "#676d88", align = "center" }
return side + 26]]
local shared = "local function band(v) return v < 4 and 1 or v < 7.5 and 2 or 3 end\n"

page = 1
add{ kind = "rect", x = 0, y = 0, w = W, h = 176, fill = main, bind = { fill = "setting.color" } }
add{ kind = "rect", x = 0, y = 176, w = W, h = 5, fill = warm }
add{ x = 56, y = 32, w = 500, size = 14, bold = true, fill = "#ffd9a0", text = "{{ setting.brand }}" }
add{ x = 56, y = 56, w = 680, size = 36, bold = true, fill = "#ffffff", text = "How {{ payload.person.short }} leads" }
add{ x = 56, y = 112, w = 680, size = 15, fill = "#d9def5", text = "{{ payload.person.name }}{% if payload.person.role then %}, {{ payload.person.role }}{% end %}, {{ datefmt(payload.person.date) }}" }
add{ kind = "html", x = 56, y = 204, w = 682, html = [[
{% local a = rows(whole)[1] %}<p style="font-size:14px;line-height:1.55;margin:0">Leading is two jobs. One is to <b>run things</b>: plans, order, results. The other is to <b>change things</b>: ideas, people, direction. Nobody needs both all the time. Over all four areas, {{ payload.person.short }} comes out as <b style="color:#c24a2d">{{ a.style }}</b>, someone who {{ a.about }}{% if a.spread >= 4 then %} But the areas differ a lot, so read them one by one.{% end %}</p>]] }
add{ x = 56, y = 312, w = 380, size = 18, bold = true, text = "The four areas on one map" }
add{ kind = "custom", x = 56, y = 344, w = 416, h = 420, name = "Map", code = shared .. [[
local dots = rows(areas)
for i, a in ipairs(dots) do a.mark = i end
local all = rows(whole)[1] all.all = true dots[#dots + 1] = all
local small = w < 380
]] .. grid }
add{ kind = "html", x = 500, y = 344, w = 238, html = [[
<style>.r { border-bottom: 1px solid #dcdfec; padding: 9px 0 } h4 { margin: 0; font-size: 14px } p { margin: 2px 0 0; font-size: 12.5px; line-height: 1.4; color: #676d88 }</style>
{% for i, a in ipairs(rows(areas)) do %}<div class="r"><h4>{{ i }}. {{ a.name }}</h4><p><b style="color:#20243a">{{ a.style }}</b>. Runs {{ fmt(a.run, 0) }}, changes {{ fmt(a.renew, 0) }}</p></div>{% end %}
<p style="margin-top:10px">Scores go from 1 to 10. The orange ring is the average of the four.</p>]] }
add{ x = 56, y = 790, w = 682, size = 18, bold = true, text = "What to build on, and what to watch" }
add{ kind = "html", x = 56, y = 822, w = 682, html = [[
{% local best, low = top(rows(sides), 3, "score"), bottom(rows(sides), 3, "score") %}
<style>li { font-size: 13px; line-height: 1.45; margin-bottom: 4px } ul { margin: 0; padding-left: 16px } h4 { margin: 0 0 6px; font-size: 14px } .c { flex: 1; padding: 12px 16px; background: #f3f4f9 }</style>
<div style="display:flex;gap:14px"><div class="c" style="border-top:4px solid #2f3c8f"><h4>Three highest scores</h4><ul>{% for _, s in ipairs(best) do %}<li><b>{{ s.side }}</b> ({{ fmt(s.score, 0) }}): {{ s.high }}</li>{% end %}</ul></div>
<div class="c" style="border-top:4px solid #ee6c4d"><h4>Three lowest scores</h4><ul>{% for _, s in ipairs(low) do %}<li><b>{{ s.side }}</b> ({{ fmt(s.score, 0) }}): {{ s.low }}</li>{% end %}</ul></div></div>]] }

page = 2
add{ x = 56, y = Y(48), w = 682, size = 21, bold = true, text = "Area by area", bind = { fill = "setting.color" } }
add{ kind = "component", use = "Area", x = 56, y = Y(84), w = 682, each = "rows(areas)", gap = 10 }
page = 1
add{ kind = "html", x = 56, y = 980, w = 682, html = [[<p style="font-size:12px;line-height:1.5;color:#676d88;margin:0">The scores come from a questionnaire about preferences{% if payload.group then %}, compared with {{ payload.group }}{% end %}. They show what comes easily, not what someone can do. Up to 4 counts as less, from 7.5 as more. Talk about the result with {{ payload.person.short }} before you decide anything.</p>]] }

local styles = {
  { 11, "Specialist", "leads by knowing the subject, and leaves the rest to others.", "Expert teams who need little steering|Questions where being right counts most", "Teams that wait for a plan or a push|Weeks with many small decisions" },
  { 12, "Organizer", "keeps an eye on the plan without making much of it.", "Known work with a steady team|Filling in until a new leader arrives", "Hard cuts under time pressure|Work whose aim is still open" },
  { 13, "Steady hand", "makes sure that what was promised gets done.", "Budgets, audits and tight dates|Work where a slip is expensive", "Markets that move faster than the plan|People who want to try their own way" },
  { 21, "Questioner", "opens up topics that others had closed.", "Reviews and first drafts|Teams stuck in habits", "Taking ideas to the end|A clear yes or no" },
  { 22, "All-rounder", "does some of everything and adapts to the day.", "Mixed teams with changing tasks|Standing between two strong views", "Moments that need one bold line|Being remembered for something" },
  { 23, "Driver", "sets a target and gets there, with small changes on the way.", "Growing what already works|Teams with a clear pace", "Ideas that need patience|Slow, careful agreement" },
  { 31, "Explorer", "sees what could be and wins people for it.", "New fields and first customers|Teams that have lost heart", "Following up, week after week|Rules that can't be bent" },
  { 32, "Pathfinder", "brings change, and enough order to survive it.", "Turning a strategy into first steps|Joining two teams into one", "Long stretches of routine|Details that others left behind" },
  { 33, "Builder", "imagines the new thing and also builds it.", "Starting something from nothing|Large changes with a fixed date", "Leaving room for others to lead|Knowing when to stop" },
}
return {
  title = "Leadership style",
  page = { w = W, h = H, count = 2, flow = "pages" },
  settings = {
    { name = "brand", label = "Company", type = "text", value = "Kryptis Assessments", group = "Branding" },
    { name = "color", label = "Main color", type = "color", value = main, group = "Branding" },
  },
  payload = {
    person = { name = "Paulius Pavyzdys", short = "Paulius", role = "Head of a business unit", date = "2026-12-18" },
    group = "860 managers",
    areas = { direction = { run = 4.5, renew = 8.8 }, message = { run = 5.8, renew = 7.9 }, people = { run = 3.2, renew = 6.6 }, results = { run = 8.4, renew = 5.1 } },
  },
  data = {
    { name = "styles", cols = { "square", "style", "about", "well", "hard" }, rows = styles },
    { name = "parts", cols = { "id", "name", "question", "side_run", "run_low", "run_high", "side_renew", "renew_low", "renew_high" }, rows = {
      { "direction", "Seeing where to go", "How are goals found?", "Weighs the facts", "decides on a feeling when figures are at hand", "checks the figures before choosing", "Imagines the future", "stays close to what is known", "sees chances early" },
      { "message", "Telling the story", "How do others hear of it?", "Informs", "leaves people guessing about details", "says clearly what happens when", "Inspires", "explains, but rarely moves people", "makes people want to come along" },
      { "people", "Winning people", "How do they get on board?", "Assigns", "leaves it open who does what", "gives everyone a clear part", "Coaches", "steps in where a question would help", "lets people grow into tasks" },
      { "results", "Getting it done", "How does it become real?", "Follows up", "loses sight of dates", "keeps promises and dates", "Improves as they go", "sticks to the first plan", "changes the plan when it stops working" },
    } },
    { name = "areas", lua = [[
local function band(v) return v < 4 and 1 or v < 7.5 and 2 or 3 end
local out = {}
for _, p in ipairs(rows(parts)) do
  local s = payload.areas[p.id]
  if s and s.run and s.renew then
    p.run, p.renew, p.area = s.run, s.renew, p.name
    for _, t in ipairs(rows(styles)) do if t.square == band(s.renew) * 10 + band(s.run) then p.style, p.about, p.well, p.hard = t.style, t.about, t.well, t.hard end end
    out[#out + 1] = p
  end
end
return out]] },
    { name = "whole", lua = [[
local function band(v) return v < 4 and 1 or v < 7.5 and 2 or 3 end
local list = rows(areas)
if #list == 0 then return { { run = 0, renew = 0, style = "nothing yet", about = "has no scores in the payload.", spread = 0 } } end
local run, renew = avg(areas.run), avg(areas.renew)
for _, t in ipairs(rows(styles)) do
  if t.square == band(renew) * 10 + band(run) then
    return { { run = run, renew = renew, style = t.style:match("^[AEIO]") and "an " .. t.style or "a " .. t.style, about = t.about, spread = math.max(max(areas.run) - min(areas.run), max(areas.renew) - min(areas.renew)) } }
  end
end]] },
    { name = "sides", lua = [[
local out = {}
for _, a in ipairs(rows(areas)) do
  out[#out + 1] = { side = a.side_run, score = a.run, low = a.run_low, high = a.run_high }
  out[#out + 1] = { side = a.side_renew, score = a.renew, low = a.renew_low, high = a.renew_high }
end
return out]] },
  },
  components = { { name = "Area", w = 682, h = 232, settings = { { name = "name", type = "text", value = "Area" }, { name = "run", type = "number", value = 5 }, { name = "renew", type = "number", value = 5 } }, nodes = {
    { kind = "rect", x = 0, y = 0, w = 682, h = 232, fill = "#ffffff", stroke = line, stroke_w = 1, radius = 4 },
    { kind = "text", x = 20, y = 14, w = 420, size = 17, bold = true, fill = ink, text = "{{ prop.index }}. {{ prop.name }}" },
    { kind = "custom", x = 460, y = 18, w = 206, h = 206, code = shared .. "local small, dots = true, { { run = prop.run, renew = prop.renew, area = prop.name } }\n" .. grid },
    { kind = "html", x = 20, y = 40, w = 420, fill = ink, html = [[
{% local function list(s) local out = {} for x in (s or ""):gmatch("[^|]+") do out[#out + 1] = x end return out end %}
<style>p { margin: 0 0 9px; font-size: 13px; line-height: 1.45 } h4 { margin: 0 0 3px; font-size: 12.5px } li { font-size: 12.5px; line-height: 1.35; margin-bottom: 2px } ul { margin: 0; padding-left: 15px } td { vertical-align: top; width: 50%; padding: 0 12px 0 0 }</style>
<p><span style="color:#676d88">{{ prop.question }}</span> <b>{{ prop.style }}</b> {{ prop.about }}</p>
<table style="width:100%"><tr><td><h4>Works well for</h4><ul>{% for _, s in ipairs(list(prop.well)) do %}<li>{{ s }}</li>{% end %}</ul></td><td><h4>Harder with</h4><ul>{% for _, s in ipairs(list(prop.hard)) do %}<li>{{ s }}</li>{% end %}</ul></td></tr></table>]] },
    { kind = "custom", x = 20, y = 164, w = 420, h = 62, code = [[
for i, s in ipairs{ { prop.side_run, prop.run }, { prop.side_renew, prop.renew } } do
  local y, left = (i - 1) * 27, 142
  text{ x = 0, y = y + 13, w = left - 8, text = s[1], size = 12.5, fill = "#20243a" }
  local cw = (w - left - 30) / 10
  for k = 1, 10 do rect{ x = left + (k - 1) * cw, y = y + 2, w = cw - 2, h = 13, r = 2, fill = k <= math.floor(s[2] + 0.5) and (i == 1 and setting.color or "#ee6c4d") or "#e8eaf3" } end
  text{ x = w, y = y + 13, text = fmt(s[2], 0), size = 12.5, bold = true, align = "right", fill = "#20243a" }
end]] },
  } } },
  nodes = n,
}
