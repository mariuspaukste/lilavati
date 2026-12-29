-- A report in whole sentences: the scores choose the texts, so it is longer for
-- one person and shorter for another, and lines and pages end elsewhere each
-- time. Change the person or the language above and watch where pages end.
-- The scales and all texts are written for this example. The people are invented.
page{ size = "A4", margin = 64, gap = 9, snug = true, title = "Working with others" }
local green = setting("color", "#1f5f56", { label = "Main color", group = "Branding" })
local company = setting("company", "Northfield Bakery", { label = "Company", group = "Branding" })

local people = {
  Rasa = { role = "shift lead", scores = { listen = 9, speak = 3, decide = 6, calm = 8, plan = 2, learn = 10 } },
  Tomas = { role = "head of purchasing", scores = { listen = 2, speak = 9, decide = 10, calm = 3, plan = 8, learn = 5 } },
  Elena = { role = "apprentice baker", scores = { listen = 5, speak = 6, decide = 4, calm = 5, plan = 6, learn = 9 } },
}

words[==[
key,en,lt
title,Working with others,Darbas su kitais
for,"{name}, {role}","{name}"
intro,"This report puts six scores into words. Each score runs from 1 to 10 and compares {name} with other people at work. A low score is not a bad one: it says what comes less easily, and so where a little help goes a long way. The words below are a beginning. Whoever knows {name} well should have the last one.","Ši ataskaita šešis įvertinimus pasako žodžiais. Kiekvienas įvertinimas yra nuo 1 iki 10 ir lygina {name} su kitais dirbančiais žmonėmis. Žemas įvertinimas nėra blogas: jis parodo, kas sekasi sunkiau, taigi ir kur nedidelė pagalba duoda daugiausia. Šie žodžiai yra tik pradžia. Paskutinį žodį turi tarti tie, kurie {name} gerai pažįsta."
try,Worth trying,Verta pabandyti
ask,A question for your next talk,Klausimas kitam pokalbiui
of,"{n} of 10","{n} iš 10"
short,In short,Trumpai
high,What comes easily,Kas sekasi lengvai
low,What takes effort,Kas reikalauja pastangų
none,"No score stands out in this direction.","Šia kryptimi nė vienas įvertinimas neišsiskiria."
foot,"{company}. Confidential.","{company}. Konfidencialu."
listen,Listening,Klausymasis
speak,Speaking up,Drąsa pasisakyti
decide,Deciding,Sprendimų priėmimas
calm,Staying calm,Ramybė
plan,Planning ahead,Planavimas
learn,Learning,Mokymasis
]==]

row{
  input{ name = "person", label = "Whose report", options = { "Rasa", "Tomas", "Elena" }, on = "screen" },
  language{ on = "screen" },
}
local who = sample{ name = input.person, role = people[input.person].role, scores = people[input.person].scores }

