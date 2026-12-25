-- An eleven-page motivation report in the classic assessment layout: a cover,
-- a summary, one ruled table for each driver, what matters little, and the
-- method. The scores come from the payload, the words from a table of texts. A driver
-- goes to the section that its score belongs to, so other scores make another report.
-- Drivers, person, brand and texts were made up for this example.
local brand = setting("brand", "Northlight Talent", { label = "Your company", group = "Branding" })
local dark = setting("cover_color", "#23404a", { label = "Cover", group = "Branding" })
local sign = setting("accent", "#e08a2e", { label = "Accent", group = "Branding" })
local green = setting("motivates", "#1d6b57", { label = "Motivates", group = "Colors of the tables" })
local blue = setting("demotivates", "#4a3a78", { label = "Demotivates", group = "Colors of the tables" })
local method = setting("show_method", true, { label = "Page about the method", group = "Pages" })

page{ size = "Letter", margin = 51, gap = 14, title = "Motivation at work" }
theme{ accent = sign, color = "#111111", size = 12 }

sample{
  report = "Motivation at work",
  test = "Work Motives Survey",
  person = { title = "Ms.", name = "Ieva Sample", short = "Ieva", they = "she", them = "her", their = "her", date = "2026-11-16" },
  group = "Working adults, Baltic states, 2024",
  drivers = {
    { id = "A1", name = "Clear goals", score = 10 },
    { id = "A2", name = "Being noticed", score = 10 },
    { id = "B1", name = "Learning", score = 9 },
    { id = "A3", name = "Moving up", score = 9 },
    { id = "C1", name = "Having a say", score = 8 },
    { id = "D1", name = "Steady ground", score = 8 },
    { id = "B2", name = "Variety", score = 7 },
    { id = "B3", name = "Own way of working", score = 7 },
    { id = "A4", name = "Rivalry", score = 1 },
    { id = "A5", name = "Work without end", score = 1 },
    { id = "A6", name = "Fear of mistakes", score = 3 },
    { id = "B4", name = "Open rules", score = 3 },
    { id = "D2", name = "Pay and extras", score = 2 },
    { id = "D3", name = "Rank and titles", score = 2 },
    { id = "A7", name = "Pace", score = 5 },
    { id = "C2", name = "Business sense", score = 6 },
    { id = "C3", name = "Company of others", score = 5 },
    { id = "C4", name = "Own values", score = 4 },
  },
}

