//! The document: pages, data and a z-ordered list of nodes.
use crate::art::Mark;
use crate::data::{Cell, Data, Setting};
use crate::font::Face;
use crate::json::Json;
use std::collections::HashMap;
use std::rc::Rc;

pub type Id = u32;

/// 0xRRGGBBAA. Zero alpha means "none".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Color(pub u32);

impl Color {
    pub fn parse(s: &str) -> Result<Color, String> {
        if s == "none" || s == "transparent" {
            return Ok(Color(0));
        }
        let bad = || format!("bad color \"{s}\": use #rgb, #rrggbb, #rrggbbaa or none");
        let h = s.strip_prefix('#').ok_or_else(bad)?;
        if !h.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(bad());
        }
        let v = u32::from_str_radix(h, 16).map_err(|_| bad())?;
        Ok(Color(match h.len() {
            3 => (v >> 8 & 15) * 0x1100_0000 | (v >> 4 & 15) * 0x11_0000 | (v & 15) * 0x1100 | 0xFF,
            6 => v << 8 | 0xFF,
            8 => v,
            _ => return Err(bad()),
        }))
    }
    pub fn css(self) -> String {
        match self.0 & 0xFF {
            0 => "none".into(),
            0xFF => format!("#{:06x}", self.0 >> 8),
            _ => format!("#{:08x}", self.0),
        }
    }
    pub fn visible(self) -> bool {
        self.0 & 0xFF != 0
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Text {
    pub text: Rc<str>,
    pub size: f32,
    pub face: Face,
    /// 0 left, 1 center, 2 right
    pub align: u8,
    /// Read **bold**, *italic*, `code`, # headings and - bullets.
    pub md: bool,
    /// Line height as a multiple of the size.
    pub leading: f32,
    pub wrap: crate::rich::Wrap,
    /// How far the words of a list stand from its signs' edge. 0 goes by the letters.
    pub indent: f32,
    /// The part of it that this shows, from one height to another. 0 is up to
    /// the end. Long texts go on, on the next page.
    pub cut: [f32; 2],
}

/// How the lines of a text are chosen, by `rich::Wrap`.
pub const WRAPS: [&str; 3] = ["plain", "pretty", "balance"];

#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    Rect { radius: f32 },
    Ellipse,
    /// Points are fractions of the node's box. Two points make a line.
    Path { pts: Rc<[[f32; 2]]>, closed: bool },
    Text(Text),
    Image { asset: u32 },
    Chart(Chart),
    /// Rows of a data table. `cols` empty means all of them.
    Table(TableView),
    /// Lua code that draws the node.
    Custom { code: Rc<str> },
    Input(Input),
    /// Web content. What the engine can lay out itself is drawn; the rest runs
    /// in a frame on the page and has a stand-in on paper.
    Html(Web),
    Video { src: Rc<str>, poster: u32, title: Rc<str> },
    /// A copy of a component, with its own values for some settings.
    Component(Instance),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Web {
    pub html: Rc<str>,
    /// HTML for paper. Empty makes it from `html`.
    pub paper: Rc<str>,
    /// Index into `LIVES`. "fit" is always live and as tall as its content.
    pub live: u8,
    /// `html` with its values filled in, if it needs a browser. Derived.
    pub run: Rc<str>,
    /// What a chart in it shows, as JSON, if it is one. Derived.
    pub chart: Rc<str>,
    /// The part of it that this shows, like that of a text.
    pub cut: [f32; 2],
    /// Where a page may end in it. Derived.
    pub paging: Rc<Paging>,
}
/// Places in drawn HTML, counted from its top.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Paging {
    /// A page has to end here.
    pub must: Vec<f32>,
    /// Blocks and table rows begin here.
    pub can: Vec<f32>,
    /// No page should end between these.
    pub no: Vec<[f32; 2]>,
    /// Space between blocks, which a page needn't have room for at its foot.
    pub gaps: Vec<[f32; 2]>,
    /// Tables whose headings come again: top, bottom, height of the headings.
    pub heads: Vec<[f32; 3]>,
}
impl Paging {
    /// Whether nothing speaks against ending a page at `y`.
    pub fn good(&self, y: f32) -> bool {
        !self.no.iter().any(|n| y > n[0] + 0.5 && y < n[1] - 0.5)
    }
    /// Where the content before `y` ends.
    pub fn end(&self, y: f32) -> f32 {
        self.gaps.iter().find(|g| (g[1] - y).abs() < 0.1).map_or(y, |g| g[0])
    }
    /// The headings that come again above a part that begins at `y`.
    pub fn head(&self, y: f32) -> Option<[f32; 3]> {
        self.heads.iter().copied().filter(|h| y > h[0] + h[2] - 0.5 && y < h[1] - 0.5).next_back()
    }
}
pub const LIVES: [&str; 4] = ["auto", "always", "never", "fit"];
/// Where an element appears.
pub const PLACES: [&str; 3] = ["both", "screen", "paper"];

