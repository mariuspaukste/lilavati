//! PDF export with embedded, subset fonts, selectable text and links.
use crate::grid::table;
use crate::art::{number_pages, repeat, Env, Ink, Mark, Prim};
use crate::editor::Editor;
use crate::props::{element_link, input_link, page_link};
use crate::data::Cell;
use crate::font::{of_file, u16be, u32be, Face, Font};
use crate::deflate::zlib;
use crate::image::{base64, decode, Picture};
use crate::model::*;
use std::collections::BTreeMap;
use std::fmt::Write;

/// CSS pixels to PDF points.
const PT: f32 = 0.75;

pub struct Pdf {
    pub bytes: Vec<u8>,
    pub pages: usize,
    /// Characters the built-in fonts don't have. They print as empty boxes.
    pub missing: Vec<char>,
}

#[derive(Default)]
struct Out {
    buf: Vec<u8>,
    at: Vec<usize>,
}
impl Out {
    fn id(&mut self) -> usize {
        self.at.push(0);
        self.at.len()
    }
    fn obj(&mut self, id: usize, body: &str) {
        self.at[id - 1] = self.buf.len();
        self.buf.extend(format!("{id} 0 obj\n{body}\nendobj\n").bytes());
    }
    fn stream(&mut self, id: usize, dict: &str, body: &[u8]) {
        let small = if dict.contains("/Filter") || body.len() < 60 { vec![] } else { zlib(body) };
        if small.is_empty() || small.len() >= body.len() {
            return self.plain(id, dict, body);
        }
        self.plain(id, &format!("{dict}/Filter/FlateDecode"), &small);
    }
    /// As it is: other programs look for the description without unpacking anything.
    fn plain(&mut self, id: usize, dict: &str, body: &[u8]) {
        self.at[id - 1] = self.buf.len();
        self.buf.extend(format!("{id} 0 obj\n<<{dict}/Length {}>>\nstream\n", body.len()).bytes());
        self.buf.extend_from_slice(body);
        self.buf.extend_from_slice(b"\nendstream\nendobj\n");
    }
}

/// An area that leads somewhere, and what stands there.
struct Link {
    at: [f32; 4],
    to: String,
    says: String,
}
/// Content of a finished page, its links, and its height.
type Sheet = (String, Vec<Link>, f32);

/// A part of the document for those who have it read to them, and where on
/// which page it is drawn.
#[derive(Default)]
struct Tag {
    role: &'static str,
    alt: String,
    page: usize,
    marks: Vec<u32>,
    kids: Vec<Tag>,
    /// How many columns and rows a cell covers, and what a heading is for.
    cell: [usize; 2],
    /// Where a cell is within its table.
    at: [f32; 4],
    /// One of the page's links.
    link: Option<usize>,
}
impl Tag {
    fn new(role: &'static str, page: usize, marks: Vec<u32>) -> Tag {
        Tag { role, page, marks, ..Tag::default() }
    }
    /// Put a link into this, or into the cell at a point.
    fn link(&mut self, n: usize, page: usize, at: [f32; 2], whole: bool) {
        let own = |t: &Tag| at[0] >= t.at[0] && at[0] < t.at[0] + t.at[2] && at[1] >= t.at[1] && at[1] < t.at[1] + t.at[3];
        if let Some(c) = self.kids.iter_mut().flat_map(|r| &mut r.kids).find(|c| own(c)) {
            return c.link(n, page, at, whole);
        }
        let marks = if whole { std::mem::take(&mut self.marks) } else { vec![] };
        self.kids.push(Tag { link: Some(n), ..Tag::new("Link", page, marks) });
    }
}
/// A heading, for the list of contents beside the pages.
struct Head {
    level: u8,
    text: String,
    page: usize,
    y: f32,
}

#[derive(Default)]
struct Ctx {
    tags: Vec<Tag>,
    heads: Vec<Head>,
    /// Marked parts on the page that is being drawn.
    marked: u32,
    /// How deep the last heading was.
    level: u8,
    /// Glyphs used per font file, with the character each stands for.
    used: BTreeMap<usize, BTreeMap<u16, char>>,
    missing: Vec<char>,
    alphas: Vec<u8>,
    /// Changing colors, and how much shows through if that changes too.
    shades: Vec<(String, Option<String>)>,
    images: Vec<u32>,
    /// The next text gets a space at its end, which nobody sees, so that words
    /// don't run together when they are read or copied.
    space: bool,
}

fn text_string(s: &str) -> String {
    let mut o = String::from("<FEFF");
    for u in s.encode_utf16() {
        let _ = write!(o, "{u:04X}");
    }
    o.push('>');
    o
}
/// Links are ASCII; anything else is percent-encoded and brackets are escaped.
fn uri_string(s: &str) -> String {
    let mut o = String::from("(");
    for b in s.bytes() {
        match b {
            b'(' | b')' | b'\\' => {
                o.push('\\');
                o.push(b as char);
            }
            0x21..=0x7E => o.push(b as char),
            _ => {
                let _ = write!(o, "%{b:02X}");
            }
        }
    }
    o.push(')');
    o
}
fn rgb(c: Color) -> [f32; 3] {
    [24, 16, 8].map(|s| (c.0 >> s & 255) as f32 / 255.0)
}

impl Ctx {
    fn alpha(&mut self, o: &mut String, a: f32) {
        let a = (a * 255.0).round() as u8;
        if !self.alphas.contains(&a) {
            self.alphas.push(a);
        }
        let _ = writeln!(o, "/A{a} gs");
    }
    fn paint(&mut self, o: &mut String, ink: &Ink, closed: bool, opacity: f32, path: &str) {
        let line = ink.stroke.visible() && ink.width > 0.0;
        let fa = (ink.fill.0 & 255) as f32 / 255.0 * opacity;
        let sa = (ink.stroke.0 & 255) as f32 / 255.0 * opacity;
        if ink.fill.visible() {
            let [r, g, b] = rgb(ink.fill);
            self.alpha(o, fa);
            let _ = writeln!(o, "{r:.3} {g:.3} {b:.3} rg\n{path}f");
        }
        if line {
            let [r, g, b] = rgb(ink.stroke);
            self.alpha(o, sa);
            let dash = if ink.dash > 0.0 { format!("[{0:.2} {0:.2}] 0 d\n", ink.dash) } else { String::new() };
            let _ = writeln!(o, "{r:.3} {g:.3} {b:.3} RG {:.3} w\n{dash}{path}{}{}", ink.width, if closed { "s" } else { "S" }, if dash.is_empty() { "" } else { " [] 0 d" });
        }
    }

