page{ size = "A4", margin = 56, title = "Links of every kind" }
heading("Where links stand", { id = "top" })
text("A whole element that leads out.", { link = "https://example.org/a (b)" })
text("A whole element that leads to a page.", { link = "#2" })
html[[<p>Inside a line, <a href="https://example.org/one">one</a> and <a href="https://example.org/two">two words</a>, then <a href="#3">page three</a>.</p>
<ul><li><a href="https://example.org/list">in a list</a></li><li>none</li></ul>
<table><tr><th>Name</th><th>Link</th></tr><tr><td>Ann</td><td><a href="https://example.org/cell">in a cell</a></td></tr></table>]]
data("t", { { name = "Ann", site = "ann" }, { name = "Bo", site = "bo" }, { name = "Cy", site = "" } })
table{ "t", cell = [[ if col == "site" and value ~= "" then return { link = "https://example.org/" .. value } end ]] }
footer("example.org — page {page} of {pages}", { link = "https://example.org/foot" })
newpage()
heading("Second", { level = 4 })
text("A level was left out before this heading.")
box{ h = 40, color = "#dde7f0", link = "https://example.org/box" }
newpage()
heading("Third", { level = 2 })
text("Back to the start.", { link = "#1" })
