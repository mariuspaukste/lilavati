//! A PDF as a template: drawings stay sharp drawings, fonts come along, and every
//! text is a place in a library, with its section and what it is for. So the shell looks like the
//! original at once, and real narratives take the places later.
use super::lua;
use lilavati_core::image::to_base64;
use lilavati_core::pdf::read::{sketch::{self, Layer, Shell, Slot}, trace};

pub struct Ported { pub script: String, pub words: String, pub fonts: Vec<(String, Vec<u8>)>, pub notes: Vec<String>, pub pages: usize, pub texts: usize }
const PX: f64 = 4.0 / 3.0;
fn n(v: f64) -> String { let s = format!("{v:.3}"); let s = s.trim_end_matches('0').trim_end_matches('.'); if s == "-0" || s.is_empty() { "0".into() } else { s.into() } }
pub fn cell(s: &str) -> String { if s.contains([',', '"', '\n', '\r']) || s.starts_with(' ') || s.ends_with(' ') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.into() } }
/// A long string that nothing in it can end.
pub fn long(s: &str) -> String { let k = (1..9).find(|k| !s.contains(&format!("]{}]", "=".repeat(*k)))).unwrap_or(9); let e = "=".repeat(k); format!("[{e}[{}{s}]{e}]", if s.starts_with('\n') { "\n" } else { "" }) }

/// The words that are put into the places, and how a program calls what belongs to one person.
pub const HELPERS: &str = r#"-- The words of a place. **bold** and *leaning* are marks, a line end is a line end.
local function words(at) return (say("words", { at = at }):gsub("\\%*", "*")) end
local function marked(at)
  local s = say("words", { at = at }):gsub("&", "&amp;"):gsub("<", "&lt;"):gsub("\\%*", "\1")
  s = s:gsub("%*%*%*(.-)%*%*%*", "<b><i>%1</i></b>"):gsub("%*%*(.-)%*%*", "<b>%1</b>"):gsub("%*(.-)%*", "<i>%1</i>"):gsub("\1", "*"):gsub("\n", "<br>"):gsub("  ", "&#160; ")
  return s
end
local function rich(at) return raw(marked(at)) end
"#;
/// What stands below a text that grows moves down, and up again where a row is missing.
pub const GROWS: &str = r#"-- Below each row of a page: how far things move, because texts there are longer or shorter than in the original, or because the row isn't there.
local function below(rows)
  local o, sum = { [0] = 0 }, 0
  for i, r in ipairs(rows) do
    local tall = r.least or 0
    for _, c in ipairs(r) do tall = math.max(tall, high('<div style="' .. c[2] .. '">' .. marked(c[1]) .. "</div>", c[3])) end
    if r.shift then sum = sum + r.shift elseif r.is == false then sum = sum - r.room else sum = sum + tall - r.base end
    o[i] = sum
    -- A list that is longer than the original's: more rows like the last.
    for k, m in ipairs(r.more or {}) do if m then sum = sum + r.step o[i .. "_" .. k] = sum end end
    o[i] = sum
  end
  return o
end
"#;
/// A part of a page that moves as one: below which row of the page it stands, and when it is there.
#[derive(Clone, Debug, Default)]
pub struct Band { pub page: usize, pub below: Option<usize>, pub at: Option<String>, pub range: Option<[f64; 2]>, pub when: Option<String>, pub live: String, pub top: String }
/// How a page is put together from its parts.
#[derive(Default)]
pub struct Flow { pub bands: Vec<Band>, pub slots: std::collections::HashMap<String, usize>, pub wraps: std::collections::HashSet<String>, pub rows: Vec<(usize, Vec<Row>)>, pub step: bool, pub held: std::collections::HashMap<String, char>, pub places: std::collections::HashMap<String, (String, String)>, pub centered: std::collections::HashSet<String>, pub drawn: std::collections::HashSet<String>, /// Paragraphs that go on on the next page: which, from which page, down to where, and where they go on.
    pub spills: Vec<(String, usize, f64, f64)>,
    /// A label that stands right before a text that is held at its end: the label, the text, the gap.
    pub leads: Vec<(String, String, f64)> }
#[derive(Default)]
pub struct Row { /// Moves everything below it by this much, for reasons of its own.
    pub shift: Option<String>, pub base: f64, pub least: f64, pub room: f64, /// From one row of the list to the next.
    pub step: f64, pub is: Option<String>, pub cells: Vec<String>, pub more: Vec<String> }


