-- One assessment, three reports. The same scores become a friendly report for
-- the person, a short one for the manager, and a guide for the interviewer.
-- A program sends the scores and says who reads: payload.reader. On a screen,
-- the menu at the top switches. The person, skills and scores are made up.
page{ size = "A4", margin = 56, langs = { "en", "lt" } }
local color = setting("color", "#22577a", { label = "Brand color", group = "Branding" })
local company = setting("company", "Kryptis Assessments", { label = "Company", group = "Branding" })
local few = setting("few", 3, { label = "How many strengths and areas to show", group = "Content" })
theme{ accent = color }
local good, weak = "#2a8c6a", "#c26a2d"

words{
  en = {
    candidate = "For you", manager = "For the manager", interviewer = "For the interviewer", reader = "Report",
    t_candidate = "What your answers say", t_manager = "{name} in short", t_interviewer = "Interview guide: {name}",
    i_candidate = "Hello, {name}. This is what you told us about how you like to work, put next to the answers of {n} other people. There are no right answers here, and no pass mark.",
    i_manager = "{name} was compared with {n} people in similar roles. Use this next to an interview and references, never instead of them.",
    i_interviewer = "Forty-five minutes, and the questions that matter most for this role. Ask everyone the same ones, and write down what you hear before you score it.",
    strong = "What comes easily to you", grow = "Where a little practice goes far", all = "All the skills", asked = "What the role asks for", match = "Match with the role",
    high = "above most people", mid = "like most people", low = "below most people", role = "the role asks for {n}",
    listen = "Listen for", notes = "Notes", score = "Score 1 to 5", minutes = { "{n} minute", "{n} minutes" }, risk = "Look into this before you decide", none = "Nothing falls short of what the role asks for.",
    try = "Try this", foot = "An example. The person, the skills and the scores are made up.", scale = "Scores run from 1 to 10. The darker band is where most people are.",
  },
  lt = {
    candidate = "Jums", manager = "Vadovui", interviewer = "Pokalbio vedėjui", reader = "Ataskaita",
    t_candidate = "Ką sako Jūsų atsakymai", t_manager = "{name}: trumpai", t_interviewer = "Pokalbio gidas: {name}",
    i_candidate = "Sveiki, {name}. Štai ką papasakojote apie tai, kaip mėgstate dirbti, greta kitų {n} žmonių atsakymų. Teisingų atsakymų ir išlaikymo ribos čia nėra.",
    i_manager = "Rezultatai palyginti su {n} žmonių, dirbančių panašų darbą. Naudokite kartu su pokalbiu ir rekomendacijomis, niekada vietoj jų.",
    i_interviewer = "Keturiasdešimt penkios minutės ir šiam darbui svarbiausi klausimai. Visiems užduokite tuos pačius ir pirma užrašykite, ką išgirdote, tik tada vertinkite.",
    strong = "Kas Jums sekasi lengvai", grow = "Kur daug duotų nedidelė praktika", all = "Visi įgūdžiai", asked = "Ko reikia šiam darbui", match = "Tinka šiam darbui",
    high = "daugiau nei dauguma", mid = "kaip dauguma", low = "mažiau nei dauguma", role = "darbui reikia {n}",
    listen = "Klausykitės, ar", notes = "Pastabos", score = "Balas nuo 1 iki 5", minutes = { "{n} minutė", "{n} minutės", "{n} minučių" }, risk = "Išsiaiškinkite prieš nuspręsdami", none = "Viskas, ko reikia darbui, yra.",
    try = "Pabandykite", foot = "Pavyzdys. Žmogus, įgūdžiai ir įverčiai išgalvoti.", scale = "Įverčiai nuo 1 iki 10. Tamsesnė juosta rodo, kur yra dauguma.",
  },
}

