-- A web page with its own HTML, CSS and JavaScript. Lua fills it in:
-- {{ value }} puts one in, {% code %} runs anything, line by line.
page{ size = "web", margin = 0, title = "Harbour rowing club" }

local club = setting("club", "Harbour Rowing", { label = "Club name" })
local accent = setting("accent", "#0b6e75", { label = "Accent color", kind = "color" })
local dark = setting("dark", false, { label = "Dark page" })
page{ color = dark and "#10201f" or "#f4f8f7" }

data("crews", {
  { crew = "Kestrel", seats = 8, km = 412, wins = 5 },
  { crew = "Otter",   seats = 4, km = 365, wins = 3 },
  { crew = "Heron",   seats = 4, km = 298, wins = 4 },
  { crew = "Tern",    seats = 2, km = 187, wins = 1 },
})
local most = 0
for _, c in ipairs(crews) do most = math.max(most, c.km) end

web[[
<style>
  :root { --accent: {{ accent }}; --ink: {{ dark and "#eef4f4" or "#14282b" }}; --page: {{ dark and "#10201f" or "#f4f8f7" }}; --card: {{ dark and "#1a302f" or "#fff" }} }
  body { background: var(--page); color: var(--ink); font: 17px/1.5 Georgia, serif; }
  .hero { padding: clamp(28px, 7vw, 80px); color: #fff; background: linear-gradient(120deg, var(--accent), color-mix(in srgb, var(--accent) 45%, black)); clip-path: polygon(0 0, 100% 0, 100% 90%, 0 100%); }
  .hero h1 { font-size: clamp(32px, 6vw, 64px); line-height: 1.05; margin: 0 0 12px; text-wrap: balance; }
  .crews { display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 18px; padding: clamp(16px, 4vw, 48px); }
  .crew { background: var(--card); border-radius: 14px; padding: 20px; transition: transform .2s; }
  .crew:hover { transform: translateY(-4px); }
  .crew h2 { margin: 0; font-size: 22px; }
  .bar { height: 8px; border-radius: 4px; background: color-mix(in srgb, var(--accent) 18%, transparent); overflow: hidden; }
  .bar i { display: block; height: 100%; width: var(--w); background: var(--accent); animation: grow .9s ease-out; }
  @keyframes grow { from { width: 0 } }
  @media (prefers-reduced-motion: reduce) { .bar i { animation: none } }
  button { font: inherit; padding: 8px 18px; border: 0; border-radius: 99px; background: #fff; color: var(--accent); cursor: pointer; }
</style>
<section class="hero">
  <h1>{{ club }} is on the water</h1>
  <p>{{ #crews }} crews, {{ sum(crews.km) }} km this season.</p>
  <button id="sort">Sort by wins</button>
</section>
<section class="crews" id="crews">
  {% for i, c in ipairs(crews) do %}
  <article class="crew" data-wins="{{ c.wins }}">
    <h2>{{ c.crew }}</h2>
    <p>{{ c.km }} km, {{ c.wins }} {{ c.wins == 1 and "win" or "wins" }}</p>
    <div class="bar" style="--w: {{ math.floor(100 * c.km / most) }}%"><i></i></div>
    {% if c.km == most then %}<p><strong>Longest season</strong></p>{% end %}
  </article>
  {% end %}
</section>
<script>
  const all = {{ json(crews) }};
  document.getElementById('sort').onclick = () => {
    const box = document.getElementById('crews');
    [...box.children].sort((a, b) => b.dataset.wins - a.dataset.wins).forEach(x => box.append(x));
  };
</script>
]]