    /// Words from `at` on, turned by an angle in radians.
    #[allow(clippy::too_many_arguments)]
    fn word(&mut self, o: &mut String, [x, y]: [f32; 2], turn: f32, s: &str, size: f32, face: Face, color: Color, opacity: f32) {
        let (sin, cos) = turn.sin_cos();
        let lean = face.slant();
        let [r, g, b] = rgb(color);
        self.alpha(o, (color.0 & 255) as f32 / 255.0 * opacity);
        let f = face.font();
        // A character that no font has is drawn as a box and says what it is.
        let gone = s.chars().any(|c| f.glyph(c) == 0);
        let mut boxes = vec![];
        if gone {
            let _ = writeln!(o, "/Span <</ActualText{}>> BDC", text_string(s));
        }
        let _ = write!(o, "BT {r:.3} {g:.3} {b:.3} rg /F{} {size:.3} Tf {:.4} {:.4} {:.4} {:.4} {x:.3} {y:.3} Tm [<", face.file(), cos, sin, lean * cos + sin, lean * sin - cos);
        let mut done = 0.0;
        for c in s.chars() {
            let g = f.glyph(c);
            let wide = f.advance(c);
            done += wide;
            if g == 0 {
                if !self.missing.contains(&c) {
                    self.missing.push(c);
                }
                boxes.push((done - wide, wide));
                let _ = write!(o, "> {:.0} <", -wide * 1000.0);
                continue;
            }
            self.used.entry(face.file()).or_default().entry(g).or_insert(c);
            let _ = write!(o, "{g:04X}");
            // Line widths were computed with a guess for missing glyphs. Keep to it.
            let gap = (f.glyph_width(g) - wide) * 1000.0;
            if gap.abs() > 0.5 {
                let _ = write!(o, "> {gap:.0} <");
            }
        }
        if std::mem::take(&mut self.space) {
            let g = f.glyph(' ');
            self.used.entry(face.file()).or_default().entry(g).or_insert(' ');
            let _ = write!(o, "{g:04X}");
        }
        o.push_str(">] TJ ET\n");
        for (at, wide) in boxes {
            let _ = writeln!(o, "{r:.3} {g:.3} {b:.3} RG {:.3} w {:.3} {:.3} {:.3} {:.3} re S", size * 0.05, x + (at + wide * 0.12) * size, y - size * 0.68, wide * size * 0.76, size * 0.68);
        }
        if gone {
            o.push_str("EMC\n");
        }
    }
    fn prim(&mut self, o: &mut String, p: &Prim, opacity: f32) {
        let mut d = String::new();
        match p {
            Prim::Rect { x, y, w, h, r, ink } => {
                let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
                if r < 0.01 {
                    let _ = writeln!(d, "{x:.3} {y:.3} {w:.3} {h:.3} re");
                } else {
                    let (x1, y1, k) = (x + w, y + h, r * 0.4477153);
                    let _ = writeln!(
                        d,
                        "{:.3} {y:.3} m {:.3} {y:.3} l {:.3} {y:.3} {x1:.3} {:.3} {x1:.3} {:.3} c {x1:.3} {:.3} l {x1:.3} {:.3} {:.3} {y1:.3} {:.3} {y1:.3} c {:.3} {y1:.3} l {:.3} {y1:.3} {x:.3} {:.3} {x:.3} {:.3} c {x:.3} {:.3} l {x:.3} {:.3} {:.3} {y:.3} {:.3} {y:.3} c h",
                        x + r, x1 - r, x1 - k, y + k, y + r, y1 - r, y1 - k, x1 - k, x1 - r, x + r, x + k, y1 - k, y1 - r, y + r, y + k, x + k, x + r
                    );
                }
                self.paint(o, ink, true, opacity, &d);
            }
            Prim::Ellipse { x, y, w, h, ink } => {
                let (rx, ry) = (w / 2.0, h / 2.0);
                let (cx, cy, kx, ky) = (x + rx, y + ry, rx * 0.5523, ry * 0.5523);
                let _ = writeln!(d, "{:.3} {cy:.3} m", cx + rx);
                for (a, b, c) in [
                    ([cx + rx, cy + ky], [cx + kx, cy + ry], [cx, cy + ry]),
                    ([cx - kx, cy + ry], [cx - rx, cy + ky], [cx - rx, cy]),
                    ([cx - rx, cy - ky], [cx - kx, cy - ry], [cx, cy - ry]),
                    ([cx + kx, cy - ry], [cx + rx, cy - ky], [cx + rx, cy]),
                ] {
                    let _ = writeln!(d, "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c", a[0], a[1], b[0], b[1], c[0], c[1]);
                }
                d.push_str("h\n");
                self.paint(o, ink, true, opacity, &d);
            }
            Prim::Path { pts, closed, ink } => {
                for (i, p) in pts.iter().enumerate() {
                    let _ = writeln!(d, "{:.3} {:.3} {}", p[0], p[1], if i == 0 { 'm' } else { 'l' });
                }
                self.paint(o, ink, *closed, opacity, &d);
            }
            Prim::Text { x, y, s, size, face, color, align } => self.word(o, [x - face.width(s, *size) * *align as f32 / 2.0, *y], 0.0, s, *size, *face, *color, opacity),
            Prim::Turned { at, turn, s, size, face, color } => self.word(o, *at, *turn, s, *size, *face, *color, opacity),
            Prim::Shade { pts, by } => {
                let [a, b] = [by.from, by.to];
                let coords = if by.round { format!("/ShadingType 3/Coords[{0:.3} {1:.3} 0 {0:.3} {1:.3} {2:.3}]", a[0], a[1], by.long()) } else { format!("/ShadingType 2/Coords[{:.3} {:.3} {:.3} {:.3}]", a[0], a[1], b[0], b[1]) };
                // Every stop at a place of its own, from 0 to 1.
                let mut stops = by.stops.clone();
                if stops[0].0 > 0.0 { stops.insert(0, (0.0, stops[0].1)); }
                if stops[stops.len() - 1].0 < 1.0 { stops.push((1.0, stops[stops.len() - 1].1)); }
                let last = stops.len() - 1;
                for i in 1..=last { stops[i].0 = stops[i].0.max(stops[i - 1].0 + 1e-4).min(1.0 - (last - i) as f32 * 1e-4); }
                let along = |space: &str, of: &dyn Fn(Color) -> String| {
                    let parts: String = stops.windows(2).map(|w| format!("<</FunctionType 2/Domain[0 1]/N 1/C0[{}]/C1[{}]>>", of(w[0].1), of(w[1].1))).collect();
                    let bounds: String = stops[1..last].iter().map(|s| format!("{:.4} ", s.0)).collect();
                    format!("<<{coords}/ColorSpace/{space}/Extend[true true]/Function<</FunctionType 3/Domain[0 1]/Functions[{parts}]/Bounds[{bounds}]/Encode[{}]>>>>", "0 1 ".repeat(last))
                };
                let color = along("DeviceRGB", &|c| rgb(c).map(|v| format!("{v:.3}")).join(" "));
                let see = |c: Color| (c.0 & 255) as f32 / 255.0 * opacity;
                let even = stops.iter().all(|s| s.1 .0 & 255 == stops[0].1 .0 & 255);
                let s = (color, (!even).then(|| along("DeviceGray", &|c| format!("{:.3}", see(c)))));
                let i = self.shades.iter().position(|x| *x == s).unwrap_or_else(|| { self.shades.push(s); self.shades.len() - 1 });
                o.push_str("q\n");
                if even { self.alpha(o, see(stops[0].1)); } else { let _ = writeln!(o, "/M{i} gs"); }
                for (i, p) in pts.iter().enumerate() {
                    let _ = writeln!(o, "{:.3} {:.3} {}", p[0], p[1], if i == 0 { 'm' } else { 'l' });
                }
                let _ = writeln!(o, "W n /S{i} sh Q");
            }
            Prim::Image { x, y, w, h, asset } => {
                if !self.images.contains(asset) {
                    self.images.push(*asset);
                }
                self.alpha(o, opacity);
                let _ = writeln!(o, "q {w:.3} 0 0 {:.3} {x:.3} {:.3} cm /I{asset} Do Q", -h, y + h);
            }
        }
    }
}