pub fn shell(stem: &str, bytes: &[u8]) -> Result<Ported, String> { make(stem, sketch::shell(trace::trace(bytes)?)) }
pub fn make(stem: &str, s: Shell) -> Result<Ported, String> { let f = Flow { bands: (0..s.t.pages.len()).map(|page| Band { page, ..Band::default() }).collect(), ..Flow::default() }; make_in(stem, s, f) }
/// The drawings in `s` belong to the bands of `flow`, one after another.
pub fn make_in(stem: &str, s: Shell, flow: Flow) -> Result<Ported, String> {
    let t = &s.t;
    if s.slots.is_empty() && t.pages.iter().all(|p| !p.items.iter().any(|i| matches!(i, trace::Item::Text(_)))) { return Err("there are no words in this PDF, only pictures of them. It was scanned; take the file it was made from".into()); }
    let (w, h) = t.pages.iter().fold((0.0f64, 0.0f64), |a, p| (a.0.max(p.w), a.1.max(p.h)));
    let title = if t.title.is_empty() { stem } else { &t.title };
    let mut o = format!("-- Read from a PDF. Drawings are SVG, words are in the table below, one row for each place.\npage{{ w = {}, h = {}, margin = 0, flow = \"off\", like = \"browser\", title = {} }}\n", n(w * PX), n(h * PX), lua(title));
    // What belongs to one person.
    let mut fields: Vec<(String, String)> = vec![];
    for x in &s.slots { if x.kind == "field" && !fields.iter().any(|f| f.0 == x.name) { fields.push((x.name.clone(), sketch::plain_words(&x.words))); } }
    if !fields.is_empty() { o += "-- What a program sends. These are the values of the original.\nsample{"; for (k, v) in &fields { o += &format!(" {k} = {},", lua(v)); } o.pop(); o += " }\n"; }
    let filled = |x: &Slot| { let mut v = x.words.clone(); for (k, f) in &fields { if f.chars().count() > 2 { v = v.replace(f.as_str(), &format!("{{{k}}}")); } } v };
    let (mut table, mut words) = (String::from("at,note,en\n"), String::from("at,page,section,kind,field,longest,words\n"));
    for x in &s.slots {
        let v = filled(x);
        table += &format!("{},{},{}\n", x.id, cell(&if x.section.is_empty() || x.kind == "heading" { x.kind.to_string() } else { format!("{} in {}", x.kind, x.section) }), cell(&v));
        words += &format!("{},{},{},{},{},{},{}\n", x.id, x.page + 1, cell(&x.section), x.kind, x.name, x.words.chars().count(), cell(&v));
    }
    o += &format!("texts(\"words\", {})\n{HELPERS}", long(&format!("\n{}", table.trim_end())));
    let count = flow.bands.iter().map(|b| b.page + 1).max().unwrap_or(1);
    if flow.step { o += "-- The color for a value: color, up to where, next color, …\nlocal function step(v, ...) local c = { ... } for i = 2, #c, 2 do if v <= c[i] then return c[i - 1] end end return c[#c] end\n"; }
    if !flow.rows.is_empty() { o += GROWS; }
    if count > 1 { o += &format!("local P = {} -- from the top of one page to that of the next\n", n(h * PX + lilavati_core::model::PAGE_GAP as f64)); }
    let mut at = usize::MAX;
    for (v, band) in flow.bands.iter().enumerate() {
        let (i, p) = (band.page, &t.pages[v]);
        if at != i {
            if at != usize::MAX { o += "newpage()\n"; }
            at = i;
            o += &format!("\n-- Page {}\n", i + 1);
            if let Some((_, r)) = flow.rows.iter().find(|r| r.0 == i) {
                o += &format!("local d{} = below{{\n", i + 1);
                for r in r { if let Some(w) = &r.shift { o += &format!("  {{ shift = {w} }},\n"); continue; } let cells: String = r.cells.iter().filter_map(|c| s.slots.iter().find(|x| x.id == *c)).map(|x| { let (_, css, w) = cloth(&s, x, true); format!(", {{ \"{}\", {}, {} }}", x.id, lua(&css), n(w)) }).collect(); o += &format!("  {{ base = {}, least = {}, room = {}{}{cells} }},\n", n(r.base * PX), n(r.least * PX), n(r.room * PX), r.is.as_ref().map_or(String::new(), |w| format!(", is = {w}")) + &if r.more.is_empty() { String::new() } else { format!(", step = {}, more = {{ {} }}", n(r.step * PX), r.more.join(", ")) }); }
                o += "}\n";
            }
            if let Some((x, _, limit, _)) = flow.spills.iter().find(|x| x.1 == i).and_then(|q| s.slots.iter().find(|x| x.id == q.0).map(|x| (x, q.1, q.2, q.3))) {
                let (_, css, w) = cloth(&s, x, true); let lead = x.lead * PX; let b = flow.slots.get(&x.id).and_then(|v| flow.bands[*v].below);
                o += &format!("-- The last paragraph goes on on the next page: how many lines of it, and how many are here.\nlocal all{0} = math.floor(high('<div style=\"{css}\">' .. marked(\"{1}\") .. \"</div>\", {2}) / {3} + 0.5)\nlocal over{0} = math.min(all{0}, math.max(0, all{0} - math.floor(({4} - {5}) / {3}) - 1))\n", i + 1, x.id, n(w), n(lead), n((limit - x.lines[0].y) * PX), b.map_or("0".into(), |b| format!("d{}[{b}]", i + 1)));
            }
            if let Some((x, q, _, y)) = flow.spills.iter().find(|x| x.1 + 1 == i).and_then(|q| s.slots.iter().find(|x| x.id == q.0).map(|x| (x, q.1, q.2, q.3))) {
                let (y0, css, w) = cloth(&s, x, true); let lead = x.lead * PX; let at = y0 + (y - x.lines[0].y) * PX;
                o += &format!("if over{0} > 0 then html({1}, {{ x = {2}, y = P * {i} + {3}, w = {4}, cut = {{ (all{0} - over{0}) * {5}, 0 }} }}) end\n", q + 1, long(&format!("{}<div style=\"{css}\">{{{{ rich(\"{}\") }}}}</div>", strong(&s, x), x.id)), n(x.lines[0].x * PX), n(at), n(w), n(lead));
            }
        }
        let mut top = if i == 0 { String::new() } else { format!("P * {i} + ") };
        if let Some(b) = &band.at { top += &format!("(d{}[{b}] or 0) + ", i + 1); } else if let Some(b) = band.below { top += &format!("d{}[{b}] + ", i + 1); }
        // Only as high as it needs to be, so that nothing reaches into the next page.
        let moves = band.at.is_some() || band.below.is_some();
        let draw = |body: &str, looks: &str, range: Option<[f64; 2]>| { let (css, defs) = s.needs(body); let [a, b] = range.filter(|_| moves).map_or([0.0, p.h], |r| [r[0].max(0.0).floor(), r[1].min(p.h).ceil()]);
            format!("svg({}, {{ x = 0, y = {top}{}, w = {}, h = {} }})\n", long(&format!("<svg viewBox=\"0 {} {} {}\"><style>{css}{looks}</style>{}{body}</svg>", n(a), n(p.w), n(b - a), if defs.is_empty() { String::new() } else { format!("<defs>{defs}</defs>") })), n(a * PX), n(p.w * PX), n((b - a) * PX)) };
        let mut out = String::new();
        if !band.top.is_empty() { out += &draw(&band.top, "", band.range); }
        for l in &s.layers[v] { match l {
            Layer::Svg(b) => out += &draw(&b.replace("{{", "{\u{200b}{").replace("{%", "{\u{200b}%"), "", band.range),
            Layer::Photo { data, x, y, w, h, .. } => { let (b, k) = &t.pictures[*data]; out += &format!("image(\"data:image/{k};base64,{}\", {{ x = {}, y = {}, w = {}, h = {} }})\n", to_base64(b), n(x * PX), top.clone() + &n(y * PX), n(w * PX), n(h * PX)); }
        } }
        if !band.live.is_empty() { out += &draw(&band.live, "", band.range); }
        let (mut singles, mut looks, mut blocks): (String, Vec<String>, String) = (String::new(), vec![], String::new()); let mut span = [f64::MAX, f64::MIN];
        for x in s.slots.iter().filter(|x| !flow.drawn.contains(&x.id)).filter(|x| flow.slots.get(&x.id).map_or(x.page == i && (v == 0 || flow.bands[v - 1].page != i), |b| *b == v)) {
            let l = &x.lines[0]; let q = &l.pieces[0]; let wraps = flow.wraps.contains(&x.id);
            let whole = !wraps && x.lines.len() == 1 && l.pieces.len() == 1 && sketch::stretches(&t.faces[q.face], q, l.x).len() == 1;
            if whole {
                span = [span[0].min(l.y - q.size * 1.2), span[1].max(l.y + q.size * 0.4)];
                let k = sketch::look(t, q); let c = looks.iter().position(|y| *y == k).unwrap_or_else(|| { looks.push(k); looks.len() - 1 });
                let (px, held) = match flow.held.get(&x.id) { Some('r') => (l.end, " text-anchor=\"end\""), Some(_) => ((l.x + l.end) / 2.0, " text-anchor=\"middle\""), None => (l.x, "") };
                if flow.leads.iter().any(|q| q.0 == x.id) { continue; }
                if let Some(q) = flow.leads.iter().find(|q| q.1 == x.id) { if let Some(o) = s.slots.iter().find(|o| o.id == q.0) { singles += &format!("<text class=\"t{c}\" x=\"{}\" y=\"{}\" text-anchor=\"end\"><tspan style=\"{}\">{{{{ words(\"{}\") }}}}</tspan><tspan dx=\"{}\">{{{{ words(\"{}\") }}}}</tspan></text>\n", n(l.end), n(l.y), sketch::look(t, &o.lines[0].pieces[0]).replace('"', "'"), o.id, n(q.2), x.id); continue; } }
                if let Some((x2, y2)) = flow.places.get(&x.id) { singles += &format!("<text class=\"t{c}\" x=\"{x2}\" y=\"{y2}\"{held}>{{{{ words(\"{}\") }}}}</text>\n", x.id); continue; }
                singles += &format!("<text class=\"t{c}\" x=\"{}\" y=\"{}\"{held}>{{{{ words(\"{}\") }}}}</text>\n", n(px), n(l.y), x.id);
            } else if let Some(q) = flow.spills.iter().find(|q| q.0 == x.id) { let b = block(&s, x, &top, true, false); let b = b.trim_end().trim_end_matches("})").trim_end().to_string(); blocks += &format!("if over{0} < all{0} then {b}, cut = {{ 0, over{0} > 0 and (all{0} - over{0}) * {1} or 0 }} }}) end\n", q.1 + 1, n(x.lead * PX)); }
            else { blocks += &block(&s, x, &top, wraps, flow.centered.contains(&x.id)); }
        }
        if !singles.is_empty() { out += &draw(&format!("\n{singles}"), &looks.iter().enumerate().map(|(i, l)| format!(".t{i}{{{l}}}")).collect::<String>(), Some(span)); }
        out += &blocks;
        match &band.when { Some(w) if !out.is_empty() => { o += &format!("if {w} then\n{out}end\n"); } _ => o += &out }
    }
    let fonts = t.faces.iter().filter(|f| !f.letters.is_empty()).map(|f| (format!("{}{}{}.ttf", f.family.replace(' ', ""), if f.bold { "-Bold" } else { "" }, if f.italic { "-Italic" } else { "" }), f.file())).collect();
    Ok(Ported { script: o, words, fonts, notes: t.notes.clone(), pages: count, texts: s.slots.len() })
}
/// A paragraph that fills its lines by itself, with the first one exactly where it was.
fn block(s: &Shell, x: &Slot, top: &str, wraps: bool, centered: bool) -> String {
    let (y, css, w) = cloth(s, x, wraps); let strong = strong(s, x);
    format!("html({}, {{ x = {}, y = {}, w = {} }})\n", long(&format!("{strong}<div style=\"{css}\">{{{{ rich(\"{}\") }}}}</div>", x.id)), n(x.lines[0].x * PX), if centered { format!("{top}{} - high('<div style=\"{}\">' .. marked(\"{}\") .. \"</div>\", {}) / 2", n(y + x.lines.len() as f64 * x.lead * PX / 2.0), css.replace('\'', "\\'"), x.id, n(w)) } else { top.to_string() + &n(y) }, n(w))
}
/// Where a paragraph begins, its style, and its width.
fn cloth(s: &Shell, x: &Slot, wraps: bool) -> (f64, String, f64) {
    let t = &s.t; let which = sketch::basis(t, &x.lines);
    let base = x.lines.iter().flat_map(|l| &l.pieces).find(|p| p.face == which).unwrap_or(&x.lines[0].pieces[0]);
    let f = &t.faces[base.face];
    let (up, down) = if f.letters.is_empty() { match &*f.family { "mono" => (0.8333, 0.3), "serif" => (0.891, 0.216), _ => (0.905, 0.212) } } else { (if f.up > 0.0 { f.up } else { 0.9 }, if f.down < 0.0 { -f.down } else { 0.25 }) };
    let (size, lead) = (base.size * PX, x.lead * PX);
    let y = x.lines[0].y * PX - (lead - (up + down) * size) / 2.0 - up * size;
    let css = |look: &str| look.replace("fill:", "color:").replacen(&format!("px {}", sketch::quoted(&f.family)), &format!("px/{}px {}", n(lead), sketch::quoted(&f.family)), 1);
    // In a paragraph sizes are pixels, in the drawing they were points.
    let mut b = base.clone(); b.size = size;
    (y, css(&sketch::look(t, &b)), x.wide * PX + if x.lines.len() == 1 && !wraps { 2.0 * size } else { 0.0 })
}
fn strong(s: &Shell, x: &Slot) -> String {
    let t = &s.t; let f = &t.faces[sketch::basis(t, &x.lines)];
    let mut strong = String::new();
    for p in x.lines.iter().flat_map(|l| &l.pieces) { let g = &t.faces[p.face]; if g.family != f.family && (g.weight > f.weight || g.bold || g.family.starts_with(&*f.family)) { strong = format!("<style>b {{ font-family: {}; font-weight: {} }}</style>", sketch::quoted(&g.family), if g.bold { "bold" } else { "normal" }); break; } }
    strong
}
