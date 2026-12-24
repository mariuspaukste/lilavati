-- Uses the components, colors and words of brand.lua. Change them there, and
-- every document follows. The language follows the reader, or the menu.
use("brand.lua")
page{ size = "A4", title = "Spring trips", langs = { "en", "lt", "de" } }

words{
  en = { title = "Spring trips", line = "Short ones, close to home. Prices for two.", calm = "Bring a book.", market = "The Saturday market is worth getting up for.", mushrooms = "No mushrooms yet, but nobody else either.", chart = "Where our guests went", sample = "An example. The company and its trips are made up." },
  lt = { title = "Pavasario kelionės", line = "Trumpos, netoli namų. Kainos dviem.", calm = "Pasiimkite knygą.", market = "Dėl šeštadienio turgaus verta keltis anksti.", mushrooms = "Grybų dar nėra, bet ir žmonių nėra.", chart = "Kur keliavo mūsų svečiai", sample = "Pavyzdys. Įmonė ir kelionės išgalvotos." },
  de = { title = "Frühlingsreisen", line = "Kurz und nah. Preise für zwei.", calm = "Nehmen Sie ein Buch mit.", market = "Für den Samstagsmarkt lohnt sich das frühe Aufstehen.", mushrooms = "Noch keine Pilze, aber auch sonst niemand.", chart = "Wohin unsere Gäste fuhren", sample = "Ein Beispiel. Firma und Reisen sind erfunden." },
}

Letterhead{ title = tr("title"), line = tr("line") }
row{
  Trip{ name = "Riga", price = 190, nights = 2, text = tr("market") },
  Trip{ name = "Nida", price = 240, nights = 3, kind = "sea", text = tr("calm") },
  Trip{ name = "Dzūkija", price = 150, nights = 1, kind = "forest", text = tr("mushrooms") },
}
data("guests", { { place = "Riga", n = 1240 }, { place = "Nida", n = 2115 }, { place = "Dzūkija", n = 640 } })
chart{ "guests", x = "place", y = "n", title = tr("chart"), h = 240 }
Contact{}
note(tr("sample"))