/// The words of something drawn, in the order they are drawn.
fn words(art: &[Prim]) -> String {
    let all: Vec<&str> = art.iter().filter_map(|p| if let Prim::Text { s, .. } | Prim::Turned { s, .. } = p { Some(s.trim()).filter(|s| !s.is_empty()) } else { None }).collect();
    all.join(" ")
}

impl Ctx {
    fn tag(&mut self, o: &mut String, role: &str) -> u32 {
        let id = self.marked;
        self.marked += 1;
        let _ = writeln!(o, "/{role} <</MCID {id}>> BDC");
        id
    }
    /// Draw an element and say what it is.
    fn node(&mut self, o: &mut String, n: &Node, art: &[Prim], head: Option<u8>, page: usize, cells: &[crate::grid::Box]) {
        let text = words(art);
        let plain = |s: &mut Ctx, o: &mut String| {
            o.push_str("/Artifact BMC\n");
            art.iter().for_each(|p| s.prim(o, p, n.opacity));
            o.push_str("EMC\n");
        };
        // Lines, boxes, and what stands on every page say nothing of their own.
        if art.is_empty() || n.every || n.repeat || text.is_empty() && !matches!(n.kind, Kind::Image { .. } | Kind::Html(_) | Kind::Video { .. }) {
            return plain(self, o);
        }
        const H: [&str; 6] = ["H1", "H2", "H3", "H4", "H5", "H6"];
        if let Kind::Table(_) = n.kind {
            // Bars and lines first, then the cells row by row.
            o.push_str("/Artifact BMC\n");
            art.iter().filter(|p| !matches!(p, Prim::Text { .. })).for_each(|p| self.prim(o, p, n.opacity));
            o.push_str("EMC\n");
            let mut said: Vec<(&Prim, bool)> = art.iter().filter(|p| matches!(p, Prim::Text { .. })).map(|p| (p, false)).collect();
            let mut rows: Vec<Tag> = vec![];
            let mut order: Vec<&crate::grid::Box> = cells.iter().collect();
            order.sort_by_key(|c| (c.row, c.col));
            for c in order {
                while rows.len() <= c.row {
                    rows.push(Tag::new("TR", page, vec![]));
                }
                let role = if c.head { "TH" } else { "TD" };
                let [x, y, w, h] = c.at;
                let own = |p: &Prim| matches!(p, Prim::Text { x: a, y: b, .. } if *a > x - 0.5 && *a < x + w + 0.5 && *b > y && *b < y + h);
                let mut marks = vec![];
                if said.iter().any(|(p, done)| !done && own(p)) {
                    marks.push(self.tag(o, role));
                    for (p, done) in said.iter_mut().filter(|(p, done)| !done && own(p)) {
                        self.space = true;
                        self.prim(o, p, n.opacity);
                        *done = true;
                    }
                    o.push_str("EMC\n");
                }
                rows[c.row].kids.push(Tag { cell: [c.cols, c.rows], at: c.at, ..Tag::new(role, page, marks) });
            }
            // Such as how many rows there are more.
            let rest: Vec<&Prim> = said.iter().filter(|s| !s.1).map(|s| s.0).collect();
            if !rest.is_empty() {
                let id = self.tag(o, "P");
                rest.iter().for_each(|p| self.prim(o, p, n.opacity));
                o.push_str("EMC\n");
                self.tags.push(Tag::new("P", page, vec![id]));
            }
            if rows.is_empty() {
                return;
            }
            self.tags.push(Tag { kids: rows, ..Tag::new("Table", page, vec![]) });
            return;
        }
        let (role, alt) = match &n.kind {
            Kind::Text(_) | Kind::Input(_) | Kind::Component(_) => (head.map_or("P", |l| H[(l.clamp(1, 6) - 1) as usize]), String::new()),
            Kind::Chart(c) => ("Figure", format!("{} chart. {text}", CHARTS[c.ty as usize])),
            Kind::Html(t) if !t.chart.is_empty() => ("Figure", format!("{} {text}", if n.name.is_empty() { "Chart." } else { &n.name })),
            Kind::Html(_) if !text.is_empty() => ("P", String::new()),
            _ if !n.name.is_empty() => ("Figure", format!("{} {text}", n.name)),
            _ => ("Figure", if text.is_empty() { "Picture".into() } else { text }),
        };
        let id = self.tag(o, role);
        let ends = |p: &Prim| if let Prim::Text { x, y, s, size, face, align, .. } = p { let w = face.width(s, *size); let a = x - [0.0, w / 2.0, w][*align as usize]; Some((a, a + w, *y, *size)) } else { None };
        let next: Vec<_> = art.iter().map(ends).collect();
        for (i, p) in art.iter().enumerate() {
            if let Some((_, end, y, size)) = next[i] {
                self.space = next[i + 1..].iter().flatten().next().is_some_and(|n| (n.2 - y).abs() > size * 0.4 || n.0 - end > size * 0.1);
            }
            self.prim(o, p, n.opacity);
        }
        o.push_str("EMC\n");
        self.tags.push(Tag { alt: alt.trim().chars().take(1500).collect(), ..Tag::new(role, page, vec![id]) });
    }
}

