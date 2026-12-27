//! Turns nodes into drawing primitives. The screen and the PDF writer draw
//! nothing but these, so every widget works in both.
use crate::chart::{chart, worded};
use crate::data::{Cell, Charts, Data};
use crate::font::{fit, wrap, Face};
use crate::grid::table;
use crate::model::*;
pub use crate::markup::{high, qr};
use crate::markup::{film, note, still};
pub(crate) use crate::rich::expand;
use crate::rich::rich;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Ink {
    pub fill: Color,
    pub stroke: Color,
    pub width: f32,
    /// Length of dashes and gaps. 0 draws a solid line.
    pub dash: f32,
}

impl Ink {
    pub fn fill(c: u32) -> Ink {
        Ink { fill: Color(c), ..Ink::default() }
    }
    pub fn line(c: u32, width: f32) -> Ink {
        Ink { stroke: Color(c), width, ..Ink::default() }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Prim {
    Rect { x: f32, y: f32, w: f32, h: f32, r: f32, ink: Ink },
    Ellipse { x: f32, y: f32, w: f32, h: f32, ink: Ink },
    Path { pts: Rc<[[f32; 2]]>, closed: bool, ink: Ink },
    /// `y` is the baseline. `align`: 0 starts at x, 1 centered on x, 2 ends at x.
    Text { x: f32, y: f32, s: Rc<str>, size: f32, face: Face, color: Color, align: u8 },
    /// Words along a line that isn't level, from `at`. `turn` is in radians, clockwise.
    Turned { at: [f32; 2], turn: f32, s: Rc<str>, size: f32, face: Face, color: Color },
    /// An area whose color changes.
    Shade { pts: Rc<[[f32; 2]]>, by: Rc<Shade> },
    Image { x: f32, y: f32, w: f32, h: f32, asset: u32 },
}

/// The color between the stops of a gradient.
pub fn between(stops: &[(f32, Color)], t: f32) -> Color {
    let Some(k) = stops.iter().position(|s| s.0 >= t) else { return stops.last().map_or(Color(0), |s| s.1) };
    let (a, z) = (stops[k.saturating_sub(1)], stops[k]);
    let f = if z.0 > a.0 { ((t - a.0) / (z.0 - a.0)).clamp(0.0, 1.0) } else { 1.0 };
    let mix = |s: u32| { let (p, q) = ((a.1 .0 >> s & 255) as f32, (z.1 .0 >> s & 255) as f32); ((p + (q - p) * f).round() as u32) << s };
    Color(mix(24) | mix(16) | mix(8) | mix(0))
}
/// Colors along a line, or around a point.
#[derive(Clone, PartialEq, Debug)]
pub struct Shade {
    pub from: [f32; 2],
    pub to: [f32; 2],
    /// Around `from`, as far as `to` is away.
    pub round: bool,
    /// Where each color is, from 0 to 1.
    pub stops: Vec<(f32, Color)>,
}
impl Shade {
    pub fn long(&self) -> f32 {
        (self.to[0] - self.from[0]).hypot(self.to[1] - self.from[1])
    }
    pub fn at(&self, p: [f32; 2]) -> Color {
        let (d, v) = ([self.to[0] - self.from[0], self.to[1] - self.from[1]], [p[0] - self.from[0], p[1] - self.from[1]]);
        let l = self.long().max(1e-6);
        self.color(if self.round { v[0].hypot(v[1]) / l } else { (v[0] * d[0] + v[1] * d[1]) / l / l })
    }
    /// The color at a part of the way.
    pub fn color(&self, t: f32) -> Color {
        between(&self.stops, t)
    }
    /// The same somewhere else. The way there may turn and size, but not stretch.
    pub fn moved(&self, at: impl Fn([f32; 2]) -> [f32; 2], fade: f32) -> Shade {
        Shade { from: at(self.from), to: at(self.to), round: self.round, stops: self.stops.iter().map(|s| (s.0, Color(s.1 .0 & 0xFFFF_FF00 | ((s.1 .0 & 255) as f32 * fade).round() as u32))).collect() }
    }
}

/// Page numbers are only known when a page is drawn: "{page} of {pages}".
pub fn number_pages(p: &Prim, page: u32, pages: u32) -> Option<Prim> {
    match p {
        Prim::Text { x, y, s, size, face, color, align } if s.contains("{page") => {
            let mut s = s.replace("{pages}", &pages.to_string()).replace("{page}", &page.to_string());
            // {page:3} is where the third page of the design begins. Growing
            // layouts fill in their own numbers before this.
            while let Some((a, b)) = s.split_once("{page:").and_then(|(a, r)| r.split_once('}').map(|(n, b)| (a.to_string(), format!("{n}{b}")))) {
                s = a + &b;
            }
            Some(Prim::Text { x: *x, y: *y, s: s.into(), size: *size, face: *face, color: *color, align: *align })
        }
        _ => None,
    }
}

/// Hover text, and what tapping filters by. Web only.
#[derive(Clone, PartialEq, Debug)]
pub struct Tip {
    pub text: Rc<str>,
    pub pick: Option<(Rc<str>, Cell)>,
    /// Opened when tapped, for links inside components.
    pub link: Rc<str>,
    /// Hover target in box coordinates.
    pub area: Rect,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Mark {
    pub prim: Prim,
    pub tip: Option<Rc<Tip>>,
}

impl From<Prim> for Mark {
    fn from(prim: Prim) -> Mark {
        Mark { prim, tip: None }
    }
}

/// Evaluates the scripted parts of a document. The core has no script engine
/// of its own; the `lilavati-script` crate plugs Lua in here.
pub trait Script {
    fn eval(&mut self, expr: &str, data: &Data) -> Result<Cell, String>;
    fn draw(&mut self, code: &str, w: f32, h: f32, data: &Data) -> Result<(Vec<Mark>, Option<f32>), String>;
    /// Compute the rows of a table.
    fn table(&mut self, name: &str, code: &str, data: &Data) -> Result<crate::data::Table, String>;
    /// What went wrong in scripts, since the last call.
    fn failed(&mut self) -> Vec<String> {
        vec![]
    }
    /// Words that had no translation, since the last call.
    fn untranslated(&mut self) -> Vec<String> {
        vec![]
    }
    /// Fields that were asked of the payload and not there, since the last call.
    fn missed(&mut self) -> Vec<String> {
        vec![]
    }
    /// Style one cell of a table.
    fn cell(&mut self, code: &str, col: &str, table: &crate::data::Table, row: usize, data: &Data) -> Result<CellStyle, String>;
}

#[derive(Clone, Default, Debug)]
pub struct CellStyle {
    pub text: Option<String>,
    pub color: Option<Color>,
    pub fill: Option<Color>,
    pub bold: bool,
    /// Fraction of the cell to fill with a bar.
    pub bar: Option<f32>,
    /// Numbers to show as a small line.
    pub trend: Vec<f32>,
    pub align: Option<u8>,
    /// How many columns and rows it covers. 0 is one.
    pub cols: u32,
    pub rows: u32,
}

pub struct NoScript;
impl Script for NoScript {
    fn eval(&mut self, _: &str, _: &Data) -> Result<Cell, String> {
        Err("no script engine".into())
    }
    fn draw(&mut self, _: &str, _: f32, _: f32, _: &Data) -> Result<(Vec<Mark>, Option<f32>), String> {
        Err("no script engine".into())
    }
    fn table(&mut self, _: &str, _: &str, _: &Data) -> Result<crate::data::Table, String> {
        Err("no script engine".into())
    }
    fn cell(&mut self, _: &str, _: &str, _: &crate::data::Table, _: usize, _: &Data) -> Result<CellStyle, String> {
        Err("no script engine".into())
    }
}

/// Categorical colors, in the order they are assigned. Checked for color blindness.
pub const SERIES: [u32; 8] = [
    0x257de0ff, 0xf47230ff, 0x00b894ff, 0xf2a600ff, 0xee7facff, 0x008a17ff, 0x6a4ce2ff, 0xec4647ff,
];
thread_local!(static DARK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
thread_local!(static PAPER: std::cell::Cell<u32> = const { std::cell::Cell::new(0xffffffff) });
/// What charts and tables are drawn with follows the color of the page: light on a dark one.
pub(crate) fn begin(page: Color) { let c = page.0; let (r, g, b) = (c >> 24, c >> 16 & 255, c >> 8 & 255); PAPER.set(if page.visible() { c | 255 } else { 0xffffffff }); DARK.set(page.visible() && r * 299 + g * 587 + b * 114 < 110_000); }
fn on(light: u32, dark: u32) -> u32 { if DARK.get() { dark } else { light } }
/// The page itself, between things that touch, and what the reader's controls are filled with.
pub(crate) fn paper() -> u32 { PAPER.get() }
fn field() -> u32 { on(0xffffffff, 0x1e2736ff) }
pub(crate) fn pen() -> u32 { on(0x191919ff, 0xeef1f6ff) }
pub(crate) fn pen2() -> u32 { on(0x666666ff, 0xa9b2c0ff) }
pub(crate) fn faint() -> u32 { on(0xe4e3deff, 0x343c4aff) }
pub(crate) fn axes() -> u32 { on(0xb9b8b1ff, 0x5b6577ff) }
pub(crate) const SANS: Face = Face { font: 0, bold: false, italic: false };
pub(crate) const BOLD: Face = Face { font: 0, bold: true, italic: false };

pub(crate) fn label(x: f32, y: f32, s: impl Into<Rc<str>>, size: f32, face: Face, color: u32, align: u8) -> Mark {
    Prim::Text { x, y, s: s.into(), size, face, color: Color(color), align }.into()
}
pub(crate) fn bar(x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) -> Mark {
    Prim::Rect { x, y, w, h, r, ink: Ink::fill(c) }.into()
}
pub(crate) fn dim(c: u32, on: bool) -> u32 {
    if on { c } else { c & 0xFFFF_FF00 | 0x48 }
}

/// What drawing a node may need.
pub struct Env<'a> {
    pub data: &'a Data,
    pub script: &'a mut dyn Script,
    pub assets: &'a mut Vec<Rc<str>>,
    pub components: &'a [Rc<Component>],
    /// How many components deep we are.
    pub depth: u32,
}

/// Recompute a node's derived parts. Text boxes also take the height of their text.
/// Words in charts, tables and drawings whose font lacks a letter, in pieces
/// of fonts that have it. Wrapped text comes in such pieces already.
pub(crate) fn lettered(marks: Vec<Mark>) -> Vec<Mark> {
    if !marks.iter().any(|m| matches!(&m.prim, Prim::Text { s, face, .. } if !s.is_ascii() && (crate::bidi::any(s) || crate::fonts::split(s, *face).is_some()))) { return marks; }
    marks.into_iter().map(|mut m| {
        // The signs at its ends stand on the right side of such words too.
        if let Prim::Text { s, .. } = &mut m.prim { if crate::bidi::any(s) && !s.contains(crate::bidi::RTL) && crate::bidi::right(s.chars()) { *s = format!("{}{s}{}", crate::bidi::RTL, crate::bidi::END).into(); } }
        m
    }).flat_map(|m| match &m.prim {
        Prim::Text { x, y, s, size, face, color, align } => match crate::fonts::split(s, *face) {
            Some(parts) => {
                let all: f32 = parts.iter().map(|(s, f)| f.width(s, *size)).sum();
                let mut at = x - all * *align as f32 / 2.0;
                parts.into_iter().map(|(s, face)| { let x = at; at += face.width(&s, *size); Mark { prim: Prim::Text { x, y: *y, s: s.into(), size: *size, face, color: *color, align: 0 }, ..m.clone() } }).collect()
            }
            None => vec![m],
        },
        _ => vec![m],
    }).collect()
}
pub fn build(n: &mut Node, env: &mut Env) {
    for (k, e) in n.bind.clone().iter() {
        // A link that can't be followed leaves the last good value.
        if let Ok(v) = env.script.eval(e, env.data) {
            let _ = crate::props::patch(n, &crate::json::Json::Obj(vec![(k.clone(), v.to_json())]), env.assets);
        }
    }
    let data = env.data;
    let script = &mut *env.script;
    n.shown = n.show.is_empty()
        || match script.eval(&n.show, data) {
            Ok(Cell::Bool(b)) => b,
            Ok(Cell::Str(s)) => !s.is_empty(),
            Ok(_) => true,
            // A broken condition must not make things vanish.
            Err(_) => true,
        };
    n.shown &= n.on == 0 || (n.on == 2) == data.paper;
    n.href = if n.link.contains("{{") {
        let l = expand(&n.link, data, script, false);
        if crate::props::safe_link(&l) { l.into() } else { "".into() }
    } else {
        n.link.clone()
    };
    let ink = Ink { fill: n.fill, stroke: n.stroke, width: n.stroke_w, dash: n.dash };
    let (w, h) = (n.w, n.h);
    let mut marks: Vec<Mark> = match &n.kind {
        Kind::Rect { radius } => vec![Prim::Rect { x: 0.0, y: 0.0, w, h, r: *radius, ink }.into()],
        Kind::Ellipse => vec![Prim::Ellipse { x: 0.0, y: 0.0, w, h, ink }.into()],
        Kind::Path { pts, closed } => {
            let pts = pts.iter().map(|p| [p[0] * w, p[1] * h]).collect();
            vec![Prim::Path { pts, closed: *closed, ink }.into()]
        }
        Kind::Image { asset } => vec![Prim::Image { x: 0.0, y: 0.0, w, h, asset: *asset }.into()],
        Kind::Text(t) if t.md => {
            let (m, height) = rich(&expand(&t.text, data, script, false), t, n.fill, w, &data.lang().code);
            n.h = height;
            m
        }
        Kind::Text(t) => {
            let s = expand(&t.text, data, script, false);
            let lines = wrap(&s, t.face, t.size, w, &data.lang().code);
            let lh = t.size * t.leading;
            n.h = lh * lines.len() as f32;
            let base = t.face.baseline_in(t.size, t.leading);
            let align = if t.align > 2 { 0 } else { t.align };
            // One that is read from the right begins there.
            let own = crate::bidi::from_right(&data.lang().code);
            let align = if align == 0 && (own || crate::bidi::any(&s) && crate::bidi::right(s.chars())) { 2 } else { align };
            let x = [0.0, w / 2.0, w][align as usize];
            lines
                .iter()
                .enumerate()
                .filter(|(_, l)| !l.is_empty())
                .map(|(i, l)| {
                    let y = i as f32 * lh + base;
                    Prim::Text { x, y, s: if own { format!("{}{}{}", crate::bidi::RTL, crate::font::hyphens(l), crate::bidi::END).into() } else { crate::font::hyphens(l).into() }, size: t.size, face: t.face, color: n.fill, align }.into()
                })
                .collect()
        }
        Kind::Chart(c) => match chart(&worded(c, data, script), w, h, data) {
            Ok(m) => m,
            Err(e) => notice(&e, w, h),
        },
        Kind::Table(t) => match table(t, w, h, data, script, 0) {
            // Say so when rows don't fit. Only the first ones can be seen here.
            Ok((_, Some(_))) if !t.clip && h > t.row() * 3.0 => match crate::grid::part(t, w, h - t.row(), data, script, 0) {
                Ok((mut m, Some(next), tall)) => {
                    let left = data.table(&t.data).map_or(0, |d| data.rows(d, "").len()) - next;
                    let at = tall + t.row() * 0.5 + t.size * 0.35;
                    m.push(label(t.size * 0.7, at, { let l = data.lang(); l.words.more.replace("{}", &l.number(left as f64)) }, t.size, SANS, pen2(), 0));
                    m
                }
                Ok((m, ..)) => m,
                Err(e) => notice(&e, w, h),
            },
            Ok((m, _)) => m,
            Err(e) => notice(&e, w, h),
        },
        Kind::Custom { code } if code.is_empty() && n.extra.is_some() => notice("This version of Lilavati can't show this. It stays in the file.", w, h),
        Kind::Custom { code } => match script.draw(code, w, h, data) {
            Ok((m, tall)) => {
                if let (Some(t), true) = (tall, sizes_itself(code)) {
                    n.h = t.clamp(4.0, 50_000.0);
                }
                m
            }
            Err(e) => notice(&e, w, h),
        },
        Kind::Input(i) if i.label.contains("{{") => control(&Input { label: expand(&i.label, data, script, false), ..i.clone() }, w, h, data),
        Kind::Input(i) => control(i, w, h, data),
        Kind::Html(t) if Charts::spec(&t.html).is_some() => {
            let (h, spec) = Charts::spec(&t.html).unwrap();
            let got = data.charts.borrow_mut().get(spec, w, h);
            let chart: Rc<str> = spec.into();
            if let Kind::Html(t) = &mut n.kind {
                (t.chart, t.run, t.paging) = (chart, "".into(), Default::default());
            }
            n.h = h;
            let mut m = vec![];
            match got {
                Some(Ok(svg)) => m = still(&svg, w, n.fill, None, env.assets).art.clone(),
                Some(Err(e)) => note(&format!("echarts: {e}"), 0.0, 0.0, w, h, "", &mut m),
                // Nobody here can draw it, or not yet.
                None => note("Chart: open the web page to see it", 0.0, 0.0, w, h, "", &mut m),
            }
            m
        }
        Kind::Html(t) => {
            let src = if data.paper && !t.paper.is_empty() { &t.paper } else { &t.html };
            let html = expand(src, data, script, true);
            let shot = data.shots.iter().find(|s| s.0 == n.id && data.paper && t.paper.is_empty());
            let s = still(&html, w, n.fill, data.paper.then(|| data.lang()), env.assets);
            let fit = t.live == 3;
            let live = t.live == 1 || fit || t.live == 0 && s.foreign;
            if let Kind::Html(t) = &mut n.kind {
                t.paging = s.paging.clone();
                t.run = if live && !data.paper { (*html).into() } else { "".into() };
            }
            // Until a browser has told, the still version is a fair guess.
            if fit && !(data.paper && shot.is_none()) {
                n.h = data.tall.of(n.id, &html, w).unwrap_or(s.height.max(40.0)).min(50_000.0);
            }
            let h = n.h;
            match shot {
                Some((_, _, svg)) if !svg.is_empty() && !still(svg, w, n.fill, None, env.assets).foreign => still(svg, w, n.fill, None, env.assets).art.clone(),
                Some((_, p, _)) => vec![Prim::Image { x: 0.0, y: 0.0, w, h, asset: asset(env.assets, p) }.into()],
                // Nothing here can be drawn without a browser, so at least say what it is.
                None if live && data.paper && s.art.is_empty() => {
                    let mut m = vec![];
                    n.h = h.min(140.0);
                    let name = if n.name.is_empty() { "This part".into() } else { n.name.to_string() };
                    note(&format!("{name}: see the web version"), 0.0, 0.0, w, n.h, "", &mut m);
                    m
                }
                None => {
                    // A frame keeps the size it was given. Drawn content decides its own.
                    if !live || data.paper {
                        n.h = s.height;
                    }
                    match &n.kind {
                        Kind::Html(t) if t.cut != [0.0; 2] => {
                            let end = if t.cut[1] > 0.0 { t.cut[1].min(n.h) } else { n.h };
                            let top = t.cut[0];
                            let some = |a: f32, b: f32| crate::flow::split(&crate::flow::split(&s.art, b).0, a).1;
                            let mut m = some(top, end);
                            let head = t.paging.head(top);
                            let extra = head.map_or(0.0, |h| h[2]);
                            crate::markup::shift(&mut m, 0.0, extra - top);
                            if let Some(h) = head {
                                let mut again = some(h[0], h[0] + h[2]);
                                crate::markup::shift(&mut again, 0.0, -h[0]);
                                again.extend(m);
                                m = again;
                            }
                            n.h = (end - top).max(0.0) + extra;
                            m
                        }
                        _ => s.art.clone(),
                    }
                }
            }
        }
        Kind::Video { src, poster, title } => film(src, &expand(title, data, script, false), Some(*poster), w, h, data.paper.then(|| data.lang()), env.assets),
        Kind::Component(c) if !c.each.is_empty() => match repeat(c, w, f32::MAX, env, 0) {
            Ok((m, height, _)) => {
                n.h = height;
                m
            }
            Err(e) => notice(&e, w, h),
        },
        Kind::Component(c) => match find_component(c, env) {
            Ok(comp) => {
                let own = narrowed(&c.only, &c.props, env.data);
                if narrow(&comp, w) {
                    n.h = 0.0;
                }
                let (m, tall) = instance(&comp, &c.props, w, h, &mut Env { data: own.as_ref().unwrap_or(env.data), script: &mut *env.script, assets: &mut *env.assets, components: env.components, depth: env.depth });
                if n.h == 0.0 {
                    n.h = tall;
                }
                m
            }
            Err(e) => notice(&e, w, h),
        },
    };
    if let Kind::Text(Text { cut: [top, end], .. }) = n.kind {
        if top > 0.0 || end > 0.0 {
            let end = if end > 0.0 { end.min(n.h) } else { n.h };
            marks = crate::flow::split(&crate::flow::split(&marks, end).0, top).1;
            crate::markup::shift(&mut marks, 0.0, -top);
            n.h = (end - top).max(0.0);
        }
    }
    if matches!(n.kind, Kind::Input(_) | Kind::Table(_)) {
        tint(&mut marks, n.fill);
    }
    if n.shadow > 0.0 && !matches!(n.kind, Kind::Text(_) | Kind::Path { .. }) {
        marks.splice(0..0, shadow(n));
    }
    n.art = lettered(marks).into();
}

/// Inputs and tables are drawn in the usual blue. Give them the element's own color.
pub(crate) fn tint(marks: &mut [Mark], to: Color) {
    if !to.visible() {
        return;
    }
    let own = |c: &mut Color| {
        if c.0 & 0xFFFF_FF00 == SERIES[0] & 0xFFFF_FF00 {
            c.0 = to.0 & 0xFFFF_FF00 | c.0 & 255;
        }
    };
    for m in marks {
        if let Prim::Rect { ink, .. } | Prim::Ellipse { ink, .. } | Prim::Path { ink, .. } = &mut m.prim {
            own(&mut ink.fill);
            own(&mut ink.stroke);
        }
    }
}

/// Stacked faint shapes stand in for a blur, so PDFs show it too.
fn shadow(n: &Node) -> Vec<Mark> {
    let r = match n.kind {
        Kind::Rect { radius } => radius,
        Kind::Ellipse => n.w.min(n.h) / 2.0,
        _ => 0.0,
    };
    const LAYERS: usize = 8;
    (0..LAYERS)
        .map(|i| {
            let d = n.shadow * (1.0 - 2.0 * i as f32 / LAYERS as f32) * 0.75;
            let (x, y, w, h) = (-d, n.shadow * 0.35 - d, (n.w + 2.0 * d).max(0.0), (n.h + 2.0 * d).max(0.0));
            let ink = Ink::fill(0x10182807);
            if matches!(n.kind, Kind::Ellipse) { Prim::Ellipse { x, y, w, h, ink }.into() } else { Prim::Rect { x, y, w, h, r: (r + d).max(0.0), ink }.into() }
        })
        .collect()
}

fn find_component(c: &Instance, env: &Env) -> Result<Rc<Component>, String> {
    if env.depth >= 4 {
        return Err("Components are nested too deeply".into());
    }
    env.components.iter().find(|x| x.name == c.name).cloned().ok_or_else(|| format!("No component \"{}\"", c.name))
}

/// Draw a component for each row from `from` on, as far as `room` allows.
/// Returns the marks, their height and the row to continue at, if any.
pub fn repeat(c: &Instance, w: f32, room: f32, env: &mut Env, from: usize) -> Result<(Vec<Mark>, f32, Option<usize>), String> {
    let comp = find_component(c, env)?;
    let t = env.script.table("each", &format!("return {}", c.each), env.data)?;
    let cols = c.columns as usize;
    let cw = ((w - c.gap * (cols - 1) as f32) / cols as f32).max(1.0);
    let mut out = vec![];
    let (mut at, mut y) = (from, 0.0);
    while at < t.len {
        let line: Vec<(Vec<Node>, f32)> = (at..t.len.min(at + cols))
            .map(|r| {
                let mut props = c.props.clone();
                for (name, col) in t.cols.iter().zip(&t.columns) {
                    props.retain(|(k, _)| **k != **name);
                    props.push((name.as_str().into(), col.get(r)));
                }
                // Which copy this is, unless the row says something else by that name.
                if !props.iter().any(|(k, _)| &**k == "index") {
                    props.push(("index".into(), Cell::Num(r as f64 + 1.0)));
                }
                let own = narrowed(&c.only, &props, env.data);
                lay(&comp, &props, cw, comp.h, &mut Env { data: own.as_ref().unwrap_or(env.data), script: &mut *env.script, assets: &mut *env.assets, components: env.components, depth: env.depth })
            })
            .collect();
        let tall = line.iter().map(|l| l.1).fold(0.0, f32::max);
        if at > from && y + tall > room {
            break;
        }
        at += line.len();
        for (k, (mut nodes, h)) in line.into_iter().enumerate() {
            stretch(&mut nodes, comp.h, h, tall, env);
            emit(&nodes, [k as f32 * (cw + c.gap), y], &mut out);
        }
        y += tall + c.gap;
        if out.len() > 200_000 {
            return Err("this repeats too often to draw".into());
        }
    }
    Ok((out, (y - c.gap).max(0.0), (at < t.len).then_some(at)))
}

/// The data as one copy sees it: only rows where column `only` has its value.
fn narrowed(only: &str, props: &[(Rc<str>, Cell)], data: &Data) -> Option<Data> {
    let v = &props.iter().find(|(k, _)| **k == *only)?.1;
    let mut d = data.clone();
    d.filters.retain(|(c, _)| c != only);
    d.filters.push((only.into(), v.clone()));
    // Scripts keep what they read until the number changes, so give each value its own.
    d.rev = v.to_string().bytes().chain(only.bytes()).fold(data.rev ^ 0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)) | 1 << 63;
    Some(d)
}

fn instance(comp: &Component, props: &[(Rc<str>, Cell)], w: f32, h: f32, env: &mut Env) -> (Vec<Mark>, f32) {
    let mut out = vec![];
    let (nodes, tall) = lay(comp, props, w, h, env);
    emit(&nodes, [0.0, 0.0], &mut out);
    (out, tall)
}

/// Whether a component made for a page is shown on a phone, where its parts go
/// below each other.
fn narrow(comp: &Component, w: f32) -> bool {
    comp.w > 420.0 && w < 420.0 && w < comp.w * 0.62
}

/// The parts of one copy, built with its values, and the height they need.
fn lay(comp: &Component, props: &[(Rc<str>, Cell)], w: f32, h: f32, env: &mut Env) -> (Vec<Node>, f32) {
    // The component's own values first, then whatever this copy brings.
    let mut all: Vec<(Rc<str>, Cell)> = comp.settings.iter().map(|s| (s.name.clone(), s.value.clone())).collect();
    for (k, v) in props {
        match all.iter_mut().find(|(n, _)| n == k) {
            Some(slot) => slot.1 = v.clone(),
            None => all.push((k.clone(), v.clone())),
        }
    }
    let data = Data { props: all, ..env.data.clone() };
    let mut env = Env { data: &data, script: &mut *env.script, assets: &mut *env.assets, components: env.components, depth: env.depth + 1 };
    if narrow(comp, w) {
        let mut nodes = comp.nodes.clone();
        nodes.iter_mut().for_each(|n| build(n, &mut env));
        return crate::reflow::stack(&nodes, [comp.w, comp.h], w, &mut |n| build(n, &mut env));
    }
    let (sx, sy) = (w / comp.w.max(1.0), h / comp.h.max(1.0));
    let nodes: Vec<Node> = comp
        .nodes
        .iter()
        .map(|child| {
            let mut n = child.clone();
            n.x *= sx;
            n.y *= sy;
            n.w *= sx;
            n.h *= sy;
            build(&mut n, &mut env);
            n
        })
        .collect();
    let (mut nodes, tall) = crate::flow::grow(nodes, h, &mut env);
    stretch(&mut nodes, h, h, tall, &mut env);
    (nodes, tall)
}

/// Backgrounds and side bars reach to the bottom of a copy that got taller.
fn stretch(nodes: &mut [Node], made: f32, from: f32, to: f32, env: &mut Env) {
    if to > from + 0.5 {
        for n in nodes.iter_mut().filter(|n| crate::reflow::holds(n) && !matches!(n.kind, Kind::Image { .. }) && n.y + n.h >= from.min(made) - 1.0 && n.h >= made * 0.9) {
            n.h = to - n.y;
            // Its colors are settled by now, and its links may need the row.
            let binds = std::mem::take(&mut n.bind);
            build(n, env);
            n.bind = binds;
        }
    }
}

fn emit(nodes: &[Node], at: [f32; 2], out: &mut Vec<Mark>) {
    for n in nodes.iter().filter(|n| n.shown) {
        let n = Node { x: n.x + at[0], y: n.y + at[1], ..n.clone() };
        let first = out.len();
        out.extend(n.art.iter().map(|m| place(m, &n)));
        if let (false, Some(m)) = (n.href.is_empty(), out.get_mut(first)) {
            let (text, pick) = m.tip.as_ref().map_or(("".into(), None), |t| (t.text.clone(), t.pick.clone()));
            m.tip = Some(Rc::new(Tip { text, pick, link: n.href.clone(), area: n.frame() }));
        }
    }
}

/// Move a mark from its node's box to where the node lies.
pub(crate) fn place(m: &Mark, n: &Node) -> Mark {
    let fade = |c: Color| Color(c.0 & 0xFFFF_FF00 | ((c.0 & 255) as f32 * n.opacity).round() as u32);
    let tint = |i: &Ink| Ink { fill: fade(i.fill), stroke: fade(i.stroke), ..*i };
    let (dx, dy) = (n.x, n.y);
    let path = |pts: Vec<[f32; 2]>, closed: bool, ink: &Ink| Prim::Path { pts: pts.into_iter().map(|p| n.to_world(p)).collect(), closed, ink: tint(ink) };
    let turned = n.rot != 0.0;
    let prim = match &m.prim {
        Prim::Rect { x, y, w, h, ink, .. } if turned => path(vec![[*x, *y], [x + w, *y], [x + w, y + h], [*x, y + h]], true, ink),
        Prim::Ellipse { x, y, w, h, ink } if turned => {
            let pts = (0..64).map(|i| (i as f32 / 64.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| [x + w / 2.0 * (1.0 + c), y + h / 2.0 * (1.0 + s)]).collect();
            path(pts, true, ink)
        }
        Prim::Rect { x, y, w, h, r, ink } => Prim::Rect { x: x + dx, y: y + dy, w: *w, h: *h, r: *r, ink: tint(ink) },
        Prim::Ellipse { x, y, w, h, ink } => Prim::Ellipse { x: x + dx, y: y + dy, w: *w, h: *h, ink: tint(ink) },
        Prim::Path { pts, closed, ink } => path(pts.to_vec(), *closed, ink),
        Prim::Text { x, y, s, size, face, color, align } => Prim::Text { x: x + dx, y: y + dy, s: s.clone(), size: *size, face: *face, color: fade(*color), align: *align },
        Prim::Turned { at, turn, s, size, face, color } => Prim::Turned { at: n.to_world(*at), turn: turn + n.rot.to_radians(), s: s.clone(), size: *size, face: *face, color: fade(*color) },
        Prim::Shade { pts, by } => Prim::Shade { pts: pts.iter().map(|p| n.to_world(*p)).collect(), by: Rc::new(by.moved(|p| n.to_world(p), n.opacity)) },
        Prim::Image { x, y, w, h, asset } => Prim::Image { x: x + dx, y: y + dy, w: *w, h: *h, asset: *asset },
    };
    let tip = m.tip.as_ref().map(|t| {
        let a = t.area;
        Rc::new(Tip { area: Rect { x0: a.x0 + dx, y0: a.y0 + dy, x1: a.x1 + dx, y1: a.y1 + dy }, ..(**t).clone() })
    });
    Mark { prim, tip }
}

fn notice(msg: &str, w: f32, h: f32) -> Vec<Mark> {
    let mut m = vec![Prim::Rect { x: 0.0, y: 0.0, w, h, r: 4.0, ink: Ink { fill: Color(0xf4f3efff), stroke: Color(axes()), width: 1.0, dash: 0.0 } }.into()];
    let lines = wrap(msg, SANS, 13.0, (w - 16.0).max(20.0), "en");
    for (i, l) in lines.iter().enumerate().take(((h - 8.0) / 17.0).max(1.0) as usize) {
        m.push(label(8.0, 20.0 + i as f32 * 17.0, *l, 13.0, SANS, pen2(), 0));
    }
    m
}


/// Round step so that about `n` of them span `range`.
/// Whether a drawing says how tall it came out, by ending with `return`.
pub fn sizes_itself(code: &str) -> bool {
    code.trim_end().lines().next_back().is_some_and(|l| l.trim_start().starts_with("return "))
}

/// Choices of a select, from its options or its data column.
pub fn choices(i: &Input, data: &Data) -> Vec<Cell> {
    if i.column.is_empty() {
        return i.options.iter().map(|o| Cell::Str(o.as_str().into())).collect();
    }
    let mut out: Vec<Cell> = vec![];
    for t in data.tables.iter() {
        if let Some(c) = t.col(&i.column) {
            for v in t.columns[c].distinct() {
                if out.len() < 500 && !out.contains(&v) {
                    out.push(v);
                }
            }
        }
    }
    out
}

fn control(i: &Input, w: f32, h: f32, data: &Data) -> Vec<Mark> {
    let fs = i.size;
    let val = data.input(&i.name).cloned().unwrap_or(Cell::Str("".into()));
    let frame = |y: f32, h: f32| -> Mark {
        Prim::Rect { x: 0.5, y, w: w - 1.0, h, r: 6.0, ink: Ink { fill: Color(field()), stroke: Color(axes()), width: 1.0, dash: 0.0 } }.into()
    };
    let mut m = vec![];
    if CONTROLS[i.ty as usize] == "toggle" {
        let (tw, th) = (fs * 2.2, fs * 1.25);
        let y = (h - th) / 2.0;
        let on = val == Cell::Bool(true);
        m.push(bar(0.0, y, tw, th, th / 2.0, if on { SERIES[0] } else { axes() }));
        let k = th - 4.0;
        let kx = if on { tw - k - 2.0 } else { 2.0 };
        m.push(Prim::Ellipse { x: kx, y: y + 2.0, w: k, h: k, ink: Ink::fill(0xFFFF_FFFF) }.into());
        m.push(label(tw + fs * 0.6, h / 2.0 + fs * 0.35, fit(&i.label, SANS, fs, w - tw - fs), fs, SANS, pen(), 0));
        return m;
    }
    let mut top = 0.0;
    if !i.label.is_empty() {
        // A slider shows its value at the end of the same line.
        let taken = if CONTROLS[i.ty as usize] == "slider" { SANS.width(&data.lang().number(val.num().unwrap_or(i.min as f64)), fs) + fs } else { 0.0 };
        m.push(label(0.0, SANS.baseline(fs), fit(&i.label, SANS, fs, (w - taken).max(fs * 2.0)), fs, SANS, pen2(), 0));
        top = fs * 1.6;
    }
    let bh = (h - top - 1.0).max(4.0);
    let mid = top + bh / 2.0;
    if CONTROLS[i.ty as usize] == "slider" {
        let v = val.num().unwrap_or(i.min as f64) as f32;
        let f = ((v - i.min) / (i.max - i.min).max(1e-6)).clamp(0.0, 1.0);
        let r = fs * 0.55;
        let x = r + f * (w - 2.0 * r);
        m.push(bar(0.0, mid - 2.0, w, 4.0, 2.0, faint()));
        m.push(bar(0.0, mid - 2.0, x, 4.0, 2.0, SERIES[0]));
        m.push(Prim::Ellipse { x: x - r, y: mid - r, w: 2.0 * r, h: 2.0 * r, ink: Ink { fill: Color(0xFFFF_FFFF), stroke: Color(SERIES[0]), width: 2.0, dash: 0.0 } }.into());
        if !i.label.is_empty() {
            m.push(label(w, SANS.baseline(fs), data.lang().number(v as f64), fs, SANS, pen(), 2));
        }
        return m;
    }
    m.push(frame(top, bh));
    let s = val.to_string();
    let select = CONTROLS[i.ty as usize] == "select";
    let shown = if s.is_empty() && select { data.lang().words.all.to_string() } else { s };
    m.push(label(fs * 0.7, mid + fs * 0.35, fit(&shown, SANS, fs, w - fs * 2.4), fs, SANS, pen(), 0));
    if select {
        let (x, r) = (w - fs * 1.1, fs * 0.28);
        m.push(Prim::Path { pts: [[x - r, mid - r * 0.5], [x, mid + r * 0.5], [x + r, mid - r * 0.5]].into(), closed: false, ink: Ink::line(pen2(), 1.5) }.into());
    }
    m
}

/// Tops of the lines in a text's marks, leaving out places where a cut would
/// strand a heading.
pub fn line_tops(art: &[Mark], any: bool) -> Vec<f32> {
    let mut lines: Vec<(f32, f32)> = vec![];
    for m in art {
        if let Prim::Text { y, size, .. } = &m.prim {
            match lines.last_mut() {
                Some(l) if (l.0 - y).abs() < 0.5 => l.1 = l.1.max(*size),
                _ => lines.push((*y, *size)),
            }
        }
    }
    // The size most lines have. A small note doesn't make the rest headings.
    let body = lines.iter().map(|l| l.1).max_by_key(|s| (lines.iter().filter(|l| l.1 == *s).count(), -(s * 100.0) as i64)).unwrap_or(0.0);
    let mut tops: Vec<f32> = lines.windows(2).filter(|w| any || w[0].1 <= body * 1.05).map(|w| w[1].0 - w[1].1).collect();
    // Columns side by side need a place where all of them can be cut.
    let solid: Vec<(f32, f32)> = art
        .iter()
        .filter_map(|m| match &m.prim {
            Prim::Text { y, size, .. } => Some((y - size * 0.75, y + size * 0.2)),
            Prim::Image { y, h, .. } | Prim::Ellipse { y, h, .. } => Some((*y, y + h)),
            _ => None,
        })
        .collect();
    tops.retain(|t| !solid.iter().any(|s| s.0 < t - 0.5 && s.1 > t + 0.5));
    tops.sort_by(f32::total_cmp);
    tops.dedup();
    tops
}
