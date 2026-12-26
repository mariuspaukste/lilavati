-- An offer letter. A program sends the customer and the lines; the sample
-- shows what they look like. Nothing here is real.
local color = setting("color", "#7a2e4d", { label = "Brand color", group = "Branding" })
local company = setting("company", "Medžio Darbai", { label = "Company", group = "Branding" })
local logo = setting("logo", "", { label = "Logo", type = "image", group = "Branding" })
local hello = setting("hello", "Thank you for visiting our workshop. Here is what we discussed.", { label = "First words", type = "long", group = "Words" })

local p = sample{
  number = "P-2026-31", date = "2026-12-24", language = "en", valid_days = 14, vat = 0.21, discount = 0.05,
  customer = { name = "Rūta Pavyzdė", company = "UAB Pavyzdys", city = "Vilnius", new = true },
  lines = {
    { item = "Oak table, 200 × 90 cm", note = "Oiled, seats eight", qty = 1, price = 1480 },
    { item = "Oak bench, 180 cm", qty = 2, price = 390 },
    { item = "Delivery and assembly", qty = 1, price = 120 },
  },
}

page{ size = "A4", title = company .. " " .. p.number, lang = "payload.language or en", margin = 64 }
theme{ accent = color }

row{
  logo ~= "" and image(logo, { h = 48, w = 160 }) or text(company, { size = 22, bold = true, color = color }),
  note(tr{ en = "Offer", lt = "Pasiūlymas" } .. " " .. p.number .. "\n" .. datefmt(p.date), { align = "right" }),
}
space(24)
text("**" .. p.customer.name .. "**\n" .. (p.customer.company and p.customer.company .. "\n" or "") .. p.customer.city)
space(8)
heading(tr{ en = "Our offer for you", lt = "Mūsų pasiūlymas Jums" }, { size = 26 })
text(hello)
if p.customer.new then
  card{ text(tr{ en = "As a new customer you get **" .. fmt(p.discount * 100) .. " % off**.", lt = "Naujam klientui – **" .. fmt(p.discount * 100) .. " % nuolaida**." }), fill = "#f8eef2" }
end

local total = 0
line()
for _, l in ipairs(p.lines) do
  local sum = l.qty * l.price
  total = total + sum
  row{
    column{ text("**" .. l.item .. "**"), l.note and note(l.note), gap = 2 },
    text(l.qty .. " × " .. money(l.price), { align = "right" }),
    text(money(sum), { align = "right" }),
    widths = { 5, 3, 2 },
  }
  line()
end
local off = p.customer.new and total * p.discount or 0
local function last(name, value, big)
  row{ text(name, { align = "right", bold = big, size = big and 17 }), text(money(value), { align = "right", bold = big, size = big and 17 }), widths = { 4, 1.4 } }
end
if off > 0 then last(tr{ en = "Discount", lt = "Nuolaida" }, -off) end
last(tr{ en = "VAT", lt = "PVM" }, (total - off) * p.vat)
last(tr{ en = "Total", lt = "Iš viso" }, (total - off) * (1 + p.vat), true)

space(12)
text(tr{ en = "Valid until ", lt = "Galioja iki " } .. datefmt(adddays(p.date, p.valid_days)) .. ".")
footer(company .. " · example, not a real offer")