/// What tags refer to: pages and links by their objects.
struct Places<'a> {
    pages: &'a [usize],
    links: &'a [Vec<usize>],
    /// The tags of each page's marks, and of each link.
    owner: Vec<Vec<usize>>,
    linked: BTreeMap<usize, usize>,
}
impl Places<'_> {
    /// Write a tag and what is in it. Gives its object.
    fn write(&mut self, out: &mut Out, t: &Tag, parent: usize) -> usize {
        let id = out.id();
        let mut kids = String::new();
        for m in &t.marks {
            let _ = write!(kids, "{m} ");
            // Marks count up on each page, and that is where they are looked up.
            let all = &mut self.owner[t.page];
            all.resize(all.len().max(*m as usize + 1), id);
            all[*m as usize] = id;
        }
        for k in &t.kids {
            let k = self.write(out, k, id);
            let _ = write!(kids, "{k} 0 R ");
        }
        let page = self.pages[t.page];
        if let Some(n) = t.link {
            let note = self.links[t.page][n];
            let _ = write!(kids, "<</Type/OBJR/Obj {note} 0 R/Pg {page} 0 R>>");
            self.linked.insert(note, id);
        }
        let mut alt = if t.alt.is_empty() { String::new() } else { format!("/Alt{}", text_string(&t.alt)) };
        if t.cell[0] > 0 {
            let of = |k: &str, n: usize| if n > 1 { format!("/{k} {n}") } else { String::new() };
            let all = format!("{}{}{}", if t.role == "TH" { "/Scope/Column" } else { "" }, of("ColSpan", t.cell[0]), of("RowSpan", t.cell[1]));
            if !all.is_empty() {
                let _ = write!(alt, "/A<</O/Table{all}>>");
            }
        }
        out.obj(id, &format!("<</S/{}/P {parent} 0 R/Pg {page} 0 R/K[{kids}]{alt}>>", t.role));
        id
    }
}

impl Editor {
    /// Which texts are headings, and how deep. A script says so. In others,
    /// short bold lines that are larger than most text are taken for headings.
    pub fn headings(&self) -> Vec<(Id, u8)> {
        let own = self.wide.as_ref().unwrap_or(&self.doc);
        if let Some(h) = &own.heads {
            return h.to_vec();
        }
        let texts = || self.doc.nodes.iter().filter_map(|n| if let Kind::Text(t) = &n.kind { Some((n, t)) } else { None }).filter(|(n, _)| n.shown && !n.every);
        // The size that most letters have.
        let mut sizes: BTreeMap<u32, usize> = BTreeMap::new();
        texts().for_each(|(_, t)| *sizes.entry((t.size * 10.0) as u32).or_default() += t.text.len());
        let body = sizes.iter().max_by_key(|s| s.1).map_or(0.0, |s| *s.0 as f32 / 10.0);
        let is = |n: &Node, t: &Text| t.face.bold && t.size > body * 1.12 && n.h < t.size * t.leading * 2.5 && { let (l, d) = t.text.chars().fold((0, 0), |(l, d), c| (l + c.is_alphabetic() as u32, d + c.is_ascii_digit() as u32)); l > 2 && l > d };
        let mut steps: Vec<u32> = texts().filter(|(n, t)| is(n, t)).map(|(_, t)| (t.size * 10.0) as u32).collect();
        steps.sort_by(|a, b| b.cmp(a));
        steps.dedup();
        texts().filter(|(n, t)| is(n, t)).map(|(n, t)| (n.id, steps.iter().position(|s| *s == (t.size * 10.0) as u32).unwrap_or(0).min(5) as u8 + 1)).collect()
    }
    /// Draw everything as it should be on paper. Returns what to go back to.
    pub(crate) fn to_paper(&mut self) -> (Vec<Node>, Rect) {
        self.trade();
        let was = (self.doc.nodes.clone(), self.dirty);
        self.doc.data.paper = true;
        self.refresh();
        was
    }
    /// The layout for the screen and the one for paper change places.
    fn trade(&mut self) {
        if let Some(s) = &mut self.sheet {
            std::mem::swap(&mut self.doc, s);
            self.doc.data = s.data.clone();
            (self.doc.title, self.doc.assets, self.doc.heads) = (s.title.clone(), s.assets.clone(), s.heads.clone());
            self.doc.components = s.components.clone();
        }
    }
    pub(crate) fn to_screen(&mut self, (nodes, dirty): (Vec<Node>, Rect)) {
        self.trade();
        self.doc.data.paper = false;
        self.refresh();
        // Some elements take the size of their stand-in on paper.
        for (i, n) in nodes.into_iter().enumerate().filter(|_| self.sheet.is_none()) {
            if n != self.doc.nodes[i] {
                self.doc.replace(i, n);
            }
        }
        self.dirty = dirty;
    }

    pub fn pdf(&mut self) -> Pdf {
        let screen = self.to_paper();
        let mut cx = Ctx::default();
        let mut pages = vec![];
        self.print(&mut cx, &mut pages);
        let pdf = self.write_pdf(cx, pages);
        self.to_screen(screen);
        pdf
    }