-- What is said about each driver, by score. Rows without a driver are for all
-- that have nothing of their own. Another language is another column.
texts("drivers", [==[
driver,part,score,en
Clear goals,line,7-10,"Wants a target to aim at, and one that asks a lot of her."
Clear goals,helps,7-10,A hard target with a date brings out her best work
Clear goals,helps,7-10,Seeing that a goal was reached gives her new energy
Clear goals,helps,7-10,Enjoys teams that agree on what done means
Clear goals,hinders,7-10,Weeks without a goal wear her down
Clear goals,hinders,7-10,Easy work soon feels pointless
Clear goals,tip,7-10,Agree on one demanding goal for each quarter
Clear goals,tip,7-10,Let {name} suggest how success will be measured
Clear goals,tip,7-10,Look at progress together every second week
Clear goals,tip,7-10,Mark the day when a hard goal is reached
Clear goals,tip,7-10,Watch that small duties don't suffer while she chases the big one
Being noticed,line,7-10,Works harder when others see and value what she does.
Being noticed,helps,7-10,Thanks from people she respects mean a lot
Being noticed,helps,7-10,Feedback soon after the work keeps her going
Being noticed,helps,7-10,Likes to show results to a wider group
Being noticed,hinders,7-10,Silence after a big effort is taken as criticism
Being noticed,tip,7-10,"Ask which kind of praise she likes, in private or in front of the team"
Being noticed,tip,7-10,Say what exactly was good and whom it helped
Being noticed,tip,7-10,Give it while the work is still fresh
Being noticed,tip,7-10,Pass on kind words from customers
Being noticed,tip,7-10,"Don't praise everything, or it stops counting"
Learning,line,7-10,Is drawn to work that teaches her something new.
Learning,helps,7-10,New subjects and methods wake her curiosity
Learning,helps,7-10,A course that fits her work is a strong reward
Learning,helps,7-10,Learns with pleasure from people who know more
Learning,hinders,7-10,Doing the same thing for years would make her leave
Learning,hinders,7-10,A cancelled course is a real disappointment
Learning,tip,7-10,Plan together what she wants to know a year from now
Learning,tip,7-10,Pair her with someone who is a step ahead
Learning,tip,7-10,Leave time to try out what was learned
Learning,tip,7-10,Give a new kind of task before the old one is routine
Learning,tip,7-10,Let her teach the team what she picked up
Moving up,line,7-10,Wants to see where the next step leads.
Moving up,helps,7-10,A clear path to a larger role keeps her loyal
Moving up,helps,7-10,Taking over from someone senior is an honor
Moving up,helps,7-10,Prepares early for what comes next
Moving up,hinders,7-10,A role with no way forward weighs on her
Moving up,hinders,7-10,Promises that are put off cost trust
Moving up,tip,7-10,Talk openly about roles that could come up
Moving up,tip,7-10,Name the skills that the next step needs
Moving up,tip,7-10,Let her stand in for a lead for a week
Moving up,tip,7-10,"Say honestly when nothing is free, and what else could grow"
Moving up,tip,7-10,Check twice a year whether the plan still fits
Having a say,line,7-10,"Likes to steer, and to answer for what comes of it."
Having a say,helps,7-10,Leading a piece of work gives her energy
Having a say,helps,7-10,Glad to be asked before things are decided
Having a say,helps,7-10,Takes responsibility without being pushed
Having a say,hinders,7-10,Having no voice makes her step back
Having a say,tip,7-10,Give her a part of the work to lead
Having a say,tip,7-10,"Ask for her view before the meeting, not after"
Having a say,tip,7-10,Agree on what she decides alone
Having a say,tip,7-10,Explain decisions that went another way
Steady ground,line,7-10,Works best when job and surroundings feel safe.
Steady ground,helps,7-10,A secure contract lets her think about the work
Steady ground,helps,7-10,Good tools and a calm room help more than most expect
Steady ground,helps,7-10,Values a team that stays together
Steady ground,hinders,7-10,Rumors about changes distract her for days
Steady ground,tip,7-10,"Tell her early about changes, also when little is known"
Steady ground,tip,7-10,Say what will stay the same
Steady ground,tip,7-10,Fix small troubles at her desk quickly
Steady ground,tip,7-10,Keep agreed hours and places where you can
Variety,line,7-10,Prefers days that aren't all alike.
Variety,helps,7-10,Switching between kinds of work keeps her fresh
Variety,helps,7-10,Unusual questions are welcome
Variety,helps,7-10,Likes to combine thinking and doing
Variety,hinders,7-10,Long runs of routine tire her
Variety,tip,7-10,Mix one new task into each week of routine
Variety,tip,7-10,Share the dull parts fairly in the team
Variety,tip,7-10,Let her swap tasks with a colleague now and then
Variety,tip,7-10,Ask which parts of the job have gone stale
Own way of working,line,7-10,Likes to choose how the work gets done.
Own way of working,helps,7-10,Freedom in method shows that she is trusted
Own way of working,helps,7-10,Finds better ways when nobody prescribes them
Own way of working,helps,7-10,Plans her own week well
Own way of working,hinders,7-10,Being checked at every step takes the joy out of it
Own way of working,tip,7-10,Agree on the result and leave the way to her
Own way of working,tip,7-10,"Fix a few dates to talk, and trust her in between"
Own way of working,tip,7-10,Explain rules that can't be bent
Own way of working,tip,7-10,Offer help without taking over
Rivalry,line,1-3,Loses heart when colleagues are set against each other.
Rivalry,helps,1-3,Work where all win together suits her
Rivalry,helps,1-3,Compares herself with her own last result
Rivalry,hinders,1-3,League tables within the team put her off
Rivalry,hinders,1-3,Bonuses for the first only feel unfair to her
Rivalry,hinders,1-3,Avoids meetings where people try to outdo others
Rivalry,tip,1-3,Set goals for the team rather than ranks within it
Rivalry,tip,1-3,"Compare results with last year, not with colleagues"
Rivalry,tip,1-3,"Keep contests short, playful and free to join"
Rivalry,tip,1-3,Stop needling early
Rivalry,tip,1-3,Praise help given to others as much as results
Work without end,line,1-3,Is worn out by work that takes over private life.
Work without end,helps,1-3,Keeps good energy when evenings are free
Work without end,helps,1-3,"Plans well, so late work is seldom needed"
Work without end,hinders,1-3,Regular overtime would soon cost her motivation
Work without end,hinders,1-3,Messages at night feel like pressure
Work without end,hinders,1-3,Resents plans that count on weekends
Work without end,tip,1-3,Agree on hours when nobody expects an answer
Work without end,tip,1-3,Plan peaks early and share them out
Work without end,tip,1-3,Give time back after a busy spell
Work without end,tip,1-3,Ask what can be dropped when something is added
Work without end,tip,1-3,"Keep to it yourself, because she will notice"
Fear of mistakes,line,1-3,Isn't spurred on by the thought that things may go wrong.
Fear of mistakes,helps,1-3,Stays calm when much is at stake
Fear of mistakes,helps,1-3,Learns from errors when they are discussed kindly
Fear of mistakes,hinders,1-3,Warnings and threats lower her effort
Fear of mistakes,hinders,1-3,Blame in front of others stays with her for long
Fear of mistakes,tip,1-3,"Talk about what can be won, not only what can be lost"
Fear of mistakes,tip,1-3,Go through mistakes one to one
Fear of mistakes,tip,1-3,Say early when something is off course
Fear of mistakes,tip,1-3,Show that you make mistakes too
Open rules,line,1-3,Finds it tiring when structure is missing.
Open rules,helps,1-3,Clear roles let her get going at once
Open rules,helps,1-3,Likes to know how things are done here
Open rules,hinders,1-3,Loose plans and shifting duties cost her energy
Open rules,hinders,1-3,Gets impatient when nobody knows who decides
Open rules,tip,1-3,Write down who does what
Open rules,tip,1-3,Begin new work with a short plan
Open rules,tip,1-3,Explain why a rule changed
Open rules,tip,1-3,Give her the task of bringing order to something messy
Pay and extras,line,1-3,Money that seems unfair drags her down more than a bonus lifts her.
Pay and extras,helps,1-3,Fair and open pay lets her forget the subject
Pay and extras,helps,1-3,Sees a rise as a sign of respect
Pay and extras,hinders,1-3,A bonus alone won't win her for a task
Pay and extras,hinders,1-3,Pay that lags behind colleagues' would sting
Pay and extras,tip,1-3,Check once a year that her pay is fair
Pay and extras,tip,1-3,Explain how pay is decided
Pay and extras,tip,1-3,Link rewards to things she can influence
Pay and extras,tip,1-3,Offer learning or time as well as money
Rank and titles,line,1-3,"Outward signs of rank leave her cold, or worse."
Rank and titles,helps,1-3,Respects people for what they know
Rank and titles,helps,1-3,"Is at ease with everybody, whatever their title"
Rank and titles,hinders,1-3,Status games in the office annoy her
Rank and titles,hinders,1-3,Privileges for a few spoil the mood
Rank and titles,tip,1-3,Give a wider task rather than a grander title
Rank and titles,tip,1-3,Keep perks the same for all where you can
Rank and titles,tip,1-3,Let her deal directly with whoever knows the answer
Rank and titles,tip,1-3,Don't use rank as an argument
Pace,about,,How much someone likes to have a lot to do and little time for it.
Business sense,about,,"How much someone is moved by turnover, costs and profit."
Company of others,about,,How much someone draws energy from working among people.
Own values,about,,How much it matters to someone that work agrees with what they think is right.
,line,7-10,Gets energy from it.
,line,1-3,It costs {name} energy.
,helps,7-10,Work that offers plenty of it
,helps,1-3,Work that asks little of it
,hinders,7-10,Long stretches without it
,hinders,1-3,Days that are full of it
,tip,7-10,Ask {name} where the job could hold more of it
,tip,7-10,Come back to the question in three months
,tip,1-3,Ask {name} which part of the job brings it
,tip,1-3,See whether someone else would like to take that part
,about,,How much it matters to someone.
]==])

