-- A small website of one tall page. Everything in it is made up.
local color = setting("color", "#e4572e", { label = "Main color", group = "Branding" })
local name = setting("name", "Studio Banga", { label = "Studio name", group = "Branding" })
local open = setting("open", true, { label = "Taking new students", group = "Content" })

page{ size = "web", title = name, margin = 72, gap = 18 }
theme{ accent = color, size = 16, color = "#22252e" }

row{ text(name, { bold = true, size = 20 }), text("[Classes](#1)   [Prices](#1)   [Contact](mailto:hello@example.com)", { align = "right" }), align = "center" }
space(36)
heading("Dance by the river, whatever your level", { size = 52, w = 760 })
text("Small groups, live music on Fridays, and a floor that forgives beginners.", { size = 20, w = 620, color = "#667085" })
if open then card{ text("**Book a free first class**", { color = "#ffffff", align = "center" }), fill = color, w = 260, pad = 14, link = "mailto:hello@example.com" } end
space(30)

heading("Classes")
data("classes", [[
name,level,day,time,price
Tango,Beginner,Monday,18:00,12
Salsa,Everyone,Tuesday,19:00,10
Swing,Beginner,Wednesday,18:30,11
Contemporary,Advanced,Thursday,19:30,14
Folk,Everyone,Friday,18:00,8
Ballet for adults,Beginner,Saturday,11:00,14
]])
local day = input.level or "All"
input{ name = "level", label = "Level", options = { "All", "Beginner", "Everyone", "Advanced" }, w = 240 }
local cards = {}
for _, c in ipairs(rows(classes)) do
  if day == "All" or c.level == day then
    cards[#cards + 1] = card{ text("**" .. c.name .. "**", { size = 20 }), note(c.level .. " · " .. c.day .. " " .. c.time), text(money(c.price, "EUR", 0), { size = 24, bold = true, color = color }), fill = "#fbf3ef", pad = 22 }
    if #cards == 3 then row(cards) cards = {} end
  end
end
if #cards > 0 then
  while #cards < 3 do cards[#cards + 1] = space(1) end
  row(cards)
end

space(20)
heading("What it costs")
row{
  kpi("One class", "from " .. money(min(classes.price), "EUR", 0)),
  kpi("Ten classes", money(avg(classes.price) * 10 * 0.85, "EUR", 0), "15 % off"),
  kpi("A month, no limits", money(79, "EUR", 0), "All classes"),
}
space(30)
line()
row{ note(name .. ", Pavyzdžio g. 1, Vilnius"), note("An example site. The studio is made up.", { align = "right" }) }
