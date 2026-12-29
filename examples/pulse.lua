-- A dashboard. Choose a team, move the slider, or tap a bar. Made-up numbers.
local color = setting("color", "#4455cc", { label = "Accent", group = "Branding" })
local goal = setting("goal", 48, { label = "Goal for answers, hours", group = "Targets" })
page{ size = "screen", title = "Support pulse", margin = 36, gap = 14, flow = "taller" }
theme{ accent = color, colors = { color, "#e0803a", "#2a9d78" } }

local teams, list = { "Phone", "Chat", "Mail" }, {}
for w = 1, 26 do
  for t, name in ipairs(teams) do
    list[#list + 1] = { week = w, team = name, tickets = 120 + (w * 13 * t) % 70 + t * 20 - w, hours = 20 + (w * 7 * t) % 45 + t * 4 }
  end
end
data("tickets", list)

local last = input.weeks or 12
row{
  heading("Support pulse", { size = 28 }),
  input{ column = "team", label = "Team" },
  input{ name = "weeks", label = "Weeks to look at", min = 4, max = 26, value = 12 },
  widths = { 3, 1, 1 },
}
local seen = where(rows(tickets), function(r) return r.week > 26 - last end)
local slow, all = 0, 0
for _, r in ipairs(seen) do all = all + r.tickets if r.hours > goal then slow = slow + 1 end end
data("recent", seen)
row{
  kpi("Tickets", fmt(all), "last " .. last .. " weeks"),
  kpi("Hours to an answer", fmt(avg(recent.hours), 1), "goal " .. goal),
  kpi("Weeks over the goal", slow .. " of " .. #seen, slow == 0 and "Well done" or "Look at the red ones below"),
}
row{
  chart{ "recent", x = "week", y = "tickets", by = "team", type = "stacked", title = "Tickets by week", h = 260 },
  chart{ "recent", x = "team", y = "hours", agg = "avg", type = "hbar", title = "Hours to an answer", goal = goal, h = 260 },
  widths = { 2, 1 },
}
table{ "recent", cols = { "week", "team", "tickets", "hours" }, h = 300, cell = "if col == 'hours' and value > " .. goal .. " then return { color = '#c5352b', bold = true } end" }