    /// The document once for each value of a column, filtered to it: one
    /// statement per customer, one report per region.
    pub fn pdf_each(&mut self, column: &str) -> Result<Pdf, String> {
        let mut values: Vec<Cell> = vec![];
        for t in self.doc.data.tables.iter() {
            if let Some(c) = t.col(column) {
                for v in t.columns[c].distinct() {
                    if v != Cell::Str("".into()) && !values.contains(&v) {
                        values.push(v);
                    }
                }
            }
        }
        if values.is_empty() || values.len() > 1000 {
            return Err(format!("\"{column}\" has {} values to make copies for", values.len()));
        }
        let before = self.doc.data.filter(column).cloned();
        let screen = self.to_paper();
        let mut cx = Ctx::default();
        let mut pages = vec![];
        for v in values {
            self.set_filter(column, Some(v));
            self.refresh();
            self.print(&mut cx, &mut pages);
        }
        let pdf = self.write_pdf(cx, pages);
        self.set_filter(column, before);
        self.to_screen(screen);
        Ok(pdf)
    }

    fn print(&mut self, cx: &mut Ctx, pages: &mut Vec<Sheet>) {
        if self.spread(5000 - pages.len().min(4999)) {
            let total = self.doc.page.count;
            self.print_as(cx, pages, total);
            self.unflow();
            return;
        }
        let counted = self.doc.nodes.iter().any(|n| n.art.iter().any(|m| matches!(&m.prim, Prim::Text { s, .. } if s.contains("{pages}"))));
        // Long tables add pages, so the total is only known after a first run.
        let total = if counted && self.doc.nodes.iter().any(|n| matches!(n.kind, Kind::Table(_) | Kind::Component(_))) {
            let mut trial = vec![];
            self.print_as(&mut Ctx::default(), &mut trial, 1);
            trial.len() as u32
        } else {
            self.doc.page.count
        };
        self.print_as(cx, pages, total);
    }

    fn print_as(&mut self, cx: &mut Ctx, pages: &mut Vec<Sheet>, total: u32) {
        let heads = self.headings();
        // Where they are, for links to them.
        let mut spots: Vec<(Id, usize, f32)> = vec![];
        let mut page = self.doc.page;
        let tall = page.h;
        let start = pages.len();
        // Finished page that each document page begins at, for links between them.
        let mut begins = vec![];
        for i in 0..page.count {
            begins.push(pages.len());
            page.h = tall;
            let area = page.rect(i);
            let nodes: Vec<Node> = self
                .doc
                .nodes
                .iter()
                .zip(&self.doc.bounds)
                .filter(|(n, b)| n.shown && (page.runs(n, i) || !n.every && b.hits(&area)))
                .map(|(n, _)| {
                    let mut n = n.clone();
                    if n.every {
                        n.y += (i as f32 - page.at(n.center()[1]) as f32) * page.stride();
                    }
                    n
                })
                .collect();
            let whose = page;
            page.h = self.heights.get(i as usize).map_or(tall, |h| h + 16.0);
            // Where each long table continues.
            let mut next: Vec<(Id, usize)> = vec![];
            let mut first = true;
            loop {
                let mut o = String::new();
                let mut links = vec![];
                cx.marked = 0;
                if page.color.visible() {
                    let ink = Ink { fill: page.color, ..Ink::default() };
                    let _ = writeln!(o, "/Artifact BMC\nq {PT} 0 0 {PT} 0 0 cm");
                    cx.prim(&mut o, &Prim::Rect { x: 0.0, y: 0.0, w: page.w, h: page.h, r: 0.0, ink }, 1.0);
                    o.push_str("Q\nEMC\n");
                }
                let mut more = vec![];
                for n in &nodes {
                    let from = next.iter().find(|(id, _)| *id == n.id).map(|x| x.1);
                    if !first && from.is_none() && !n.repeat {
                        continue;
                    }
                    let mut part: Option<Vec<Mark>> = None;
                    // Continued parts use the whole page, below any repeated header.
                    let mut n: std::borrow::Cow<Node> = std::borrow::Cow::Borrowed(n);
                    if !first && from.is_some() && n.rot == 0.0 {
                        let top = nodes
                            .iter()
                            .filter(|r| r.repeat && r.frame().y1 <= n.y)
                            .map(|r| r.frame().y1 + 16.0)
                            .fold(area.y0 + 48.0, f32::max)
                            .min(n.y);
                        let c = n.to_mut();
                        c.h += c.y - top;
                        c.y = top;
                    }
                    if let (Kind::Table(t), true) = (&n.kind, whose.at(n.center()[1]) == i) {
                        if first || from.is_some() {
                            if let Ok((mut m, rest)) = table(t, n.w, n.h, &self.doc.data, &mut *self.script, from.unwrap_or(0)) {
                                crate::art::tint(&mut m, n.fill);
                                part = Some(m);
                                more.extend(rest.filter(|_| pages.len() < 5000 && !t.clip).map(|r| (n.id, r)));
                            }
                        }
                    }
                    if let (Kind::Component(c), true) = (&n.kind, whose.at(n.y) == i && (first || from.is_some())) {
                        if !c.each.is_empty() {
                            // Copies that don't fit go on to the next page.
                            let room = area.y1 - 48.0 - n.y;
                            let mut assets = self.doc.assets.clone();
                            let mut env = Env { data: &self.doc.data, script: &mut *self.script, assets: &mut assets, components: &self.doc.components, depth: 0 };
                            let fits = n.h <= area.y1 - n.y && from.is_none();
                            if let Ok((m, _, rest)) = repeat(c, n.w, if fits { f32::MAX } else { room }, &mut env, from.unwrap_or(0)) {
                                part = Some(m);
                                more.extend(rest.filter(|_| pages.len() < 5000).map(|r| (n.id, r)));
                            }
                        }
                    }
                    let (s, c) = n.rot.to_radians().sin_cos();
                    let p = n.to_world([0.0, 0.0]);
                    // Flip: documents count down from the top, PDF counts up from the bottom.
                    let _ = writeln!(
                        o, "q {:.4} {:.4} {:.4} {:.4} {:.3} {:.3} cm",
                        c * PT, -s * PT, -s * PT, -c * PT, p[0] * PT, (page.h - (p[1] - area.y0)) * PT
                    );
                    let now = pages.len();
                    let art: Vec<Prim> = part.as_deref().unwrap_or(&n.art[..]).iter().map(|m| number_pages(&m.prim, (now - start) as u32 + 1, total).unwrap_or_else(|| m.prim.clone())).collect();
                    // Readers go by levels, so none may be left out.
                    let head = heads.iter().find(|h| h.0 == n.id).filter(|_| !n.every && !n.repeat && !words(&art).is_empty()).map(|h| h.1.min(cx.level + 1));
                    cx.level = head.unwrap_or(cx.level);
                    if let (Some(level), true) = (head, first) {
                        let text = words(&art);
                        if !text.is_empty() {
                            spots.push((n.id, now, (page.h - (n.y - area.y0) + 8.0) * PT));
                            cx.heads.push(Head { level, text, page: now, y: (page.h - (n.y - area.y0) + 8.0) * PT });
                        }
                    }
                    let cells = match &n.kind {
                        Kind::Table(t) => crate::grid::cells(t, n.w, n.h, &self.doc.data, &mut *self.script, from.unwrap_or(0)),
                        _ => vec![],
                    };
                    let before = cx.tags.len();
                    cx.node(&mut o, &n, &art, head, now, &cells);
                    o.push_str("Q\n");
                    let says = words(&art);
                    let mut link = |f: Rect, to: &str, whole: bool| {
                        if !to.is_empty() && input_link(to).is_none() {
                            // What is on every page isn't read out, but where it leads is.
                            if cx.tags.len() == before {
                                cx.tags.push(Tag::new("P", now, vec![]));
                            }
                            let home = cx.tags.last_mut().unwrap();
                            home.link(links.len(), now, [(f.x0 + f.x1) / 2.0 - n.x, (f.y0 + f.y1) / 2.0 - n.y], whole && home.role != "Figure");
                            let y = |v: f32| (page.h - (v - area.y0)) * PT;
                            links.push(Link { at: [f.x0 * PT, y(f.y1), f.x1 * PT, y(f.y0)], to: to.to_string(), says: says.chars().take(200).collect() });
                        }
                    };
                    link(n.frame(), &n.href, true);
                    for t in part.as_deref().unwrap_or(&n.art).iter().filter_map(|m| m.tip.as_ref()) {
                        let a = t.area;
                        link(Rect { x0: a.x0 + n.x, y0: a.y0 + n.y, x1: a.x1 + n.x, y1: a.y1 + n.y }, &t.link, false);
                    }
                }
                pages.push((o, links, page.h));
                first = false;
                next = more;
                if next.is_empty() {
                    break;
                }
            }
        }
        for l in pages[start..].iter_mut().flat_map(|p| &mut p.1) {
            if let Some(n) = page_link(&l.to) {
                if let Some(s) = element_link(&l.to).and_then(|id| spots.iter().find(|s| s.0 == id)) {
                    l.to = format!("#{}@{:.1}", s.1, s.2);
                    continue;
                }
                l.to = format!("#{}", begins.get(n as usize).unwrap_or(&start));
            }
        }
    }

