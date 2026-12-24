-- A shortlist for one role. Whoever hires moves the sliders to say what
-- matters, and the ranking follows. People, skills and scores are made up.
local color = setting("color", "#1f6f6b", { label = "Brand color", group = "Branding" })
local company = setting("company", "Kryptis Assessments", { label = "Company", group = "Branding" })
local floor_at = setting("floor", 4, { label = "Lowest score that is fine", group = "Rules" })
local seats = setting("invite", 3, { label = "How many to invite", group = "Rules" })

local p = sample{
  role = "Head of customer care",
  norm = "1210 team leads",
  skills = { "Setting direction", "Deciding", "Developing people", "Working with numbers", "Winning people over" },
  start = { 3, 2, 3, 1, 2 },
  people = {
    { name = "Ieva Pavyzdė",   scores = { 7, 4, 8, 3, 6 } },
    { name = "Tomas Bandys",   scores = { 5, 8, 5, 7, 6 } },
    { name = "Rūta Mėginė",    scores = { 8, 7, 6, 5, 9 } },
    { name = "Jonas Modelis",  scores = { 6, 6, 9, 4, 5 } },
    { name = "Agnė Spėtytė",   scores = { 9, 5, 7, 6, 4 } },
    { name = "Karolis Tariamas", scores = { 4, 9, 3, 8, 7 } },
  },
}
page{ size = "screen", title = "Shortlist: " .. p.role, margin = 40, flow = "taller", gap = 16 }
theme{ accent = color }

-- What each skill counts for, from the sliders.
local weight, all = {}, 0
for i in ipairs(p.skills) do weight[i] = tonumber(input["w" .. i]) or p.start[i] or 1 all = all + weight[i] end
local people, cells = {}, {}
for _, one in ipairs(p.people) do
  local total, low = 0, {}
  for i, skill in ipairs(p.skills) do
    local s = one.scores[i]
    total = total + s * weight[i]
    cells[#cells + 1] = { person = one.name, skill = skill, score = s }
    if s < floor_at and weight[i] > 0 then low[#low + 1] = skill:lower() end
  end
  people[#people + 1] = { name = one.name, fit = all > 0 and total / all * 10 or 0, low = table.concat(low, ", "), scores = one.scores }
end
people = sortby(people, "fit", true)
local place = {}
for i, one in ipairs(people) do place[one.name] = i end
data("ranking", (function() local o = {} for i, one in ipairs(people) do o[i] = { place = i, name = one.name, fit = one.fit, low = one.low } end return o end)())
data("cells", sortby(cells, function(c) return place[c.person] end))

row{
  column{ note(company, { color = color, bold = true }), heading(p.role, { size = 28 }), note("Six people took the same tests. Scores run from 1 to 10 and are compared with " .. p.norm .. "."), gap = 2 },
  column{ note("Best match right now", { align = "right" }), text("**" .. people[1].name .. "**", { size = 20, align = "right", color = color }), gap = 2 },
  widths = { 3, 2 },
}
row{
  card{
    heading("What matters in this role", { size = 15 }),
    note("0 leaves a skill out."),
    (function() local c = { gap = 8 } for i, skill in ipairs(p.skills) do c[i] = input{ name = "w" .. i, label = skill, min = 0, max = 5, value = p.start[i] } end return column(c) end)(),
  },
  column{
    heading("Ranking", { size = 15 }),
    table{ "ranking", heads = { "#", "Name", "Match", "To look into" }, cell = [[
      local first = row.place <= setting.invite
      if col == "fit" then return { text = fmt(value, 0) .. " %", bar = value / 100, bold = first } end
      if col == "low" then return value ~= "" and { text = "Low: " .. value, color = "#b8432e" } or { text = "Nothing stands out", color = "#667085" } end
      if col == "place" then return { text = tostring(value), color = first and setting.color or "#667085", bold = first } end
      return { text = value, bold = first }
    ]] },
    note("Bold: the " .. seats .. " to invite. The match is the weighted average of the scores."),
  },
  widths = { 2, 5 },
}
heading("Score by score", { size = 17 })
heatmap{ "cells", x = "skill", y = "person", value = "score", min = 1, max = 10, digits = 0 }

heading("The first " .. math.min(seats, #people) .. " side by side", { size = 17 })
local side = {}
for i = 1, math.min(seats, #people) do
  local one, best, least = people[i], 1, 1
  for k, s in ipairs(one.scores) do if s > one.scores[best] then best = k end if s < one.scores[least] then least = k end end
  side[i] = card{
    text("**" .. i .. ". " .. one.name .. "**", { size = 16 }),
    gauge{ one.fit, unit = " %", h = 120 },
    text("Strongest in **" .. p.skills[best]:lower() .. "** (" .. one.scores[best] .. ")."),
    text("Ask about **" .. p.skills[least]:lower() .. "** (" .. one.scores[least] .. ")."),
  }
end
if #side > 0 then row(side) end
note("A ranking supports a decision and doesn't make it. An example with invented people.")