local who, report = payload.person, payload.report
local date = datefmt(who.date, "MMMM D, YYYY")
local BANDS = {
  { name = "Highly motivating", verb = "highly motivate", from = 9, to = 10, up = true },
  { name = "Moderately motivating", verb = "moderately motivate", from = 7, to = 8, up = true },
  { name = "Highly demotivating", verb = "highly demotivate", from = 1, to = 1 },
  { name = "Moderately demotivating", verb = "moderately demotivate", from = 2, to = 3 },
}
local all = rows(payload.drivers)
local function within(from, to, down) return sortby(where(all, function(r) return r.score >= from and r.score <= to end), "score", not down) end

-- What all pages but the cover share.
local RULED = [[<style>
table { border-collapse: collapse; width: 100%; font-size: 11.5px; line-height: 1.25 }
td { border: 2px solid #111; padding: 7px 8px; vertical-align: top }
table.box { border: 3px solid #111 }
ul { margin: 0; padding-left: 28px } li { padding-left: 4px; margin-bottom: 5px }
.name { color: #fff; font-weight: bold; font-size: 14px; vertical-align: middle; height: 32px }
.head { font-weight: bold; font-size: 12.5px; padding: 12px 8px }
.mid { vertical-align: middle }
</style>]]

component("Title", { text = "" }, function(p)
  return html([[<div style="display:flex;align-items:center;gap:14px;font-weight:bold;font-size:17px"><svg width="15" height="22" viewBox="0 0 15 22"><path d="M2 2h7v18H2z" fill="{{ setting.accent }}"/><path d="M11 2h2v18h-2z" fill="{{ setting.cover_color }}"/></svg>]] .. p.text .. "</div>", { stick = true })
end)

local function list(items)
  local out = {}
  for i, s in ipairs(items or {}) do out[i] = "<li>" .. s .. "</li>" end
  return "<ul>" .. table.concat(out) .. "</ul>"
end
-- One driver: its name and line, two columns, and tips.
component("Driver", { of = {}, up = true }, function(p)
  local d = p.of
  local function told(part) return { driver = d.name, part = part, score = d.score, name = who.short } end
  return html(RULED .. [[<table class="box">
<tr><td class="name" style="width:30%;background:]] .. (p.up and green or blue) .. [[">]] .. d.name .. [[</td><td colspan="2" class="mid">]] .. say("drivers", told("line")) .. [[</td></tr>
<tr><td colspan="2" class="head" style="width:50%">What helps</td><td class="head">What gets in the way</td></tr>
<tr><td colspan="2">]] .. list(says("drivers", told("helps"))) .. [[</td><td>]] .. list(says("drivers", told("hinders"))) .. [[</td></tr>
<tr><td colspan="3"><b style="font-size:12.5px;display:block;margin:2px 0 8px">]] .. (p.up and "How to give " .. who.short .. " more of it:" or "How to keep it from holding " .. who.short .. " back:") .. "</b>" .. list(says("drivers", told("tip"))) .. [[</td></tr>
</table>]], { w = 672, keep = true, after = 26 })
end)

-- 1. The cover
box{ x = 0, y = 328, w = 700, h = 210, color = dark }
box{ x = 700, y = 328, w = 58, h = 210, color = sign }
box{ x = 758, y = 328, w = 58, h = 210, color = sign, opacity = 0.45 }
text(brand, { x = 57, y = 70, w = 500, size = 26, bold = true, color = dark })
text("People do their best where work suits them", { x = 57, y = 106, w = 500, size = 13, color = "#5d6b70" })
text(payload.test, { x = 65, y = 368, w = 600, size = 34, bold = true, color = "#ffffff" })
text(report, { x = 65, y = 440, w = 600, size = 34, bold = true, color = "#ffffff" })
text("**Name**\n" .. who.title .. " " .. who.name, { x = 96, y = 646, w = 500, size = 17, color = "#4c5a60" })
text("**Date**\n" .. date, { x = 96, y = 762, w = 500, size = 17, color = "#4c5a60" })
note(brand, { x = 36, y = 1012, w = 300 })
newpage()

footer{ html = [[<div style="display:flex;justify-content:space-between;font-size:10.5px;line-height:1.3"><span style="width:180px">]] .. date .. [[</span><span style="text-align:center"><b>]] .. report .. "&nbsp;&nbsp;&nbsp;" .. who.title .. " " .. who.name .. "</b><br>© " .. brand .. [[. Sample with invented data.</span><span style="width:180px;text-align:right">{page} of {pages}</span></div>]], from = 2, y = 1010 }

-- 2. Introduction and summary
Title{ text = report }
text("**Introduction**")
text("This report shows what is likely to raise or lower " .. who.short .. "'s energy for work.")
text("It begins with a summary. The pages after it look at each driver in turn: what helps, what gets in the way, and what a manager can do about it.")
text("It rests on " .. who.short .. "'s own answers to the " .. payload.test .. ", so it is as accurate as " .. who.their .. " answers were open and " .. who.their .. " view of " .. who.them .. "self is clear.")
text("Keep it confidential, and use it for two years at most. After a big change at work or at home, " .. who.they .. " should answer the questions again.")
text("**Summary**", { before = 18 })
text("The strongest come first. A talk about the top row usually gives the most for the time it takes.")
text("Check with " .. who.short .. " whether " .. who.they .. " sees it the same way, and what it means for the work " .. who.they .. " does now.")
local function summary(b)
  local names = {}
  for i, r in ipairs(within(b.from, b.to, not b.up)) do names[i] = r.name end
  return html([[<div style="border:2px solid #111;font-size:11.5px"><div style="background:]] .. (b.up and green or blue) .. [[;color:#fff;font-weight:bold;font-size:12px;padding:1px 8px;border-bottom:1px solid #111">]] .. b.name .. [[</div><div style="padding:14px 8px;min-height:52px;line-height:1.15">]] .. (#names > 0 and table.concat(names, "<br>") or "None") .. "</div></div>", { w = 268 })
end
column{ row{ summary(BANDS[1]), summary(BANDS[3]), gap = 66 }, row{ summary(BANDS[2]), summary(BANDS[4]), gap = 66 }, gap = 18, pad = { 6, 0, 0, 33 } }

-- 3 to 9. A section for each band, two drivers a page
for _, b in ipairs(BANDS) do
  for i, r in ipairs(within(b.from, b.to, not b.up)) do
    if i % 2 == 1 then
      newpage()
      Title{ text = b.name }
      html("<b style='font-size:12.5px'>" .. (i == 1 and "These are likely to <u>" or "These are also likely to <u>") .. b.verb .. "</u> " .. who.short .. ":</b>", { stick = true })
    end
    Driver{ of = r, up = b.up == true }
  end
end

-- 10. What matters little
local rest = within(4, 6)
if #rest > 0 then
  newpage()
  Title{ text = "Little or no effect" }
  text("**These are likely to matter little for " .. who.short .. "'s motivation:**", { size = 12.5, after = 16 })
  local t = {}
  for i, r in ipairs(rest) do t[i] = '<tr><td class="mid" style="width:25%;height:32px"><b>' .. r.name .. '</b></td><td class="mid">' .. say("drivers", { driver = r.name, part = "about" }) .. "</td></tr>" end
  html(RULED .. '<table class="box">' .. table.concat(t) .. "</table>", { w = 672 })
end

-- 11. The method
if method then
  newpage()
  local GRAY = "background:#cfd3d4;font-weight:bold"
  text("**HOW THIS WAS MEASURED**", { size = 16 })
  text("The report about " .. who.title .. " " .. who.name .. " uses these sources:")
  html(RULED .. [[<table style="font-size:12px;width:616px"><tr><td style="width:50%;]] .. GRAY .. [[">Questionnaire</td><td style="]] .. GRAY .. [[">Compared with</td></tr><tr><td>]] .. payload.test .. "</td><td>" .. payload.group .. "</td></tr></table>", { w = 616 })
  text("**ABOUT THE PERSON**", { size = 16, before = 20 })
  local scores = {}
  for i, r in ipairs(sortby(all, "id")) do scores[i] = r.id .. " = " .. r.score end
  html(RULED .. [[<table style="font-size:12px;width:616px"><tr><td style="width:122px;]] .. GRAY .. [[">Name</td><td>]] .. who.title .. " " .. who.name .. [[</td></tr><tr><td class="mid" style="]] .. GRAY .. [[">Scores, 1 to 10</td><td>]] .. table.concat(scores, ", ") .. [[</td></tr><tr><td style="]] .. GRAY .. [[">Report</td><td>]] .. report .. " <sup>1.0</sup></td></tr></table>", { w = 616 })
  text("**ABOUT THIS REPORT**", { size = 16, before = 20 })
  text("A program wrote this report from the answers to a questionnaire. People who use it should know how such questionnaires work and where their limits are.")
  text("The answers are one person's view of themselves on one day. Weigh them together with what you know from working with that person, and never decide about somebody on this report alone.")
  text("The report can be changed after it was made. If in doubt, ask for the original.")
  text("Person, company, survey and scores in this sample are invented.", { before = 20 })
end
