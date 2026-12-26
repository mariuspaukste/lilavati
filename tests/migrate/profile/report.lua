-- The report of old.py, moved over. The first page is a drawing with the
-- coordinates of the old program; the parts after it fill pages by themselves.
-- One point of the old report is 4/3 pixels here.
page{ w = 816, h = 1056, margin = { 64.3, 62, 138.7, 64 }, gap = 24.3, title = "Profile for the job", font = "Carlito", like = "office" }
sample{ candidate = { first = "Ona", last = "Sample", themself = "herself" }, job = { title = "Branch manager", place = "Vilnius" }, date = "24 December 2026",
  results = { { id = "CUST", stars = 2 }, { id = "PLAN", stars = 5 }, { id = "TEAM", stars = 5 }, { id = "LEAD", stars = 2 }, { id = "LEARN", stars = 3 }, { id = "CALM", stars = 5 } } }
local p, who, stars, sum = payload, payload.candidate, {}, 0
texts("library", [==[
competency,kind,stars,en
CUST,name,,Serving customers
CUST,fit,1-2,"May see a customer's question as an interruption. {first} is likely to need a clear routine for replies, and somebody who checks that they went out."
CUST,fit,3-3,"Deals with customers in a friendly and correct way, and asks for help when a case is unusual."
CUST,fit,4-5,"Finds out what customers need before they have said it twice. {first} is likely to keep promises even when that takes an extra hour, and to tell colleagues what was learned."
CUST,ask,1-3,Tell me about a customer who was not satisfied. What did you do first?
CUST,ask,4-5,"When did you last say no to a customer, and how did you say it?"
PLAN,name,,Planning work
PLAN,fit,1-2,"Prefers to begin and see. Without a plan from outside, deadlines may come as a surprise & other people may have to wait."
PLAN,fit,3-3,Plans the week and keeps to most of it. Large tasks are easier when someone helps to cut them into parts.
PLAN,fit,4-5,"Knows on Monday what has to be done by Friday. {first} notices early when something will be late, and says so while there is still time to act."
PLAN,ask,1-3,Which task took much longer than you thought? How did you notice?
PLAN,ask,4-5,What do you do when someone else's plan breaks yours?
TEAM,name,,Working with others
TEAM,fit,1-2,Works best alone. In a team {first} may keep problems to {themself} longer than is good for the result.
TEAM,fit,3-3,"Helps when asked, and takes part in what the team decides."
TEAM,fit,4-5,"Brings people together who would not have talked to each other. Gives credit to others, by name and in front of them."
TEAM,ask,1-3,Whose help made a difference to your work last month?
TEAM,ask,4-5,Describe a time when the team was wrong and you were right. What happened next?
LEAD,name,,Leading
LEAD,fit,1-2,"Is likely to leave decisions about people to others. Feedback may come late, or in words that nobody understands."
LEAD,fit,3-3,"Takes the lead when it is given. Gives tasks to others, though sometimes without saying why they matter."
LEAD,fit,4-5,"Sets goals that people can repeat in their own words, and lets them choose the way. {first} speaks about mistakes soon, in private, and without blame."
LEAD,ask,1-3,How do you tell somebody that their work was not good enough?
LEAD,ask,4-5,"What did you stop doing yourself, so that somebody else could learn it?"
LEARN,name,,Learning
LEARN,fit,1-2,"Likes what is known and has worked. New tools need time, and a reason that {first} finds convincing."
LEARN,fit,3-3,"Learns what the job asks for, best by doing it next to someone who can already do it."
LEARN,fit,4-5,"Asks why, and then why again. Is likely to bring ideas from other fields and to try them out on a small scale first."
LEARN,ask,1-3,What was the last thing you learned that you did not have to?
LEARN,ask,4-5,"Which of your ideas did not work, and what did it cost?"
CALM,name,,Staying calm
CALM,fit,1-2,Pressure shows. On hard days short breaks and one task at a time help more than advice.
CALM,fit,3-3,"Copes with a normal amount of pressure. When several things go wrong together, {first} may become quiet."
CALM,fit,4-5,"Becomes slower and clearer when others hurry. People come to {first} when something has gone wrong, because the first question will be what to do now."
CALM,ask,1-3,"What does a bad day at work look like, and how does it end?"
CALM,ask,4-5,When did calm not help?
]==])
for _, r in ipairs(p.results) do stars[r.id] = r.stars sum = sum + r.stars end
local ORDER = { "CUST", "PLAN", "TEAM", "LEAD", "LEARN", "CALM" }
local total = math.floor(sum / #p.results * 20 + 0.5)
local function of(id, kind) return say("library", { competency = id, kind = kind, stars = stars[id], first = who.first, themself = who.themself }) end
local function boxes(x, y, v) local o = {} for i = 0, 4 do o[#o + 1] = ('<rect x="%g" y="%g" width="19" height="11" fill="%s"/>'):format(x + i * 22, y, i < v and "#2a8c82" or "#e6eaf0") end return raw(table.concat(o)) end

svg([[<svg viewBox="0 0 612 780" font-family="Carlito" fill="#27303c">
<rect width="612" height="150" fill="#1c2f4a"/><rect y="150" width="612" height="6" fill="#d9912b"/>
<g fill="#ffffff"><text x="48" y="74" font-size="26" font-weight="bold">Profile for the job</text><text x="48" y="98" font-size="13">{{ who.first }} {{ who.last }}</text><text x="48" y="116" font-size="13">{{ p.job.title }}, {{ p.job.place }}</text><text x="564" y="116" font-size="13" text-anchor="end">{{ p.date }}</text></g>
<text x="48" y="196" font-size="15" font-weight="bold">At a glance</text>
{% for i, id in ipairs(ORDER) do local y = 202 + i * 26 %}<text x="48" y="{{ y }}" font-size="11">{{ of(id, "name") }}</text>{{ boxes(300, y - 9, stars[id]) }}<text x="564" y="{{ y }}" font-size="11" font-weight="bold" text-anchor="end">{{ stars[id] }} of 5</text><path d="M48 {{ y + 10 }}H564" stroke="#e6eaf0" stroke-width="0.75"/>{% end %}
<g font-size="11" font-weight="bold"><text x="48" y="390">Fit for the job</text><rect x="300" y="381" width="264" height="11" fill="#e6eaf0"/><rect x="300" y="381" width="{{ 2.64 * total }}" height="11" fill="#d9912b"/><text x="300" y="408">{{ total }} %</text></g></svg>]], { x = 0, y = 0, w = 816 })
html{ x = 64, y = 592, w = 688, html = [[<div style="font:10.5pt/14.5pt Carlito;color:#5a6473">This profile compares the answers with what the job needs. It helps to prepare a conversation and should never be the only reason for a decision. Each part has a question that you may want to ask.</div>]] }
newpage()
for i, id in ipairs(ORDER) do
  html([[<style>.part { font: 10.5pt/14.5pt Carlito; color: #27303c; break-inside: avoid } .name { font: bold 14pt/14pt Carlito; color: #1c2f4a; height: 21.78pt; position: relative } .name svg { position: absolute; right: 0; top: 1.8pt; width: 107pt; height: 11pt }
.ask { margin-top: 8pt; border-left: 3pt solid #d9912b; padding-left: 11pt; color: #5a6473 } .ask b { display: block; color: #d9912b; height: 14pt; line-height: 14pt }</style>
<div class="part"><div class="name">{{ of(id, "name") }}<svg viewBox="0 0 107 11">{{ boxes(0, 0, stars[id]) }}</svg></div>{{ of(id, "fit") }}<div class="ask"><b>Ask</b>{{ of(id, "ask") }}</div></div>]])
end
footer{ html = [[<div style="font:8pt/10pt Carlito;color:#7a8494;display:flex;justify-content:space-between"><span>{{ who.first }} {{ who.last }}</span><span>Page {page}</span></div>]], y = 1005 }