texts("bands", [==[
scale,score,part,en,lt
listen,8-10,body,"{name} hears what others leave out. In meetings the quiet ones get their turn, and people say afterwards that they were understood.","{name} išgirsta, ką kiti nutyli. Susirinkimuose tylesnieji gauna žodį, o žmonės paskui sako, kad buvo suprasti."
listen,4-7,body,"{name} listens well when there is time for it. On full days, answers sometimes come before the question has ended, and then a detail or two is lost. Colleagues know this and repeat what matters.","{name} gerai klausosi, kai tam yra laiko. Įtemptomis dienomis atsakymas kartais pasigirsta anksčiau, nei baigiasi klausimas, ir tada viena kita smulkmena prapuola. Bendradarbiai tai žino ir pakartoja, kas svarbu."
listen,1-3,body,"{name} is often a step ahead of the person speaking. The answer is ready early, and it is often a good one, but the other person may not have come to the point that troubled them most. Over months this adds up: people begin to bring only what is finished and safe, and the half-formed worries, which would have been the useful ones, stay with them. This is less about patience than about habit, and habits of this kind change quickly once there is a small sign to remember them by, such as a pen that is put down while others speak.","{name} dažnai būna žingsniu priekyje kalbančiojo. Atsakymas paruoštas anksti ir neretai yra geras, tačiau kitas žmogus gal dar nespėjo pasakyti to, kas jam labiausiai rūpi. Per kelis mėnesius tai susikaupia: žmonės ima ateiti tik su tuo, kas užbaigta ir saugu, o neišbaigtus nuogąstavimus, kurie būtų buvę naudingiausi, pasilieka sau. Čia svarbi ne tiek kantrybė, kiek įprotis, o tokie įpročiai greitai keičiasi, kai yra mažas ženklas juos prisiminti, pavyzdžiui, rašiklis, padedamas ant stalo, kol kalba kiti."
speak,8-10,body,"When something is wrong, {name} says so, early and to the right person. That saves the team from surprises. Now and then the message arrives before the listener is ready for it, so a sentence about why it matters helps it land.","Kai kas nors negerai, {name} tai pasako anksti ir tam, kam reikia. Tai apsaugo komandą nuo netikėtumų. Kartais žinia pasiekia klausytoją, kai šis dar nepasiruošęs, todėl praverčia sakinys apie tai, kodėl tai svarbu."
speak,4-7,body,"{name} speaks up about the things that count and lets the small ones pass. In a new group it takes a few weeks.","{name} pasisako apie tai, kas svarbu, o smulkmenas praleidžia. Naujoje grupėje tam prireikia kelių savaičių."
speak,1-3,body,"{name} tends to keep doubts back and to mention them later, to one person, over coffee. By then the decision has often been made. The doubts themselves are worth hearing: they are usually about something practical that others missed.

What helps is a fixed place for them. A round at the end of the meeting, in which everyone names one risk, costs five minutes and takes away the need to interrupt anybody. Written notes the day before work as well, and some people find them easier still.","{name} abejones dažnai pasilaiko ir jas pamini vėliau, vienam žmogui, prie kavos. Tuo metu sprendimas dažnai jau būna priimtas. O išgirsti tas abejones verta: paprastai jos susijusios su kuo nors praktišku, ko kiti nepastebėjo.

Padeda tam skirta vieta. Ratas susirinkimo pabaigoje, kai kiekvienas įvardija po vieną riziką, trunka penkias minutes, ir nieko nebereikia pertraukti. Tinka ir pastabos raštu iš vakaro, kai kuriems žmonėms taip net lengviau."
decide,8-10,body,"{name} decides fast and stands by it. Where time is short this is worth a great deal. Where others have to carry the decision out, it is worth ten more minutes to hear what they know about it. The decision will seldom change; how willingly it is carried out often does.","{name} sprendžia greitai ir savo sprendimų laikosi. Kai laiko mažai, tai labai vertinga. Kai sprendimą turės vykdyti kiti, verta skirti dar dešimt minučių ir išklausyti, ką jie apie tai žino. Sprendimas retai pasikeis, o noras jį vykdyti pasikeičia dažnai."
decide,4-7,body,"Everyday matters are settled on the spot. Larger ones wait until the numbers are in, or until somebody else has said yes.","Kasdieniai reikalai išsprendžiami vietoje. Didesni laukia, kol bus skaičiai arba kol kas nors kitas pasakys „taip“."
decide,1-3,body,"{name} likes to look at a choice from every side, and then from one more. The result is careful and rarely wrong. The price is time, and the people waiting for an answer pay it. Agree beforehand which decisions can be undone; those may be made in a day.","{name} mėgsta pasirinkimą apžiūrėti iš visų pusių, o paskui dar iš vienos. Rezultatas kruopštus ir retai klaidingas. Kaina yra laikas, o ją moka tie, kurie laukia atsakymo. Iš anksto susitarkite, kuriuos sprendimus galima atšaukti: juos galima priimti per dieną."
calm,8-10,body,"On hard days {name} becomes quieter, not louder, and others take their cue from that.","Sunkiomis dienomis {name} ima kalbėti tyliau, o ne garsiau, ir kiti į tai lygiuojasi."
calm,4-7,body,"Ordinary pressure does not trouble {name}. When several things go wrong at once, it shows: sentences get shorter and lunch is skipped. A colleague who takes over one of the open matters for an afternoon does more good than advice.","Įprastas spaudimas {name} netrikdo. Kai vienu metu nesiseka keli dalykai, tai matyti: sakiniai trumpėja, pietūs praleidžiami. Bendradarbis, popietei perėmęs vieną iš neužbaigtų reikalų, padeda labiau nei patarimai."
calm,1-3,body,"{name} feels pressure early and strongly. There is a good side to this: trouble is noticed while it is still small. But it also takes strength, and in weeks with many changes little is left for the work itself.

It helps to know what will not change. Three fixed points a week, always at the same hour, are enough for most people. So is an honest “I don't know yet, I will tell you on Thursday”, which is far easier to bear than silence.

Nobody has to become a different person for this. The aim is that the early warning stays, and that it costs less.","{name} spaudimą jaučia anksti ir stipriai. Tai turi ir gerąją pusę: bėda pastebima, kol dar maža. Tačiau tam reikia jėgų, ir savaitėmis, kai daug kas keičiasi, pačiam darbui jų lieka nedaug.

Padeda žinoti, kas nesikeis. Daugumai užtenka trijų pastovių dalykų per savaitę, visada tą pačią valandą. Padeda ir sąžiningas „dar nežinau, pasakysiu ketvirtadienį“: jį pakelti daug lengviau nei tylą.

Niekam dėl to nereikia tapti kitu žmogumi. Tikslas yra, kad ankstyvas įspėjimas liktų, bet kainuotų mažiau."
plan,8-10,body,"{name} knows on Monday what Friday will need. Orders go out in time, and there is a second plan for the day the van does not come. People who live from hour to hour may find this strict. Tell them which parts of the plan are fixed and which are only a suggestion, and most of the friction goes away.","{name} pirmadienį žino, ko reikės penktadienį. Užsakymai išsiunčiami laiku, o tai dienai, kai furgonas neatvažiuos, yra antras planas. Gyvenantiems nuo valandos iki valandos tai gali atrodyti griežta. Pasakykite jiems, kurios plano dalys tvirtos, o kurios tėra pasiūlymas, ir didžioji trinties dalis išnyks."
plan,4-7,body,"{name} plans what has to be planned: deliveries, holidays, larger orders. The rest is decided on the day.","{name} suplanuoja, ką būtina suplanuoti: pristatymus, atostogas, didesnius užsakymus. Visa kita sprendžiama tą pačią dieną."
plan,1-3,body,"{name} works best with what is in front of them. A changed order or a broken oven at 5 a.m. is dealt with calmly, while others are still looking for the list. What suffers is everything that has no date yet. It is put off, not from laziness but because something nearer always calls.","{name} geriausiai dirba su tuo, kas priešais akis. Su pasikeitusiu užsakymu ar 5 val. ryto sugedusia krosnimi susitvarko ramiai, kol kiti dar ieško sąrašo. Nukenčia visa, kas dar neturi datos. Tai atidedama ne iš tingumo, o todėl, kad visada šaukia kas nors artimesnis."
learn,8-10,body,"{name} asks how things work, tries them out and tells others about it. New machines and new recipes are welcome. Routine is not: after about a year without anything new, expect a wish for a change.","{name} klausia, kaip kas veikia, išbando ir papasakoja kitiems. Nauji įrenginiai ir nauji receptai laukiami. Rutina ne: maždaug po metų be nieko naujo tikėkitės noro ką nors keisti."
learn,4-7,body,"{name} learns what the work asks for, and learns it well. Courses for their own sake are of little interest. Show what will be easier afterwards, and the interest is there.","{name} išmoksta to, ko reikia darbui, ir išmoksta gerai. Kursai vien dėl kursų mažai domina. Parodykite, kas paskui bus lengviau, ir susidomėjimas atsiras."
learn,1-3,body,"{name} trusts what has worked for years, and there is much to be said for that. New ways are accepted when somebody trusted has gone first.","{name} pasitiki tuo, kas veikia daugelį metų, ir tam yra rimtų priežasčių. Nauji būdai priimami, kai juos pirmiau išbando kas nors patikimas."
listen,1-3,tip,Say back in one sentence what you have heard before you answer.,"Prieš atsakydami vienu sakiniu pakartokite, ką išgirdote."
listen,1-3,tip,Count to three after the other person stops.,"Kai kitas nutyla, suskaičiuokite iki trijų."
listen,1-3,tip,"In every meeting, ask one question to which you do not know the answer, and write down what comes.","Kiekviename susirinkime užduokite vieną klausimą, į kurį atsakymo nežinote, ir užsirašykite, ką išgirsite."
speak,1-3,tip,Name one risk in every meeting. A small one will do.,Kiekviename susirinkime įvardykite vieną riziką. Tiks ir maža.
speak,1-3,tip,"Send doubts in writing the day before, in three lines at most.","Abejones atsiųskite raštu iš vakaro, daugiausia trimis eilutėmis."
decide,8-10,tip,Ask those who will do the work before you decide. Ten minutes are enough.,"Prieš spręsdami paklauskite tų, kurie darbą atliks. Užteks dešimties minučių."
decide,1-4,tip,"Set a day for the decision, and tell someone about it.",Nustatykite sprendimo dieną ir kam nors ją pasakykite.
calm,1-3,tip,Keep three fixed points in the week and move everything else around them.,Savaitėje turėkite tris pastovius dalykus ir visa kita derinkite prie jų.
calm,1-3,tip,"When it becomes too much, write down everything that is open. It is usually less than it feels like.","Kai pasidaro per daug, surašykite visa, kas neužbaigta. Paprastai to yra mažiau, nei atrodo."
calm,1-3,tip,Go outside for ten minutes before you answer a message that upset you.,"Prieš atsakydami į supykdžiusią žinutę, dešimčiai minučių išeikite į lauką."
plan,1-3,tip,Give every task a date on the day it appears. A wrong date is better than none.,Kiekvienam darbui datą skirkite tą pačią dieną. Netiksli data geriau nei jokios.
plan,1-3,tip,"Look at next week on Thursday, for a quarter of an hour, together with someone who likes lists.","Ketvirtadienį ketvirtį valandos peržiūrėkite kitą savaitę kartu su tuo, kas mėgsta sąrašus."
learn,8-10,tip,Agree on one new thing for each quarter.,Susitarkite dėl vieno naujo dalyko kiekvienam ketvirčiui.
,1-3,ask,"When did {scale} cost you the most in the last month, and who noticed?","Kada per pastarąjį mėnesį tai jums kainavo daugiausia ir kas tai pastebėjo?"
,8-10,ask,"Who could learn this from you, and what would you show them first?","Kas galėtų to iš jūsų išmokti ir ką parodytumėte pirmiausia?"
]==])

