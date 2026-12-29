-- One invoice for customers in many countries. The language comes from the
-- order (payload.language), or from the menu at the top while you look at it.
-- Words are in the data table "words"; add a column to add a language.
local ink, soft, accent = "#1b1f2a", "#5f6675", "#3a4fc4"
local n = {}
local function add(kind, p) p.kind = kind n[#n + 1] = p end
local function text(x, y, w, s, p) p = p or {} p.x, p.y, p.w, p.text = x, y, w, s p.size = p.size or 13 p.fill = p.fill or ink add("text", p) end

add("input", { x = 500, y = 36, w = 238, h = 52, input = "language", control = "select", on = "screen", label = "{{ tr('language') }}",
  options = { "Auto", "English", "Lietuvių", "Latviešu", "Polski", "Deutsch", "Українська" } })
text(56, 44, 420, "Siūlas & Co", { size = 15, bold = true, fill = accent })
text(56, 78, 440, "{{ tr('invoice') }} {{ payload.number }}", { size = 30, bold = true })
text(56, 122, 440, "{{ datefmt(payload.date) }}", { fill = soft })

text(56, 172, 320, "[{{ tr('for') }}]{#5f6675}\n{{ payload.customer.name }}\n{{ payload.customer.city }}", { size = 15, md = true })
text(418, 172, 320, "[{{ tr('due') }}]{#5f6675}\n{{ datefmt(adddays(payload.date, payload.days)) }}\n{{ payload.days .. ' ' .. plural(payload.days, tr('day1'), tr('day2'), tr('day5')) }}", { size = 15, md = true })

add("table", { x = 56, y = 268, w = 682, h = 150, size = 13, data = "bill", cols = { "item", "qty", "price", "amount" },
  heads = { "{{ tr('item') }}", "{{ tr('qty') }}", "{{ tr('price') }}", "{{ tr('amount') }}" },
  style = [[if col == "price" or col == "amount" then return money(value, payload.currency) end]] })

for i, r in ipairs({ { "net", "sum(bill.amount)" }, { "vat", "sum(bill.amount) * payload.vat" } }) do
  text(400, 416 + i * 24, 170, "{{ tr('" .. r[1] .. "') }}", { fill = soft })
  text(578, 416 + i * 24, 152, "{{ money(" .. r[2] .. ", payload.currency) }}", { align = "right" })
end
text(400, 494, 170, "{{ tr('total') }}", { size = 18, bold = true })
text(540, 494, 190, "{{ money(sum(bill.amount) * (1 + payload.vat), payload.currency) }}", { size = 18, bold = true, align = "right" })

text(56, 580, 682, "{{ tr('history') }}", { size = 18, bold = true })
add("chart", { x = 56, y = 616, w = 682, h = 280, size = 12, type = "bar", data = "spent", xcol = "month", ycols = { "before", "now" }, agg = "sum",
  names = { "{{ tr('last') }}", "{{ tr('this') }}" }, colors = { "#b9c1e8", accent } })

text(56, 960, 682, "{{ tr('thanks') }}", { size = 14 })
text(56, 1064, 682, "{{ tr('sample') }}", { size = 11, fill = soft })

local words = {
  { "key", "en", "lt", "lv", "pl", "de", "uk" },
  { "language", "Language", "Kalba", "Valoda", "Język", "Sprache", "Мова" },
  { "invoice", "Invoice", "Sąskaita", "Rēķins", "Faktura", "Rechnung", "Рахунок" },
  { "for", "Bill to", "Pirkėjas", "Pircējs", "Nabywca", "Rechnung an", "Покупець" },
  { "due", "Pay by", "Apmokėti iki", "Apmaksāt līdz", "Termin płatności", "Zahlbar bis", "Сплатити до" },
  { "day1", "day", "diena", "diena", "dzień", "Tag", "день" },
  { "day2", "days", "dienos", "dienas", "dni", "Tage", "дні" },
  { "day5", "days", "dienų", "dienas", "dni", "Tage", "днів" },
  { "item", "Item", "Prekė", "Prece", "Towar", "Artikel", "Товар" },
  { "qty", "Quantity", "Kiekis", "Daudzums", "Ilość", "Menge", "Кількість" },
  { "price", "Price", "Kaina", "Cena", "Cena", "Preis", "Ціна" },
  { "amount", "Amount", "Suma", "Summa", "Kwota", "Betrag", "Сума" },
  { "net", "Without VAT", "Be PVM", "Bez PVN", "Netto", "Netto", "Без ПДВ" },
  { "vat", "VAT", "PVM", "PVN", "VAT", "MwSt.", "ПДВ" },
  { "total", "Total", "Iš viso", "Kopā", "Razem", "Gesamt", "Разом" },
  { "history", "Your orders", "Jūsų užsakymai", "Jūsu pasūtījumi", "Twoje zamówienia", "Ihre Bestellungen", "Ваші замовлення" },
  { "last", "Last year", "Pernai", "Pērn", "Rok temu", "Vorjahr", "Торік" },
  { "this", "This year", "Šiemet", "Šogad", "W tym roku", "Dieses Jahr", "Цього року" },
  { "thanks", "Thank you for your order.", "Ačiū, kad perkate.", "Paldies par pasūtījumu.", "Dziękujemy za zamówienie.", "Vielen Dank für Ihre Bestellung.", "Дякуємо за замовлення." },
  { "sample", "An example. The company and the customer are made up.", "Pavyzdys. Įmonė ir pirkėjas išgalvoti.", "Paraugs. Uzņēmums un pircējs ir izdomāti.", "Przykład. Firma i nabywca są zmyśleni.", "Ein Beispiel. Firma und Kunde sind erfunden.", "Приклад. Компанія та покупець вигадані." },
  { "linen", "Linen tablecloth", "Lininė staltiesė", "Lina galdauts", "Obrus lniany", "Leinentischdecke", "Лляна скатертина" },
  { "towel", "Kitchen towel", "Virtuvinis rankšluostis", "Virtuves dvielis", "Ręcznik kuchenny", "Geschirrtuch", "Кухонний рушник" },
  { "napkin", "Napkins, set of 6", "Servetėlės, 6 vnt.", "Salvetes, 6 gab.", "Serwetki, 6 szt.", "Servietten, 6 Stück", "Серветки, 6 шт." },
}
local cols = table.remove(words, 1)

return {
  title = "Invoice in many languages",
  lang = "input.language or payload.language or en",
  page = { w = 794, h = 1123, flow = "pages" },
  payload = {
    number = "2026-118", date = "2026-12-24", days = 21, currency = "EUR", vat = 0.21, language = "lt",
    customer = { name = "UAB Pavyzdys", city = "Kaunas" },
    lines = { { item = "linen", qty = 4, price = 64.5 }, { item = "towel", qty = 12, price = 9.9 }, { item = "napkin", qty = 250, price = 48 } },
    spent = { { 8200, 9400 }, { 7600, 10250 }, { 9900, 12600 }, { 11200, 14376.8 } },
  },
  data = {
    { name = "words", cols = cols, rows = words },
    { name = "bill", lua = [[
local out = {}
for i, r in ipairs(payload.lines) do
  out[i] = { item = tr(r.item), qty = r.qty, price = r.price, amount = r.qty * r.price }
end
return out]] },
    { name = "spent", lua = [[
local out = {}
for i, r in ipairs(payload.spent) do
  out[i] = { month = datefmt("2026-" .. 8 + i, "MMM"), before = r[1], now = r[2] }
end
return out]] },
  },
  nodes = n,
}
