-- A programme to print: tables with merged cells, and rules for where pages
-- end. The county, the places and all numbers are made up.
page{ size = "A4", margin = 56, title = "Lakeside culture programme 2027" }
local color = setting("color", "#7a3e65", { label = "Brand color", group = "Branding" })
local county = setting("county", "Lakeside County", { label = "Name", group = "Branding" })
local each = setting("each", false, { label = "Begin each part on a new page", group = "Pages" })
theme{ accent = color }

data("plan", [[
area,place,kind,spring,summer,autumn
Lakes,Old Mill,Concerts,14,32,11
Lakes,Old Mill,Workshops,22,18,25
Lakes,Boathouse,Concerts,6,41,4
Lakes,Boathouse,Exhibitions,3,5,3
Hills,Station Hall,Theatre,18,,21
Hills,Station Hall,Workshops,12,9,16
Hills,Quarry,Concerts,2,27,1
Forest,Library,Readings,31,12,34
Forest,Library,Workshops,19,8,22
Forest,Chapel,Concerts,7,15,9
]])
local names = { "Choir evening", "Clay for beginners", "Night of poems", "Brass by the water", "Shadow theatre", "Weaving circle", "Jazz at the mill", "Films in the open" }
local places = { "Old Mill", "Boathouse", "Station Hall", "Quarry", "Library", "Chapel" }
local months = { "March", "April", "May", "June", "July", "August", "September", "October" }
local list = {}
for m, month in ipairs(months) do
  for i = 1, 5 + m * 3 % 4 do
    list[#list + 1] = { month = month, day = i * 3 + m % 4, what = names[(i * 3 + m) % #names + 1], place = places[(i + m * 2) % #places + 1], seats = 40 + (i * 37 + m * 23) % 160 }
  end
end
data("events", list)

note(county, { stick = true })
heading("Culture programme 2027")
text("What happens where, how much of it, and when. The tables come first, then every event by month.")

contents("What is inside")
heading("How many events, by season", { level = 2 })
table{ "plan", heads = { "Area", "Place", "What", "Spring", "Summer", "Autumn" }, merge = { "area", "place" },
  groups = { { "Where", 2 }, "", { "Events in 2027", 3 } }, borders = true, total = true,
  cell = [[
    if col == "spring" and row.place == "Quarry" then return { text = "Opens in June", cols = 1, color = "#8a8f99", align = "center" } end
    if col == "summer" and row.kind == "Theatre" then return { text = "Closed", fill = "#f6eef3", align = "center" } end
    if col == "area" or col == "place" then return { bold = col == "area" } end
  ]] }
note("Station Hall is closed for repairs in summer.")

data("worries", [[
worry,likely,answer,who
Rain on the day of an outdoor concert,often,"The concert moves to the Station Hall. The choice is made by noon and stands on the door, on the radio and on the county's page.",Office
Too few people come,sometimes,"Two events share one evening, and the bus is asked to wait.",Places
Someone who performs falls ill,seldom,A list of six who live near and can come within a day.,Office
The key can't be found,seldom,The neighbour has another.,Places
]])
heading("What could go wrong", { level = 2 })
table{ "worries", heads = { "What", "How often", "What we do", "Who" }, borders = true }

local parts = {
  { "Who it is for", "The programme is for the people who live here first, and for guests second. Most events begin after six in the evening, so that those who work can come, and one in five is meant for children. Every place has a way in without steps, and every reading has a printed text for those who would rather follow with their eyes. " },
  { "What it costs", "Seven events out of ten cost nothing. The others ask for a small fee, which goes to the people who perform. Those who can't pay tell the person at the door, who won't ask why. Workshops charge for clay, wool and paper at the price the county pays for them. " },
  { "How places were chosen", "Each area gets at least two places, and none has more than a third of all events. A place needs heating, light, and a neighbour who keeps the key. Where two were equally good, the one with a bus stop nearby was taken, because most visitors under twenty and over seventy come by bus. " },
}
for i, p in ipairs(parts) do
  heading(p[1], { level = 2, newpage = each })
  text(p[2])
end

-- The box stays whole, and the line above it stays with it.
text("**Before you come**", { stick = true })
card{ keep = true, text("- Seats are kept until ten minutes before the start\n- Outdoor concerts move to the Station Hall when it rains\n- Dogs are welcome at the Quarry, and nowhere else") }

heading("Every event", { level = 2, newpage = each })
note("A month stays on one page where it can.")
table{ "events", cols = { "month", "day", "what", "place", "seats" }, heads = { "Month", "Day", "Event", "Place", "Seats" }, merge = "month", total = false,
  cell = [[ if col == "month" then return { bold = true } end ]] }
text("The county may move events. The door of each place has the latest list.", { keep = true })
footer("Made up, as an example.  {page} / {pages}")
