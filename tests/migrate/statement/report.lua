-- The statement of old.py, moved over from LaTeX. The distances are those of
-- its lines, measured in the old PDF, in points.
page{ size = "A4", margin = { 88, 93, 60, 94.5 }, gap = 0, title = "Statement of the year", font = "Caladea", like = "browser" }
sample{ name = "Northfield Bakery", year = 2026, income = { { "Bread and rolls", 16369, 15918 }, { "Cakes to order", 48165, 47464 } }, costs = { { "Flour", 35000, 35179 }, { "Wages", 19032, 19777 } } }
local p = payload
local function n(v) local s = ("%d"):format(math.abs(v)) s = s:reverse():gsub("(%d%d%d)", "%1,"):reverse():gsub("^,", "") return (v < 0 and "-" or "") .. s end
local function total(k) local a, b = 0, 0 for _, r in ipairs(p[k]) do a, b = a + r[2], b + r[3] end return a, b end
local function told(part, a, b)
texts("library", [==[
part,is,en
result,below,"Income stayed below the plan by {gap}. The kitchen was closed for eleven days in spring, and the summer did not make up for it."
result,near,Income was close to what was planned. Small losses in one place were balanced by small gains in another.
result,above,"Income was {gap} above the plan. Most of it comes from the evening courses, which were full in every month."
cost,below,"Costs were lower than planned. Two repairs were put off, and they will come next year."
cost,near,"Costs went as planned, apart from heating, which rose by a tenth."
cost,above,"Costs were higher than planned by {gap}. The new oven came earlier than expected, and the wages of two helpers were paid for the whole year."
advice,below,We advise to look at prices before summer and to keep a reserve of three months.
advice,near,We advise to go on as before and to decide about the second room in autumn.
advice,above,"We advise to put a third of the surplus aside, and to use the rest for the second room."
]==])
  local g = (b - a) * 100 / a
  return say("library", { part = part, is = g < -2 and "below" or g > 2 and "above" or "near", gap = ("%.0f percent"):format(math.abs(g)) })
end
local ia, ib = total("income")
local ca, cb = total("costs")
local parts = { { "Income", "income", ia, ib }, { "Costs", "costs", ca, cb } }
header{ html = [[<div style="font:9.96pt/12pt Caladea;color:#000;text-align:right">{{ p.name }}</div>]], x = 94.5, w = 605.2, y = 46.9 }
footer{ html = [[<div style="font:9.96pt/12pt Caladea;color:#000;text-align:center">{page}</div>]], x = 94.5, w = 605.2, y = 1060.8 }
html[==[<style>.s { font: 10.91pt/13.55pt Caladea; color: #000 } h1 { font: bold 20.66pt/24pt Caladea; color: #1f3a5f; margin: 0 } p { margin: 6.97pt 0 0 }
h2 { font: bold 11.96pt/13.55pt Caladea; color: #1f3a5f; margin: 14.96pt 0 0; break-after: avoid } h2.t { margin-top: 14.28pt } h2 + p { margin-top: 7.35pt }
table { border-collapse: separate; border-spacing: 0; width: 467.35pt; margin: 4.37pt 0 0 -5.98pt; break-inside: avoid } td { padding: 0 5.98pt; text-align: right; width: 73.69pt } td:first-child { text-align: left; width: 198.41pt }
.head td { background: #eef2f6; font-weight: bold } .sum td { font-weight: bold } .rule td { height: .4pt; line-height: 0; font-size: 0 } .rule div { height: .4pt; background: #000 }</style>
<div class="s"><h1>Statement of the year</h1><p style="margin-top:5.29pt">{{ p.name }}, {{ p.year }}</p><p>{{ told("result", ia, ib) }}</p><p>{{ told("cost", ca, cb) }}</p>
{% for i, t in ipairs(parts) do %}<h2 class="{{ i > 1 and "t" or "" }}">{{ t[1] }}</h2><table><tr class="head"><td>Item</td><td>Plan</td><td>Year</td><td>Change</td></tr><tr class="rule"><td colspan="4"><div></div></td></tr>
{% for _, r in ipairs(p[t[2]]) do %}<tr><td>{{ r[1] }}</td><td>{{ n(r[2]) }}</td><td>{{ n(r[3]) }}</td><td>{{ n(r[3] - r[2]) }}</td></tr>{% end %}
<tr class="rule"><td colspan="4"><div></div></td></tr><tr class="sum"><td>Total</td><td>{{ n(t[3]) }}</td><td>{{ n(t[4]) }}</td><td>{{ n(t[4] - t[3]) }}</td></tr></table>{% end %}
<h2 class="t">What we advise</h2><p>{{ told("advice", cb, ib) }}</p><p>This statement was made from the books that we were given. It says what they say, and we did not count the flour ourselves.</p></div>]==]
