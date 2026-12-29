-- A loan calculator with the whole repayment schedule. Print it for the full table.
local ink, soft, green = "#17241c", "#5c6b62", "#1f7a4d"
local n = {}
local function add(kind, p) p.kind = kind n[#n + 1] = p end
local function text(x, y, w, s, p) p = p or {} p.x, p.y, p.w, p.text = x, y, w, s p.size = p.size or 14 p.fill = p.fill or ink add("text", p) end

add("rect", { x = 0, y = 0, w = 794, h = 300, fill = "#e4f1ea" })
text(56, 40, 500, "Loan calculator", { size = 32, bold = true })
local inputs = {
  { "amount", "Amount, €", 5000, 300000, 120000 }, { "rate", "Interest a year, %", 0, 12, 4.2 },
  { "years", "Years", 1, 35, 20 }, { "extra", "Extra each month, €", 0, 1000, 0 },
}
for i, f in ipairs(inputs) do
  add("input", { x = 56 + ((i - 1) % 2) * 360, y = 106 + (i > 2 and 80 or 0), w = 322, h = 56, size = 14, control = "slider", input = f[1], label = f[2], min = f[3], max = f[4], value = f[5] })
end
local facts = { { "Each month", "{{ fmt(sums.month[1], 2) }} €" }, { "Interest in all", "{{ fmt(sums.interest[1], 0) }} €" }, { "Paid off", "{{ datefmt(sums.last[1], 'MMMM YYYY') }}" } }
for i, f in ipairs(facts) do
  local x = 56 + (i - 1) * 234
  add("rect", { x = x, y = 322, w = 214, h = 66, radius = 8, fill = "#f1f7f3" })
  text(x + 12, 330, 190, f[1], { fill = soft })
  text(x + 12, 351, 190, f[2], { size = 22, bold = true, fill = green })
end
text(56, 396, 682, "The extra payments save {{ fmt(sums.saved[1], 0) }} € of interest and {{ sums.sooner[1] }} months.", { bold = true, show = "input.extra > 0 and sums.sooner[1] > 0" })
add("chart", { x = 56, y = 430, w = 682, h = 250, type = "area", data = "byyear", xcol = "year", ycols = { "balance" }, title = "Still owed at the end of each year", unit = " €" })
add("table", { x = 56, y = 716, w = 682, h = 330, data = "plan", size = 12, cols = { "nr", "date", "payment", "interest", "principal", "balance" }, heads = { "No.", "Month", "Payment", "Interest", "Repaid", "Still owed" },
  style = [[if col == "date" then return datefmt(value, "MMM YYYY") elseif col ~= "nr" then return fmt(value, 2) end]] })
text(56, 1072, 682, "An estimate, not an offer. Page {page} of {pages}", { size = 11, fill = soft, align = "center", ["repeat"] = true })

return {
  title = "Loan calculator",
  page = { w = 794, h = 1123, flow = "pages" },
  settings = { { name = "start", label = "First payment", type = "text", value = "2027-01-01" } },
  data = {
    { name = "plan", lua = [[
local left, r, months = input.amount or 0, (input.rate or 0) / 1200, (input.years or 1) * 12
local pay = r > 0 and left * r / (1 - (1 + r) ^ -months) or left / months
local out = {}
for i = 1, months do
  local interest = left * r
  local part = math.min(left, pay - interest + (input.extra or 0))
  left = left - part
  out[i] = { nr = i, date = addmonths(setting.start, i - 1), payment = interest + part, interest = interest, principal = part, balance = math.max(0, left) }
  if left < 0.005 then break end
end
return out]] },
    { name = "sums", lua = [[
local a, r, months = input.amount or 0, (input.rate or 0) / 1200, (input.years or 1) * 12
local pay = r > 0 and a * r / (1 - (1 + r) ^ -months) or a / months
local paid = sum(plan.interest)
return { { month = pay + (input.extra or 0), interest = paid, last = plan.date[#plan.date], saved = pay * months - a - paid, sooner = months - #plan.nr } }]] },
    { name = "byyear", lua = [[
local out = {}
for i, b in ipairs(plan.balance) do if i % 12 == 0 or i == #plan.nr then out[#out + 1] = { year = math.ceil(i / 12), balance = b } end end
return out]] },
  },
  nodes = n,
}