#[derive(Clone, PartialEq, Debug)]
pub struct Instance {
    pub name: Rc<str>,
    pub props: Vec<(Rc<str>, Cell)>,
    /// Lua list of rows. The component is drawn once for each, with the row as its props.
    pub each: Rc<str>,
    /// Column that must equal the prop of the same name in the data a copy sees.
    pub only: Rc<str>,
    pub columns: u32,
    pub gap: f32,
}

/// A block built once and used many times. Expressions inside read `prop.<setting>`.
#[derive(Clone, PartialEq, Debug)]
pub struct Component {
    pub name: Rc<str>,
    pub w: f32,
    pub h: f32,
    pub settings: Vec<Setting>,
    pub nodes: Vec<Node>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct TableView {
    pub data: Rc<str>,
    pub cols: Rc<[String]>,
    /// Headings to show instead of the column names.
    pub heads: Rc<[String]>,
    pub size: f32,
    pub total: bool,
    /// Show only the rows that fit, instead of continuing on more PDF pages.
    pub clip: bool,
    /// Lua run for each cell with `value`, `col` and `row`. Returns nil, text,
    /// or a table with text, color, fill, bold, bar, align, and cols and rows
    /// for how many cells it covers.
    pub style: Rc<str>,
    /// Columns where equal values below each other become one cell. "*" is
    /// every column of words.
    pub merge: Rc<[String]>,
    /// A line above the headings. The same name next to itself is one cell.
    pub groups: Rc<[String]>,
    /// Words too long for a cell go on in another line.
    pub wrap: bool,
    /// Tapping a heading sorts by it.
    pub sort: bool,
    /// Lines around every cell, not only between rows.
    pub borders: bool,
    /// Headings come again where the table goes on, on another page.
    pub again: bool,
    /// The rows this part shows, from one up to another. 0 is up to the end.
    pub cut: [f32; 2],
    /// Lines of the first row that stood on the page before, and up to which
    /// line the last row is shown, if a row had to be divided. 0 is all of it.
    pub lines: [u32; 2],
}
/// As the second number of `lines`: a tall row may be divided where the page ends.
pub const DIVIDE: u32 = u32::MAX;

#[derive(Clone, PartialEq, Debug)]
pub struct Chart {
    /// Index into `CHARTS`.
    pub ty: u8,
    pub data: Rc<str>,
    pub x: String,
    pub y: Rc<[String]>,
    /// Index into `AGGS`.
    pub agg: u8,
    /// Split the first value column into one series per value of this column.
    pub by: String,
    /// 0 as in the data, 1 largest first, 2 by label
    pub sort: u8,
    /// Keep this many groups. 0 keeps all.
    pub limit: u32,
    /// Draw a line at this value.
    pub goal: Option<f32>,
    /// The value axis reaches at least this far, so charts can share a scale.
    pub top: Option<f32>,
    /// Text after numbers, such as " €".
    pub unit: String,
    /// Colors of the series, in place of the usual ones.
    pub colors: Rc<[Color]>,
    /// What to call the value columns, in place of their own names.
    pub names: Rc<[String]>,
    pub title: String,
    pub size: f32,
}
pub const CHARTS: [&str; 8] = ["bar", "hbar", "line", "area", "pie", "stacked", "scatter", "radar"];
pub const SORTS: [&str; 3] = ["none", "value", "label"];
pub const AGGS: [&str; 5] = ["sum", "avg", "count", "min", "max"];

/// A control whose value expressions can read as `input.<name>`.
#[derive(Clone, PartialEq, Debug)]
pub struct Input {
    /// Index into `CONTROLS`.
    pub ty: u8,
    pub name: Rc<str>,
    pub label: String,
    pub options: Rc<[String]>,
    /// When set, the choices come from this data column and picking one filters by it.
    pub column: String,
    pub min: f32,
    pub max: f32,
    pub size: f32,
}
pub const CONTROLS: [&str; 4] = ["select", "toggle", "slider", "text"];

impl Kind {
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Rect { .. } => "rect",
            Kind::Ellipse => "ellipse",
            Kind::Path { pts, .. } if pts.len() == 2 => "line",
            Kind::Path { .. } => "path",
            Kind::Text(_) => "text",
            Kind::Image { .. } => "image",
            Kind::Chart(_) => "chart",
            Kind::Table(_) => "table",
            Kind::Custom { .. } => "custom",
            Kind::Input(_) => "input",
            Kind::Html(_) => "html",
            Kind::Video { .. } => "video",
            Kind::Component(_) => "component",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Node {
    pub id: Id,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Degrees, clockwise, about the center.
    pub rot: f32,
    pub fill: Color,
    pub stroke: Color,
    pub stroke_w: f32,
    pub opacity: f32,
    /// Opened when the node is tapped in view mode, and in the PDF.
    pub link: Rc<str>,
    /// Lua condition. The node is shown when it is empty or true.
    pub show: Rc<str>,
    /// Properties computed by Lua expressions, such as fill = setting.accent.
    pub bind: Rc<[(String, String)]>,
    /// What the author calls it.
    pub name: Rc<str>,
    /// Can't be picked on the canvas.
    pub locked: bool,
    /// Elements with the same number are picked together. 0 is none.
    pub group: u32,
    pub dash: f32,
    /// Blur of a soft shadow below the element.
    pub shadow: f32,
    /// `link` with its expressions filled in. Derived.
    pub href: Rc<str>,
    /// Shown on all pages, at the same place on each.
    pub every: bool,
    /// Index into `PLACES`.
    pub on: u8,
    /// Repeat on PDF pages added for long tables (letterheads, footers).
    pub repeat: bool,
    pub kind: Kind,
    /// What the node paints, in box coordinates. Derived.
    /// What the file says about it that this version doesn't know. Written back
    /// as it was. If even the kind is unknown, all of it is here.
    pub extra: Option<Rc<Json>>,
    pub art: Rc<[Mark]>,
    /// Result of `show`. Derived.
    pub shown: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Rect {
    pub const EMPTY: Rect = Rect { x0: f32::MAX, y0: f32::MAX, x1: f32::MIN, y1: f32::MIN };
    pub fn new(a: [f32; 2], b: [f32; 2]) -> Rect {
        Rect { x0: a[0].min(b[0]), y0: a[1].min(b[1]), x1: a[0].max(b[0]), y1: a[1].max(b[1]) }
    }
    pub fn is_empty(&self) -> bool {
        self.x0 > self.x1 || self.y0 > self.y1
    }
    #[inline]
    pub fn hits(&self, o: &Rect) -> bool {
        self.x0 <= o.x1 && self.x1 >= o.x0 && self.y0 <= o.y1 && self.y1 >= o.y0
    }
    pub fn contains(&self, o: &Rect) -> bool {
        self.x0 <= o.x0 && self.x1 >= o.x1 && self.y0 <= o.y0 && self.y1 >= o.y1
    }
    pub fn union(&self, o: &Rect) -> Rect {
        Rect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    pub fn grow(&self, d: f32) -> Rect {
        Rect { x0: self.x0 - d, y0: self.y0 - d, x1: self.x1 + d, y1: self.y1 + d }
    }
    pub fn center(&self) -> [f32; 2] {
        [(self.x0 + self.x1) / 2.0, (self.y0 + self.y1) / 2.0]
    }
}

pub fn rotate(p: [f32; 2], deg: f32) -> [f32; 2] {
    if deg == 0.0 {
        return p;
    }
    let (s, c) = deg.to_radians().sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

impl Node {
    pub fn center(&self) -> [f32; 2] {
        [self.x + self.w / 2.0, self.y + self.h / 2.0]
    }
    /// World point to unrotated coordinates relative to the box's top left.
    pub fn to_local(&self, p: [f32; 2]) -> [f32; 2] {
        let c = self.center();
        let q = rotate([p[0] - c[0], p[1] - c[1]], -self.rot);
        [q[0] + self.w / 2.0, q[1] + self.h / 2.0]
    }
    pub fn to_world(&self, p: [f32; 2]) -> [f32; 2] {
        let c = self.center();
        let q = rotate([p[0] - self.w / 2.0, p[1] - self.h / 2.0], self.rot);
        [q[0] + c[0], q[1] + c[1]]
    }
    pub fn corners(&self) -> [[f32; 2]; 4] {
        [[0.0, 0.0], [self.w, 0.0], [self.w, self.h], [0.0, self.h]].map(|p| self.to_world(p))
    }
    /// The box as placed, without the stroke. What alignment and snapping use.
    pub fn frame(&self) -> Rect {
        if self.rot == 0.0 {
            return Rect { x0: self.x, y0: self.y, x1: self.x + self.w, y1: self.y + self.h };
        }
        self.corners().iter().fold(Rect::EMPTY, |r, p| r.union(&Rect::new(*p, *p)))
    }
    /// Everything the node can paint.
    pub fn bounds(&self) -> Rect {
        let pad = match &self.kind {
            // Glyphs may reach a little outside their line box.
            Kind::Text(t) => t.size * 0.3,
            _ if self.stroke.visible() => self.stroke_w / 2.0 + self.shadow * 1.5,
            _ => self.shadow * 1.5,
        };
        self.frame().grow(pad)
    }

    pub fn hit(&self, p: [f32; 2], tol: f32) -> bool {
        let [x, y] = self.to_local(p);
        if x < -tol || y < -tol || x > self.w + tol || y > self.h + tol {
            return false;
        }
        match &self.kind {
            Kind::Ellipse => {
                let (rx, ry) = (self.w / 2.0 + tol, self.h / 2.0 + tol);
                let (dx, dy) = ((x - self.w / 2.0) / rx, (y - self.h / 2.0) / ry);
                dx * dx + dy * dy <= 1.0
            }
            Kind::Path { pts, closed } => {
                let at = |i: usize| [pts[i][0] * self.w, pts[i][1] * self.h];
                let r = tol + self.stroke_w / 2.0;
                let n = pts.len();
                let segs = if *closed { n } else { n - 1 };
                if (0..segs).any(|i| seg_dist2([x, y], at(i), at((i + 1) % n)) <= r * r) {
                    return true;
                }
                if !self.fill.visible() || n < 3 {
                    return false;
                }
                let mut inside = false;
                for i in 0..n {
                    let (a, b) = (at(i), at((i + 1) % n));
                    if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
                        inside = !inside;
                    }
                }
                inside
            }
            _ => true,
        }
    }

    /// Web content laid out by the engine, as tall as its words need.
    pub fn is_drawn(&self) -> bool {
        matches!(&self.kind, Kind::Html(t) if t.run.is_empty())
    }
    /// Whether data, filters or inputs can change how the node looks.
    pub fn is_live(&self) -> bool {
        !self.show.is_empty()
            || self.on != 0
            || self.link.contains("{{")
            || !self.bind.is_empty()
            || match &self.kind {
                Kind::Text(t) => t.text.contains("{{") || t.text.contains("{%"),
                Kind::Chart(_) | Kind::Table(_) | Kind::Custom { .. } | Kind::Input(_) | Kind::Component(_) | Kind::Html(_) | Kind::Video { .. } => true,
                _ => false,
            }
    }
    /// Whether the art depends on anything that differs between the two.
    pub(crate) fn same_art(&self, o: &Node) -> bool {
        self.w == o.w
            && self.h == o.h
            && self.fill == o.fill
            && self.stroke == o.stroke
            && self.stroke_w == o.stroke_w
            && self.show == o.show
            && self.on == o.on
            && self.link == o.link
            && self.bind == o.bind
            && self.dash == o.dash
            && self.shadow == o.shadow
            && self.kind == o.kind
    }

    pub fn to_json(&self, assets: &[Rc<str>]) -> Json {
        let mut j = Json::obj()
            .with("id", self.id)
            .with("kind", self.kind.name())
            .with("x", self.x)
            .with("y", self.y)
            .with("w", self.w)
            .with("h", self.h);
        if self.rot != 0.0 {
            j = j.with("rot", self.rot);
        }
        j = j.with("fill", self.fill.css()).with("stroke", self.stroke.css()).with("stroke_w", self.stroke_w);
        if self.opacity != 1.0 {
            j = j.with("opacity", self.opacity);
        }
        if !self.link.is_empty() {
            j = j.with("link", &*self.link);
        }
        if !self.show.is_empty() {
            j = j.with("show", &*self.show);
        }
        if !self.bind.is_empty() {
            j = j.with("bind", Json::Obj(self.bind.iter().map(|(k, v)| (k.clone(), Json::from(&**v))).collect()));
        }
        if !self.name.is_empty() {
            j = j.with("name", &*self.name);
        }
        if self.locked {
            j = j.with("locked", true);
        }
        if self.group != 0 {
            j = j.with("group", self.group);
        }
        if self.dash != 0.0 {
            j = j.with("dash", self.dash);
        }
        if self.shadow != 0.0 {
            j = j.with("shadow", self.shadow);
        }
        if self.on != 0 {
            j = j.with("on", PLACES[self.on as usize]);
        }
        if self.every {
            j = j.with("every", true);
        }
        if self.repeat {
            j = j.with("repeat", true);
        }
        let strs = |v: &[String]| v.iter().map(|s| Json::from(&**s)).collect::<Vec<_>>();
        match &self.kind {
            Kind::Rect { radius } => j.with("radius", *radius),
            Kind::Ellipse => j,
            Kind::Path { pts, closed } => j
                .with("points", pts.iter().map(|p| Json::Arr(vec![p[0].into(), p[1].into()])).collect::<Vec<_>>())
                .with("closed", *closed),
            Kind::Text(t) => j
                .with("text", &*t.text)
                .with("size", t.size)
                .with("font", crate::fonts::name(t.face.font))
                .with("bold", t.face.bold)
                .with("italic", t.face.italic)
                .with("align", ["left", "center", "right", "justify"][t.align as usize])
                .with("md", t.md)
                .with("leading", t.leading)
                .with("wrap", WRAPS[t.wrap as usize])
                .with_some("indent", (t.indent > 0.0).then_some(t.indent))
                .with("cut", t.cut.map(Json::from).to_vec()),
            Kind::Image { asset } => match assets.get(*asset as usize) {
                Some(src) => j.with("src", &**src),
                None => j,
            },
            Kind::Chart(c) => j
                .with("type", CHARTS[c.ty as usize])
                .with("data", &*c.data)
                .with("xcol", &*c.x)
                .with("ycols", strs(&c.y))
                .with("agg", AGGS[c.agg as usize])
                .with("by", &*c.by)
                .with("sort", SORTS[c.sort as usize])
                .with("limit", c.limit)
                .with("goal", c.goal.map_or(Json::Null, Json::from))
                .with("top", c.top.map_or(Json::Null, Json::from))
                .with("colors", c.colors.iter().map(|c| Json::from(c.css())).collect::<Vec<_>>())
                .with("unit", &*c.unit)
                .with("names", strs(&c.names))
                .with("title", &*c.title)
                .with("size", c.size),
            Kind::Table(t) => j
                .with("data", &*t.data)
                .with("cols", strs(&t.cols))
                .with("heads", strs(&t.heads))
                .with("size", t.size)
                .with("total", t.total)
                .with("clip", t.clip)
                .with("style", &*t.style)
                .with("merge", strs(&t.merge))
                .with("groups", strs(&t.groups))
                .with("wrap", t.wrap)
                .with("sort", t.sort)
                .with("borders", t.borders)
                .with("repeat_head", t.again)
                .with("cut", t.cut.map(Json::from).to_vec())
                .with("lines", t.lines.map(|n| Json::from(n as f32)).to_vec()),
            Kind::Html(h) => j.with("html", &*h.html).with("paper", &*h.paper).with("live", LIVES[h.live as usize]).with("cut", h.cut.map(Json::from).to_vec()),
            Kind::Video { src, poster, title } => {
                let j = j.with("video", &**src).with("title", &**title);
                match assets.get(*poster as usize) {
                    Some(p) => j.with("src", &**p),
                    None => j,
                }
            }
            Kind::Custom { code } => j.with("code", &**code),
            Kind::Input(i) => j
                .with("control", CONTROLS[i.ty as usize])
                .with("input", &*i.name)
                .with("label", &*i.label)
                .with("options", strs(&i.options))
                .with("column", &*i.column)
                .with("min", i.min)
                .with("max", i.max)
                .with("size", i.size),
            Kind::Component(c) => j
                .with("use", &*c.name)
                .with("each", &*c.each)
                .with("only", &*c.only)
                .with("columns", c.columns)
                .with("gap", c.gap)
                .with("props", Json::Obj(c.props.iter().map(|(k, v)| (k.to_string(), v.to_json())).collect())),
        }
    }
}

fn seg_dist2(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    let (ex, ey) = (a[0] + t * dx - p[0], a[1] + t * dy - p[1]);
    ex * ex + ey * ey
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Page {
    pub w: f32,
    pub h: f32,
    pub color: Color,
    pub count: u32,
    /// Viewing shows one page at a time, like the pages of a website.
    pub single: bool,
    /// Phones show the page as it is, smaller, instead of rearranging it.
    pub fixed: bool,
    pub flow: Flowing,
    /// The font where none is named, see `fonts.rs`.
    pub font: u8,
    /// Pairs of letters stand closer where the font says so.
    pub kerning: bool,
    /// One of `fonts::LIKES`.
    pub like: u8,
}

/// What happens when content outgrows the place it was drawn in.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flowing {
    /// Everything stays where it is.
    Off,
    /// What lies below moves down, on to new pages if need be.
    Pages,
    /// What lies below moves down, and the page gets taller.
    Taller,
}
pub const FLOWS: [&str; 3] = ["off", "pages", "taller"];

/// Pages are stacked downwards with this much space between them.
pub const PAGE_GAP: f32 = 40.0;

impl Page {
    pub fn rect(&self, i: u32) -> Rect {
        let y = i as f32 * (self.h + PAGE_GAP);
        Rect { x0: 0.0, y0: y, x1: self.w, y1: y + self.h }
    }
    /// Whether page `i` shows an element that is on every page from its own on.
    pub fn runs(&self, n: &Node, i: u32) -> bool {
        n.every && i >= self.at(n.center()[1])
    }
    /// From the top of one page to the next.
    pub fn stride(&self) -> f32 {
        self.h + PAGE_GAP
    }
    /// The page a point belongs to, counting the gap below as part of it.
    pub fn at(&self, y: f32) -> u32 {
        ((y / (self.h + PAGE_GAP)).floor().max(0.0) as u32).min(self.count - 1)
    }
}

/// Nodes in paint order. `bounds` mirrors `nodes`, packed tightly so culling
/// and hit tests only touch 16 bytes a node.
pub struct Doc {
    pub page: Page,
    pub(crate) nodes: Vec<Node>,
    pub(crate) bounds: Vec<Rect>,
    index: HashMap<Id, u32>,
    pub(crate) next: Id,
    /// Where new numbers start when several people add at once, each with
    /// `BLOCK` numbers of their own. 0 when nobody else does.
    pub(crate) block: Id,
    pub assets: Vec<Rc<str>>,
    pub data: Data,
    pub components: Rc<[Rc<Component>]>,
    pub title: String,
    /// What the PDF says about itself, its password, and files inside it.
    pub file: Rc<Json>,
    /// Which texts a script made as headings, and their levels. Not saved either.
    pub heads: Option<Rc<[(Id, u8)]>>,
    /// What a script put into rows, cards and columns. Not saved, since the script says it.
    pub groups: Option<Rc<crate::reflow::Groups>>,
    /// A script gave the places. Not saved.
    pub scripted: bool,
    /// Parts of the file that this version doesn't know, kept for saving.
    pub extra: Vec<(String, Json)>,
}

impl Default for Doc {
    fn default() -> Self {
        Doc {
            page: Page { w: 794.0, h: 1123.0, color: Color(0xFFFF_FFFF), count: 1, single: false, fixed: false, flow: Flowing::Off, font: 0, kerning: true, like: 0 },
            nodes: vec![],
            bounds: vec![],
            index: HashMap::new(),
            next: 1,
            block: 0,
            assets: vec![],
            data: Data::default(),
            components: Rc::new([]),
            title: "Untitled".into(),
            file: Rc::new(Json::Null),
            extra: vec![],
            groups: None,
            scripted: false,
            heads: None,
        }
    }
}

pub(crate) const BLOCK: Id = 1 << 14;

impl Doc {
    /// The first number free for new elements.
    pub(crate) fn renumber(&mut self) {
        let own = |id: &Id| self.block == 0 || (self.block..self.block + BLOCK).contains(id);
        self.next = self.nodes.iter().map(|n| n.id).filter(own).max().map_or(self.block.max(1), |m| m + 1);
    }
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }
    pub fn pos(&self, id: Id) -> Option<usize> {
        self.index.get(&id).map(|i| *i as usize)
    }
    pub fn node(&self, id: Id) -> Option<&Node> {
        self.pos(id).map(|i| &self.nodes[i])
    }
    pub(crate) fn insert(&mut self, at: usize, n: Node) {
        let at = at.min(self.nodes.len());
        if self.block == 0 || (self.block..self.block + BLOCK).contains(&n.id) {
            self.next = self.next.max(n.id + 1);
        }
        self.bounds.insert(at, n.bounds());
        self.nodes.insert(at, n);
        self.reindex(at, self.nodes.len());
    }
    pub(crate) fn push(&mut self, n: Node) {
        self.insert(self.nodes.len(), n);
    }
    pub(crate) fn remove(&mut self, at: usize) -> Node {
        self.bounds.remove(at);
        let n = self.nodes.remove(at);
        self.index.remove(&n.id);
        self.reindex(at, self.nodes.len());
        n
    }
    pub(crate) fn replace(&mut self, at: usize, n: Node) -> Node {
        self.bounds[at] = n.bounds();
        std::mem::replace(&mut self.nodes[at], n)
    }
    pub(crate) fn shift(&mut self, from: usize, to: usize) {
        if from < to {
            self.nodes[from..=to].rotate_left(1);
            self.bounds[from..=to].rotate_left(1);
        } else {
            self.nodes[to..=from].rotate_right(1);
            self.bounds[to..=from].rotate_right(1);
        }
        self.reindex(from.min(to), from.max(to) + 1);
    }
    fn reindex(&mut self, a: usize, b: usize) {
        for i in a..b {
            self.index.insert(self.nodes[i].id, i as u32);
        }
    }
    /// Topmost node under a point.
    pub fn hit(&self, p: [f32; 2], tol: f32) -> Option<Id> {
        let r = Rect::new(p, p).grow(tol);
        (0..self.nodes.len()).rev().find(|&i| self.bounds[i].hits(&r) && !self.nodes[i].locked && self.nodes[i].hit(p, tol)).map(|i| self.nodes[i].id)
    }
}

/// Number of a picture, storing it if it's new.
pub(crate) fn asset(assets: &mut Vec<Rc<str>>, src: &str) -> u32 {
    if let Some(i) = assets.iter().position(|a| &**a == src) {
        return i as u32;
    }
    assets.push(src.into());
    assets.len() as u32 - 1
}
