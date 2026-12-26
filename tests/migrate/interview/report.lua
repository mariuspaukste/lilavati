page{ size = "A4", margin = { 94.47, 83.13, 83.13, 83.13 }, gap = 8, title = "template", font = "Carlito", like = "office" }
theme{ size = 14.67, leading = 1.4, color = "#222b36" }
-- What a program sends. These are examples, made of the names of the fields.
sample{
  person = { name = "person.name", first = "person.first" },
  job = "job",
  date = "date",
  steps = { { minutes = "minutes", what = "what", who = "who" } },
  scales = { { name = "name", score = "score", id = "id" } },
}
-- A list, or one thing, or nothing.
local function each(v) if not v or v == "" then return {} end return type(v) == "table" and (#v > 0 or next(v) == nil) and v or { v } end
-- The facts of an item, and more.
local function with(a, b) local o = {} for _, t in ipairs{ type(a) == "table" and a or {}, b } do for k, v in pairs(t) do o[k] = v end end return o end
texts("library", [==[
scale,part,score,en
order,text,1-3,"Order comes from outside for {person.first}. Without a list, small things are forgotten, and they are usually the ones that others wait for."
order,text,4-7,{person.first} keeps things in order where it matters and lets the rest be. On full weeks the balance may shift.
order,text,8-10,"Things have their place, and {person.first} knows it. The question is how much disorder of others is bearable before it takes strength."
order,ask,1-5,Show us how you keep track of what you have promised.
order,ask,6-10,When was the last time that a plan of yours was useless by noon? What did you do in the afternoon?
order,listen,1-5,"Listen for a method, however simple. A notebook counts."
order,listen,6-10,"Listen for what happened to the people around, not only to the plan."
trust,text,1-3,"{person.first} trusts slowly. This protects from disappointments, and it costs time with new people, who may take it for coldness."
trust,text,4-7,"{person.first} trusts people until there is a reason not to, and checks what is important."
trust,text,8-10,{person.first} expects the best of others and says so. Most people live up to it. Agree on who looks at contracts.
trust,ask,1-5,Who in your last job could you rely on without checking? How did that come about?
trust,ask,6-10,Tell us about a time when trust was a mistake. What do you do differently since then?
trust,listen,1-10,Listen for names and for details. General answers are often about how things should be.
pace,text,1-3,"Work goes at a steady pace with {person.first}. What is finished is finished. Sudden changes of direction are hard, and an early word about them helps more than a good reason later."
pace,text,4-7,The pace of {person.first} follows that of the others.
pace,text,8-10,"{person.first} is quick, and is already at the next thing while others look at the first. That carries a team along when it knows where it is going."
pace,ask,1-5,What do you need to do good work under time pressure?
pace,ask,6-10,What did you overlook lately because you were quick?
pace,listen,1-10,Listen for whether the pace is chosen or suffered.
voice,text,1-3,"{person.first} says little in larger groups. The thoughts are there, and they come when somebody asks for them by name."
voice,text,4-7,{person.first} speaks when there is something to say. In heated moments it may be left to others.
voice,text,8-10,"{person.first} says what others only think. That is worth a lot in a meeting, and worth even more if it leaves room for an answer."
voice,ask,1-5,How do people find out that you disagree?
voice,ask,6-10,"Whose mind did you change this year, and who changed yours?"
voice,listen,1-10,Listen for the other person in the story.
]==])
header{ html = [[<div style="font-size:14.67px;line-height:1.22;color:#222b36"><p style="margin:0;text-align:right;font-size:12px">Interview guide</p></div>]], y = 48 }
footer{ html = [[<div style="font-size:14.67px;line-height:1.22;color:#222b36"><p style="margin:0;font-size:12px">{{ payload.person.name }}, page {page}</p></div>]], y = 1059.88 }

text("**Interview guide**", { size = 34.67, color = "#7a1f3d", leading = 1.22 })
text("{{ payload.person.name }} for {{ payload.job }}, {{ payload.date }}", { before = -2.67 })
text([[This guide helps two people to lead a conversation of one hour. It chooses its questions by the answers that {{ payload.person.first }} gave. Ask what helps you, leave out the rest, and write down what was said and not what you think of it.]])
heading("The conversation", { size = 20, color = "#7a1f3d", leading = 1.22, before = 13.33 })
html([[<table style="border-collapse:collapse;width:627.4px;font-size:14.67px;line-height:1.22;color:#222b36;margin-left:-7.2px"><tr><td style="border:0.7px solid #000000;padding:0px 7.2px 0px 7.2px;background:#7A1F3D;vertical-align:top;width:33.33%"><p style="margin:2.7px 0 2.7px"><span style="font-weight:bold;color:#ffffff;">Minutes</span></p></td><td style="border:0.7px solid #000000;padding:0px 7.2px 0px 7.2px;background:#7A1F3D;vertical-align:top;width:33.33%"><p style="margin:2.7px 0 2.7px"><span style="font-weight:bold;color:#ffffff;">What</span></p></td><td style="border:0.7px solid #000000;padding:0px 7.2px 0px 7.2px;background:#7A1F3D;vertical-align:top;width:33.33%"><p style="margin:2.7px 0 2.7px"><span style="font-weight:bold;color:#ffffff;">Who</span></p></td></tr>{% for _, item in ipairs(each(payload.steps)) do %}<tr><td style="border:0.7px solid #000000;padding:0px 7.2px 0px 7.2px;vertical-align:top;width:33.33%"><p style="margin:2.7px 0 2.7px">{{ (item.minutes or payload.minutes) }}</p></td><td style="border:0.7px solid #000000;padding:0px 7.2px 0px 7.2px;vertical-align:top;width:33.33%"><p style="margin:2.7px 0 2.7px">{{ (item.what or payload.what) }}</p></td><td style="border:0.7px solid #000000;padding:0px 7.2px 0px 7.2px;vertical-align:top;width:33.33%"><p style="margin:2.7px 0 2.7px">{{ (item.who or payload.who) }}</p></td></tr>{% end %}</table>]], { before = -1.33 })
heading("What to ask", { size = 20, color = "#7a1f3d", leading = 1.22, before = 13.33 })
for _, item in ipairs(each(payload.scales)) do
  heading("{{ (item.name or payload.name) }}: {{ (item.score or payload.score) }} of 10", { level = 2, size = 16, leading = 1.22, before = 5.33 })
  text([[{{ say("library", with(item, { scale = (item.id or payload.id), part = "text", score = (item.score or payload.score) })) }}]], { before = -4 })
  text([[- {{ say("library", with(item, { scale = (item.id or payload.id), part = "ask", score = (item.score or payload.score) })) }}
- {{ say("library", with(item, { scale = (item.id or payload.id), part = "listen", score = (item.score or payload.score) })) }}]], { indent = 24 })
end
heading("Afterwards", { size = 20, color = "#7a1f3d", leading = 1.22, before = 13.33 })
text([[Compare your notes before you talk about a decision. Thank {{ payload.person.first }} within two days, whatever the answer is.]], { before = -1.33 })
