-- What a round of assessments says about a whole department. The scores are
-- made by the script itself, so nobody real is in here.
local color = setting("color", "#0b5c7a", { label = "Brand color", group = "Branding" })
local company = setting("company", "Kryptis Assessments", { label = "Company", group = "Branding" })
local pass = setting("pass", 60, { label = "Score to pass", group = "Rules" })

page{ size = "screen", title = "Assessment insights", margin = 40, flow = "taller", gap = 16 }
theme{ accent = color, colors = { color, "#e08a3c", "#5aa58c", "#8a6fc0" } }

local names = { "Rasa", "Tomas", "Ieva", "Jonas", "Lina", "Marius", "Agnė", "Darius", "Eglė", "Paulius", "Rūta", "Simas", "Ugnė", "Vytas", "Milda", "Karolis", "Gabija", "Lukas", "Austėja", "Matas" }
local teams = { "Sales", "Care", "Finance", "Product" }
local skills = { "Listening", "Deciding", "Numbers", "Planning", "Teamwork", "Pressure" }
local people, scores = {}, {}
for i, n in ipairs(names) do
  local all = 0
  for k, s in ipairs(skills) do
    local v = 35 + (i * 37 + k * k * 23 + i * k * 11) % 58
    all = all + v
    scores[#scores + 1] = { person = n, team = teams[i % 4 + 1], skill = s, score = v }
  end
  people[i] = { name = n, team = teams[i % 4 + 1], score = math.floor(all / #skills), performance = 20 + (i * 47) % 75, potential = 18 + (i * 61 + 13) % 78 }
end
local team = input.team or "All"
local function mine(r) return team == "All" or r.team == team end
data("people", where(people, mine))
data("scores", where(scores, mine))
local passed = where(rows(data.people), function(r) return r.score >= pass end)

row{
  column{ note(company, { color = color, bold = true }), heading("Assessment insights", { size = 28 }), gap = 2 },
  input{ name = "team", label = "Department", options = { "All", "Sales", "Care", "Finance", "Product" } },
  widths = { 4, 1 },
}
row{
  kpi("People assessed", #data.people.name),
  kpi("Average score", fmt(avg(data.people.score), 1), "of 100"),
  kpi("Reached " .. pass, #passed, fmt(#passed / #data.people.name * 100, 0) .. " % of them"),
  kpi("Ready for more", #where(rows(data.people), function(r) return r.performance > 66 and r.potential > 66 end), "top right in the grid"),
}
row{
  column{ heading("Performance and potential", { size = 17 }), grid{ "people", x = "performance", y = "potential", xname = "Performance now", yname = "Potential", h = 360,
    names = { "Find the reason", "Steady", "Expert", "Support", "Core", "Strong", "New in the role", "Growing", "Ready for more" } } },
  column{ heading("How scores are spread", { size = 17 }), spread{ "people", x = "score", bins = 8, min = 40, max = 80, mark = pass, name = "Pass", h = 150 },
    heading("From invitation to offer", { size = 17 }), funnel{ { "Invited", 260 }, { "Finished the tests", 184 }, { "Interviewed", 41 }, { "Offered", 9 } } },
}
heading("Who is good at what")
note("Average scores. The darker, the stronger. Tap a name of a department above to look closer.")
heatmap{ "scores", x = "skill", y = team == "All" and "team" or "person", value = "score", min = 35, max = 92, digits = 0 }
row{
  chart{ "scores", x = "skill", y = "score", by = "team", agg = "avg", type = "radar", title = "Departments side by side", h = 320 },
  chart{ "scores", x = "skill", y = "score", agg = "avg", type = "hbar", sort = "value", goal = pass, title = "Skills, best first", h = 320 },
}
note("An example. People and scores are made up.")
