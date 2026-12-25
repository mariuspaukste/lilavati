-- An eleven-page motivation report in the classic assessment layout: a cover,
-- a summary, one ruled table for each driver, what matters little, and the
-- method. All words and scores come from the payload. A driver goes to the
-- section that its score belongs to, so other scores make another report.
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
    { id = "A1", name = "Clear goals", score = 10, line = "Wants a target to aim at, and one that asks a lot of her.", good = { "A hard target with a date brings out her best work", "Seeing that a goal was reached gives her new energy", "Enjoys teams that agree on what done means" }, bad = { "Weeks without a goal wear her down", "Easy work soon feels pointless" }, tips = { "Agree on one demanding goal for each quarter", "Let Ieva suggest how success will be measured", "Look at progress together every second week", "Mark the day when a hard goal is reached", "Watch that small duties don't suffer while she chases the big one" } },
    { id = "A2", name = "Being noticed", score = 10, line = "Works harder when others see and value what she does.", good = { "Thanks from people she respects mean a lot", "Feedback soon after the work keeps her going", "Likes to show results to a wider group" }, bad = { "Silence after a big effort is taken as criticism" }, tips = { "Ask which kind of praise she likes, in private or in front of the team", "Say what exactly was good and whom it helped", "Give it while the work is still fresh", "Pass on kind words from customers", "Don't praise everything, or it stops counting" } },
    { id = "B1", name = "Learning", score = 9, line = "Is drawn to work that teaches her something new.", good = { "New subjects and methods wake her curiosity", "A course that fits her work is a strong reward", "Learns with pleasure from people who know more" }, bad = { "Doing the same thing for years would make her leave", "A cancelled course is a real disappointment" }, tips = { "Plan together what she wants to know a year from now", "Pair her with someone who is a step ahead", "Leave time to try out what was learned", "Give a new kind of task before the old one is routine", "Let her teach the team what she picked up" } },
    { id = "A3", name = "Moving up", score = 9, line = "Wants to see where the next step leads.", good = { "A clear path to a larger role keeps her loyal", "Taking over from someone senior is an honor", "Prepares early for what comes next" }, bad = { "A role with no way forward weighs on her", "Promises that are put off cost trust" }, tips = { "Talk openly about roles that could come up", "Name the skills that the next step needs", "Let her stand in for a lead for a week", "Say honestly when nothing is free, and what else could grow", "Check twice a year whether the plan still fits" } },
    { id = "C1", name = "Having a say", score = 8, line = "Likes to steer, and to answer for what comes of it.", good = { "Leading a piece of work gives her energy", "Glad to be asked before things are decided", "Takes responsibility without being pushed" }, bad = { "Having no voice makes her step back" }, tips = { "Give her a part of the work to lead", "Ask for her view before the meeting, not after", "Agree on what she decides alone", "Explain decisions that went another way" } },
    { id = "D1", name = "Steady ground", score = 8, line = "Works best when job and surroundings feel safe.", good = { "A secure contract lets her think about the work", "Good tools and a calm room help more than most expect", "Values a team that stays together" }, bad = { "Rumors about changes distract her for days" }, tips = { "Tell her early about changes, also when little is known", "Say what will stay the same", "Fix small troubles at her desk quickly", "Keep agreed hours and places where you can" } },
    { id = "B2", name = "Variety", score = 7, line = "Prefers days that aren't all alike.", good = { "Switching between kinds of work keeps her fresh", "Unusual questions are welcome", "Likes to combine thinking and doing" }, bad = { "Long runs of routine tire her" }, tips = { "Mix one new task into each week of routine", "Share the dull parts fairly in the team", "Let her swap tasks with a colleague now and then", "Ask which parts of the job have gone stale" } },
    { id = "B3", name = "Own way of working", score = 7, line = "Likes to choose how the work gets done.", good = { "Freedom in method shows that she is trusted", "Finds better ways when nobody prescribes them", "Plans her own week well" }, bad = { "Being checked at every step takes the joy out of it" }, tips = { "Agree on the result and leave the way to her", "Fix a few dates to talk, and trust her in between", "Explain rules that can't be bent", "Offer help without taking over" } },
    { id = "A4", name = "Rivalry", score = 1, line = "Loses heart when colleagues are set against each other.", good = { "Work where all win together suits her", "Compares herself with her own last result" }, bad = { "League tables within the team put her off", "Bonuses for the first only feel unfair to her", "Avoids meetings where people try to outdo others" }, tips = { "Set goals for the team rather than ranks within it", "Compare results with last year, not with colleagues", "Keep contests short, playful and free to join", "Stop needling early", "Praise help given to others as much as results" } },
    { id = "A5", name = "Work without end", score = 1, line = "Is worn out by work that takes over private life.", good = { "Keeps good energy when evenings are free", "Plans well, so late work is seldom needed" }, bad = { "Regular overtime would soon cost her motivation", "Messages at night feel like pressure", "Resents plans that count on weekends" }, tips = { "Agree on hours when nobody expects an answer", "Plan peaks early and share them out", "Give time back after a busy spell", "Ask what can be dropped when something is added", "Keep to it yourself, because she will notice" } },
    { id = "A6", name = "Fear of mistakes", score = 3, line = "Isn't spurred on by the thought that things may go wrong.", good = { "Stays calm when much is at stake", "Learns from errors when they are discussed kindly" }, bad = { "Warnings and threats lower her effort", "Blame in front of others stays with her for long" }, tips = { "Talk about what can be won, not only what can be lost", "Go through mistakes one to one", "Say early when something is off course", "Show that you make mistakes too" } },
    { id = "B4", name = "Open rules", score = 3, line = "Finds it tiring when structure is missing.", good = { "Clear roles let her get going at once", "Likes to know how things are done here" }, bad = { "Loose plans and shifting duties cost her energy", "Gets impatient when nobody knows who decides" }, tips = { "Write down who does what", "Begin new work with a short plan", "Explain why a rule changed", "Give her the task of bringing order to something messy" } },
    { id = "D2", name = "Pay and extras", score = 2, line = "Money that seems unfair drags her down more than a bonus lifts her.", good = { "Fair and open pay lets her forget the subject", "Sees a rise as a sign of respect" }, bad = { "A bonus alone won't win her for a task", "Pay that lags behind colleagues' would sting" }, tips = { "Check once a year that her pay is fair", "Explain how pay is decided", "Link rewards to things she can influence", "Offer learning or time as well as money" } },
    { id = "D3", name = "Rank and titles", score = 2, line = "Outward signs of rank leave her cold, or worse.", good = { "Respects people for what they know", "Is at ease with everybody, whatever their title" }, bad = { "Status games in the office annoy her", "Privileges for a few spoil the mood" }, tips = { "Give a wider task rather than a grander title", "Keep perks the same for all where you can", "Let her deal directly with whoever knows the answer", "Don't use rank as an argument" } },
    { id = "A7", name = "Pace", score = 5, line = "How much someone likes to have a lot to do and little time for it." },
    { id = "C2", name = "Business sense", score = 6, line = "How much someone is moved by turnover, costs and profit." },
    { id = "C3", name = "Company of others", score = 5, line = "How much someone draws energy from working among people." },
    { id = "C4", name = "Own values", score = 4, line = "How much it matters to someone that work agrees with what they think is right." },
  },
}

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
  return html(RULED .. [[<table class="box">
<tr><td class="name" style="width:30%;background:]] .. (p.up and green or blue) .. [[">]] .. d.name .. [[</td><td colspan="2" class="mid">]] .. d.line .. [[</td></tr>
<tr><td colspan="2" class="head" style="width:50%">What helps</td><td class="head">What gets in the way</td></tr>
<tr><td colspan="2">]] .. list(d.good) .. [[</td><td>]] .. list(d.bad) .. [[</td></tr>
<tr><td colspan="3"><b style="font-size:12.5px;display:block;margin:2px 0 8px">]] .. (p.up and "How to give " .. who.short .. " more of it:" or "How to keep it from holding " .. who.short .. " back:") .. "</b>" .. list(d.tips) .. [[</td></tr>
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
  for i, r in ipairs(rest) do t[i] = '<tr><td class="mid" style="width:25%;height:32px"><b>' .. r.name .. '</b></td><td class="mid">' .. r.line .. "</td></tr>" end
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
