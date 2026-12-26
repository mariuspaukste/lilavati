-- An invoice that adds itself up. Change the lines under "data" and print.
local ink, soft, line, accent = "#1b1b1f", "#6a6a75", "#d9d9df", "#0b6e4f"
local n = {}
local function add(kind, p) p.kind = kind n[#n + 1] = p end
local function text(x, y, w, s, p) p = p or {} p.x, p.y, p.w, p.text = x, y, w, s p.size = p.size or 13 p.fill = p.fill or ink add("text", p) end

add("rect", { x = 0, y = 0, w = 794, h = 12, fill = accent, ["repeat"] = true })
text(56, 52, 300, "Žalia Lentyna", { size = 26, bold = true, fill = accent })
text(56, 90, 300, "Pavyzdžio g. 1, Vilnius\nhello@example.com", { fill = soft })
text(438, 52, 300, "Invoice", { size = 26, align = "right" })
text(438, 90, 300, "No. LT-0042\nIssued 24 December 2026\nDue 7 January 2027", { align = "right", fill = soft })

text(56, 178, 300, "Bill to", { fill = soft })
text(56, 198, 300, "**UAB Pavyzdys**\nJonas Jonaitis\nBandymų al. 5, Kaunas", { md = true })

add("table", { x = 56, y = 292, w = 682, h = 420, size = 13, data = "bill",
  cols = { "item", "qty", "price", "vat", "amount" }, heads = { "Description", "Quantity", "Price", "VAT", "Amount" },
  style = [[
if col == "price" or col == "amount" then return fmt(value, 2) .. " €" end
if col == "vat" then return value .. " %" end]] })

local sums = {
  { "Subtotal", "{{ fmt(sum(bill.amount), 2) }} €" },
  { "VAT", "{{ fmt(sum(bill.tax), 2) }} €" },
}
for i, s in ipairs(sums) do
  text(438, 736 + i * 26, 150, s[1], { fill = soft })
  text(588, 736 + i * 26, 141, s[2], { align = "right" })
end
add("line", { x = 438, y = 820, w = 300, h = 0, stroke = line, stroke_w = 1 })
text(438, 832, 150, "Total due", { size = 18, bold = true })
text(568, 832, 161, "{{ fmt(sum(bill.amount) + sum(bill.tax), 2) }} €", { size = 18, bold = true, align = "right" })

add("rect", { x = 56, y = 900, w = 682, h = 96, fill = "#eef6f2", radius = 8 })
text(76, 916, 642, "Pay by bank transfer to **LT00 0000 0000 0000 0000** and quote *LT-0042*.\nThis is an example document. The company, people and account are made up.", { md = true })
text(56, 1064, 682, "Page {page} of {pages}", { align = "center", size = 11, fill = soft, ["repeat"] = true })

return {
  title = "Invoice LT-0042",
  page = { w = 794, h = 1123 },
  data = {
    { name = "lines", cols = { "item", "qty", "price", "vat" }, rows = {
      { "Oak shelf, 120 cm", 4, 89.5, 21 },
      { "Wall bracket, brass", 8, 12.4, 21 },
      { "Children's picture books, set", 2, 48, 5 },
      { "Delivery within Lithuania", 1, 15, 21 },
      { "Assembly, hours", 3, 35, 21 },
    } },
    { name = "bill", lua = [[
local out = {}
for i, r in ipairs(rows(lines)) do
  r.amount = r.qty * r.price
  r.tax = r.amount * r.vat / 100
  out[i] = r
end
return out]] },
  },
  nodes = n,
}