local p = sample{
  reader = "candidate", name = "Ieva Pavyzdė", people = 1210, norm = { 4, 7 },
  skills = {
    { name = { en = "Listening", lt = "Klausymasis" }, score = 9, wanted = 7,
      you = { en = "People tell you things, because you let them finish.", lt = "Žmonės Jums pasakoja, nes leidžiate pabaigti." }, tip = { en = "Say what you think a little sooner. They want to know.", lt = "Savo nuomonę sakykite kiek anksčiau. Ji rūpi." },
      ask = { en = "When did listening change your mind?", lt = "Kada klausydamiesi pakeitėte nuomonę?" }, hear = { en = "a real case, what was said, and what changed after it.", lt = "pasakojamas tikras atvejis, kas pasakyta ir kas po to pasikeitė." } },
    { name = { en = "Deciding", lt = "Sprendimai" }, score = 4, wanted = 7,
      you = { en = "You like to know everything before you choose.", lt = "Prieš rinkdamiesi norite žinoti viską." }, tip = { en = "Give each open decision a day by which it is made.", lt = "Kiekvienam sprendimui paskirkite dieną, iki kurios jis bus priimtas." },
      ask = { en = "Tell me about a decision you made with half of the facts.", lt = "Papasakokite apie sprendimą, kurį priėmėte žinodami pusę faktų." }, hear = { en = "how the choice was made and what it cost, not only that it went well.", lt = "aišku, kaip rinktasi ir kiek tai kainavo, ne tik kad pavyko." } },
    { name = { en = "Setting direction", lt = "Krypties rodymas" }, score = 7, wanted = 7,
      you = { en = "You turn a goal into steps that others can follow.", lt = "Tikslą paverčiate žingsniais, kuriais gali sekti kiti." }, tip = { en = "Check once a week which of the steps still matter.", lt = "Kartą per savaitę pasitikrinkite, kurie žingsniai dar svarbūs." },
      ask = { en = "How did your team last find out what matters most?", lt = "Kaip Jūsų komanda paskutinį kartą sužinojo, kas svarbiausia?" }, hear = { en = "few goals, in words that anyone would understand.", lt = "tikslų nedaug ir jie pasakyti visiems suprantamai." } },
    { name = { en = "Working with numbers", lt = "Darbas su skaičiais" }, score = 3, wanted = 5,
      you = { en = "You would rather hear the story than read the table.", lt = "Mieliau išklausote istoriją nei skaitote lentelę." }, tip = { en = "Take over one monthly figure and explain it to the team.", lt = "Perimkite vieną mėnesio rodiklį ir paaiškinkite jį komandai." },
      ask = { en = "Which figure do you look at first in the morning, and why?", lt = "Į kurį skaičių ryte žiūrite pirmiausia ir kodėl?" }, hear = { en = "what the person does when the figure is bad.", lt = "pasakoma, kas daroma, kai skaičius blogas." } },
    { name = { en = "Developing people", lt = "Žmonių auginimas" }, score = 8, wanted = 8,
      you = { en = "You notice what others could do next.", lt = "Pastebite, ką kiti galėtų daryti toliau." }, tip = { en = "Ask them before you tell them.", lt = "Pirma paklauskite, tik tada patarkite." },
      ask = { en = "Whom did you help to grow, and how can one see it?", lt = "Kam padėjote augti ir iš ko tai matyti?" }, hear = { en = "a name, a plan, and what that person does now.", lt = "yra vardas, planas ir ką tas žmogus daro dabar." } },
    { name = { en = "Handling pressure", lt = "Darbas įtampoje" }, score = 6, wanted = 6,
      you = { en = "You keep the order of things when much happens at once.", lt = "Išlaikote tvarką, kai daug kas vyksta vienu metu." }, tip = { en = "Say out loud what will have to wait.", lt = "Garsiai pasakykite, kas turės palaukti." },
      ask = { en = "What did you leave undone in your busiest week?", lt = "Ko nepadarėte per sunkiausią savo savaitę?" }, hear = { en = "a choice made on purpose, and who was told.", lt = "rinktasi sąmoningai ir kam apie tai pasakyta." } },
  },
}

