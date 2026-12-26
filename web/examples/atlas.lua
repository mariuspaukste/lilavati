-- Drawings of one's own with the library D3, in web content. Each shows one
-- SVG, so the page puts it into a PDF as it is: sharp, with words to select.
-- Point at something and it answers. The numbers are made up.
local color = setting("color", "#257de0", { label = "Brand color", group = "Branding" })
page{ size = "web", title = "Atlas of a small railway", margin = 40, gap = 16 }
theme{ accent = color }

data("trips", [[
from,to,people
Vilnius,Kaunas,820
Vilnius,Klaipėda,410
Vilnius,Šiauliai,230
Vilnius,Riga,190
Kaunas,Vilnius,790
Kaunas,Klaipėda,260
Kaunas,Šiauliai,140
Klaipėda,Vilnius,430
Klaipėda,Šiauliai,180
Klaipėda,Kaunas,240
Šiauliai,Vilnius,250
Šiauliai,Riga,160
Riga,Vilnius,210
Riga,Šiauliai,150
]])
data("cargo", [[
group,name,tons
Food,Grain,420
Food,Milk,180
Food,Beer,130
Food,Fish,90
Building,Timber,380
Building,Cement,260
Building,Glass,70
Goods,Furniture,210
Goods,Post,160
Goods,Textiles,120
Goods,Books,50
Energy,Pellets,240
Energy,Oil,310
]])
-- How many people sit in a train at each hour, for each day.
local hours = {}
for d, day in ipairs{ "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday" } do
  for h = 5, 23 do
    local work = d <= 5 and 90 * math.exp(-((h - 7.6) ^ 2) / 2.4) + (d == 5 and 110 or 80) * math.exp(-((h - 17.2) ^ 2) / 4) or 0
    local free = (d > 5 and 70 or 18) * math.exp(-((h - (d == 7 and 18 or 12)) ^ 2) / 14)
    hours[#hours + 1] = { day = day, hour = h, people = math.floor(work + free + 4) }
  end
end
data("hours", hours)

note("Drawn with D3", { color = color, bold = true })
heading("Atlas of a small railway", { size = 30 })
text("Three drawings that no chart menu has. Point at one of them, or touch it, to look closer.")
row{
  column{
    heading("Who goes where", { size = 18 }),
    note("Each band joins two towns. Its ends are as wide as the number of people who leave there."),
    web[=[<style>svg { width: 100%; height: auto } text { font: 12px Arial, sans-serif; fill: #344054 } .faint { opacity: .12 } path { transition: opacity .2s }</style>
<svg viewBox="0 0 480 440"></svg>
<script src="d3"></script>
<script>
const rows = {{ json(rows(trips)) }}, towns = [...new Set(rows.map(r => r.from))];
const colors = ['{{ color }}', '#f47230', '#00b894', '#f2a600', '#ee7fac'];
const grid = towns.map(a => towns.map(b => rows.find(r => r.from === a && r.to === b)?.people ?? 0));
const c = d3.chord().padAngle(.05).sortSubgroups(d3.descending)(grid);
const g = d3.select('svg').append('g').attr('transform', 'translate(240,220)');
const bands = g.append('g').selectAll('path').data(c).join('path').attr('d', d3.ribbon().radius(130)).attr('fill', d => colors[d.source.index]).attr('fill-opacity', .6);
const ends = g.append('g').selectAll('path').data(c.groups).join('path').attr('d', d3.arc().innerRadius(134).outerRadius(148)).attr('fill', d => colors[d.index]);
g.append('g').selectAll('text').data(c.groups).join('text').each(d => { d.at = (d.startAngle + d.endAngle) / 2; })
  .attr('transform', d => `rotate(${d.at * 180 / Math.PI - 90}) translate(156) ${d.at > Math.PI ? 'rotate(180)' : ''}`).attr('text-anchor', d => d.at > Math.PI ? 'end' : 'start').attr('dominant-baseline', 'central')
  .text(d => `${towns[d.index]} ${d.value}`);
ends.on('pointerenter', (e, d) => bands.classed('faint', b => b.source.index !== d.index && b.target.index !== d.index)).on('pointerleave', () => bands.classed('faint', false));
</script>]=],
  },
  column{
    heading("What the trains carry", { size = 18 }),
    note("The larger the circle, the more tons in a week."),
    web[=[<style>svg { width: 100%; height: auto } text { font: 11px Arial, sans-serif; fill: #ffffff; text-anchor: middle; pointer-events: none } .name { font-weight: bold; fill: #344054 } .leaf { transition: r .2s }</style>
<svg viewBox="0 0 480 440"></svg>
<script src="d3"></script>
<script>
const rows = {{ json(rows(cargo)) }}, colors = d3.scaleOrdinal(['#b8860b', '#6a4ce2', '{{ color }}', '#c2410c']);
const root = d3.pack().size([480, 436]).padding(d => d.depth ? 4 : 18)(d3.hierarchy({ children: d3.groups(rows, r => r.group).map(([name, children]) => ({ name, children })) }).sum(d => d.tons).sort((a, b) => b.value - a.value));
const s = d3.select('svg');
s.selectAll('.group').data(root.children).join('circle').attr('class', 'group').attr('cx', d => d.x).attr('cy', d => d.y).attr('r', d => d.r + 3).attr('fill', d => colors(d.data.name)).attr('fill-opacity', .12);
s.selectAll('.leaf').data(root.leaves()).join('circle').attr('class', 'leaf').attr('cx', d => d.x).attr('cy', d => d.y).attr('r', d => d.r).attr('fill', d => colors(d.parent.data.name))
  .on('pointerenter', function (e, d) { d3.select(this).attr('r', d.r + 3); }).on('pointerleave', function (e, d) { d3.select(this).attr('r', d.r); });
const words = s.selectAll('.word').data(root.leaves().filter(d => d.r > 20)).join('text').attr('x', d => d.x);
words.attr('y', d => d.y - 2).text(d => d.data.name);
s.selectAll('.tons').data(root.leaves().filter(d => d.r > 20)).join('text').attr('x', d => d.x).attr('y', d => d.y + 12).text(d => d.data.tons);
s.selectAll('.name').data(root.children).join('text').attr('class', 'name').attr('x', d => d.x).attr('y', d => d.y - d.r - 7).text(d => d.data.name);
</script>]=],
  },
  gap = 30,
}
heading("A week, hour by hour", { size = 18 })
note("How many people sit in the trains. Working days have two peaks, Sunday has one in the evening.")
web[=[<style>svg { width: 100%; height: auto } text { font: 12px Arial, sans-serif; fill: #475467 }</style>
<svg viewBox="0 0 1000 380"></svg>
<script src="d3"></script>
<script>
const rows = {{ json(rows(hours)) }}, days = d3.groups(rows, r => r.day);
const x = d3.scaleLinear([5, 23], [96, 990]), y = d3.scalePoint(days.map(d => d[0]), [92, 344]), z = d3.scaleLinear([0, d3.max(rows, r => r.people)], [0, -84]);
const s = d3.select('svg'), area = d3.area().curve(d3.curveMonotoneX).x(r => x(r.hour)).y0(0).y1(r => z(r.people));
s.append('defs').append('linearGradient').attr('id', 'high').attr('gradientUnits', 'userSpaceOnUse').attr('x1', 0).attr('x2', 0).attr('y1', 0).attr('y2', -84)
  .selectAll('stop').data([['0', '#dbe9fb'], ['1', '{{ color }}']]).join('stop').attr('offset', d => d[0]).attr('stop-color', d => d[1]);
s.append('g').selectAll('line').data(d3.range(6, 24, 3)).join('line').attr('x1', x).attr('x2', x).attr('y1', 14).attr('y2', 350).attr('stroke', '#e4e7ec');
s.append('g').selectAll('text').data(d3.range(6, 24, 3)).join('text').attr('x', x).attr('y', 370).attr('text-anchor', 'middle').text(h => h + ':00');
const day = s.append('g').selectAll('g').data(days).join('g').attr('transform', d => `translate(0,${y(d[0])})`);
day.append('path').attr('d', d => area(d[1])).attr('fill', 'url(#high)').attr('fill-opacity', .85);
day.append('path').attr('d', d => area.lineY1()(d[1])).attr('fill', 'none').attr('stroke', '{{ color }}').attr('stroke-width', 1.5);
day.append('text').attr('x', 0).attr('y', -2).text(d => d[0]);
</script>]=]
note("All numbers are made up. The drawings are made with D3 by Mike Bostock and Observable.")
