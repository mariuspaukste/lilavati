-- A motivation report, filled by one payload: a person and their scores.
-- The three strongest drivers and the five weakest come first, and each gets
-- its signs, risks and tips. Change the payload and the report rewrites itself.
-- The twelve drivers and all texts are written for this example.
local ink, soft, line, up, down, dark = "#1b2438", "#667089", "#dbe0ea", "#0c7c6c", "#c8453f", "#14213d"
local W, H, STEP = 794, 1123, 1163
local n, page = {}, 1
local function add(p) p.kind = p.kind or "text" if p.kind == "text" or p.kind == "html" then p.fill = p.fill or ink end n[#n + 1] = p end
local function Y(y) return (page - 1) * STEP + y end
local function head(y, s, note)
  add{ x = 56, y = Y(y), w = 682, size = 21, bold = true, text = s, bind = { fill = "setting.color" } }
  if note then add{ x = 56, y = Y(y + 31), w = 682, size = 13, leading = 1.5, fill = soft, text = note } end
end
for p = 1, 2 do
  page = p
  add{ x = 56, y = Y(1086), w = 500, size = 11, fill = soft, text = "Motivation at work, {{ payload.person.name }}. Confidential, for two years at most", ["repeat"] = true }
  add{ x = 588, y = Y(1086), w = 150, size = 11, fill = soft, align = "right", text = "{page} / {pages}", ["repeat"] = true }
end

page = 1
add{ kind = "rect", x = 0, y = 0, w = W, h = 196, fill = dark, bind = { fill = "setting.color" } }
add{ x = 56, y = 34, w = 500, size = 14, bold = true, fill = "#ffc145", text = "{{ setting.brand }}" }
add{ x = 56, y = 60, w = 680, size = 38, bold = true, fill = "#ffffff", text = "What moves {{ payload.person.short or payload.person.name or 'this person' }}" }
add{ x = 56, y = 116, w = 680, size = 15, leading = 1.5, fill = "#cfd6e6", text = "{{ payload.person.name }}{% if payload.person.role then %}, {{ payload.person.role }}{% end %}\n{{ datefmt(payload.person.date) }}{% if payload.group then %}, compared with {{ payload.group }}{% end %}" }
add{ kind = "html", x = 56, y = 222, w = 682, html = [[<p style="font-size:14px;line-height:1.55;margin:0">People put in more when work gives them what they care about, and less when it takes that away. This page shows which of twelve things do that for <b>{{ payload.person.short }}</b>. The answers are {{ payload.person.short }}'s own, so use them to start a conversation, not to end one.</p>]] }
head(316, "All twelve at a glance", "Bars to the right give energy, bars to the left cost it. Short bars in the middle matter little either way.")
add{ x = 56, y = 384, w = 682, size = 14, fill = down, text = "The payload has no scores, so there is nothing to show yet.", show = "#rows(drivers) == 0" }
add{ kind = "custom", x = 56, y = 384, w = 682, h = 420, name = "Drivers", show = "#rows(drivers) > 0", code = [[
local list, slim = sortby(rows(drivers), "score", true), w < 500
local left = slim and 118 or 190
local mid, half, rh = left + (w - left) / 2, (w - left) / 2 - 22, 34
for s = -4.5, 4.5, 1.5 do path{ points = { { mid + s / 4.5 * half, 6 }, { mid + s / 4.5 * half, #list * rh + 6 } }, stroke = s == 0 and "#8b94aa" or "#e4e8f0" } end
for i, r in ipairs(list) do
  local y, v = (i - 1) * rh + 10, (r.score - 5.5) / 4.5 * half
  local strong = r.score >= 8.5 or r.score < 2.5
  local c = (r.score >= 4.5 and r.score < 6.5) and "#aab2c4" or v > 0 and (strong and "#0c7c6c" or "#74bcb0") or (strong and "#c8453f" or "#e79d98")
  text{ x = 0, y = y + 17, w = left - 12, text = r.name, size = 13.5, bold = strong, fill = "#1b2438" }
  rect{ x = math.min(mid, mid + v), y = y + 3, w = math.max(2, math.abs(v)), h = 20, r = 3, fill = c, tip = r.name .. ": " .. r.word .. ", sten " .. fmt(r.score, 1) }
  text{ x = mid + v + (v >= 0 and 7 or -7), y = y + 18, text = fmt(r.score, 1), size = 12, align = v >= 0 and "left" or "right", fill = "#667089" }
end
local low = #list * rh + 26
text{ x = left, y = low, text = "costs energy", size = 12, fill = "#c8453f" }
text{ x = w, y = low, text = "gives energy", size = 12, align = "right", fill = "#0c7c6c" }
return low + 8]] }

page = 2
head(48, "What gives the most", "{% if #rows(best) == 0 then %}Nothing here gives {{ payload.person.short }} energy yet.{% else %}The {{ #rows(best) == 1 and 'highest score' or #rows(best) .. ' highest scores' }}. Work that offers this will bring out more.{% end %}")
add{ kind = "component", use = "Driver", x = 56, y = Y(118), w = 682, each = "rows(best)", gap = 14 }
head(300, "What gives the least", "{% local n = #where(rows(drivers), function(r) return r.score < 4.5 end) %}{% if #rows(least) == 0 then %}The scores leave nothing for this list.{% elseif n == 0 then %}The {{ #rows(least) }} lowest scores. None of these really costs energy. They just matter least.{% else %}The {{ #rows(least) }} lowest scores, with the lowest first. {{ n }} of all {{ #rows(drivers) }} cost {{ payload.person.short }} energy.{% end %}")
add{ kind = "component", use = "Driver", x = 56, y = Y(368), w = 682, each = "rows(least)", gap = 14 }
add{ x = 56, y = Y(520), w = 682, size = 21, bold = true, text = "In between", bind = { fill = "setting.color" }, show = "#rows(drivers) > 8" }
add{ kind = "html", x = 56, y = Y(554), w = 682, show = "#rows(drivers) > 8", html = [[
<style>td { padding: 8px 0; font-size: 13px; line-height: 1.45; border-bottom: 1px solid #dbe0ea; vertical-align: top } td.a { width: 170px } td.b { width: 90px; text-align: right; color: #667089 }</style>
<table style="width:100%">{% for _, r in ipairs(sortby(without(rows(drivers), rows(best), rows(least)), "score", true)) do %}<tr><td class="a"><b>{{ r.name }}</b></td><td>{{ r.about }}</td><td class="b">{{ r.word }}</td></tr>{% end %}</table>]] }
add{ x = 56, y = Y(640), w = 682, size = 21, bold = true, text = "For your next talk", bind = { fill = "setting.color" }, show = "payload.manager" }
add{ kind = "html", x = 56, y = Y(674), w = 682, show = "payload.manager", html = [[
<style>li { font-size: 13.5px; line-height: 1.5; margin-bottom: 5px } ul { margin: 0; padding-left: 18px }</style>
{% local best, worst = top(rows(drivers), 1, "score")[1], bottom(rows(drivers), 1, "score")[1] %}
<ul><li>{{ payload.manager.name }}, when did {{ payload.person.short }} last get <b>{{ best.name:lower() }}</b> at work? What would it take to have more of it next month?</li>
{% if worst.score < 4.5 then %}<li><b>{{ worst.name }}</b> costs energy. Which part of the job brings it, and can someone else take that part?</li>{% end %}
<li>Ask {{ payload.person.short }} which line of this report is wrong. The answer is often the most useful one.</li></ul>]] }

local function driver(id, name, about, yes, no, give, spare) return { id, name, about, yes, no, give, spare } end
local list = {
  driver("learning", "Learning", "Getting better at something, and time to do it", "Takes hard tasks as a chance to grow|Asks for feedback and uses it|Shares what is new with others", "Loses interest once a job is routine|May look for growth elsewhere|Finds old habits hard to defend", "Agree on one skill for each quarter|Hand over a task slightly too big, with help near", "Don't make every task a lesson|Let proven ways of working stand"),
  driver("say", "A say in how", "Deciding yourself how to do the work", "Finds own ways to a goal|Needs little steering|Owns the result, good or bad", "Feels watched by close checks|May skip agreed steps|Waits when left without direction", "Agree on the goal and the date, not on the steps|Ask before you correct", "Give clear steps and a first example|Check in early, so nobody is left alone"),
  driver("people", "Good company", "Working next to people one likes", "Builds bridges between teams|Helps without being asked|Keeps the mood up on hard days", "Fades when working alone for long|May avoid needed arguments|Is tired by constant meetings", "Start new work in pairs|Plan a day a week together", "Protect hours without meetings|Prefer writing to calling"),
  driver("meaning", "A purpose", "Seeing who the work is good for", "Goes further when it helps someone|Explains the why to others|Stays loyal in lean times", "Doubts work that only looks good|Asks hard questions about aims|Shrugs at mission statements", "Bring in a customer once a month|Say who used the result", "Speak about results, not missions|Keep the reason short and practical"),
  driver("contest", "Contest", "Measuring up against others", "Rises to a target|Likes to see where the team stands|Keeps going when it gets close", "May hold back help from rivals|Loses heart when out of the race|Finds rankings unfair or childish", "Show progress in numbers|Set a team against a record, not against each other", "Keep rankings out of the room|Praise progress against last month"),
  driver("thanks", "Being noticed", "Hearing that good work was seen", "Remembers a kind word for months|Gives credit to others too|Repeats what was praised", "Reads silence as criticism|May choose visible over useful work|Is embarrassed by praise in public", "Say what was good, on the same day|Name people when you report upwards", "Thank in private and in one sentence|Skip the stage and the applause"),
  driver("pay", "Pay and extras", "A fair price for the work, and more for more", "Works towards a clear bonus|Knows own market value|Negotiates well", "Compares with others often|May leave for a better offer|Barely reacts to a bonus", "Make the link from result to reward plain|Talk about pay before it is asked", "Don't use money to fix a dull job|Offer time or tasks instead"),
  driver("rising", "Moving up", "A next step on the ladder", "Prepares for the next role early|Takes on extra duty|Wants to be judged", "Grows restless without a plan|May look past today's job|Feels pushed by career talks", "Draw the next two steps together|Give a small lead role now", "Make it fine to stay|Value depth as much as rank"),
  driver("pace", "Pressure", "Much to do and little time", "Is at their best near a deadline|Sorts the urgent from the rest|Brings speed to the group", "Gets sluggish in quiet weeks|May wear others out|Makes slips when rushed", "Set short deadlines with a clear end|Follow a sprint with rest", "Announce peaks early|Take something away when you add something"),
  driver("variety", "Variety", "Something different every week", "Switches without fuss|Connects ideas from many fields|Likes being asked for odd jobs", "Leaves the last tenth undone|Tires of long projects|Is thrown by sudden changes", "Mix one long task with short ones|Rotate the dull parts", "Keep a steady week|Finish one thing before the next begins"),
  driver("order", "Clear rules", "Knowing what is right and who decides", "Keeps to what was agreed|Documents without a reminder|Brings calm to chaos", "Is unsettled when rules shift|May cling to a dead process|Feels boxed in by forms", "Write decisions down|Explain a change before it starts", "Explain what each rule is for|Drop the ones nobody can explain"),
  driver("calm", "Safety", "A job and a workplace one can count on", "Stays and builds knowledge|Plans for the long run|Warns of risks early", "Holds back in uncertain times|Avoids bets with an open end|Finds safe choices dull", "Tell news early, also when it is bad|Name what will not change", "Offer a project with a real risk|Let small failures be cheap"),
}

return {
  title = "Motivation at work",
  page = { w = W, h = H, count = 2, flow = "pages" },
  settings = {
    { name = "brand", label = "Company", type = "text", value = "Kryptis Assessments", group = "Branding" },
    { name = "color", label = "Main color", type = "color", value = dark, group = "Branding" },
  },
  payload = {
    person = { name = "Ieva Pavyzdė", short = "Ieva", role = "Project manager", date = "2026-12-18" },
    group = "1210 professionals",
    manager = { name = "Domas" },
    scores = { learning = 9.2, say = 8.8, people = 6.1, meaning = 7.4, contest = 2.1, thanks = 5.2, pay = 4.8, rising = 6.9, pace = 3.2, variety = 8.6, order = 1.8, calm = 3.9 },
  },
  data = {
    { name = "library", cols = { "id", "name", "about", "yes", "no", "give", "spare" }, rows = list },
    { name = "drivers", lua = [[
-- Texts from the library, scores from the payload. Without a score, no driver.
local out = {}
for _, r in ipairs(rows(library)) do
  local s = tonumber(payload.scores[r.id])
  if s then
    s = math.max(1, math.min(10, s))
    r.score = s
    r.word = s >= 8.5 and "gives much energy" or s >= 6.5 and "gives energy" or s >= 4.5 and "matters little" or s >= 2.5 and "costs energy" or "costs much energy"
    out[#out + 1] = r
  end
end
return out]] },
    { name = "best", lua = "return top(where(rows(drivers), function(r) return r.score >= 4.5 end), 3, 'score')" },
    { name = "least", lua = "return bottom(without(rows(drivers), rows(best)), 5, 'score')" },
  },
  components = { { name = "Driver", w = 682, h = 214, settings = { { name = "name", type = "text", value = "Driver" }, { name = "score", type = "number", value = 8 } }, nodes = {
    { kind = "rect", x = 0, y = 0, w = 682, h = 214, fill = "#ffffff", stroke = line, stroke_w = 1, radius = 4 },
    { kind = "rect", x = 0, y = 0, w = 6, h = 214, bind = { fill = "prop.score >= 6.5 and '" .. up .. "' or prop.score < 4.5 and '" .. down .. "' or '#aab2c4'" } },
    { kind = "text", x = 24, y = 14, w = 440, size = 17, bold = true, fill = ink, text = "{{ prop.index }}. {{ prop.name }}" },
    { kind = "text", x = 474, y = 17, w = 190, size = 13, align = "right", text = "{{ prop.word }}", bind = { fill = "prop.score >= 6.5 and '" .. up .. "' or prop.score < 4.5 and '" .. down .. "' or '#667089'" } },
    { kind = "html", x = 24, y = 40, w = 640, fill = ink, html = [[
{% local function list(s) local out = {} for x in s:gmatch("[^|]+") do out[#out + 1] = x end return out end %}{% local likes = prop.score >= 4.5 %}
<style>p { margin: 0 0 9px; font-size: 13px; color: #667089 } h4 { margin: 0 0 4px; font-size: 13px } li { font-size: 13px; line-height: 1.4; margin-bottom: 2px } ul { margin: 0; padding-left: 16px } td { vertical-align: top; width: 50%; padding: 0 12px 10px 0 }</style>
<p>{{ prop.about }}</p>
<table style="width:100%"><tr><td><h4>{% if likes then %}What you will see{% else %}What to be ready for{% end %}</h4><ul>{% for i, s in ipairs(list(likes and prop.yes or prop.no)) do %}<li>{{ s }}</li>{% end %}</ul></td>
<td><h4>{% if likes then %}When it is missing{% else %}What {{ payload.person.short }} may think of it{% end %}</h4>{% if likes then %}<ul>{% for i, s in ipairs(list(prop.no)) do if i < 3 then %}<li>{{ s }}</li>{% end end %}</ul>{% else %}<span style="font-size:13px;line-height:1.45">{% if prop.score < 2.5 then %}More of this makes work clearly worse. Keep it away where you can.{% else %}A little is fine. A lot of it wears {{ payload.person.short }} down.{% end %}</span>{% end %}</td></tr></table>
<div style="background:#f3f5f9;padding:9px 12px;font-size:13px;line-height:1.45"><b>{% if likes then %}Give more{% else %}Ask less{% end %}:</b> {% for i, s in ipairs(list(likes and prop.give or prop.spare)) do %}{{ s }}. {% end %}</div>]] },
  } } },
  nodes = n,
}