-- What is needed again and again
component("Head", { title = "", intro = "" }, function(q)
  return column{
    row{ text(company, { bold = true, color = color, size = 15 }), input{ name = "reader", options = readers, value = tr(p.reader or "candidate"), on = "screen", h = 36 }, language{ w = 130 }, widths = { 4, 3, 2 }, align = "center" },
    space(14), heading(q.title, { size = 30 }), text(q.intro, { size = 14, color = "#4b5565" }), gap = 8 }
end)
component("Point", { title = "", text = "", more = "", score = 5, color = "#2a8c6a" }, function(q)
  return card{ row{ column{ text("**" .. q.title .. "**"), text(q.text), q.more ~= "" and note(q.more) or nil, gap = 3 }, text("**" .. q.score .. "**", { size = 24, align = "right", color = q.color }), widths = { 9, 1 } }, fill = mix(q.color, "#ffffff", 0.91), pad = 14 }
end)
component("Question", { n = 1, ask = "", hear = "", skill = "", minutes = 7 }, function(q)
  return column{
    row{ text("**" .. q.n .. ". " .. q.ask .. "**", { size = 15 }), note(q.skill .. " · " .. tr("minutes", { n = q.minutes }), { align = "right" }), widths = { 3, 1 } },
    text(tr("listen") .. " " .. q.hear), space(2),
    row{ column{ note(tr("notes")), box{ h = 64, color = "#f4f6fa", radius = 6 }, gap = 4 }, column{ note(tr("score")), box{ h = 64, color = mix(color, "#ffffff", 0.85), radius = 6 }, gap = 4 }, widths = { 5, 1 } }, gap = 6 }
end)

readers = { tr("candidate"), tr("manager"), tr("interviewer") }
local who = p.reader or "candidate"
for _, k in ipairs{ "candidate", "manager", "interviewer" } do if input.reader == tr(k) then who = k end end
local first = p.name:match("^%S+")
title(tr("t_" .. who, { name = p.name }))
Head{ title = tr("t_" .. who, { name = p.name }), intro = tr("i_" .. who, { name = first, n = p.people }) }

local function level(s) return s >= p.norm[2] + 1 and tr("high") or s < p.norm[1] + 1 and tr("low") or tr("mid") end
local function scores(role)
  local out = {}
  for i, s in ipairs(sortby(p.skills, "score", true)) do out[i] = { name = tr(s.name), note = level(s.score), value = s.score, target = role and s.wanted or nil } end
  scales{ rows = out, norm = p.norm }
end
local short = where(p.skills, function(s) return s.score < s.wanted end)
short = sortby(short, function(s) return s.wanted - s.score end, true)

if who == "candidate" then
  heading(tr("strong"))
  for _, s in ipairs(top(p.skills, few, "score")) do Point{ title = tr(s.name), text = tr(s.you), score = s.score } end
  heading(tr("grow"))
  for _, s in ipairs(bottom(without(p.skills, top(p.skills, few, "score")), few, "score")) do Point{ title = tr(s.name), text = tr(s.you), more = tr("try") .. ": " .. tr(s.tip), score = s.score, color = weak } end
  heading(tr("all")) note(tr("scale")) scores(false)
elseif who == "manager" then
  local met = 0
  for _, s in ipairs(p.skills) do met = met + math.min(1, s.score / s.wanted) end
  row{ card{ note(tr("match")), gauge{ met / #p.skills * 100, unit = " %", h = 120 } }, column{ heading(tr("risk"), { size = 16 }),
    #short == 0 and text(tr("none")) or (function() local o = { gap = 6 } for i, s in ipairs(short) do o[i] = text("**" .. tr(s.name) .. "**: " .. s.score .. ", " .. tr("role", { n = s.wanted }), { color = weak }) end return column(o) end)() }, widths = { 2, 3 } }
  heading(tr("asked")) note(tr("scale")) scores(true)
else
  local asks = {}
  for _, s in ipairs(short) do asks[#asks + 1] = s end
  for _, s in ipairs(sortby(without(p.skills, short), "wanted", true)) do asks[#asks + 1] = s end
  for i, s in ipairs(asks) do if i <= 5 then Question{ n = i, ask = tr(s.ask), hear = tr(s.hear), skill = tr(s.name), minutes = i <= #short and 11 or 7 } end end
end
footer(tr("foot") .. "  {page} / {pages}")