local order = { "listen", "speak", "decide", "calm", "plan", "learn" }
local all = {}
for _, k in ipairs(order) do if who.scores[k] then all[#all + 1] = { key = k, name = tr(k), score = who.scores[k] } end end

header(tr("foot", { company = company }))
footer("{page} / {pages}")

heading(tr("title"), { color = green })
note(tr("for", who))
text(tr("intro", who), { size = 13.5, leading = 1.5, align = "justify" })

heading(tr("short"), { color = green, level = 2 })
local function names(list) local out = {} for _, r in ipairs(list) do out[#out + 1] = r.name .. " (" .. r.score .. ")" end return #out > 0 and table.concat(out, ", ") or tr("none") end
text("**" .. tr("high") .. ":** " .. names(where(all, function(r) return r.score >= 8 end)))
text("**" .. tr("low") .. ":** " .. names(where(all, function(r) return r.score <= 3 end)))

for _, r in ipairs(all) do
  heading(r.name, { color = green, level = 2 })
  note(tr("of", { n = r.score }) .. "  " .. "[" .. ("●"):rep(r.score) .. "]{" .. green .. "}" .. (r.score < 10 and "[" .. ("●"):rep(10 - r.score) .. "]{#d3ddd9}" or ""))
  local facts = { scale = r.key, score = r.score, name = who.name }
  facts.part = "body"
  text(say("bands", facts), { size = 13.5, leading = 1.5, align = "justify" })
  facts.part = "tip"
  local tips = says("bands", facts)
  if #tips > 0 then
    text("**" .. tr("try") .. "**", { stick = true })
    for _, t in ipairs(tips) do text("- " .. t, { size = 13.5, leading = 1.5 }) end
  end
  if r.score <= 3 or r.score >= 8 then
    facts.part = "ask"
    facts.scale = r.name:lower()
    card{ keep = true, fill = "#eef4f2", stroke = "#eef4f2", text("**" .. tr("ask") .. "**"), text(say("bands", facts), { size = 13.5, leading = 1.5 }) }
  end
end
