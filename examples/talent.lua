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
    { name = "Setting direction", area = "Leading", score = 7, wanted = 7, text = "Turns a goal into steps that others can follow.", grow = "Write down the three goals of the quarter and check each week what serves them.", ask = "Tell me about a time when your team lost sight of the goal. What did you do?" },
    { name = "Listening", area = "Working with others", score = 9, wanted = 7, text = "Hears what is behind the words and checks that it was understood.", grow = "Sum up what you heard before you answer.", ask = "When did listening change your mind?" },
    { name = "Deciding", area = "Leading", score = 4, wanted = 7, text = "Weighs the options and picks one in time.", grow = "Set a day for each open decision and name who may stop it.", hear = "what was known, what was not, and why waiting was worse", ask = "Describe a decision you made with half of the facts. How did you go about it?",
      steps = { "Write down every open decision, with a day and one person who may stop it.", "Decide two small things a week on the same day they come up, and note what it cost.", "Look back at ten decisions with your manager: which waited too long?" } },
    { name = "Handling pressure", area = "Getting things done", score = 6, wanted = 6, text = "Stays calm and keeps the order of things when much happens at once.", grow = "Agree with the team on what can wait.", hear = "a choice made on purpose, and who was told", ask = "What was your busiest week this year, and what did you leave undone?",
      steps = { "Agree with the team on what can wait when two things burn at once.", "Plan one hour a day that nobody may book.", "Let someone else run a busy week, and watch." } },
    { name = "Developing people", area = "Leading", score = 8, wanted = 8, text = "Gives work that stretches people and talks with them about it.", grow = "Plan one talk a month about growth only.", ask = "Whom did you help to grow, and how can one see it?" },
    { name = "Working with numbers", area = "Getting things done", score = 3, wanted = 5, text = "Finds what matters in figures and explains it simply.", grow = "Take over the monthly report for a quarter, with someone to ask.", hear = "one figure, and what happens when it is bad", ask = "Which figure do you look at first in the morning, and why?",
      steps = { "Pick one figure that shows how the team is doing, and look at it every Monday.", "Take over the monthly report, with someone to ask.", "Explain the figures to the team without slides." } },
    { name = "Winning people over", area = "Working with others", score = 6, wanted = 6, text = "Builds a case that fits those who listen.", grow = "Before a talk, write down what the other side gains.", hear = "what the other side wanted, not only what was said", ask = "When did you fail to convince someone? What would you do now?" },
    { name = "Keeping agreements", area = "Getting things done", score = 8, wanted = 7, text = "Does what was promised, or says early that it won't work.", grow = "Promise less, and give a day.", ask = "When did you last break a promise at work?" },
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
contents("In this report")

newpage()
heading("Skills and what the role asks for", { level = 2 })
note("The dot is " .. first .. ", the line is what the role asks for, and the darker band is where most people are.")
local bars = {}
for i, s in ipairs(sortby(p.skills, "score", true)) do bars[i] = { name = s.name, note = word(s.score), value = s.score, target = s.wanted, color = s.score >= 8 and good or s.score <= 4 and weak or nil } end
scales{ rows = bars, norm = { p.norm.from, p.norm.to } }

heading("The skills by area", { level = 2 })
local by_area = {}
for _, g in ipairs(grouped(p.skills, "area")) do
  for _, s in ipairs(sortby(g.items, "score", true)) do
    by_area[#by_area + 1] = { area = g.name, skill = s.name, means = s.text, score = s.score, asks = s.wanted }
  end
end
data("by_area", by_area)
table{ "by_area", cols = { "area", "skill", "means", "score", "asks" }, heads = { "Area", "Skill", "What it means", first, "The role" }, groups = { "", "", "", { "Score, 1 to 10", 2 } }, merge = "area", borders = true, cell = [[
  if col == "score" then return { bold = true, color = row.score < row.asks and "#c26a2d" or row.score >= 8 and "#2a8c6a" or nil } end
  if col == "area" or col == "skill" then return { bold = true } end ]] }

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

-- Steps for the skills that need them most, one row for each step.
local plan = {}
for _, s in ipairs(bottom(rest, least_n, "score")) do
  for i, step in ipairs(s.steps or { s.grow }) do plan[#plan + 1] = { skill = s.name, by = ({ "This month", "In three months", "In half a year" })[i] or "Later", step = step, done = "" } end
end
if #plan > 0 then
  heading("A plan for half a year")
  note("To fill in together with " .. first .. "'s manager. Cross out what doesn't fit.")
  data("plan", plan)
  table{ "plan", heads = { "Skill", "When", "Step", "Done on" }, merge = "skill", borders = true, cell = [[ if col == "skill" then return { bold = true } end ]] }
end

if questions then
  heading("Questions for the interview", { newpage = true })
  note("Ask everyone the same questions. Write down what you hear before you give a score.")
  local sheet = {}
  for i, s in ipairs(bottom(p.skills, 4, "score")) do
    sheet[#sheet + 1] = { n = i .. ".", what = s.ask, side = s.name, score = "" }
    sheet[#sheet + 1] = { n = i .. ".", what = s.hear and "Listen for " .. s.hear .. "." or "", side = s.name, score = "" }
    sheet[#sheet + 1] = { n = i .. ".", what = "\n\n\n", side = s.name, score = "" }
  end
  data("sheet", sheet)
  table{ "sheet", heads = { " ", "Question, and what you hear", "Skill", "Score 1 to 5" }, merge = { "n", "side", "score" }, borders = true,
    cell = [[ if col == "what" and value:match("^Listen") then return { color = "#667085" } end
      if col == "what" and value:match("%?") then return { bold = true } end ]] }
end
footer(company .. " · " .. p.person.name .. " · confidential · {page} / {pages}. An example with an invented person.")
