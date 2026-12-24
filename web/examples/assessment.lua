-- A competency and ability report, the kind assessment companies write.
-- Everything in it follows from the scores: the bars, the sentences, the
-- questions for the interview and the advice. Pick another person at the top,
-- or use "Export PDF for each…" on "person" to print them all.
-- People, scores and the competency model are invented for this example.
local ink, soft, deep, line = "#2b2435", "#6d6479", "#41295a", "#ddd6e6"
local W, H, STEP = 794, 1123, 1163
local n, page = {}, 0
local function add(p) p.kind = p.kind or "text" if p.kind == "text" or p.kind == "html" then p.fill = p.fill or ink end n[#n + 1] = p return p end
local function Y(y) return (page - 1) * STEP + y end

-- Each section starts a page: a colored band, then a running line below.
local titles = {}
local function section(title, intro)
  page = page + 1
  titles[#titles + 1] = { title, page }
  local tall = intro and 132 or 88
  add{ kind = "rect", x = 0, y = Y(0), w = W, h = tall, bind = { fill = "setting.color" }, fill = deep }
  add{ kind = "rect", x = 0, y = Y(tall), w = W, h = 4, bind = { fill = "setting.accent" }, fill = "#e2803f" }
  add{ kind = "html", x = 56, y = Y(26), w = 682, fill = "#ffffff", html = '<h2 style="margin:0;font-size:25px">' .. (#titles) .. ". " .. title .. "</h2>" .. (intro and '<p style="margin:9px 0 0;font-size:13.5px;line-height:1.45;color:#e6dcf0">' .. intro .. "</p>" or "") }
  add{ x = 56, y = Y(1086), w = 460, size = 11, fill = soft, text = "{{ people.person[1] }}, competency and ability report", ["repeat"] = true }
  add{ x = 588, y = Y(1086), w = 150, size = 11, fill = soft, align = "right", text = "{page} / {pages}", ["repeat"] = true }
  return tall
end

-- ---------------------------------------------------------------- cover
page = 1
add{ kind = "custom", x = 0, y = 0, w = W, h = 793, name = "Cover art", locked = true, code = [[
rect{ x = 0, y = 0, w = w, h = h, fill = setting.color }
local cx, cy = w * 0.80, h * 0.30
-- Contour lines, cut where they leave the box.
for k = 1, 26 do
  local function at(i)
    local a = i / 120 * 2 * math.pi
    local r = 20 + k * 19 + (6 + k * 1.1) * math.sin(3 * a + k * 0.22) + k * 0.9 * math.sin(7 * a - k * 0.35)
    return cx + r * math.cos(a), cy + r * math.sin(a)
  end
  local function inside(x, y) return x >= 0 and x <= w and y >= 0 and y <= h - 4 end
  local runs, was = { {} }, inside(at(0))
  for i = 0, 120 do
    local x, y = at(i)
    local now = inside(x, y)
    if now ~= was then
      local out, on = i, i - 1
      if now then out, on = i - 1, i end
      for _ = 1, 8 do
        local mid = (out + on) / 2
        if inside(at(mid)) then on = mid else out = mid end
      end
      if now then runs[#runs + 1] = {} end
      local run = runs[#runs]
      run[#run + 1] = { at(on) }
    end
    if now then local run = runs[#runs] run[#run + 1] = { x, y } end
    was = now
  end
  for _, pts in ipairs(runs) do if #pts > 1 then path{ points = pts, stroke = k % 5 == 0 and setting.accent or "#ffffff30", stroke_w = k % 5 == 0 and 1.6 or 1 } end end
end
path{ closed = true, fill = setting.accent, points = { { cx, cy - 34 }, { cx + 9, cy }, { cx - 9, cy } } }
path{ closed = true, fill = "#ffffff", points = { { cx, cy + 34 }, { cx + 9, cy }, { cx - 9, cy } } }
rect{ x = 0, y = h - 4, w = w, h = 4, fill = setting.accent }]] }
add{ x = 56, y = 60, w = 400, size = 21, bold = true, fill = "#ffffff", text = "{{ setting.brand }}" }
add{ x = 56, y = 560, w = 600, size = 50, bold = true, leading = 1.1, fill = "#ffffff", text = "Competency and ability report" }
add{ kind = "html", x = 56, y = 836, w = 682, fill = ink, html = [[
<style>td { padding: 7px 0; font-size: 16px } td.k { color: #6d6479; width: 170px }</style>
<table style="width:100%">
<tr><td class="k">Name</td><td><b style="font-size:22px">{{ people.person[1] }}</b></td></tr>
<tr><td class="k">Considered for</td><td>{{ people.role[1] }}</td></tr>
<tr><td class="k">Assessed on</td><td>{{ datefmt(people.date[1]) }}</td></tr>
<tr><td class="k">Compared with</td><td>{{ people.group[1] }}</td></tr>
</table>]] }
add{ x = 56, y = 1078, w = 682, size = 11.5, fill = soft, text = "Sample. The person, the scores and the company are invented." }
add{ kind = "input", x = 498, y = 1010, w = 240, h = 52, input = "person", label = "Show the report of", column = "person", on = "screen" }

-- ------------------------------------------------- about, contents and key
local top = section("About this report")
add{ kind = "html", x = 56, y = Y(116), w = 682, html = [[
<style>p { font-size: 13.5px; line-height: 1.55 }</style>
<p style="margin-top:0">This report brings together a questionnaire about how <b>{{ people.person[1] }}</b> prefers to work and {{ #ability.test }} timed tests of reasoning. It is written for the people who will hold the interview, and for {{ people.short[1] }}.</p>
<p>A preference is not a skill. Someone can do well what they don't enjoy, and enjoy what they do badly. So read each result as a <b>good question to ask</b>, not as an answer, and decide only together with an interview, references and work samples.</p>]] }
add{ x = 56, y = Y(290), w = 300, size = 18, bold = true, text = "What is inside", name = "Contents title" }
local contents = page
add{ x = 56, y = Y(552), w = 400, size = 18, bold = true, text = "How to read it" }
add{ kind = "html", x = 56, y = Y(586), w = 682, html = [[
<style>td, th { padding: 9px 8px; border-bottom: 1px solid #ddd6e6; font-size: 13px; text-align: left } th { color: #6d6479 } td.s { width: 44px }</style>
<table style="width:100%">
<tr><th>Sign</th><th>What it says</th><th>Where to go from there</th></tr>
<tr><td class="s"><svg width="18" viewBox="0 0 24 24" fill="none" stroke="{{ setting.color }}" stroke-width="3.4"><path d="M4 13l5 5L20 6"/></svg></td><td><b>Helps.</b> This way of working supports the competency.</td><td>Ask for an example, then move on.</td></tr>
<tr><td class="s"><svg width="18" viewBox="0 0 24 24"><circle cx="12" cy="12" r="6" fill="#ad90cc"/></svg></td><td><b>Depends.</b> Close to how most people work.</td><td>Ask when it helped and when it didn't.</td></tr>
<tr><td class="s"><svg width="18" viewBox="0 0 24 24" fill="none" stroke="{{ setting.accent }}" stroke-width="3.4"><path d="M6 6l12 12M18 6L6 18"/></svg></td><td><b>May get in the way.</b></td><td>Ask what the person does about it.</td></tr>
</table>]] }
add{ kind = "custom", x = 56, y = Y(776), w = 682, h = 92, name = "Key to the bars", code = [[
local words = { "Takes real effort", "Takes some effort", "Depends on the day", "Comes naturally", "Stands out" }
local cw, slim = w / 5, w < 500
for i = 1, 5 do
  local x = slim and 0 or (i - 1) * cw
  local y = slim and (i - 1) * 19 - 4 or 0
  for k = 1, 5 do rect{ x = x + (k - 1) * 21, y = y + 8, w = 19, h = 13, r = 2, fill = k <= i and mix("#ffffff", setting.color, 0.1 + 0.18 * i) or "#ece8f1" } end
  text{ x = slim and 116 or x, y = slim and y + 19 or 42, text = words[i], size = 12.5, bold = true, fill = "#2b2435" }
  text{ x = slim and w or x, y = slim and y + 19 or 60, align = slim and "right" or "left", text = ({ "stens 1 and 2", "stens 3 and 4", "stens 5 and 6", "stens 7 and 8", "stens 9 and 10" })[i], size = slim and 10.5 or 11.5, fill = "#6d6479" }
end]] }
add{ kind = "html", x = 56, y = Y(862), w = 682, html = [[<p style="font-size:12.5px;line-height:1.5;color:#6d6479;margin:0">A <b>sten</b> places an answer on a ten-step scale made from the comparison group. About two people in three fall between 4 and 7, so 5 and 6 are the middle.</p>]] }

-- ---------------------------------------------------------- at a glance
section("At a glance", "Fifteen competencies in five areas. Choose the ones that matter most for the role, and spend the interview on those.")
add{ kind = "chart", x = 40, y = Y(150), w = 360, h = 300, type = "radar", data = "areas", xcol = "area", ycols = { "score" }, size = 11.5, top = 10, bind = { colors = "setting.color" } }
add{ kind = "html", x = 420, y = Y(166), w = 318, html = [[
<style>h4 { margin: 0 0 6px; font-size: 14.5px } li { font-size: 13px; margin-bottom: 3px } ul { padding-left: 18px; margin: 0 0 16px }</style>
<h4 style="color:#674092">Likely strengths</h4>
<ul>{% for _, r in ipairs(top(sortby(rows(results), "score", true), 3)) do %}<li><b>{{ r.name }}</b>, {{ r.word }}</li>{% end %}</ul>
<h4 style="color:#c4602a">Worth exploring</h4>
<ul>{% for _, r in ipairs(top(sortby(rows(results), "score"), 3)) do %}<li><b>{{ r.name }}</b>, {{ r.word }}</li>{% end %}</ul>
<h4>Reasoning tests</h4>
<ul>{% for _, r in ipairs(rows(ability)) do %}<li>{{ r.test }}: better than <b>{{ r.percentile }} %</b> of the group</li>{% end %}</ul>]] }
add{ kind = "component", use = "Area", x = 56, y = Y(470), w = 682, each = "rows(areas)", gap = 10 }

-- --------------------------------------------------------------- detail
section("Competency by competency", "Each competency starts with what it means. The signs show which of the answers point towards it, and which away from it.")
add{ kind = "component", use = "Competency", x = 56, y = Y(160), w = 682, each = "rows(results)", gap = 12 }

-- ------------------------------------------------------------ style map
section("Style at a glance", "The same answers on one page. Neither side is better: each suits some work and gets in the way of other work.")
add{ kind = "custom", x = 56, y = Y(160), w = 682, h = 760, name = "Style map", code = [[
local slim = w < 500
local left, rh, head = slim and w * 0.31 or 206, 44, 34
local cell, size = (slim and w - left * 2 or 270) / 10, slim and 10.5 or 12.5
local right = left + cell * 10
rect{ x = left + cell * 3, y = head - 8, w = cell * 4, h = rh * #results.name + 14, fill = "#f4f0f8" }
for s = 1, 10 do text{ x = left + (s - 0.5) * cell, y = 16, text = s, size = 12, bold = true, align = "center", fill = "#6d6479" } end
local dots, area = {}, nil
for i, name in ipairs(results.name) do
  local y = head + (i - 0.5) * rh
  if results.area[i] ~= area then
    area = results.area[i]
    if i > 1 then path{ points = { { 0, y - rh / 2 }, { w, y - rh / 2 } }, stroke = "#c9bdd6" } end
  end
  for s = 1, 10 do ellipse{ x = left + (s - 0.5) * cell - 2, y = y - 2, w = 4, h = 4, fill = "#cfc4db" } end
  local x = left + (results.score[i] - 0.5) * cell
  dots[#dots + 1] = { x, y }
  local function side(s, x, align)
    local a, b = s:match("^(.-)|(.*)$")
    text{ x = x, y = y - 3, text = a, size = size, align = align, fill = "#2b2435" }
    text{ x = x, y = y + 12, text = b, size = size, align = align, fill = "#2b2435" }
  end
  side(results.low[i], left - (slim and 8 or 14), "right")
  side(results.high[i], right + (slim and 8 or 14), "left")
end
path{ points = dots, stroke = setting.accent, stroke_w = 2 }
for i, d in ipairs(dots) do
  ellipse{ x = d[1] - 9.5, y = d[2] - 9.5, w = 19, h = 19, fill = setting.color, tip = results.name[i] .. ": sten " .. fmt(results.score[i], 1) }
  text{ x = d[1], y = d[2] + 4, text = fmt(results.score[i], 0), size = 11, bold = true, align = "center", fill = "#ffffff" }
end
return head + rh * #dots + 26]] }
add{ x = 56, y = Y(934), w = 682, size = 12.5, leading = 1.45, fill = soft, text = "The shaded columns hold about two people in three. Points outside them are where {{ people.short[1] }} differs most from the comparison group: {% local out = {} for _, r in ipairs(rows(results)) do if r.score < 3.5 or r.score > 7.5 then out[#out + 1] = r.name:lower() end end %}{{ #out > 0 and table.concat(out, ', ') or 'none this time' }}." }

-- -------------------------------------------------------------- ability
section("Reasoning tests", "Timed tests, compared with other people who took the same test for similar work. They say how quickly someone picks up new material, not how much they know.")
add{ kind = "component", use = "Test", x = 56, y = Y(160), w = 682, each = "rows(ability)", gap = 14 }

-- ------------------------------------------------------------ interview
section("Questions for the interview", "One question for each of the four competencies with the lowest scores. Take notes first and rate afterwards.")
add{ kind = "component", use = "Question", x = 56, y = Y(160), w = 682, each = "top(sortby(rows(results), 'score'), 4)", gap = 14 }

-- --------------------------------------------------------- development
section("Ideas for development", "For {{ people.short[1] }}, whatever the outcome. Two or three small habits change more than a long list.")
add{ kind = "html", x = 56, y = Y(156), w = 682, html = [[
<style>
.c { border: 1px solid #ddd6e6; border-left: 5px solid #e2803f; padding: 12px 16px; margin: 0 0 12px } .s { border-left-color: #674092 }
h4 { margin: 0 0 5px; font-size: 14.5px } p { font-size: 13px; line-height: 1.5; margin: 0 } h3 { font-size: 17px; margin: 0 0 10px }
</style>
<h3>Practise</h3>
{% for _, r in ipairs(top(sortby(rows(results), "score"), 3)) do %}<div class="c"><h4>{{ r.name }}</h4><p>{{ r.tip }}</p></div>{% end %}
<h3 style="margin-top:22px">Use more</h3>
{% for _, r in ipairs(top(sortby(rows(results), "score", true), 2)) do %}<div class="c s"><h4>{{ r.name }}</h4><p>{{ r.use }}</p></div>{% end %}]] }
add{ x = 56, y = Y(720), w = 400, size = 17, bold = true, text = "My plan" }
add{ kind = "html", x = 56, y = Y(752), w = 682, html = [[
<style>th { background: #f1ecf6; text-align: left } td, th { border: 1px solid #ddd6e6; padding: 8px 10px; font-size: 12.5px } td { height: 40px }</style>
<table style="width:100%"><tr><th style="width:45%">What I will do</th><th>Who can help</th><th style="width:18%">By when</th></tr><tr><td></td><td></td><td></td></tr><tr><td></td><td></td><td></td></tr><tr><td></td><td></td><td></td></tr></table>]] }

-- -------------------------------------------------------------- method
section("How this was measured")
add{ kind = "html", x = 56, y = Y(116), w = 682, html = [[
<style>p, li { font-size: 13px; line-height: 1.55 } h3 { font-size: 16px; margin: 20px 0 8px } td, th { font-size: 12.5px; padding: 7px 8px; border-bottom: 1px solid #ddd6e6; text-align: left } th { background: #f1ecf6 } .n { text-align: right }</style>
<h3 style="margin-top:0">Sources</h3>
<table style="width:100%"><tr><th>Source</th><th>Compared with</th><th class="n">Result</th></tr>
<tr><td>Work style questionnaire, 45 statements</td><td>{{ people.group[1] }}</td><td class="n">average sten {{ fmt(avg(results.score), 1) }}</td></tr>
{% for _, r in ipairs(rows(ability)) do %}<tr><td>{{ r.test }} test, {{ r.minutes }} minutes</td><td>{{ people.group[1] }}</td><td class="n">percentile {{ r.percentile }}</td></tr>{% end %}</table>
<h3>From answers to bars</h3>
<ul><li>Each competency rests on three groups of statements, scored in stens from 1 to 10.</li><li>Their average decides the bar: up to 2.5 gives one step, up to 4.5 two, up to 6.5 three, up to 8.5 four, and more than that five.</li><li>A group of statements counts as <b>helps</b> from sten 7, and as <b>may get in the way</b> up to sten 4.</li></ul>
<h3>Take care</h3>
<ul><li>People describe themselves here. Mood, haste and hopes for the job all leave a mark.</li><li>Small differences mean little. Treat stens next to each other as the same.</li><li>Work styles change. After about two years, ask again instead of using an old report.</li><li>Tests taken without supervision should be confirmed with a short test on site.</li></ul>
<h3>Privacy</h3>
<p>Only the people who take part in this decision should read the report. {{ people.short[1] }} may see it and ask for explanations.</p>]] }

local list = {}
for i, t in ipairs(titles) do list[i] = '<tr><td class="i">' .. i .. "</td><td>" .. t[1] .. '</td><td class="p"><a href="#' .. t[2] .. '">{page:' .. t[2] .. "}</a></td></tr>" end
page = contents
add{ kind = "html", x = 56, y = Y(320), w = 682, name = "Contents", html = '<style>td { padding: 3px 6px; font-size: 13.5px; border-bottom: 1px solid #ece7f1 } .i { width: 26px; color: #6d6479 } .p { text-align: right }</style><table style="width:100%">' .. table.concat(list) .. "</table>" }

-- ---------------------------------------------------------------- blocks
local bar = [[
for k = 1, 5 do rect{ x = (k - 1) * 23, y = 0, w = 21, h = h, r = 2, fill = k <= prop.level and mix("#ffffff", setting.color, 0.1 + 0.18 * prop.level) or "#ece8f1" } end]]
local components = {
  { name = "Area", w = 682, h = 92, settings = { { name = "area", type = "text", value = "Area" }, { name = "about", type = "text", value = "" } }, nodes = {
    { kind = "rect", x = 0, y = 0, w = 682, h = 92, fill = "#ffffff", stroke = line, stroke_w = 1, radius = 4 },
    { kind = "text", x = 18, y = 15, w = 206, size = 16, bold = true, fill = ink, text = "{{ prop.area }}" },
    { kind = "text", x = 18, y = 40, w = 200, size = 12, fill = soft, leading = 1.35, text = "{{ prop.about }}" },
    { kind = "custom", x = 240, y = 12, w = 424, h = 70, code = [[
local i = 0
for _, r in ipairs(rows(results)) do
  if r.area == prop.area then
    local y = i * 24
    text{ x = 20, y = y + 15, w = w - 185, text = r.name, size = 13, fill = "#2b2435" }
    text{ x = w - 128, y = y + 15, text = fmt(r.score, 1), size = 12, align = "right", fill = "#6d6479" }
    for k = 1, 5 do rect{ x = w - 115 + (k - 1) * 23, y = y + 4, w = 21, h = 13, r = 2, fill = k <= r.level and mix("#ffffff", setting.color, 0.1 + 0.18 * r.level) or "#ece8f1", tip = r.name .. ": " .. r.word } end
    i = i + 1
  end
end
local tall = math.max(3, i) * 24 - 2
path{ points = { { 0, 0 }, { 0, tall } }, stroke = "#ddd6e6" }
return tall]] },
  } },
  { name = "Competency", w = 682, h = 154, settings = { { name = "name", type = "text", value = "Name" }, { name = "area", type = "text", value = "Area" }, { name = "define", type = "text", value = "" }, { name = "level", type = "number", value = 3 }, { name = "notes", type = "text", value = "" } }, nodes = {
    { kind = "rect", x = 0, y = 0, w = 682, h = 154, fill = "#ffffff", stroke = line, stroke_w = 1, radius = 4 },
    { kind = "text", x = 18, y = 13, w = 510, size = 16, md = true, fill = ink, text = "**{{ prop.code }} {{ prop.name }}**, {{ prop.area }}" },
    { kind = "html", x = 18, y = 34, w = 646, fill = ink, html = [[
<style>td { padding: 4px 0; font-size: 13px; vertical-align: top } td.s { width: 34px } p { font-size: 13px; line-height: 1.45; margin: 6px 0 8px; color: #6d6479 }</style>
<p>{{ prop.define }}</p>
<table style="width:100%">
{% for sign, words in prop.notes:gmatch("(.)([^\n]+)\n") do %}
<tr><td class="s">{% if sign == "+" then %}<svg width="15" viewBox="0 0 24 24" fill="none" stroke="{{ setting.color }}" stroke-width="3.6"><path d="M4 13l5 5L20 6"/></svg>{% elseif sign == "-" then %}<svg width="15" viewBox="0 0 24 24" fill="none" stroke="{{ setting.accent }}" stroke-width="3.6"><path d="M6 6l12 12M18 6L6 18"/></svg>{% else %}<svg width="15" viewBox="0 0 24 24"><circle cx="12" cy="12" r="6" fill="#ad90cc"/></svg>{% end %}</td><td>{{ words }}</td></tr>
{% end %}</table>]] },
    { kind = "custom", x = 549, y = 17, w = 115, h = 13, code = bar },
  } },
  { name = "Test", w = 682, h = 262, settings = { { name = "test", type = "text", value = "Test" }, { name = "percentile", type = "number", value = 50 }, { name = "about", type = "text", value = "" } }, nodes = {
    { kind = "rect", x = 0, y = 0, w = 682, h = 262, fill = "#ffffff", stroke = line, stroke_w = 1, radius = 4 },
    { kind = "html", x = 18, y = 14, w = 300, fill = ink, html = [[
<h3 style="margin:0 0 6px;font-size:17px">{{ prop.test }}</h3>
<p style="font-size:13px;line-height:1.5;margin:0 0 10px;color:#6d6479">{{ prop.about }}</p>
<p style="font-size:13px;line-height:1.5;margin:0">{% local p = prop.percentile %}{% if p >= 90 then %}Very quick with this kind of material. Can take on complex tasks early, and may get bored with simple ones.{% elseif p >= 70 then %}Quicker than most. Likely to need little explanation when something new comes up.{% elseif p >= 30 then %}As quick as most people in the group. Will learn new material at the usual pace.{% elseif p >= 10 then %}Slower than most in the group. Allow more time and worked examples when something is new.{% else %}Much slower than most in the group. Check in the interview which tasks need this, and what support would help.{% end %}</p>]] },
    { kind = "custom", x = 344, y = 16, w = 320, h = 230, code = [[
-- The bell curve of the group, filled up to this person.
local base, tall, pts, sums, total = 150, 118, {}, {}, 0
local function bell(z) return math.exp(-z * z / 2) end
for i = 0, 120 do total = total + bell(-3 + i / 20) sums[i] = total end
local cut = 120
for i = 0, 120 do if sums[i] / total * 100 >= prop.percentile then cut = i break end end
local function at(i) return { i / 120 * w, base - tall * bell(-3 + i / 20) } end
local all, part = { { 0, base } }, { { 0, base } }
for i = 0, 120 do all[#all + 1] = at(i) if i <= cut then part[#part + 1] = at(i) end end
all[#all + 1] = { w, base } part[#part + 1] = { cut / 120 * w, base }
path{ points = all, closed = true, fill = "#ece8f1" }
path{ points = part, closed = true, fill = "#ad90cc" }
local x = cut / 120 * w
path{ points = { { x, base }, { x, 16 } }, stroke = setting.accent, stroke_w = 2 }
local tx = math.max(46, math.min(w - 46, x))
text{ x = tx, y = 11, text = "Percentile " .. prop.percentile, size = 13.5, bold = true, align = "center", fill = "#2b2435" }
-- Bands from E to A, as wide as their share of people.
local from, names = { 0, 10, 30, 70, 90, 100 }, { "E", "D", "C", "B", "A" }
for i = 1, 5 do
  local a, b = from[i] / 100 * w, from[i + 1] / 100 * w
  local on = prop.percentile >= from[i] and (prop.percentile < from[i + 1] or i == 5)
  rect{ x = a + 1, y = 172, w = b - a - 2, h = 26, r = 3, fill = on and setting.color or "#ece8f1" }
  text{ x = (a + b) / 2, y = 190, text = names[i], size = 13, bold = true, align = "center", fill = on and "#ffffff" or "#6d6479" }
end
for _, p in ipairs{ 10, 30, 70, 90 } do text{ x = p / 100 * w, y = 214, text = p, size = 11, align = "center", fill = "#6d6479" } end]] },
  } },
  { name = "Question", w = 682, h = 206, settings = { { name = "name", type = "text", value = "Name" }, { name = "question", type = "text", value = "" }, { name = "probe", type = "text", value = "" }, { name = "level", type = "number", value = 2 } }, nodes = {
    { kind = "rect", x = 0, y = 0, w = 682, h = 206, fill = "#ffffff", stroke = line, stroke_w = 1, radius = 4 },
    { kind = "text", x = 18, y = 13, w = 510, size = 12.5, fill = soft, text = "{{ prop.name }}" },
    { kind = "html", x = 18, y = 34, w = 646, fill = ink, html = [[<p style="font-size:15px;line-height:1.4;margin:0 0 6px"><b>{{ prop.question }}</b></p><p style="font-size:12.5px;line-height:1.45;margin:0;color:#6d6479">Ask further: {{ prop.probe }}</p>]] },
    { kind = "custom", x = 549, y = 15, w = 115, h = 13, code = bar },
    { kind = "custom", x = 18, y = 104, w = 646, h = 92, code = [[
for i = 1, 3 do path{ points = { { 0, i * 21 }, { w, i * 21 } }, stroke = "#d3cbdd" } end
text{ x = 0, y = 88, text = "My rating", size = 12, fill = "#6d6479" }
for i = 1, 5 do
  rect{ x = 70 + (i - 1) * 34, y = 73, w = 26, h = 19, r = 3, stroke = "#ad90cc", stroke_w = 1 }
  text{ x = 83 + (i - 1) * 34, y = 87, text = i, size = 12, align = "center", fill = "#2b2435" }
end
if w > 500 then text{ x = w, y = 88, text = "1 no evidence, 5 strong evidence", size = 11.5, align = "right", fill = "#6d6479" } end]] },
  } },
}

-- ------------------------------------------------------------------ data
local C = { "code", "area", "name", "define", "v1", "v2", "v3", "low", "high", "question", "probe", "tip", "use" }
local model = {
  { "1.1", "Thinking", "Analysing problems", "Takes a messy situation apart, checks the facts and finds what lies behind it.", "check figures before relying on them", "look for the cause behind a problem", "ask how others know what they claim", "Goes by|first impression", "Takes problems|apart", "Tell me about a problem that turned out to have a different cause than everyone thought.", "What made you doubt the first explanation? What did you check, and how?", "Before you act on a figure, write down where it comes from and one way it could be wrong. Two minutes are enough.", "Offer to look at one stubborn problem another team has given up on, and show them how you went about it." },
  { "1.2", "Thinking", "Learning quickly", "Picks up new subjects, asks early and puts new knowledge to use.", "read up on a subject before being asked", "try a new tool as soon as it appears", "learn from people in other fields", "Builds on what|is known", "Dives into|new subjects", "What is the last thing you had to learn from nothing? How did you begin?", "How did you know you had understood it? What would you do faster now?", "Choose one skill for the next month and explain what you learned to a colleague every Friday.", "Turn what you learn into a one-page guide others can use from day one." },
  { "1.3", "Thinking", "Finding new ideas", "Questions how things are done and comes up with workable alternatives.", "suggest ideas nobody asked for", "question the way things have always been done", "enjoy problems without a known solution", "Uses what has|worked before", "Looks for|new ways", "Describe something you changed that others were happy to leave as it was.", "Whom did you have to win over? What happened to the ideas that didn't work?", "Write down three ways to do a task before you choose one, even if the first looks good.", "Collect small annoyances from colleagues for a week and propose a fix for one of them." },
  { "2.1", "People", "Building trust", "Listens, keeps promises and makes it easy for others to speak openly.", "notice when a colleague is under pressure", "keep in touch with people outside the team", "listen until the other person has finished", "Keeps a polite|distance", "Gets close to|people", "Tell me about a working relationship that started badly.", "What did you do first? How do they see you today?", "In your next three meetings, repeat in your own words what someone said before you answer.", "Take a new colleague under your wing in their first month." },
  { "2.2", "People", "Influencing", "Makes a clear case, adapts it to the listener and wins agreement.", "speak up early in a discussion", "enjoy persuading people who disagree", "adapt the message to the listener", "Lets others|decide", "Makes the|case", "When did you last change the mind of someone more senior than you?", "What mattered to them? What did you leave out?", "Before an important talk, write one sentence on what the other person wants, and begin with that.", "Offer to present a colleague's good idea together, so it gets the hearing it deserves." },
  { "2.3", "People", "Helping others grow", "Shares knowledge, gives useful feedback and hands over real responsibility.", "explain things until they are understood", "hand over tasks that others can grow with", "tell people honestly how they are doing", "Leaves people|to it", "Coaches and|gives feedback", "Whom have you helped to become better at their job? What did you do?", "What was hard to say? What would they tell me about it?", "Give one person one specific piece of praise and one specific suggestion each week.", "Ask to mentor someone outside your own team." },
  { "3.1", "Delivery", "Planning ahead", "Breaks work into steps, sets priorities and leaves room for surprises.", "make a plan before starting", "think of what could go wrong", "keep track of several deadlines at once", "Takes the day|as it comes", "Plans well|ahead", "Walk me through how you planned something with many parts and little time.", "What did you leave out on purpose? What surprised you?", "At the end of each day, write down the three things that matter most tomorrow. Start with the first.", "Share your plan for a busy week with the team, so others can fit theirs around it." },
  { "3.2", "Delivery", "Finishing work", "Keeps going when it gets dull and delivers what was agreed.", "see a task through to the last detail", "keep promises about time", "turn down extra work to finish the work at hand", "Starts many|things", "Finishes what|was started", "Tell me about something you finished although you had lost interest in it.", "What kept you going? What did you stop doing to make time?", "Limit yourself to three open tasks. Finish or hand over one before you take a new one.", "Take the last ten percent of a shared project that nobody wants to do." },
  { "3.3", "Delivery", "Quality and care", "Works accurately, notices mistakes and follows the rules that matter.", "read a text once more before sending it", "notice small mistakes", "follow the agreed procedure", "Good enough|is good enough", "Checks every|detail", "When did your eye for detail prevent something bad? When did it cost too much time?", "How do you decide that something is good enough?", "Agree with a colleague to check each other's work for the five mistakes you make most often.", "Write the checklist your team is missing." },
  { "4.1", "Change", "Setting direction", "Looks beyond the present task and shows others where it leads.", "think about where the work should be in three years", "connect daily tasks to a larger aim", "take the lead when nobody else does", "Focuses on|today", "Looks years|ahead", "Where should your present field be in five years, and what should one do about it now?", "Who sees it differently? What would change your mind?", "Once a month, spend an hour on one question: what will matter in two years that we ignore today?", "Draw the picture of where your team is going, on one page, and ask what is missing." },
  { "4.2", "Change", "Taking decisions", "Decides in good time, also with incomplete information, and stands by it.", "decide without having every fact", "accept a risk that is worth it", "stand by an unpopular decision", "Waits until|it is clear", "Decides|quickly", "Tell me about a decision you had to take too early.", "What did you know, and what did you guess? How did you limit the damage if you were wrong?", "Give small decisions a time limit. When it runs out, choose, and note how it went.", "Help a group that goes round in circles: name the decision and propose one." },
  { "4.3", "Change", "Adapting", "Stays effective when plans, people or priorities change.", "enjoy it when plans change", "work well with very different people", "let go of an approach that doesn't work", "Values a steady|rhythm", "Welcomes|change", "When did a plan of yours fall apart? What did you do in the first hour?", "What was hardest to let go of?", "When something changes, write down what stays the same. It is usually more than it feels like.", "Volunteer for the pilot of the next new system, and tell others what to expect." },
  { "5.1", "Self", "Staying calm", "Keeps a clear head under pressure and recovers quickly from setbacks.", "stay calm when others get nervous", "put a bad day behind them", "take criticism without getting upset", "Feels pressure|strongly", "Stays|unruffled", "Describe a week at work when everything came at once.", "How did others notice you were under pressure? What helps you recover?", "Find out what you do in the ten minutes after bad news, and choose a better habit for them.", "Be the person who runs the meeting when things go wrong." },
  { "5.2", "Self", "Owning mistakes", "Says openly what went wrong, puts it right and learns from it.", "say openly when something went wrong", "ask for feedback", "put things right without being asked", "Keeps mistakes|to oneself", "Speaks about|mistakes", "What is a mistake you made in the past year that others noticed?", "Who heard about it first, and from whom? What is different now?", "Ask two people the same question this month: what should I stop doing?", "Begin the next review with something you got wrong yourself. Others will follow." },
  { "5.3", "Self", "Drive", "Sets ambitious goals and puts in the effort to reach them.", "set goals that are hard to reach", "want to do better than last time", "keep looking for the next challenge", "Keeps work in|its place", "Aims for|the top", "What are you working towards at the moment that nobody asked you to do?", "What does it cost you? When would you stop?", "Pick one goal for the quarter that makes you slightly nervous, and tell someone about it.", "Set the pace in a project that has lost its energy, and keep an eye on who can't keep up." },
}
local people = {
  { "Rasa Pavyzdė", "Rasa", "Head of customer service", "2026-12-15", "Managers in services, 1840 people", { 6, 8, 5, 9, 7, 8, 5, 6, 3, 6, 7, 8, 9, 8, 6 } },
  { "Tomas Pavyzdys", "Tomas", "Lead data analyst", "2026-12-16", "Specialists in technology, 2210 people", { 9, 8, 7, 4, 3, 5, 7, 8, 9, 5, 4, 5, 6, 7, 6 } },
  { "Agnė Bandomoji", "Agnė", "Sales director", "2026-12-17", "Managers in sales, 1320 people", { 5, 6, 8, 6, 10, 5, 4, 5, 2, 9, 9, 8, 8, 5, 10 } },
}
math.randomseed(12)
local stens = {}
for _, p in ipairs(people) do
  for i, m in ipairs(model) do
    local function s() return math.max(1, math.min(10, p[6][i] + math.random(-2, 1))) end
    stens[#stens + 1] = { p[1], m[1], s(), s(), math.max(1, math.min(10, p[6][i] + 1)) }
  end
end
local info = {} for i, p in ipairs(people) do info[i] = { p[1], p[2], p[3], p[4], p[5] } end

return {
  title = "Competency and ability report",
  page = { w = W, h = H, count = #titles + 1, flow = "pages" },
  filters = { person = "Rasa Pavyzdė" },
  settings = {
    { name = "brand", label = "Company", type = "text", value = "Kryptis Assessments", group = "Branding" },
    { name = "color", label = "Main color", type = "color", value = deep, group = "Branding" },
    { name = "accent", label = "Accent color", type = "color", value = "#e2803f", group = "Branding" },
  },
  components = components,
  data = {
    { name = "people", cols = { "person", "short", "role", "date", "group" }, rows = info },
    { name = "model", cols = C, rows = model },
    { name = "stens", cols = { "person", "code", "s1", "s2", "s3" }, rows = stens },
    { name = "ability", cols = { "person", "test", "percentile", "minutes", "about" }, rows = {
      { "Rasa Pavyzdė", "Numbers", 58, 18, "Reading tables and charts, and drawing the right conclusion from them." }, { "Rasa Pavyzdė", "Words", 84, 17, "Deciding what follows from a text, and what doesn't." }, { "Rasa Pavyzdė", "Patterns", 71, 20, "Finding the rule behind a series of shapes." },
      { "Tomas Pavyzdys", "Numbers", 96, 18, "Reading tables and charts, and drawing the right conclusion from them." }, { "Tomas Pavyzdys", "Words", 62, 17, "Deciding what follows from a text, and what doesn't." }, { "Tomas Pavyzdys", "Patterns", 91, 20, "Finding the rule behind a series of shapes." },
      { "Agnė Bandomoji", "Numbers", 41, 18, "Reading tables and charts, and drawing the right conclusion from them." }, { "Agnė Bandomoji", "Words", 77, 17, "Deciding what follows from a text, and what doesn't." }, { "Agnė Bandomoji", "Patterns", 24, 20, "Finding the rule behind a series of shapes." },
    } },
    { name = "results", lua = [[
local who, by = people.person[1], {}
for _, r in ipairs(rows(stens)) do if r.person == who then by[r.code] = r end end
local say = {
  ["+"] = { "Is far more likely than most to %s.", "Will nearly always %s.", "Is quite likely to %s." },
  ["="] = { "Is about as likely as most people to %s.", "Will %s now and then.", "Will %s in some situations, but not in others." },
  ["-"] = { "Is less likely than most to %s.", "Will seldom %s.", "Is unlikely to %s." },
}
local out = {}
for i, m in ipairs(rows(model)) do
  local s = by[m.code]
  local mean = (s.s1 + s.s2 + s.s3) / 3
  local level = mean <= 2.5 and 1 or mean <= 4.5 and 2 or mean <= 6.5 and 3 or mean <= 8.5 and 4 or 5
  local notes = {}
  for k = 1, 3 do
    local v = s["s" .. k]
    local sign = v >= 7 and "+" or v <= 4 and "-" or "="
    notes[#notes + 1] = { v, sign .. say[sign][(i + k) % 3 + 1]:format(m["v" .. k]) .. "\n" }
  end
  table.sort(notes, function(a, b) return a[1] > b[1] end)
  m.score, m.level = mean, level
  m.word = ({ "takes real effort", "takes some effort", "depends on the day", "comes naturally", "stands out" })[level]
  m.notes = notes[1][2] .. notes[2][2] .. notes[3][2]
  m.v1, m.v2, m.v3 = nil, nil, nil
  out[i] = m
end
return out]] },
    { name = "areas", lua = [[
local about = { Thinking = "How new information becomes a judgement.", People = "What it is like to work with this person.", Delivery = "How plans become results.", Change = "What happens when the path isn't clear.", Self = "What keeps this person going." }
local out = {}
for _, a in ipairs(unique(results.area)) do
  local mine = where(rows(results), function(r) return r.area == a end)
  local s = 0
  for _, r in ipairs(mine) do s = s + r.score end
  out[#out + 1] = { area = a, about = about[a], score = s / #mine }
end
return out]] },
  },
  nodes = n,
}
