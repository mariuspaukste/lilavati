page{ size = "A4", margin = 48, title = "Tables over pages" }
heading("Merged, grouped and long")
local rows = {}
for i = 1, 140 do rows[i] = { area = "Area " .. (i - 1) // 17, place = "Place " .. (i - 1) // 5, n = i, note = i % 9 == 0 and "A longer remark that takes more than one line when the column is narrow" or "" } end
data("long", rows)
table{ "long", heads = { "Area", "Place", "Number", "Note" }, merge = { "area", "place" }, groups = { { "Where", 2 }, { "What", 2 } }, borders = true, total = true }
heading("None", { level = 2 })
data("none", "a,b\n")
table{ "none" }
html[[<table><thead><tr><th colspan="2">Two</th><th rowspan="2">Tall</th></tr><tr><th>a</th><th>b</th></tr></thead><tbody><tr><td rowspan="2">r</td><td>1</td><td>2</td></tr><tr><td colspan="2">wide</td></tr></tbody></table>]]
