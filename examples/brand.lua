-- A brand kit: components, colors and words that other documents use with
--   use("brand.lua")
-- Its own pages show what there is. They stay here.
library()
local color = setting("brand", "#7a3b69", { label = "Brand color", group = "Brand" })
local company = setting("company", "Upelis Travel", { label = "Company", group = "Brand" })
theme{ accent = color, colors = { color, "#d98e4a", "#5b8e7d", "#4a6fa5" } }

words{
  en = { contact = "Questions? Call us any day.", people = { "{n} person", "{n} people" }, nights = { "{n} night", "{n} nights" }, from = "from {price}" },
  lt = { contact = "Klausimai? Skambinkite kasdien.", people = { "{n} žmogus", "{n} žmonės", "{n} žmonių" }, nights = { "{n} naktis", "{n} naktys", "{n} naktų" }, from = "nuo {price}" },
  de = { contact = "Fragen? Rufen Sie uns an.", people = { "{n} Person", "{n} Personen" }, nights = { "{n} Nacht", "{n} Nächte" }, from = "ab {price}" },
}

component("Letterhead", { title = "Title", line = "" }, function(p)
  return column{
    row{ text(company, { bold = true, color = color, size = 16 }), language{ w = 150, place = "right" }, widths = { 2, 1 }, align = "center" },
    box{ h = 3, color = color },
    heading(p.title, { size = 32 }),
    p.line ~= "" and note(p.line) or nil,
    gap = 10,
  }
end)

component("Trip", { name = "Place", price = 100, nights = 3, people = 2, text = "", kind = { value = "city", options = { "city", "sea", "forest" } } }, function(p)
  local shade = ({ city = "#4a6fa5", sea = "#2f8f9d", forest = "#5b8e7d" })[p.kind]
  return card{
    box{ h = 6, color = shade, radius = 3 },
    text("**" .. p.name .. "**", { size = 18 }),
    note(tr("nights", { n = p.nights }) .. " · " .. tr("people", { n = p.people })),
    p.text ~= "" and text(p.text) or nil,
    text(tr("from", { price = money(p.price, "EUR", 0) }), { size = 20, bold = true, color = color }),
    p.inside,
    gap = 6,
  }
end)

component("Contact", {}, function()
  return card{ text(tr("contact"), { align = "center", color = "#ffffff" }), fill = color }
end)

-- What it looks like
page{ size = "A4", title = "Brand kit" }
Letterhead{ title = "Brand kit", line = "Everything the documents of " .. company .. " are made of" }
heading("Trip")
row{ Trip{ name = "Riga", price = 190 }, Trip{ name = "Nida", kind = "sea", nights = 1, people = 1, price = 80, text = "With more words." }, Trip{ name = "Dzūkija", kind = "forest", nights = 5, people = 4, price = 420, note("What stands inside comes last.") } }
heading("Contact")
Contact{}
note("An example. The company is made up.")