    fn write_pdf(&self, cx: Ctx, pages: Vec<Sheet>) -> Pdf {
        let page = self.doc.page;
        let mut out = Out::default();
        out.buf.extend_from_slice(b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n");
        let (cat, tree, info, res) = (out.id(), out.id(), out.id(), out.id());
        let mut fonts = String::new();
        for (&i, used) in &cx.used {
            let id = write_font(&mut out, i, used);
            let _ = write!(fonts, "/F{i} {id} 0 R ");
        }
        let mut images = String::new();
        // Colors for four inks look different on every press, so such a file isn't for archives.
        let mut lasting = true;
        for a in &cx.images {
            let src = self.doc.assets.get(*a as usize).map_or("", |s| &**s);
            let pic = decode(&base64(src.split_once(',').map_or("", |s| s.1)));
            let id = out.id();
            let _ = write!(images, "/I{a} {id} 0 R ");
            let head = |w: u32, h: u32, cs: &str| format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/{cs}/BitsPerComponent 8");
            match pic {
                Some(Picture::Jpeg { w, h, channels, data }) => {
                    let cs = match channels {
                        1 => "DeviceGray",
                        4 => {
                            lasting = false;
                            "DeviceCMYK"
                        }
                        _ => "DeviceRGB",
                    };
                    out.stream(id, &format!("{}/Filter/DCTDecode", head(w, h, cs)), &data);
                }
                Some(Picture::Raw { w, h, rgb, alpha }) => {
                    let mut d = head(w, h, "DeviceRGB");
                    if let Some(a) = alpha {
                        let m = out.id();
                        out.stream(m, &head(w, h, "DeviceGray"), &a);
                        let _ = write!(d, "/SMask {m} 0 R");
                    }
                    out.stream(id, &d, &rgb);
                }
                None => out.stream(id, &head(1, 1, "DeviceGray"), &[0xEE]),
            }
        }
        let gs: String = cx.alphas.iter().map(|a| format!("/A{a}<</ca {0:.3}/CA {0:.3}>>", *a as f32 / 255.0)).collect();
        let (mut gs, mut shades) = (gs, String::new());
        for (i, (color, see)) in cx.shades.iter().enumerate() {
            let id = out.id();
            out.obj(id, color);
            let _ = write!(shades, "/S{i} {id} 0 R ");
            if let Some(see) = see {
                // A picture in gray of how much shows.
                let m = out.id();
                out.stream(m, &format!("/Type/XObject/Subtype/Form/BBox[-30000 -30000 30000 30000]/Group<</S/Transparency/CS/DeviceGray>>/Resources<</Shading<</S {see}>>>>"), b"/S sh");
                let _ = write!(gs, "/M{i}<</ca 1/SMask<</S/Luminosity/G {m} 0 R>>>>");
            }
        }
        out.obj(res, &format!("<</Font<<{fonts}>>/XObject<<{images}>>/ExtGState<<{gs}>>{}>>", if shades.is_empty() { String::new() } else { format!("/Shading<<{shades}>>") }));
        let mut kids = String::new();
        let ids: Vec<usize> = pages.iter().map(|_| out.id()).collect();
        let notes: Vec<Vec<usize>> = pages.iter().map(|p| p.1.iter().map(|_| out.id()).collect()).collect();
        // The tree of tags numbers pages first, then links.
        let mut key = pages.len();
        for (k, ((body, links, h), &id)) in pages.iter().zip(&ids).enumerate() {
            let content = out.id();
            let _ = write!(kids, "{id} 0 R ");
            out.stream(content, "", format!("1 j 1 J\n{body}").as_bytes());
            for (l, &note) in links.iter().zip(&notes[k]) {
                let (n, y) = l.to.strip_prefix('#').map_or(("", None), |u| u.split_once('@').map_or((u, None), |(n, y)| (n, Some(y))));
                let to = match n.parse::<usize>().ok().and_then(|n| ids.get(n)) {
                    Some(p) if y.is_some() => format!("/Dest[{p} 0 R/XYZ 0 {} null]", y.unwrap_or("0")),
                    Some(p) => format!("/Dest[{p} 0 R/Fit]"),
                    None => format!("/A<</S/URI/URI{}>>", uri_string(&l.to)),
                };
                let [x0, y0, x1, y1] = l.at;
                let says = text_string(if l.says.is_empty() { &l.to } else { &l.says });
                out.obj(note, &format!("<</Type/Annot/Subtype/Link/F 4/Border[0 0 0]/Rect[{x0:.2} {y0:.2} {x1:.2} {y1:.2}]/Contents{says}/StructParent {key}{to}>>"));
                key += 1;
            }
            let notes = if links.is_empty() { String::new() } else { format!("/Annots[{}]", notes[k].iter().map(|n| format!("{n} 0 R ")).collect::<String>()) };
            // A4 isn't a whole number of pixels.
            let (w, h) = match (page.w, *h) { (794.0, 1123.0) => (595.28, 841.89), (1123.0, 794.0) => (841.89, 595.28), (w, h) => (w * PT, h * PT) };
            out.obj(id, &format!("<</Type/Page/Parent {tree} 0 R/MediaBox[0 0 {w:.2} {h:.2}]/Resources {res} 0 R/Contents {content} 0 R/StructParents {k}/Tabs/S{notes}>>"));
        }
        out.obj(tree, &format!("<</Type/Pages/Kids[{kids}]/Count {}>>", pages.len()));
        // Said twice: the old way and as XML.
        let title = if self.doc.title.trim().is_empty() { "Untitled" } else { &self.doc.title };
        let day = Some(crate::date::iso(self.doc.data.today)).filter(|_| self.doc.data.today > 0);
        let made = day.as_ref().map_or(String::new(), |d| format!("/CreationDate(D:{}000000Z)", d.replace('-', "")));
        out.obj(info, &format!("<</Title{}/Producer(Lilavati){made}>>", text_string(title)));
        let (about, colors) = (out.id(), out.id());
        out.plain(about, "/Type/Metadata/Subtype/XML", crate::archive::describe(title, "Lilavati", day.as_deref(), lasting).as_bytes());
        out.stream(colors, "/N 3", &crate::archive::srgb());

        // What is what, for screen readers and for copying text in order.
        let (root, doc) = (out.id(), out.id());
        let mut places = Places { pages: &ids, links: &notes, owner: vec![vec![]; ids.len()], linked: BTreeMap::new() };
        let kids: String = cx.tags.iter().map(|t| format!("{} 0 R ", places.write(&mut out, t, doc))).collect();
        out.obj(doc, &format!("<</S/Document/P {root} 0 R/K[{kids}]>>"));
        let mut nums: String = places.owner.iter().enumerate().map(|(i, o)| format!("{i} [{}] ", o.iter().map(|k| format!("{k} 0 R ")).collect::<String>())).collect();
        for (i, note) in notes.iter().flatten().enumerate() {
            if let Some(tag) = places.linked.get(note) {
                let _ = write!(nums, "{} {tag} 0 R ", pages.len() + i);
            }
        }
        out.obj(root, &format!("<</Type/StructTreeRoot/K {doc} 0 R/ParentTree<</Nums[{nums}]>>/ParentTreeNextKey {key}>>"));

        let marks = if cx.heads.len() > 1 { bookmarks(&mut out, &cx.heads, &ids) } else { None };
        let marks = marks.map_or(String::new(), |b| format!("/Outlines {b} 0 R{}", if pages.len() > 2 { "/PageMode/UseOutlines" } else { "" }));
        out.obj(cat, &format!("<</Type/Catalog/Pages {tree} 0 R/Lang({})/ViewerPreferences<</DisplayDocTitle true>>/MarkInfo<</Marked true>>/StructTreeRoot {root} 0 R/Metadata {about} 0 R/OutputIntents[<</Type/OutputIntent/S/GTS_PDFA1/OutputConditionIdentifier(sRGB)/Info(sRGB)/DestOutputProfile {colors} 0 R>>]{marks}>>", self.doc.data.lang().code));
        // The same content always gets the same name.
        let name = [0xcbf2_9ce4_8422_2325u64, 0x9e37_79b9_7f4a_7c15].map(|s| out.buf.iter().fold(s, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3)));
        let name = format!("<{:016X}{:016X}>", name[0], name[1]);
        let xref = out.buf.len();
        let mut t = format!("xref\n0 {}\n0000000000 65535 f \n", out.at.len() + 1);
        for a in &out.at {
            let _ = write!(t, "{a:010} 00000 n \n");
        }
        let _ = write!(t, "trailer\n<</Size {}/Root {cat} 0 R/Info {info} 0 R/ID[{name}{name}]>>\nstartxref\n{xref}\n%%EOF\n", out.at.len() + 1);
        out.buf.extend(t.bytes());
        Pdf { bytes: out.buf, pages: pages.len(), missing: cx.missing }
    }
}

