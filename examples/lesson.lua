-- One lesson, two forms. On the web the experiment runs and the video plays.
-- The PDF gets a picture of the experiment, a code to scan for the video, and
-- lines to write on, which the web leaves out.
local ink = "#1e2433"
return {
  title = "How a pendulum swings",
  page = { w = 794, h = 1123, flow = "pages" },
  data = {
    { name = "runs", cols = { "length", "time" }, rows = { { 0.25, 1.0 }, { 0.5, 1.42 }, { 1, 2.01 }, { 1.5, 2.46 }, { 2, 2.84 } } },
  },
  nodes = {
    { kind = "rect", x = 0, y = 0, w = 794, h = 118, fill = "#243b6b" },
    { kind = "html", x = 56, y = 26, w = 682, fill = "#ffffff", html = [[
<h1 style="margin:0">How a pendulum swings</h1>
<p style="margin:4px 0 0;color:#c9d6f5">Physics, class 9 &middot; about 40 minutes</p>]] },
    { kind = "html", x = 56, y = 140, w = 682, fill = ink, html = [[
<p>Hang a weight on a string and let it swing. Does a <b>longer string</b> make it slower? Does a <b>heavier weight</b>? Guess first, then try.</p>
{% if paper then %}<p><i>On paper you see one moment of the experiment. Open this page on a phone to move it yourself.</i></p>{% end %}]] },
    { kind = "input", x = 56, y = 236, w = 682, h = 52, control = "slider", input = "length", label = "Length of the string, m", min = 0.25, max = 2, value = 1, on = "screen" },
    { kind = "html", x = 56, y = 300, w = 682, h = 300, name = "Experiment", html = [[
<canvas id="c" style="width:100%;height:300px;display:block"></canvas>
<script>
const c = document.getElementById('c'), k = Math.min(3, devicePixelRatio || 1) * 1.5, g = c.getContext('2d');
let length = 1, t = 0, last = 0;
function draw() {
  const w = c.clientWidth, h = 300;
  if (c.width !== Math.round(w * k)) { c.width = Math.round(w * k); c.height = h * k; }
  g.setTransform(k, 0, 0, k, 0, 0);
  g.fillStyle = '#eef3fc'; g.fillRect(0, 0, w, h);
  const T = 2 * Math.PI * Math.sqrt(length / 9.81), a = 0.55 * Math.cos(2 * Math.PI * t / T), r = 40 + length * 95;
  const x = w / 2 + r * Math.sin(a), y = 16 + r * Math.cos(a);
  g.strokeStyle = '#9fb3dc'; g.setLineDash([4, 5]); g.beginPath(); g.arc(w / 2, 16, r, Math.PI / 2 - 0.55, Math.PI / 2 + 0.55); g.stroke(); g.setLineDash([]);
  g.strokeStyle = '#243b6b'; g.lineWidth = 2; g.beginPath(); g.moveTo(w / 2, 16); g.lineTo(x, y); g.stroke(); g.lineWidth = 1;
  g.fillStyle = '#e0672f'; g.beginPath(); g.arc(x, y, 17, 0, 7); g.fill();
  g.fillStyle = '#243b6b'; g.fillRect(w / 2 - 60, 10, 120, 6);
  g.font = '15px Arial'; g.fillText('String: ' + length.toFixed(2) + ' m', 16, 268); g.fillText('One swing there and back: ' + T.toFixed(2) + ' s', 16, 288);
}
lila.on(i => { if (i.length) length = i.length; });
lila.still(() => { t = 0; draw(); return c; });
requestAnimationFrame(function go(now) { t += Math.min(0.05, (now - last) / 1000); last = now; draw(); requestAnimationFrame(go); });
</script>]] },
    { kind = "html", x = 56, y = 622, w = 330, fill = ink, html = [[
<style>th, td { padding: 5px 10px; border-bottom: 1px solid #cfd6e6; text-align: right } thead th { background: #e4ebf9 }</style>
<h3 style="margin:0 0 8px">What we measured</h3>
<table style="width:100%"><thead><tr><th>String, m</th><th>Time, s</th><th>Time² ÷ m</th></tr></thead>
{% for _, r in ipairs(rows(runs)) do %}
<tr><td>{{ fmt(r.length, 2) }}</td><td>{{ fmt(r.time, 2) }}</td><td>{{ fmt(r.time ^ 2 / r.length, 1) }}</td></tr>
{% end %}
</table>
<p>The last column hardly changes. So the time grows with the <b>square root</b> of the length.</p>]] },
    { kind = "video", x = 410, y = 626, w = 328, h = 210, title = "Pendulum waves", video = "https://www.youtube.com/watch?v=yVkdfJ9PkRQ" },
    { kind = "html", x = 56, y = 910, w = 682, fill = ink, html = [[
<h3 style="margin:0 0 6px">Your turn</h3>
<ol><li>How long must the string be for one swing to take exactly one second?</li><li>What would change on the Moon?</li></ol>]] },
    { kind = "custom", x = 56, y = 1006, w = 682, h = 72, on = "paper", name = "Lines to write on", code = [[
for i = 1, 3 do path{ points = { { 0, i * 24 }, { w, i * 24 } }, stroke = "#b9c1d2" } end]] },
  },
}
