-- A short report for the manager who hires, filled by one payload. Sentences
-- come from a library of statements: each says for which trait and which
-- scores it holds, so the texts can be kept in a spreadsheet and changed
-- without touching the design. All traits, tasks and texts are original.
local ink, soft, line, main, sand = "#2b2023", "#786a6e", "#e6dcd9", "#6d2337", "#f7f1ec"
local W, H, STEP = 794, 1123, 1163
local n, page = {}, 1
local function add(p) p.kind = p.kind or "text" if p.kind == "text" or p.kind == "html" then p.fill = p.fill or ink end n[#n + 1] = p end
local function Y(y) return (page - 1) * STEP + y end
local function head(y, s, note)
  add{ x = 56, y = Y(y), w = 682, size = 20, bold = true, text = s, bind = { fill = "setting.color" } }
  if note then add{ x = 56, y = Y(y + 30), w = 682, size = 13, leading = 1.5, fill = soft, text = note } end
end
for p = 1, 2 do
  page = p
  add{ x = 56, y = Y(1086), w = 500, size = 11, fill = soft, text = "Work style, {{ payload.person.name }}{% if payload.job.title then %}, for {{ payload.job.title }}{% end %}", ["repeat"] = true }
  add{ x = 588, y = Y(1086), w = 150, size = 11, fill = soft, align = "right", text = "{page} / {pages}", ["repeat"] = true }
end

page = 1
add{ kind = "rect", x = 0, y = 0, w = W, h = 150, fill = main, bind = { fill = "setting.color" } }
add{ x = 56, y = 28, w = 420, size = 14, bold = true, fill = "#f3c9a5", text = "{{ setting.brand }}" }
add{ x = 56, y = 52, w = 460, size = 32, bold = true, fill = "#ffffff", text = "{{ payload.person.name }}" }
add{ x = 56, y = 100, w = 460, size = 15, fill = "#f0dfe0", text = "Work style, {{ datefmt(payload.person.date) }}" }
add{ x = 526, y = 54, w = 212, size = 13, leading = 1.5, align = "right", fill = "#f0dfe0", show = "payload.job.title", text = "Considered for\n{{ payload.job.title }}" }
add{ kind = "html", x = 56, y = 172, w = 682, show = "#rows(ask) > 0", html = [[
<div style="background:#f7f1ec;border-left:5px solid #c9772f;padding:12px 16px"><b style="font-size:14px">Ask about {% if #rows(ask) == 1 then %}this{% else %}these{% end %} in the interview</b>
<p style="font-size:13px;line-height:1.5;margin:4px 0 0">The job needs {% for i, r in ipairs(rows(ask)) do %}{% if i > 1 then %}{% if i == #rows(ask) then %} and {% else %}, {% end %}{% end %}<b>{{ r.name:lower() }}</b>{% end %}, and the scores there are low. That is a reason to ask for examples, not to say no.</p></div>]] }
head(292, "How {{ payload.person.short }} likes to work")
add{ kind = "component", use = "Part", x = 56, y = 326, w = 682, each = "rows(parts)", gap = 12 }
add{ x = 56, y = 470, w = 682, size = 20, bold = true, text = "In a team", bind = { fill = "setting.color" } }
add{ kind = "html", x = 56, y = 502, w = 682, html = [[
{% local sets = { { "Strong at", "#3f7d58", 7, 11 }, { "As good as most", "#a99a94", 4, 7 }, { "Needs someone else for", "#c9772f", 0, 4 } } %}
<style>h4 { margin: 0 0 6px; font-size: 14px } li { font-size: 13px; line-height: 1.4; margin-bottom: 3px } ul { margin: 0; padding-left: 16px } .c { flex: 1; background: #f7f1ec; padding: 11px 15px }</style>
<div style="display:flex;gap:12px">{% for _, s in ipairs(sets) do local list = where(sortby(payload.team, "score", true), function(t) return t.score >= s[3] and t.score < s[4] end) %}<div class="c" style="border-top:4px solid {{ s[2] }}"><h4>{{ s[1] }}</h4>{% if #list == 0 then %}<p style="font-size:13px;color:#786a6e;margin:0">Nothing stands out here.</p>{% else %}<ul>{% for _, t in ipairs(list) do %}<li>{{ t.task }}</li>{% end %}</ul>{% end %}</div>{% end %}</div>]] }

page = 2
head(48, "Skills for the job", "How likely each one is a strength, from 1, unlikely, to 5, very likely. A tick means that the job needs it.")
add{ kind = "custom", x = 56, y = Y(116), w = 682, h = 400, name = "Skills", code = [[
local list, slim = payload.skills or {}, w < 500
local left, cw, rh, y, group = slim and 142 or 250, 0, 30, 0, nil
cw = (w - left - (slim and 36 or 90)) / 5
for i = 1, 5 do text{ x = left + (i - 0.5) * cw, y = 12, text = i, size = 12, bold = true, align = "center", fill = "#786a6e" } end
text{ x = w, y = 12, text = slim and "job" or "Needed?", size = 12, bold = true, align = "right", fill = "#786a6e" }
y = 22
for _, s in ipairs(list) do
  if s.group ~= group then
    group = s.group
    text{ x = 0, y = y + 21, text = group, size = 13, bold = true, fill = setting.color }
    path{ points = { { 0, y + 28 }, { w, y + 28 } }, stroke = "#cdbfbb" }
    y = y + 30
  end
  local low = s.needed and s.score <= 2
  text{ x = slim and 0 or 12, y = y + 20, w = left - 20, text = s.name, size = 13, fill = "#2b2023" }
  for k = 1, 5 do rect{ x = left + (k - 1) * cw + 1.5, y = y + 8, w = cw - 3, h = 14, r = 2, fill = k <= s.score and (low and "#c9772f" or mix("#ffffff", setting.color, 0.25 + 0.15 * s.score)) or "#f1e9e5", tip = s.name .. ": " .. s.score .. " of 5" } end
  if s.needed then path{ points = { { w - 20, y + 15 }, { w - 14, y + 21 }, { w - 4, y + 8 } }, stroke = low and "#c9772f" or "#3f7d58", stroke_w = 2.6 } end
  path{ points = { { 0, y + 30 }, { w, y + 30 } }, stroke = "#f1e9e5" }
  y = y + rh
end
return y + 6]] }
add{ x = 56, y = Y(560), w = 682, size = 20, bold = true, text = "Tests", bind = { fill = "setting.color" }, show = "#payload.tests > 0" }
add{ kind = "html", x = 56, y = Y(592), w = 682, show = "#payload.tests > 0", html = [[
<style>td, th { font-size: 13px; line-height: 1.4; padding: 7px 8px 7px 0; border-bottom: 1px solid #e6dcd9; text-align: left } th { color: #786a6e; font-size: 12px } .n { text-align: right; padding-right: 0 }</style>
<table style="width:100%"><tr><th>Test</th><th>What it means</th><th class="n">Better than</th></tr>
{% for _, t in ipairs(payload.tests) do %}<tr><td><b>{{ t.name }}</b></td><td>{% if not t.percentile then %}Not taken yet. {% if t.needed then %}The job needs it, so invite {{ payload.person.short }} to take it.{% end %}{% elseif t.percentile >= 70 then %}Picks up such material faster than most.{% elseif t.percentile >= 30 then %}Works through such material like most people.{% else %}Needs more time than most. Plan it in.{% end %}</td><td class="n">{% if t.percentile then %}<b>{{ t.percentile }} %</b>{% else %}–{% end %}</td></tr>{% end %}</table>]] }
add{ kind = "html", x = 56, y = Y(740), w = 682, html = [[<p style="font-size:12px;line-height:1.5;color:#786a6e;margin:0">The sentences follow from {{ payload.person.short }}'s own answers{% if payload.group then %}, compared with {{ payload.group }}{% end %}. They say what is likely, not what is certain. Use them together with an interview, a work sample and references, and don't keep them longer than two years.</p>]] }

local S = {
  { "lead", 7, "", "Takes charge when nobody else does, and likes it" }, { "lead", "", 4, "Would rather support a leader than be one" }, { "lead", 4, 7, "Leads when asked, and is just as happy to follow" },
  { "social", 7, "", "Fills a room, and gets to know new people within minutes" }, { "social", "", 4, "Speaks little in groups, so ask {short} directly" }, { "social", 4, 7, "Is easy to talk to, but doesn't need company all day" },
  { "frank", 7, "", "Says what others only think. That helps, and sometimes stings" }, { "frank", "", 4, "Keeps doubts private. Ask twice before a decision" }, { "frank", 4, 7, "Gives an honest opinion when somebody asks for it" },
  { "care", 7, "", "Notices early when a colleague is struggling" }, { "care", "", 4, "Is friendly, but leaves private matters alone" }, { "care", 4, 7, "Helps colleagues who ask" },
  { "plan", 7, "", "Plans weeks ahead and expects the same from others" }, { "plan", "", 4, "Decides on the day. Long plans need a partner" }, { "plan", 4, 7, "Plans the big steps and leaves the rest open" },
  { "exact", 7, "", "Finds the mistake on page nine" }, { "exact", "", 4, "Looks at the whole and leaves details to others" }, { "exact", 4, 7, "Is careful where it counts, and quick where it doesn't" },
  { "ideas", 7, "", "Brings more ideas than the team can use" }, { "ideas", "", 4, "Trusts methods that have worked before" }, { "ideas", 4, 7, "Improves what exists rather than starting over" },
  { "figures", 7, "", "Wants to see the numbers first" }, { "figures", "", 4, "Decides by experience, and rarely opens a spreadsheet" }, { "figures", 4, 7, "Reads figures when they are put in front of {short}" },
  { "calm", 7, "", "Stays even when others panic" }, { "calm", "", 4, "Feels pressure strongly. Say early what is expected" }, { "calm", 4, 7, "Gets nervous before big days, like most people" },
  { "hope", 7, "", "Expects things to work out, and says so" }, { "hope", "", 4, "Thinks first of what could go wrong. Useful in reviews" }, { "hope", 4, 7, "Sees both sides of most news" },
  { "drive", 7, "", "Sets a higher target than the one agreed" }, { "drive", "", 4, "Works to live, and guards the evening" }, { "drive", 4, 7, "Works hard for goals that make sense" },
}
return {
  title = "Work style",
  page = { w = W, h = H, count = 2, flow = "pages" },
  settings = {
    { name = "brand", label = "Company", type = "text", value = "Kryptis Assessments", group = "Branding" },
    { name = "color", label = "Main color", type = "color", value = main, group = "Branding" },
  },
  payload = {
    person = { name = "Goda Bandomoji", short = "Goda", date = "2026-12-21" },
    job = { title = "Team lead, customer support" },
    group = "2400 people in service jobs",
    traits = { lead = 8.1, social = 6.2, frank = 3.4, care = 8.8, plan = 5.5, exact = 2.9, ideas = 6.4, figures = 3.1, calm = 7.6, hope = 7.9, drive = 5.9 },
    team = {
      { task = "Making newcomers feel welcome", score = 9 }, { task = "Settling an argument", score = 8 }, { task = "Sharing out the work", score = 7 }, { task = "Setting the aim", score = 6 },
      { task = "Finding ways around a problem", score = 5 }, { task = "Checking quality at the end", score = 3 }, { task = "Keeping an eye on costs", score = 2 },
    },
    skills = {
      { group = "People", name = "Guides a team", score = 4, needed = true }, { group = "People", name = "Works well with others", score = 5, needed = true }, { group = "People", name = "Convinces others", score = 3 },
      { group = "Thinking", name = "Weighs facts", score = 2, needed = true }, { group = "Thinking", name = "Writes clearly", score = 3, needed = true }, { group = "Thinking", name = "Finds new ways", score = 3 },
      { group = "Doing", name = "Plans and organizes", score = 3, needed = true }, { group = "Doing", name = "Keeps quality high", score = 2, needed = true }, { group = "Doing", name = "Follows rules", score = 3 },
      { group = "Self", name = "Copes with pressure", score = 4, needed = true }, { group = "Self", name = "Adapts to change", score = 4 }, { group = "Self", name = "Aims high", score = 3 },
    },
    tests = { { name = "Words", percentile = 64, needed = true }, { name = "Numbers", percentile = 27 }, { name = "Patterns", needed = true } },
  },
  data = {
    { name = "statements", cols = { "trait", "from", "to", "text" }, rows = S },
    { name = "parts", cols = { "part", "traits" }, rows = { { "With people", "lead social frank care" }, { "With tasks", "plan exact ideas figures" }, { "With feelings", "calm hope drive" } } },
    { name = "ask", lua = "return where(payload.skills, function(s) return s.needed and s.score <= 2 end)" },
  },
  components = { { name = "Part", w = 682, h = 120, settings = { { name = "part", type = "text", value = "With people" }, { name = "traits", type = "text", value = "" } }, nodes = {
    { kind = "rect", x = 0, y = 0, w = 682, h = 120, fill = "#ffffff", stroke = line, stroke_w = 1, radius = 4 },
    { kind = "text", x = 18, y = 15, w = 140, size = 15, bold = true, fill = ink, text = "{{ prop.part }}" },
    { kind = "html", x = 166, y = 13, w = 498, fill = ink, html = [[
<style>li { font-size: 13px; line-height: 1.4; margin-bottom: 4px } ul { margin: 0; padding-left: 14px }</style>
<ul>{% for id in prop.traits:gmatch("%S+") do local s = statement(rows(statements), { trait = id, score = payload.traits[id], short = payload.person.short }) if s ~= "" then %}<li>{{ s }}</li>{% end end %}</ul>]] },
  } } },
  nodes = n,
}