/// Headings as a tree beside the pages. Gives its object.
fn bookmarks(out: &mut Out, heads: &[Head], pages: &[usize]) -> Option<usize> {
    let root = out.id();
    let ids: Vec<usize> = heads.iter().map(|_| out.id()).collect();
    // The nearest one before it that is higher up.
    let above: Vec<Option<usize>> = (0..heads.len()).map(|i| (0..i).rev().find(|j| heads[*j].level < heads[i].level)).collect();
    let kids = |p: Option<usize>| -> Vec<usize> { (0..heads.len()).filter(|i| above[*i] == p).collect() };
    let family = |k: &[usize]| if k.is_empty() { String::new() } else { format!("/First {} 0 R/Last {} 0 R", ids[k[0]], ids[k[k.len() - 1]]) };
    let top = kids(None);
    for (i, h) in heads.iter().enumerate() {
        let (row, own) = (kids(above[i]), kids(Some(i)));
        let at = row.iter().position(|k| *k == i)?;
        let mut s = format!("<</Title{}/Parent {} 0 R/Dest[{} 0 R/XYZ 0 {:.1} 0]", text_string(&h.text), above[i].map_or(root, |a| ids[a]), pages.get(h.page)?, h.y);
        if at > 0 {
            let _ = write!(s, "/Prev {} 0 R", ids[row[at - 1]]);
        }
        if at + 1 < row.len() {
            let _ = write!(s, "/Next {} 0 R", ids[row[at + 1]]);
        }
        let _ = write!(s, "{}/Count {}>>", family(&own), own.len());
        out.obj(ids[i], &s);
    }
    out.obj(root, &format!("<</Type/Outlines{}/Count {}>>", family(&top), heads.len()));
    Some(root)
}

