-- An assessment report. A program sends the scores of one person. The person,
-- the model of skills and every figure are made up.
local color = setting("color", "#0b5c7a", { label = "Brand color", group = "Branding" })
local company = setting("company", "Kryptis Assessments", { label = "Company", group = "Branding" })
local logo = setting("logo", "", { label = "Logo", type = "image", group = "Branding" })
local best_n = setting("best", 3, { label = "How many strengths to show", group = "Content" })
local least_n = setting("least", 3, { label = "How many areas to develop", group = "Content" })
local questions = setting("questions", true, { label = "Show interview questions", group = "Content" })

local p = sample{
  person = { name = "Ieva Pavyzdė", role = "Team lead, customer care", date = "2026-12-18" },
  norm = { group = "1210 team leads", from = 4, to = 7 },
  fit = 78,
  ability = { { name = "Verbal reasoning", percentile = 72 }, { name = "Numerical reasoning", percentile = 41 }, { name = "Logical reasoning", percentile = 88 } },
  skills = {
    { name = "Setting direction", score = 7, wanted = 7, text = "Turns a goal into steps that others can follow.", grow = "Write down the three goals of the quarter and check each week what serves them.", ask = "Tell me about a time when your team lost sight of the goal. What did you do?" },
    { name = "Listening", score = 9, wanted = 7, text = "Hears what is behind the words and checks that it was understood.", grow = "Sum up what you heard before you answer.", ask = "When did listening change your mind?" },
    { name = "Deciding", score = 4, wanted = 7, text = "Weighs the options and picks one in time.", grow = "Set a day for each open decision and name who may stop it.", ask = "Describe a decision you made with half of the facts. How did you go about it?" },
    { name = "Handling pressure", score = 6, wanted = 6, text = "Stays calm and keeps the order of things when much happens at once.", grow = "Agree with the team on what can wait.", ask = "What was your busiest week this year, and what did you leave undone?" },
    { name = "Developing people", score = 8, wanted = 8, text = "Gives work that stretches people and talks with them about it.", grow = "Plan one talk a month about growth only.", ask = "Whom did you help to grow, and how can one see it?" },
    { name = "Working with numbers", score = 3, wanted = 5, text = "Finds what matters in figures and explains it simply.", grow = "Take over the monthly report for a quarter, with someone to ask.", ask = "Which figure do you look at first in the morning, and why?" },
    { name = "Winning people over", score = 6, wanted = 6, text = "Builds a case that fits those who listen.", grow = "Before a talk, write down what the other side gains.", ask = "When did you fail to convince someone? What would you do now?" },
    { name = "Keeping agreements", score = 8, wanted = 7, text = "Does what was promised, or says early that it won't work.", grow = "Promise less, and give a day.", ask = "When did you last break a promise at work?" },
  },
  style = {
    { left = "Reserved", right = "Outgoing", value = 6 }, { left = "Goes by feeling", right = "Goes by facts", value = 4 }, { left = "Likes the known", right = "Looks for the new", value = 7 },
    { left = "One thing at a time", right = "Many things at once", value = 8 }, { left = "Leads from behind", right = "Leads from the front", value = 5 },
  },
}

page{ size = "A4", title = p.person.name .. ", assessment", lang = "payload.language or en", margin = 60 }
theme{ accent = color }
local first = p.person.name:match("^%S+")
local good, weak = "#2a8c6a", "#c26a2d"
-- What is furthest below what the role asks for.
local gap
for _, s in ipairs(p.skills) do if s.score < s.wanted and (not gap or s.wanted - s.score > gap.wanted - gap.score) then gap = s end end
local function word(score) return score >= 8 and "a clear strength" or score >= 5 and "in line with others" or "to develop" end

-- Cover
row{ logo ~= "" and image(logo, { h = 40, w = 150 }) or text(company, { bold = true, color = color, size = 16 }), note(datefmt(p.person.date), { align = "right" }) }
space(26)
heading(p.person.name, { size = 38 })
text(p.person.role, { size = 18, color = "#667085" })
space(10)
row{
  card{ gauge{ p.fit, unit = " %", bands = { { to = 40, label = "Little in common" }, { to = 70, label = "Partly fits the role" }, { to = 100, label = "Fits the role well" } } }, pad = 18 },
  column{
    heading("In short", { size = 18, level = 2 }),
    text(first .. " is strongest in **" .. top(p.skills, 1, "score")[1].name:lower() .. "**. " .. (gap and "The role asks for more in **" .. gap.name:lower() .. "**: " .. gap.wanted .. ", and " .. first .. " has " .. gap.score .. "." or "Nothing the role asks for is missing.")),
    note("Compared with " .. p.norm.group .. ". Scores run from 1 to 10, and most people get " .. p.norm.from .. " to " .. p.norm.to .. "."),
  },
  widths = { 2, 3 },
}
heading("Reasoning")
local tests = {}
for i, a in ipairs(p.ability) do tests[i] = column{ bell(a.percentile, { h = 90 }), text("**" .. a.name .. "**", { align = "center" }), note("Better than " .. a.percentile .. " of 100", { align = "center" }), gap = 2 } end
row(tests)

newpage()
heading("Skills and what the role asks for", { level = 2 })
note("The dot is " .. first .. ", the line is what the role asks for, and the darker band is where most people are.")
local bars = {}
for i, s in ipairs(sortby(p.skills, "score", true)) do bars[i] = { name = s.name, note = word(s.score), value = s.score, target = s.wanted, color = s.score >= 8 and good or s.score <= 4 and weak or nil } end
scales{ rows = bars, norm = { p.norm.from, p.norm.to } }

heading("Way of working")
note("There is no better side here. The poles say what comes naturally.")
scales{ rows = p.style, norm = { 4, 7 } }

local strong = top(p.skills, best_n, "score")
heading("What " .. first .. " can build on")
for _, s in ipairs(strong) do
  card{ row{ text("**" .. s.name .. "**\n" .. s.text), text("**" .. s.score .. "**", { align = "right", size = 22, color = good }), widths = { 8, 1 } }, fill = "#eef7f3", pad = 12 }
end
heading("Where to grow")
local rest = without(p.skills, strong)
for _, s in ipairs(bottom(rest, least_n, "score")) do
  card{ row{ text("**" .. s.name .. "**\n" .. s.grow), text("**" .. s.score .. "**", { align = "right", size = 22, color = weak }), widths = { 8, 1 } }, fill = "#fbf2ea", pad = 12 }
end
if questions then
  heading("Questions for the interview")
  for i, s in ipairs(bottom(p.skills, 4, "score")) do text(i .. ". " .. s.ask .. "\n[" .. s.name .. "]{#667085}") end
end
footer(company .. " · " .. p.person.name .. " · confidential · {page} / {pages}. An example with an invented person.")
