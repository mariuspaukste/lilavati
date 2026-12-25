-- SVG with values in it: gradients, styles, copies, clips, words and loops.
page{ size = "A4", title = "Drawings" }
sample{ name = "Rasa", done = 0.72, skills = { { name = "Listening", v = 8 }, { name = "Planning", v = 5 }, { name = "Courage", v = 9 }, { name = "Order", v = 3 }, { name = "Humor", v = 6 } } }
heading("Drawings from data")
row{
  svg([[<svg viewBox="0 0 200 200"><defs><radialGradient id="sky" cx="50%" cy="35%" r="70%"><stop offset="0" stop-color="#ffe9a8"/><stop offset="60%" stop-color="#f29d6b"/><stop offset="1" stop-color="#7a3f63"/></radialGradient>
    <clipPath id="round"><circle cx="100" cy="100" r="92"/></clipPath><path id="hill" d="M0 150C40 110 70 120 100 140S160 170 200 130V200H0z"/></defs>
    <g clip-path="url(#round)"><rect width="200" height="200" fill="url(#sky)"/><circle cx="100" cy="82" r="22" fill="#fff6d8"/><use href="#hill" fill="#4d3a5c"/><use href="#hill" y="24" fill="#2e2540"/></g></svg>]]),
  svg([[<svg viewBox="0 0 200 200"><style>.grid{fill:none;stroke:#d5d9e2} .shape{fill:#257de0;fill-opacity:.25;stroke:#257de0;stroke-width:2} text{font-size:11px;text-anchor:middle;fill:#444}</style>
    {% local n = #payload.skills %}{% local function at(i, r) local a = (i - 1) / n * 2 * math.pi - math.pi / 2 return fmt(100 + r * math.cos(a), 1) .. "," .. fmt(98 + r * math.sin(a), 1) end %}
    {% for _, r in ipairs{ 25, 50, 75 } do %}<polygon class="grid" points="{% for i = 1, n do %}{{ at(i, r) }} {% end %}"/>{% end %}
    <polygon class="shape" points="{% for i, s in ipairs(payload.skills) do %}{{ at(i, s.v * 7.5) }} {% end %}"/>
    {% for i, s in ipairs(payload.skills) do %}{% local p = at(i, 88) %}<text x="{{ p:match('^[^,]+') }}" y="{{ p:match('[^,]+$') }}">{{ s.name }}</text>{% end %}</svg>]]),
}
svg([[<svg viewBox="0 0 680 90"><defs><linearGradient id="bar"><stop stop-color="#1d7a66"/><stop offset="1" stop-color="#9ad27a"/></linearGradient><linearGradient id="down" x2="0" y2="1"><stop stop-color="#ffffff" stop-opacity=".7"/><stop offset="1" stop-color="#ffffff" stop-opacity="0"/></linearGradient></defs>
  <text y="18" font-size="15">{{ payload.name }} is <tspan font-weight="bold" fill="#1d7a66">{{ fmt(payload.done * 100) }} %</tspan> there</text>
  <rect y="30" width="680" height="40" rx="20" fill="#e6eaef"/><rect y="30" width="{{ payload.done * 680 }}" height="40" rx="20" fill="url(#bar)"/><rect x="8" y="33" width="{{ payload.done * 680 - 16 }}" height="14" rx="7" fill="url(#down)"/>
  <g stroke="#ffffff" stroke-width="2" stroke-dasharray="4">{% for i = 1, 3 do %}<line x1="{{ i * 170 }}" x2="{{ i * 170 }}" y1="30" y2="70"/>{% end %}</g>
  <text x="680" y="86" font-size="11" text-anchor="end" fill="#667">Goal</text></svg>]])
html([[<p style="margin:0">A picture in a line <img alt="" width="28" src="data:image/svg+xml,%3Csvg viewBox='0 0 24 24' xmlns='http://www.w3.org/2000/svg'%3E%3Cpath fill='%23c8433f' d='M12 21C5 15 2 12 2 8a5 5 0 0 1 10-2 5 5 0 0 1 10 2c0 4-3 7-10 13z'/%3E%3C/svg%3E"> and more words.</p>]])
