-- A letter written by the data: loops and conditions inside ordinary text.
-- "Export PDF for each…" on "customer" makes one letter for each customer.
local ink, soft = "#22262b", "#69727c"
local n = {}
local function add(p) p.kind = p.kind or "text" p.fill = p.fill or ink n[#n + 1] = p end

add{ kind = "rect", x = 0, y = 0, w = 794, h = 10, bind = { fill = "setting.color" } }
add{ x = 72, y = 52, w = 400, size = 22, bold = true, text = "{{ setting.company }}", bind = { fill = "setting.color" } }
add{ x = 422, y = 58, w = 300, size = 13, align = "right", fill = soft, text = "{{ datefmt(setting.date) }}" }
add{ x = 72, y = 130, w = 650, size = 15, leading = 1.5, md = true, name = "Letter", text = [[
{% local who = customers.customer[1]
local mine = where(rows(bills), function(b) return b.customer == who end)
local open, late = 0, {}
for _, b in ipairs(mine) do
  if not b.paid then
    open = open + b.amount
    if days(b.due, setting.date) > 0 then late[#late + 1] = b end
  end
end %}
Dear {{ customers.contact[1] }},

thank you for another year with us. In {{ datefmt(setting.date, "YYYY") }} **{{ who }}** ordered {{ #mine }} {% if #mine == 1 then %}time{% else %}times{% end %}:

{% for _, b in ipairs(mine) do %}
- {{ datefmt(b.date, "D MMMM") }}, {{ b.what }}: {{ fmt(b.amount, 2) }} €{% if b.paid then %}, paid{% elseif days(b.due, setting.date) > 0 then %}, **{{ days(b.due, setting.date) }} days late**{% else %}, due {{ datefmt(b.due, "D MMMM") }}{% end %}

{% end %}

{% if open == 0 then %}
Everything is paid. Thank you for being so prompt!
{% elseif #late == 0 then %}
There is {{ fmt(open, 2) }} € still open, and nothing is late.
{% else %}
## Please look at this
{{ fmt(open, 2) }} € is still open, and {% if #late == 1 then %}one bill is{% else %}{{ #late }} bills are{% end %} past the due date. If you have paid already, please ignore this.
{% end %}

{% if customers.points[1] >= 100 then %}
You have collected *{{ customers.points[1] }} points*, enough for a free delivery.

{% end %}
Kind regards,
{{ setting.sender }}]] }
add{ x = 72, y = 1070, w = 650, size = 11, align = "center", fill = soft, text = "{{ setting.company }}. All names and sums here are invented.", ["repeat"] = true }

return {
  title = "Year-end letters",
  page = { w = 794, h = 1123, flow = "pages" },
  settings = {
    { name = "company", label = "Company", type = "text", value = "Medaus namai" },
    { name = "sender", label = "Signed by", type = "text", value = "Lina Pavyzdė" },
    { name = "color", label = "Color", type = "color", value = "#b3700c" },
    { name = "date", label = "Date of the letters", type = "text", value = "2026-12-24" },
  },
  data = {
    { name = "customers", cols = { "customer", "contact", "points" }, rows = {
      { "Café Rytas", "Mr Rytis", 140 }, { "Viešbutis Ąžuolas", "Ms Ąžuolė", 60 }, { "Kepykla Pyragas", "Mr Pyragius", 215 },
    } },
    { name = "bills", cols = { "customer", "date", "what", "amount", "due", "paid" }, rows = {
      { "Café Rytas", "2026-03-04", "lime honey, 12 jars", 96, "2026-04-03", true }, { "Café Rytas", "2026-10-21", "forest honey, 20 jars", 170, "2026-11-20", false },
      { "Café Rytas", "2026-12-10", "gift boxes", 240.5, "2027-01-09", false }, { "Viešbutis Ąžuolas", "2026-06-12", "breakfast portions, 400", 312, "2026-07-12", true },
      { "Kepykla Pyragas", "2026-02-02", "buckwheat honey, 30 kg", 285, "2026-03-04", true }, { "Kepykla Pyragas", "2026-12-15", "buckwheat honey, 25 kg", 240, "2027-01-14", false },
    } },
  },
  nodes = n,
}