fn write_font(out: &mut Out, file: usize, used: &BTreeMap<u16, char>) -> usize {
    let f = of_file(file);
    let own = crate::fonts::list().into_iter().find_map(|(n, files)| files.into_iter().find(|x| x.0 == file).map(|x| (n, x.1, x.2)));
    let bold = own.map_or(file % 2 == 1, |o| o.1);
    let name = match own {
        Some((n, bold, italic)) => format!("LILAVA+{}{}", n.chars().filter(char::is_ascii_alphanumeric).collect::<String>(), ["", "-Bold", "-Italic", "-BoldItalic"][bold as usize + 2 * italic as usize]),
        None => format!("LILAVA+Lila{}{}", ["Sans", "Serif", "Mono", "Math"][file.min(6) / 2], if bold { "-Bold" } else { "" }),
    };
    let (id, cid, desc, data, uni) = (out.id(), out.id(), out.id(), out.id(), out.id());
    let bytes = subset(f, used);
    out.stream(data, &format!("/Length1 {}", bytes.len()), &bytes);
    let k = |v: f32| (v * 1000.0).round();
    out.obj(desc, &format!(
        "<</Type/FontDescriptor/FontName/{name}/Flags {}/FontBBox[{} {} {} {}]/ItalicAngle 0/Ascent {}/Descent {}/CapHeight 700/StemV {}/FontFile2 {data} 0 R>>",
        if own.is_some() { 4 } else { [4, 6, 5, 4][file.min(6) / 2] }, k(f.bbox[0]), k(f.bbox[1]), k(f.bbox[2]), k(f.bbox[3]), k(f.ascent), k(f.descent), if bold { 140 } else { 80 }
    ));
    let widths: String = used.keys().map(|g| format!("{g}[{}]", k(f.glyph_width(*g)))).collect();
    out.obj(cid, &format!(
        "<</Type/Font/Subtype/CIDFontType2/BaseFont/{name}/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/FontDescriptor {desc} 0 R/CIDToGIDMap/Identity/DW 600/W[{widths}]>>"
    ));
    let mut m = String::from("/CIDInit/ProcSet findresource begin 12 dict begin begincmap/CMapName/L def/CMapType 2 def\n1 begincodespacerange<0000><FFFF>endcodespacerange\n");
    let list: Vec<_> = used.iter().filter(|(g, _)| **g != 0).collect();
    for part in list.chunks(100) {
        let _ = writeln!(m, "{} beginbfchar", part.len());
        for (g, c) in part {
            let mut b = [0; 2];
            let _ = write!(m, "<{g:04X}><");
            for u in crate::math::meant(**c).encode_utf16(&mut b) {
                let _ = write!(m, "{u:04X}");
            }
            m.push_str(">\n");
        }
        m.push_str("endbfchar\n");
    }
    m.push_str("endcmap CMapName currentdict/CMap defineresource pop end end");
    out.stream(uni, "", m.as_bytes());
    out.obj(id, &format!("<</Type/Font/Subtype/Type0/BaseFont/{name}/Encoding/Identity-H/DescendantFonts[{cid} 0 R]/ToUnicode {uni} 0 R>>"));
    id
}

/// The font with every unused outline dropped. Glyph numbers stay the same.
fn subset(f: &Font, used: &BTreeMap<u16, char>) -> Vec<u8> {
    let (head, loca, glyf) = (f.table(b"head"), f.table(b"loca"), f.table(b"glyf"));
    let long = u16be(head, 50) == 1;
    let n = u16be(f.table(b"maxp"), 4) as usize;
    let at = |g: usize| if long { u32be(loca, g * 4) as usize } else { u16be(loca, g * 2) as usize * 2 };
    let mut keep = vec![false; n];
    let mut todo: Vec<usize> = used.keys().map(|g| *g as usize).chain([0]).collect();
    while let Some(g) = todo.pop() {
        if g >= n || std::mem::replace(&mut keep[g], true) {
            continue;
        }
        let b = &glyf[at(g)..at(g + 1)];
        // Accented letters are built from other glyphs, which must stay too.
        if b.len() > 10 && u16be(b, 0) & 0x8000 != 0 {
            let mut i = 10;
            loop {
                let flags = u16be(b, i);
                todo.push(u16be(b, i + 2) as usize);
                i += 4 + if flags & 1 != 0 { 4 } else { 2 };
                i += if flags & 8 != 0 { 2 } else if flags & 0x40 != 0 { 4 } else if flags & 0x80 != 0 { 8 } else { 0 };
                if flags & 0x20 == 0 {
                    break;
                }
            }
        }
    }
    let (mut g2, mut l2) = (vec![], vec![]);
    for g in 0..n {
        l2.extend((g2.len() as u32).to_be_bytes());
        if keep[g] {
            g2.extend_from_slice(&glyf[at(g)..at(g + 1)]);
            g2.resize(g2.len().next_multiple_of(4), 0);
        }
    }
    l2.extend((g2.len() as u32).to_be_bytes());
    let mut h2 = head.to_vec();
    h2[50..52].copy_from_slice(&1u16.to_be_bytes());
    let tables: [(&[u8; 4], &[u8]); 7] = [
        (b"cmap", f.table(b"cmap")), (b"glyf", &g2), (b"head", &h2), (b"hhea", f.table(b"hhea")),
        (b"hmtx", f.table(b"hmtx")), (b"loca", &l2), (b"maxp", f.table(b"maxp")),
    ];
    let mut out = vec![0, 1, 0, 0, 0, 7, 0, 64, 0, 2, 0, 48];
    let mut off = 12 + 16 * tables.len();
    for (tag, b) in &tables {
        let sum = b.chunks(4).fold(0u32, |s, c| {
            let mut w = [0; 4];
            w[..c.len()].copy_from_slice(c);
            s.wrapping_add(u32::from_be_bytes(w))
        });
        out.extend_from_slice(*tag);
        out.extend(sum.to_be_bytes());
        out.extend((off as u32).to_be_bytes());
        out.extend((b.len() as u32).to_be_bytes());
        off += b.len().next_multiple_of(4);
    }
    for (_, b) in &tables {
        out.extend_from_slice(b);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}
