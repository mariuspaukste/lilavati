-- The report of old.py, moved over: its style sheet and markup as they were.
-- wkhtmltopdf makes every pixel 0.576 points large, and here it is 0.75.
page{ size = "A4", margin = { 68, 68.5, 68, 68 }, gap = 0, title = "Feedback", like = "browser", kerning = true, langs = { "en", "lt" } }
sample{ name = "Rita Example", lang = "EN", asked = 7, skills = { { id = "Clear words", name = "Clear words", self = 3, others = 4.2 } }, quotes = { "A sentence." } }
page{ lang = "payload.lang or en of en lt" }
words[==[
key,en,lt
title,What others see,Ką mato kiti
asked,asked,paklausta
people,people,žmonių
skill,Skill,Įgūdis
you,You,Jūs
others,Others,Kiti
means,What it means,Ką tai reiškia
own,In their own words,Jų pačių žodžiais
]==]
local p = payload
local css = ("<style>" .. [[.f{font-family:sans;font-size:13px;line-height:18px;color:#2b2b33;margin:0}h1{font-size:28px;line-height:34px;color:#5b2a86;margin:0 0 2px}.sub{color:#77778a;margin:0 0 20px}
h2{font-size:17px;line-height:22px;color:#5b2a86;margin:24px 0 8px}table{border-collapse:collapse;width:100%}th{text-align:left;font-size:12px;color:#fff;background:#5b2a86;padding:5px 8px}td{padding:6px 8px;border-bottom:1px solid #dcd8e6;vertical-align:top}
.n{text-align:center;width:44px}.s{width:130px;font-weight:bold}.b{width:120px}.t{height:7px;background:#ece8f3;margin-top:3px;position:relative}.o{height:7px;background:#a37cc7}tr{page-break-inside:avoid}
blockquote{margin:0 0 10px;padding:6px 12px;border-left:4px solid #a37cc7;background:#f7f5fa}]] .. "</style>"):gsub("([%d.]+)px", function(v) return v * 0.768 .. "px" end)
texts("library", [==[
skill,others,EN,LT
Clear words,1-2,Others often have to ask again what was meant.,"Kiti dažnai turi klausti dar kartą, ką tai reiškė."
Clear words,3-3,Others understand most of it at once.,Kiti daugumą dalykų supranta iš karto.
Clear words,4-5,Others know what to do after one sentence.,"Kitiems po vieno sakinio aišku, ką daryti."
Keeping promises,1-2,"What was agreed is sometimes forgotten, and nobody hears about it.","Kas sutarta, kartais pamirštama, ir niekas apie tai neišgirsta."
Keeping promises,3-3,"What was agreed is done, now and then a little late.","Kas sutarta, padaroma, kartais šiek tiek vėluojant."
Keeping promises,4-5,"What was agreed is done, and if it can't be, people hear about it early.","Kas sutarta, padaroma, o jei nepavyksta, žmonės apie tai sužino anksti."
Asking for help,1-2,Problems stay hidden until they are large.,"Problemos lieka paslėptos, kol tampa didelės."
Asking for help,3-3,"Help is asked for when it is needed, though not always gladly.","Pagalbos paprašoma, kai jos reikia, nors ne visada noriai."
Asking for help,4-5,"Help is asked for early, and from the right people.","Pagalbos paprašoma anksti ir tų, kurių reikia."
Giving praise,1-2,Good work of others goes without a word.,Geras kitų darbas lieka be žodžio.
Giving praise,3-3,Good work is praised when it is unusual.,"Geras darbas pagiriamas, kai jis neįprastas."
Giving praise,4-5,"Good work is praised often, and it is said what was good about it.","Geras darbas giriamas dažnai, ir pasakoma, kas jame gera."
Fair decisions,1-2,Some feel that decisions depend on who asks.,"Kai kurie jaučia, kad sprendimai priklauso nuo to, kas prašo."
Fair decisions,3-3,Decisions are mostly seen as fair.,Sprendimai dažniausiai laikomi teisingais.
Fair decisions,4-5,"Decisions are seen as fair, also by those who had hoped for others.","Sprendimus teisingais laiko ir tie, kurie tikėjosi kitokių."
]==])
html(css .. [==[<div class="f"><h1>{{ tr("title") }}</h1><p class="sub">{{ p.name }}, {{ p.asked }} {{ tr("people") }} {{ tr("asked") }}</p>
<table><thead><tr><th>{{ tr("skill") }}</th><th class="n">{{ tr("you") }}</th><th class="n">{{ tr("others") }}</th><th></th><th>{{ tr("means") }}</th></tr></thead><tbody>{% for _, s in ipairs(p.skills) do %}<tr><td class="s">{{ s.name }}</td><td class="n">{{ s.self }}</td><td class="n">{{ ("%.1f"):format(s.others) }}</td><td class="b"><div class="t"><div class="o" style="width:{{ s.others * 20 }}%"></div></div></td><td>{{ say("library", { skill = s.id, others = s.others < 2.5 and 1 or s.others < 3.5 and 3 or 5 }) }}</td></tr>{% end %}</tbody></table>
<h2>{{ tr("own") }}</h2>{% for _, q in ipairs(p.quotes) do %}<blockquote>{{ q }}</blockquote>{% end %}</div>]==])
