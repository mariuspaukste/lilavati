//! Turns nodes into drawing primitives. The screen and the PDF writer draw
//! nothing but these, so every widget works in both.
use crate::data::{Cell, Data};
use crate::lang::Lang;
use crate::font::{fit, wrap, Face, LINE_HEIGHT};
use crate::model::*;
pub use crate::markup::qr;
use crate::markup::{film, note, still};
use crate::rich::{expand, rich};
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
    Image { x: f32, y: f32, w: f32, h: f32, asset: u32 },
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

#[derive(Default)]
pub struct CellStyle {
    pub text: Option<String>,
    pub color: Option<Color>,
    pub fill: Option<Color>,
    pub bold: bool,
    /// Fraction of the cell to fill with a bar.
    pub bar: Option<f32>,
}

pub struct NoScript;
impl Script for NoScript {
    fn eval(&mut self, _: &str, _: &Data) -> Result<Cell, String> {
        Err("no script engine".into())
    }
    fn draw(&mut self, _: &str, _: f32, _: f32, _: &Data) -> Result<(Vec<Mark>, Option<f32>), String> {
        Err("no script engine".into())
    }
    fn table(&mut self, _: &str, _: &str, _: &Data) -> Result<Table2, String> {
        Err("no script engine".into())
    }
    fn cell(&mut self, _: &str, _: &str, _: &Table2, _: usize, _: &Data) -> Result<CellStyle, String> {
        Err("no script engine".into())
    }
}

/// Categorical colors, in the order they are assigned. Checked for color blindness.
pub const SERIES: [u32; 8] = [
    0x257de0ff, 0xf47230ff, 0x00b894ff, 0xf2a600ff, 0xee7facff, 0x008a17ff, 0x6a4ce2ff, 0xec4647ff,
];
const OTHER: u32 = 0x9a9992ff;
const INK: u32 = 0x191919ff;
const INK2: u32 = 0x666666ff;
const GRID: u32 = 0xe4e3deff;
const AXIS: u32 = 0xb9b8b1ff;
const SANS: Face = Face { font: 0, bold: false, italic: false };
const BOLD: Face = Face { font: 0, bold: true, italic: false };

pub(crate) fn label(x: f32, y: f32, s: impl Into<Rc<str>>, size: f32, face: Face, color: u32, align: u8) -> Mark {
    Prim::Text { x, y, s: s.into(), size, face, color: Color(color), align }.into()
}
fn bar(x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) -> Mark {
    Prim::Rect { x, y, w, h, r, ink: Ink::fill(c) }.into()
}
fn dim(c: u32, on: bool) -> u32 {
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
            let (m, height) = rich(&expand(&t.text, data, script, false), t, n.fill, w);
            n.h = height;
            m
        }
        Kind::Text(t) => {
            let s = expand(&t.text, data, script, false);
            let lines = wrap(&s, t.face, t.size, w);
            let lh = t.size * t.leading;
            n.h = lh * lines.len() as f32;
            let base = t.face.baseline_in(t.size, t.leading);
            let x = [0.0, w / 2.0, w][t.align as usize];
            lines
                .iter()
                .enumerate()
                .filter(|(_, l)| !l.is_empty())
                .map(|(i, l)| {
                    let y = i as f32 * lh + base;
                    Prim::Text { x, y, s: (*l).into(), size: t.size, face: t.face, color: n.fill, align: t.align }.into()
                })
                .collect()
        }
        Kind::Chart(c) => match chart(&worded(c, data, script), w, h, data) {
            Ok(m) => m,
            Err(e) => notice(&e, w, h),
        },
        Kind::Table(t) => match table(t, w, h, data, script, 0) {
            // Say so when rows don't fit. Only the first ones can be seen here.
            Ok((_, Some(_))) if !t.clip && h > t.row() * 3.0 => match table(t, w, h - t.row(), data, script, 0) {
                Ok((mut m, Some(next))) => {
                    let left = data.table(&t.data).map_or(0, |d| data.rows(d, "").len()) - next;
                    let at = t.row() * ((h / t.row() + 0.01).floor() - 0.5) + t.size * 0.35;
                    m.push(label(t.size * 0.7, at, { let l = data.lang(); l.words.more.replace("{}", &l.number(left as f64)) }, t.size, SANS, INK2, 0));
                    m
                }
                Ok((m, None)) => m,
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
        Kind::Html(t) => {
            let src = if data.paper && !t.paper.is_empty() { &t.paper } else { &t.html };
            let html = expand(src, data, script, true);
            let shot = data.shots.iter().find(|s| s.0 == n.id && data.paper && t.paper.is_empty());
            let s = still(&html, w, n.fill, data.paper.then(|| data.lang()), env.assets);
            let fit = t.live == 3;
            let live = t.live == 1 || fit || t.live == 0 && s.foreign;
            if let Kind::Html(t) = &mut n.kind {
                t.run = if live && !data.paper { (*html).into() } else { "".into() };
            }
            // Until a browser has told, the still version is a fair guess.
            if fit && !(data.paper && shot.is_none()) {
                n.h = data.tall.of(n.id, &html, w).unwrap_or(s.height.max(40.0)).min(50_000.0);
            }
            let h = n.h;
            match shot {
                Some((_, p)) => vec![Prim::Image { x: 0.0, y: 0.0, w, h, asset: asset(env.assets, p) }.into()],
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
                    s.art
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
    if matches!(n.kind, Kind::Input(_) | Kind::Table(_)) {
        tint(&mut marks, n.fill);
    }
    if n.shadow > 0.0 && !matches!(n.kind, Kind::Text(_) | Kind::Path { .. }) {
        marks.splice(0..0, shadow(n));
    }
    n.art = marks.into();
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
        if let Prim::Rect { ink, .. } | Prim::Ellipse { ink, .. } = &mut m.prim {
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
        Prim::Image { x, y, w, h, asset } => Prim::Image { x: x + dx, y: y + dy, w: *w, h: *h, asset: *asset },
    };
    let tip = m.tip.as_ref().map(|t| {
        let a = t.area;
        Rc::new(Tip { area: Rect { x0: a.x0 + dx, y0: a.y0 + dy, x1: a.x1 + dx, y1: a.y1 + dy }, ..(**t).clone() })
    });
    Mark { prim, tip }
}

fn notice(msg: &str, w: f32, h: f32) -> Vec<Mark> {
    let mut m = vec![Prim::Rect { x: 0.0, y: 0.0, w, h, r: 4.0, ink: Ink { fill: Color(0xf4f3efff), stroke: Color(AXIS), width: 1.0, dash: 0.0 } }.into()];
    let lines = wrap(msg, SANS, 13.0, (w - 16.0).max(20.0));
    for (i, l) in lines.iter().enumerate().take(((h - 8.0) / 17.0).max(1.0) as usize) {
        m.push(label(8.0, 20.0 + i as f32 * 17.0, *l, 13.0, SANS, INK2, 0));
    }
    m
}


struct Agg {
    n: f64,
    sum: f64,
    min: f64,
    max: f64,
}
impl Agg {
    fn get(&self, how: u8) -> f64 {
        match (how, self.n > 0.0) {
            (2, _) => self.n,
            (_, false) => 0.0,
            (0, _) => self.sum,
            (1, _) => self.sum / self.n,
            (3, _) => self.min,
            _ => self.max,
        }
    }
}

type Groups = (Vec<Cell>, Vec<Vec<f64>>, Vec<String>);

fn group(c: &Chart, t: &Table2, data: &Data) -> Result<Groups, String> {
    let find = |n: &str| t.col(n).ok_or_else(|| format!("\"{}\" has no column \"{n}\". Columns: {}", t.name, t.cols.join(", ")));
    let xi = find(&c.x)?;
    let yi: Vec<usize> = c.y.iter().map(|y| find(y)).collect::<Result<_, _>>()?;
    let mut names: Vec<String> = c.y.iter().enumerate().map(|(i, y)| c.names.get(i).filter(|n| !n.is_empty()).unwrap_or(y).clone()).collect();
    let rows = data.rows(t, &c.x);
    // Which series each row belongs to, when a column splits them.
    let split = if c.by.is_empty() {
        None
    } else {
        let col = &t.columns[find(&c.by)?];
        // Taken from all rows, so filtering never changes their colors.
        let all = col.distinct();
        if all.len() > SERIES.len() {
            return Err(format!("\"{}\" has more than {} values, too many to tell apart.", c.by, SERIES.len()));
        }
        names = all.iter().map(Cell::to_string).collect();
        let (keys, which) = col.groups(&rows);
        let order: Vec<u32> = keys.iter().map(|k| all.iter().position(|a| a == k).unwrap_or(0) as u32).collect();
        Some(which.into_iter().map(|k| order[k as usize]).collect::<Vec<u32>>())
    };
    let (keys, which) = t.columns[xi].groups(&rows);
    let mut acc: Vec<Agg> = (0..keys.len() * names.len()).map(|_| Agg { n: 0.0, sum: 0.0, min: f64::MAX, max: f64::MIN }).collect();
    for (s, y) in yi.iter().enumerate().take(if split.is_some() { 1 } else { usize::MAX }) {
        let col = &t.columns[*y];
        for (i, r) in rows.iter().enumerate() {
            let r = *r as usize;
            let v = match col.num(r) {
                Some(v) => v,
                None if c.agg == 2 && col.get(r) != Cell::Str("".into()) => 0.0,
                None => continue,
            };
            let s = split.as_ref().map_or(s, |x| x[i] as usize);
            let a = &mut acc[which[i] as usize * names.len() + s];
            a.n += 1.0;
            a.sum += v;
            a.min = a.min.min(v);
            a.max = a.max.max(v);
        }
    }
    let mut rows: Vec<(Cell, Vec<f64>)> = keys.into_iter().zip(acc.chunks(names.len().max(1)).map(|r| r.iter().map(|a| a.get(c.agg)).collect())).collect();
    let l = data.lang();
    let order = |a: &Cell, b: &Cell| match (a, b) {
        (Cell::Num(a), Cell::Num(b)) => a.total_cmp(b),
        (a, b) => l.order(&a.to_string(), &b.to_string()),
    };
    match c.sort {
        1 => rows.sort_by(|a, b| b.1.iter().sum::<f64>().total_cmp(&a.1.iter().sum())),
        2 => rows.sort_by(|a, b| order(&a.0, &b.0)),
        _ => {}
    }
    if c.limit > 0 {
        rows.truncate(c.limit as usize);
    }
    let (keys, vals) = rows.into_iter().unzip();
    Ok((keys, vals, names))
}
use crate::data::Table as Table2;

/// Round step so that about `n` of them span `range`.
/// Whether a drawing says how tall it came out, by ending with `return`.
pub fn sizes_itself(code: &str) -> bool {
    code.trim_end().lines().next_back().is_some_and(|l| l.trim_start().starts_with("return "))
}

/// A row of colored names, on as many lines as it takes. Returns its bottom.
fn legend(m: &mut Vec<Mark>, c: &Chart, names: &[impl AsRef<str>], mut top: f32, w: f32, r: f32) -> f32 {
    let (fs, lh) = (c.size, c.size * LINE_HEIGHT);
    let mut x = 0.0;
    for (s, name) in names.iter().enumerate() {
        let name = fit(name.as_ref(), SANS, fs, (w - fs * 1.2).max(fs * 2.0));
        let nw = SANS.width(&name, fs);
        if x > 0.0 && x + nw + fs * 1.2 > w {
            x = 0.0;
            top += lh;
        }
        m.push(bar(x, top + lh / 2.0 - fs * 0.4, fs * 0.8, fs * 0.8, r, c.color(s)));
        m.push(label(x + fs * 1.2, top + SANS.baseline(fs), name, fs, SANS, INK2, 0));
        x += nw + fs * 2.4;
    }
    top + lh + fs * 0.5
}

fn step(range: f64, n: f64) -> f64 {
    let raw = (range / n).max(1e-12);
    let mag = 10f64.powf(raw.log10().floor());
    let f = raw / mag;
    mag * if f <= 1.0 { 1.0 } else if f <= 2.0 { 2.0 } else if f <= 5.0 { 5.0 } else { 10.0 }
}

/// A chart with the expressions in its title, unit and names worked out.
fn worded<'a>(c: &'a Chart, data: &Data, script: &mut dyn Script) -> std::borrow::Cow<'a, Chart> {
    use std::borrow::Cow;
    if ![&c.title, &c.unit].into_iter().chain(c.names.iter()).any(|s| s.contains("{{")) {
        return Cow::Borrowed(c);
    }
    let mut say = |s: &String| expand(s, data, script, false);
    Cow::Owned(Chart { title: say(&c.title), unit: say(&c.unit), names: c.names.iter().map(&mut say).collect(), ..c.clone() })
}

fn chart(c: &Chart, w: f32, h: f32, data: &Data) -> Result<Vec<Mark>, String> {
    if data.tables.is_empty() {
        return Err("No data yet. Add a table, then pick its columns here.".into());
    }
    let t = data.table(&c.data).ok_or_else(|| {
        format!("No table \"{}\". Tables: {}", c.data, data.tables.iter().map(|t| &*t.name).collect::<Vec<_>>().join(", "))
    })?;
    if c.y.is_empty() {
        return Err("Pick at least one value column.".into());
    }
    if !t.error.is_empty() {
        return Err(format!("{}: {}", t.name, t.error));
    }
    if CHARTS[c.ty as usize] == "scatter" {
        return scatter(c, t, w, h, data);
    }
    if c.y.len() > SERIES.len() {
        return Err(format!("A chart shows at most {} value columns.", SERIES.len()));
    }
    let l = data.lang();
    let (keys, vals, series) = group(c, t, data)?;
    let (fs, lh) = (c.size, c.size * LINE_HEIGHT);
    let mut m: Vec<Mark> = vec![];
    let mut top = 0.0;
    if !c.title.is_empty() {
        m.push(label(0.0, BOLD.baseline(fs * 1.2), fit(&c.title, BOLD, fs * 1.2, w), fs * 1.2, BOLD, INK, 0));
        top = lh * 1.2 + fs * 0.6;
    }
    if keys.is_empty() {
        m.push(label(0.0, top + fs, l.words.none.as_str(), fs, SANS, INK2, 0));
        return Ok(m);
    }
    let picked = data.filter(&c.x);
    let on = |k: usize| picked.is_none_or(|p| *p == keys[k]);
    let tip = |k: usize, s: usize, area: Rect| {
        let head = if series.len() > 1 { format!("{} · {}", keys[k].show(&l), series[s]) } else { keys[k].show(&l) };
        Some(Rc::new(Tip {
            text: format!("{head}: {}{}", l.number(vals[k][s]), c.unit).into(),
            pick: Some((c.x.as_str().into(), keys[k].clone())),
            link: "".into(),
            area,
        }))
    };

    if CHARTS[c.ty as usize] == "pie" {
        pie(&mut m, &l, c, top, w, h, &keys, &vals, &on, &tip);
        return Ok(m);
    }

    if series.len() > 1 {
        top = legend(&mut m, c, &series, top, w, 2.0);
    }

    if CHARTS[c.ty as usize] == "radar" {
        radar(&mut m, &l, c, top, w, h, &keys, &vals, &on, &tip);
        return Ok(m);
    }

    let stacked = CHARTS[c.ty as usize] == "stacked";
    let goal = c.goal.map(|g| g as f64);
    if let Some(g) = goal {
        // The line is named above the chart, where no bar can be in the way.
        let s = format!("{} {}{}", l.words.goal, l.number(g), c.unit);
        let need = SANS.width(&s, fs) + fs * 2.0;
        let after = m.last().and_then(|m| if let Prim::Text { x, y, s, size, face, .. } = &m.prim { Some((x + face.width(s, *size), *y)) } else { None });
        let y = match after.filter(|(x, _)| x + fs + need <= w) {
            Some((_, y)) => y,
            None => {
                let y = top + SANS.baseline(fs);
                top += lh + fs * 0.5;
                y
            }
        };
        let x = (w - need).max(0.0);
        for i in 0..2 {
            let at = x + i as f32 * fs * 0.85;
            m.push(Prim::Path { pts: [[at, y - fs * 0.35], [at + fs * 0.55, y - fs * 0.35]].into(), closed: false, ink: Ink::line(INK2, 1.5) }.into());
        }
        m.push(label(w, y, s, fs, SANS, INK2, 2));
    }
    let (mut lo, mut hi) = (goal.unwrap_or(0.0).min(0.0), goal.unwrap_or(0.0).max(c.top.unwrap_or(0.0) as f64).max(0.0));
    for row in &vals {
        if stacked {
            lo = lo.min(row.iter().filter(|v| **v < 0.0).sum());
            hi = hi.max(row.iter().filter(|v| **v > 0.0).sum());
        } else {
            lo = row.iter().copied().fold(lo, f64::min);
            hi = row.iter().copied().fold(hi, f64::max);
        }
    }
    // Nothing but zeros still gets an axis with sensible numbers.
    if hi - lo < 1e-9 {
        hi = lo + 1.0;
    }
    // Only short units fit beside every tick; the hover text has them all.
    let unit = if c.unit.chars().count() <= 2 { &*c.unit } else { "" };
    let horizontal = CHARTS[c.ty as usize] == "hbar";
    let span = if horizontal { w } else { h - top } as f64;
    let st = step((hi - lo).max(1e-9), (span / (fs as f64 * if horizontal { 6.0 } else { 4.0 })).clamp(2.0, 8.0));
    let (lo, hi) = ((lo / st).floor() * st, ((hi / st).ceil() * st).max(st));
    let ticks: Vec<f64> = (0..=((hi - lo) / st).round() as usize).map(|i| lo + i as f64 * st).collect();
    let n = keys.len() as f32;
    let ns = series.len() as f32;

    if horizontal {
        let names: Vec<String> = keys.iter().map(|k| fit(&k.show(&l), SANS, fs, w * 0.35)).collect();
        let left = names.iter().map(|s| SANS.width(s, fs)).fold(0.0, f32::max) + fs * 0.7;
        let (pw, ph) = ((w - left - fs * 1.5).max(1.0), (h - top - lh).max(1.0));
        let px = |v: f64| left + ((v - lo) / (hi - lo)) as f32 * pw;
        for v in &ticks {
            let x = px(*v);
            m.push(Prim::Path { pts: [[x, top], [x, top + ph]].into(), closed: false, ink: Ink::line(if *v == 0.0 { AXIS } else { GRID }, 1.0) }.into());
            m.push(label(x, top + ph + SANS.baseline(fs), tick(&l, *v, st) + unit, fs, SANS, INK2, 1));
        }
        let band = ph / n;
        let bh = ((band * 0.72) / ns).min(24.0);
        let every = (lh / band).ceil().max(1.0) as usize;
        for k in 0..keys.len() {
            let mid = top + band * (k as f32 + 0.5);
            if k % every == 0 {
                m.push(label(left - fs * 0.6, mid + fs * 0.35, &*names[k], fs, SANS, INK2, 2));
            }
            for s in 0..series.len() {
                let (a, b) = (px(vals[k][s].min(0.0)), px(vals[k][s].max(0.0)));
                let y = mid - bh * ns / 2.0 + s as f32 * bh;
                let g = if ns > 1.0 { 1.0 } else { 0.0 };
                let mut b1 = bar(a, y + g, b - a, (bh - 2.0 * g).max(1.0), 0.0, dim(c.color(s), on(k)));
                b1.tip = tip(k, s, Rect { x0: left, y0: y, x1: w, y1: y + bh });
                m.push(b1);
            }
        }
        if let Some(g) = goal {
            goal_line(&mut m, [px(g), top], [px(g), top + ph]);
        }
        return Ok(m);
    }

    let left = ticks.iter().map(|v| SANS.width(&(tick(&l, *v, st) + unit), fs)).fold(0.0, f32::max) + fs * 0.7;
    let (pw, ph) = ((w - left).max(1.0), (h - top - lh - fs * 0.4).max(1.0));
    let py = |v: f64| top + ph - ((v - lo) / (hi - lo)) as f32 * ph;
    for v in &ticks {
        let y = py(*v);
        m.push(Prim::Path { pts: [[left, y], [w, y]].into(), closed: false, ink: Ink::line(if *v == 0.0 { AXIS } else { GRID }, 1.0) }.into());
        m.push(label(left - fs * 0.6, y + fs * 0.35, tick(&l, *v, st) + unit, fs, SANS, INK2, 2));
    }
    let band = pw / n;
    let names: Vec<String> = keys.iter().map(|k| k.show(&l)).collect();
    let widest = names.iter().map(|s| SANS.width(s, fs)).fold(0.0, f32::max);
    // Skip labels rather than overlap them.
    let every = ((widest.min(w * 0.25) + fs * 0.6) / band).ceil().max(1.0) as usize;
    let room = band * every as f32 - fs * 0.4;
    for (k, s) in names.iter().enumerate().step_by(every) {
        m.push(label(left + band * (k as f32 + 0.5), top + ph + fs * 0.4 + SANS.baseline(fs), fit(s, SANS, fs, room), fs, SANS, INK2, 1));
    }
    let line = |m: &mut Vec<Mark>| {
        if let Some(g) = goal {
            goal_line(m, [left, py(g)], [w, py(g)]);
        }
    };
    if stacked {
        let bw = (band * 0.72).min(24.0);
        for k in 0..keys.len() {
            let (mut up, mut down) = (0.0, 0.0);
            for s in 0..series.len() {
                let v = vals[k][s];
                if v == 0.0 {
                    continue;
                }
                let from = if v > 0.0 { &mut up } else { &mut down };
                let (a, b) = (py((*from + v).max(*from)), py((*from + v).min(*from)));
                *from += v;
                let x = left + band * (k as f32 + 0.5) - bw / 2.0;
                let g = if b - a > 4.0 { 1.0 } else { 0.0 };
                let mut b1 = bar(x, a + g, bw, b - a - g, 0.0, dim(c.color(s), on(k)));
                b1.tip = tip(k, s, Rect { x0: x - 4.0, y0: a, x1: x + bw + 4.0, y1: b });
                m.push(b1);
            }
        }
        line(&mut m);
        return Ok(m);
    }
    if CHARTS[c.ty as usize] == "bar" {
        let bw = (band * 0.72 / ns).min(24.0);
        for k in 0..keys.len() {
            let mid = left + band * (k as f32 + 0.5);
            for s in 0..series.len() {
                let (a, b) = (py(vals[k][s].max(0.0)), py(vals[k][s].min(0.0)));
                let x = mid - bw * ns / 2.0 + s as f32 * bw;
                let g = if ns > 1.0 && bw > 4.0 { 1.0 } else { 0.0 };
                let mut b1 = bar(x + g, a, bw - 2.0 * g, b - a, 0.0, dim(c.color(s), on(k)));
                b1.tip = tip(k, s, Rect { x0: x, y0: top, x1: x + bw, y1: top + ph });
                m.push(b1);
            }
        }
        line(&mut m);
        return Ok(m);
    }
    line(&mut m);
    let at = |k: usize, s: usize| [left + band * (k as f32 + 0.5), py(vals[k][s])];
    for s in 0..series.len() {
        let line: Vec<[f32; 2]> = (0..keys.len()).map(|k| at(k, s)).collect();
        if CHARTS[c.ty as usize] == "area" {
            let mut a = line.clone();
            a.push([line[line.len() - 1][0], py(0.0)]);
            a.push([line[0][0], py(0.0)]);
            m.push(Prim::Path { pts: a.into(), closed: true, ink: Ink::fill(c.color(s) & 0xFFFF_FF00 | 0x1A) }.into());
        }
        m.push(Prim::Path { pts: line.into(), closed: false, ink: Ink::line(c.color(s), 2.0) }.into());
    }
    let slice = band / 2.0;
    for s in 0..series.len() {
        for k in 0..keys.len() {
            let [x, y] = at(k, s);
            // Points double as hover targets; hide them when they would crowd.
            let r = if picked.is_some() && on(k) { 5.0 } else if band > 14.0 { 4.0 } else { 0.0 };
            let ink = Ink { fill: Color(dim(c.color(s), on(k))), stroke: Color(0xFFFF_FFFF), width: if r > 0.0 { 1.5 } else { 0.0 }, dash: 0.0 };
            let mut p: Mark = Prim::Ellipse { x: x - r, y: y - r, w: 2.0 * r, h: 2.0 * r, ink }.into();
            let (y0, y1) = if ns > 1.0 { (y - 12.0, y + 12.0) } else { (top, top + ph) };
            p.tip = tip(k, s, Rect { x0: x - slice, y0, x1: x + slice, y1 });
            m.push(p);
        }
    }
    Ok(m)
}

/// Ticks need enough decimals to differ from each other.
fn tick(l: &Lang, v: f64, st: f64) -> String {
    if st < 0.01 { l.fixed(v, (-st.log10()).ceil().clamp(0.0, 9.0) as usize, false) } else { l.short(v) }
}

fn goal_line(m: &mut Vec<Mark>, a: [f32; 2], b: [f32; 2]) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let n = (dx.hypot(dy) / 10.0).clamp(1.0, 400.0) as usize;
    for i in 0..n {
        let at = |f: f32| [a[0] + dx * (i as f32 + f) / n as f32, a[1] + dy * (i as f32 + f) / n as f32];
        m.push(Prim::Path { pts: [at(0.0), at(0.6)].into(), closed: false, ink: Ink::line(INK2, 1.5) }.into());
    }
}

fn scatter(c: &Chart, t: &Table2, w: f32, h: f32, data: &Data) -> Result<Vec<Mark>, String> {
    let find = |n: &str| t.col(n).ok_or_else(|| format!("\"{}\" has no column \"{n}\".", t.name));
    let l = data.lang();
    let (xi, yi) = (find(&c.x)?, find(&c.y[0])?);
    let by = if c.by.is_empty() { None } else { Some(find(&c.by)?) };
    let names: Vec<String> = by.map_or(vec![], |b| t.columns[b].distinct().iter().map(Cell::to_string).collect());
    if names.len() > SERIES.len() {
        return Err(format!("\"{}\" has more than {} values, too many to tell apart.", c.by, SERIES.len()));
    }
    // Name points by their first text column.
    let title = t.columns.iter().find(|c| matches!(c, crate::column::Column::Text { .. }));
    let pts: Vec<(f64, f64, usize, String)> = data
        .rows(t, "")
        .into_iter()
        .filter_map(|r| {
            let r = r as usize;
            let (a, b) = (t.columns[xi].num(r)?, t.columns[yi].num(r)?);
            let s = by.map_or(0, |b| names.iter().position(|n| *n == t.cell(r, b).to_string()).unwrap_or(0));
            Some((a, b, s, title.map_or(String::new(), |c| format!("{}: ", c.get(r)))))
        })
        .take(5000)
        .collect();
    let (fs, lh) = (c.size, c.size * LINE_HEIGHT);
    let mut m = vec![];
    let mut top = 0.0;
    if !c.title.is_empty() {
        m.push(label(0.0, BOLD.baseline(fs * 1.2), fit(&c.title, BOLD, fs * 1.2, w), fs * 1.2, BOLD, INK, 0));
        top = lh * 1.2 + fs * 0.6;
    }
    if !names.is_empty() {
        top = legend(&mut m, c, &names, top, w, fs * 0.4);
    }
    if pts.is_empty() {
        m.push(label(0.0, top + fs, "No numbers to plot", fs, SANS, INK2, 0));
        return Ok(m);
    }
    // Unlike bars, points may start their axis away from zero.
    let axis = |v: &dyn Fn(&(f64, f64, usize, String)) -> f64, n: f64| {
        let (lo, hi) = pts.iter().map(v).fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v), a.1.max(v)));
        let st = step(if hi > lo { hi - lo } else { hi.abs().max(1.0) }, n);
        ((lo / st).floor() * st, ((hi / st).ceil() * st).max((lo / st).floor() * st + st), st)
    };
    let (y0, y1, ys) = axis(&|p| p.1, ((h - top) as f64 / (fs as f64 * 4.0)).clamp(2.0, 8.0));
    let (x0, x1, xs) = axis(&|p| p.0, (w as f64 / (fs as f64 * 7.0)).clamp(2.0, 8.0));
    let yt: Vec<f64> = (0..=((y1 - y0) / ys).round() as usize).map(|i| y0 + i as f64 * ys).collect();
    let left = yt.iter().map(|v| SANS.width(&tick(&l, *v, ys), fs)).fold(0.0, f32::max) + fs * 0.7;
    let (pw, ph) = ((w - left - fs * 1.2).max(1.0), (h - top - lh * 2.2).max(1.0));
    let px = |v: f64| left + ((v - x0) / (x1 - x0)) as f32 * pw;
    let py = |v: f64| top + ph - ((v - y0) / (y1 - y0)) as f32 * ph;
    for v in &yt {
        let y = py(*v);
        m.push(Prim::Path { pts: [[left, y], [left + pw, y]].into(), closed: false, ink: Ink::line(if *v == y0 { AXIS } else { GRID }, 1.0) }.into());
        m.push(label(left - fs * 0.6, y + fs * 0.35, tick(&l, *v, ys), fs, SANS, INK2, 2));
    }
    for i in 0..=((x1 - x0) / xs).round() as usize {
        let v = x0 + i as f64 * xs;
        m.push(label(px(v), top + ph + fs * 0.4 + SANS.baseline(fs), tick(&l, v, xs), fs, SANS, INK2, 1));
    }
    m.push(label(left + pw, h - fs * 0.25, format!("{} across, {} up", c.x, c.y[0]), fs, SANS, INK2, 2));
    for (a, b, s, n) in &pts {
        let (x, y) = (px(*a), py(*b));
        let ink = Ink { fill: Color(SERIES[*s] & 0xFFFF_FF00 | 0xCC), stroke: Color(0xFFFF_FFFF), width: 1.0, dash: 0.0 };
        let mut p: Mark = Prim::Ellipse { x: x - 4.5, y: y - 4.5, w: 9.0, h: 9.0, ink }.into();
        p.tip = Some(Rc::new(Tip { text: format!("{n}{}, {}{}", l.number(*a), l.number(*b), c.unit).into(), pick: None, link: "".into(), area: Rect { x0: x - 9.0, y0: y - 9.0, x1: x + 9.0, y1: y + 9.0 } }));
        m.push(p);
    }
    Ok(m)
}

#[allow(clippy::too_many_arguments)]
fn pie(
    m: &mut Vec<Mark>,
    l: &Lang, c: &Chart, top: f32, w: f32, h: f32, keys: &[Cell], vals: &[Vec<f64>],
    on: &dyn Fn(usize) -> bool, tip: &dyn Fn(usize, usize, Rect) -> Option<Rc<Tip>>,
) {
    let (fs, lh) = (c.size, c.size * LINE_HEIGHT);
    // Colors run out after eight slices, so the rest are drawn as one.
    let mut slices: Vec<(String, f64, Option<usize>)> = vec![];
    for (k, key) in keys.iter().enumerate() {
        let v = vals[k][0].max(0.0);
        if k < 7 || keys.len() <= 8 {
            slices.push((key.show(&l), v, Some(k)));
        } else if k == 7 {
            slices.push(("Other".into(), v, None));
        } else {
            slices[7].1 += v;
        }
    }
    let total: f64 = slices.iter().map(|s| s.1).sum();
    if total <= 0.0 {
        m.push(label(0.0, top + fs, "Nothing to show", fs, SANS, INK2, 0));
        return;
    }
    let wide = w > (h - top) * 1.35;
    let legend_h = if wide { 0.0 } else { lh * slices.len() as f32 + fs };
    let d = (h - top - legend_h).min(if wide { w * 0.5 } else { w }).max(20.0);
    let (r, inner) = (d / 2.0, d / 2.0 * 0.58);
    let (cx, cy) = (if wide { r } else { w / 2.0 }, top + r);
    let mut a = -std::f64::consts::FRAC_PI_2;
    for (i, (name, v, k)) in slices.iter().enumerate() {
        let color = if k.is_some() { c.color(i) } else { OTHER };
        let color = dim(color, k.is_none_or(on));
        let sweep = v / total * std::f64::consts::TAU;
        let steps = ((sweep * r as f64 / 3.0).ceil() as usize).clamp(2, 200);
        let arc = |rad: f32, t: usize| {
            let (s, co) = (a + sweep * t as f64 / steps as f64).sin_cos();
            [cx + rad * co as f32, cy + rad * s as f32]
        };
        let mut pts: Vec<[f32; 2]> = (0..=steps).map(|t| arc(r, t)).collect();
        pts.extend((0..=steps).rev().map(|t| arc(inner, t)));
        let area = pts.iter().fold(Rect::EMPTY, |b, p| b.union(&Rect::new(*p, *p)));
        let ink = Ink { fill: Color(color), stroke: Color(0xFFFF_FFFF), width: if *v < total { 2.0 } else { 0.0 }, dash: 0.0 };
        let mut p: Mark = Prim::Path { pts: pts.into(), closed: true, ink }.into();
        p.tip = match k {
            Some(k) => tip(*k, 0, area),
            None => Some(Rc::new(Tip { text: format!("{}: {}", l.words.other, l.number(*v)).into(), pick: None, link: "".into(), area })),
        };
        m.push(p);
        a += sweep;
        let (lx, ly) = if wide {
            (d + fs * 1.5, top + (h - top - lh * slices.len() as f32) / 2.0 + i as f32 * lh)
        } else {
            (0.0, top + d + fs + i as f32 * lh)
        };
        m.push(bar(lx, ly + lh / 2.0 - fs * 0.4, fs * 0.8, fs * 0.8, 2.0, color));
        let pct = format!("{}%", (v / total * 100.0).round());
        let pw = SANS.width("100% ", fs);
        m.push(label(lx + fs * 1.2, ly + SANS.baseline(fs), pct, fs, SANS, INK, 0));
        m.push(label(lx + fs * 1.2 + pw, ly + SANS.baseline(fs), fit(name, SANS, fs, w - lx - pw - fs * 1.2), fs, SANS, INK2, 0));
    }
}

impl Chart {
    fn color(&self, i: usize) -> u32 {
        self.colors.get(i).map_or(SERIES[i % SERIES.len()], |c| c.0)
    }
}

/// One spoke for each key, and an outline for each series.
#[allow(clippy::too_many_arguments)]
fn radar(
    m: &mut Vec<Mark>,
    l: &Lang, c: &Chart, top: f32, w: f32, h: f32, keys: &[Cell], vals: &[Vec<f64>],
    on: &dyn Fn(usize) -> bool, tip: &dyn Fn(usize, usize, Rect) -> Option<Rc<Tip>>,
) {
    let (fs, lh) = (c.size, c.size * LINE_HEIGHT);
    let n = keys.len();
    if n < 3 {
        m.push(label(0.0, top + fs, "A radar chart needs at least three groups", fs, SANS, INK2, 0));
        return;
    }
    let most = vals.iter().flatten().copied().fold(c.top.unwrap_or(0.0) as f64, f64::max).max(1e-9);
    let st = step(most, 5.0);
    let most = (most / st - 1e-6).ceil() * st;
    // Room for names beside the circle, two lines at most.
    let side = (w * 0.24).min(fs * 11.0);
    let names: Vec<Vec<String>> = keys.iter().map(|k| crate::font::wrap(&k.show(&l), SANS, fs, side).into_iter().take(2).map(String::from).collect()).collect();
    let side = names.iter().flatten().map(|s| SANS.width(s, fs)).fold(0.0, f32::max);
    let r = (w / 2.0 - side - fs).min((h - top) / 2.0 - lh * if names.iter().any(|n| n.len() > 1) { 2.2 } else { 1.3 }).max(20.0);
    let (cx, cy) = (w / 2.0, top + (h - top) / 2.0);
    let at = |k: usize, v: f64| {
        let (s, co) = (k as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
        let d = (v / most) as f32 * r;
        [cx + d * s, cy - d * co]
    };
    let ring = |v: f64| (0..n).map(|k| at(k, v)).collect::<Vec<_>>();
    let steps = (most / st).round() as usize;
    for i in 1..=steps {
        m.push(Prim::Path { pts: ring(i as f64 * st).into(), closed: true, ink: Ink::line(if i == steps { AXIS } else { GRID }, 1.0) }.into());
    }
    for (k, name) in names.iter().enumerate() {
        let e = at(k, most);
        m.push(Prim::Path { pts: [[cx, cy], e].into(), closed: false, ink: Ink::line(GRID, 1.0) }.into());
        let (dx, dy) = ((e[0] - cx) / r, (e[1] - cy) / r);
        let al = if dx > 0.12 { 0 } else if dx < -0.12 { 2 } else { 1 };
        let tall = name.len() as f32 * lh;
        let y = e[1] + dy * fs * 0.9 - tall * (1.0 - dy) / 2.0;
        for (i, l) in name.iter().enumerate() {
            m.push(label(e[0] + dx * fs * 0.8, y + i as f32 * lh + SANS.baseline(fs), &**l, fs, SANS, INK2, al));
        }
    }
    for i in 1..=steps {
        m.push(label(cx + fs * 0.3, at(0, i as f64 * st)[1] + fs * 0.35, tick(l, i as f64 * st, st), fs * 0.8, SANS, INK2, 0));
    }
    let series = vals.first().map_or(0, Vec::len);
    for s in 0..series {
        let pts: Vec<[f32; 2]> = (0..n).map(|k| at(k, vals[k][s].max(0.0))).collect();
        let col = c.color(s);
        let ink = Ink { fill: Color(col & 0xFFFF_FF00 | if s == 0 { 0x30 } else { 0x14 }), stroke: Color(col), width: 2.0, dash: 0.0 };
        m.push(Prim::Path { pts: pts.clone().into(), closed: true, ink }.into());
        for (k, p) in pts.iter().enumerate() {
            let d = 3.0;
            let mut dot: Mark = Prim::Ellipse { x: p[0] - d, y: p[1] - d, w: 2.0 * d, h: 2.0 * d, ink: Ink::fill(dim(col, on(k))) }.into();
            dot.tip = tip(k, s, Rect { x0: p[0] - 9.0, y0: p[1] - 9.0, x1: p[0] + 9.0, y1: p[1] + 9.0 });
            m.push(dot);
        }
    }
}

/// Draws rows from `from` on. Returns the row to continue at, if any are left.
impl TableView {
    /// Height of a row.
    pub fn row(&self) -> f32 {
        (self.size * 1.9).round()
    }
}
/// Height that shows every row from `from` on.
pub fn table_height(v: &TableView, data: &Data, from: usize) -> f32 {
    let rows = data.table(&v.data).map_or(0, |t| data.rows(t, "").len().saturating_sub(from));
    v.row() * (rows + 1 + v.total as usize) as f32
}

pub fn table(v: &TableView, w: f32, h: f32, data: &Data, script: &mut dyn Script, from: usize) -> Result<(Vec<Mark>, Option<usize>), String> {
    let (name, cols, fs, total) = (&*v.data, &v.cols, v.size, v.total);
    if data.tables.is_empty() {
        return Err("No data yet. Add a table to fill this.".into());
    }
    let t = data.table(name).ok_or_else(|| format!("No table \"{name}\"."))?;
    if !t.error.is_empty() {
        return Err(format!("{name}: {}", t.error));
    }
    let idx: Vec<usize> = if cols.is_empty() {
        (0..t.cols.len()).collect()
    } else {
        cols.iter().map(|c| t.col(c).ok_or_else(|| format!("\"{name}\" has no column \"{c}\"."))).collect::<Result<_, _>>()?
    };
    let l = data.lang();
    let rows = data.rows(t, "");
    let at = |r: &u32, i: usize| t.cell(*r as usize, i);
    let num = |r: &u32, i: usize| t.columns[i].num(*r as usize);
    let rh = v.row();
    let fits = ((h / rh + 0.01) as usize).saturating_sub(1).max(1);
    let left = rows.len().saturating_sub(from);
    // The totals row needs a line of its own on the last part.
    let mut shown = left.min(fits);
    if total && shown == left && left == fits && fits > 1 {
        shown -= 1;
    }
    let last = shown == left;
    // Share the width by content, sampled so huge tables stay quick.
    let heads: Vec<String> = v.heads.iter().map(|h| expand(h, data, script, false)).collect();
    let head = |c: usize| heads.get(c).filter(|h| !h.is_empty()).unwrap_or(&t.cols[idx[c]]);
    let want: Vec<f32> = idx
        .iter()
        .enumerate()
        .map(|(c, &i)| {
            let big = rows.iter().take(200).any(|r| num(r, i).is_some_and(|v| v.abs() >= 9999.995));
            let raw = |r: &u32| num(r, i).map_or_else(|| at(r, i).to_string(), |v| l.grouped(v, big));
            let mut body = rows.iter().take(if v.style.is_empty() { 200 } else { 0 }).map(|r| SANS.width(&raw(r), fs)).fold(0.0, f32::max);
            // Styling may change the words, so ask it for some rows.
            for r in rows.iter().take(if v.style.is_empty() { 0 } else { 40 }) {
                let st = script.cell(&v.style, &t.cols[i], t, *r as usize, data).unwrap_or_default();
                body = body.max((if st.bold { BOLD } else { SANS }).width(&st.text.unwrap_or_else(|| raw(r)), fs));
            }
            if total && rows.first().is_some_and(|r| num(r, i).is_some()) {
                body = body.max(BOLD.width(&l.number(rows.iter().filter_map(|r| num(r, i)).sum()), fs));
            }
            body.max(BOLD.width(head(c), fs)).min(fs * 24.0)
        })
        .collect();
    // When it's tight, first give up space between columns, then text size.
    let inner = want.iter().sum::<f32>();
    let n = idx.len().max(1) as f32;
    let pad = ((w - inner) / (2.0 * n)).clamp(fs * 0.3, fs * 0.7);
    let small = ((w - 2.0 * pad * n) / inner.max(1.0)).clamp(0.6, 1.0);
    let fs = fs * small;
    let want: Vec<f32> = want.iter().map(|v| v * small + 2.0 * pad).collect();
    let k = w / want.iter().sum::<f32>().max(1.0);
    let base = rh / 2.0 + fs * 0.35;
    let mut m = vec![];
    let mut x = 0.0;
    for (c, &i) in idx.iter().enumerate() {
        let cw = want[c] * k;
        let right = rows.iter().take(50).all(|r| num(r, i).is_some() || at(r, i) == Cell::Str("".into())) && !rows.is_empty();
        let (tx, al) = if right { (x + cw - pad, 2) } else { (x + pad, 0) };
        let big = rows.iter().take(5000).any(|r| num(r, i).is_some_and(|v| v.abs() >= 9999.995));
        m.push(label(tx, base, fit(head(c), BOLD, fs, cw - pad * 2.0 + 0.5), fs, BOLD, INK, al));
        for (r, row) in rows[from.min(rows.len())..].iter().take(shown).enumerate() {
            let s = num(row, i).map_or_else(|| at(row, i).to_string(), |v| l.grouped(v, big));
            let y = rh * (r + 1) as f32;
            let mut st = CellStyle::default();
            if !v.style.is_empty() {
                st = script.cell(&v.style, &t.cols[i], t, *row as usize, data).map_err(|e| format!("style: {e}"))?;
            }
            if let Some(f) = st.fill {
                m.push(bar(x, y, cw, rh, 0.0, f.0));
            }
            if let Some(b) = st.bar {
                m.push(bar(x + 2.0, y + rh * 0.18, (cw - 4.0) * b.clamp(0.0, 1.0), rh * 0.64, 2.0, SERIES[0] & 0xFFFF_FF00 | 0x38));
            }
            let s = st.text.unwrap_or(s);
            if !s.is_empty() {
                let face = if st.bold { BOLD } else { SANS };
                m.push(label(tx, base + y, fit(&s, face, fs, cw - pad * 2.0 + 0.5), fs, face, st.color.map_or(INK, |c| c.0), al));
            }
        }
        if total && last {
            let y = base + rh * (shown + 1) as f32;
            if right {
                let sum: f64 = rows.iter().filter_map(|r| num(r, i)).sum();
                m.push(label(tx, y, l.number(sum), fs, BOLD, INK, al));
            } else if c == 0 {
                m.push(label(tx, y, l.words.total.as_str(), fs, BOLD, INK, al));
            }
        }
        x += cw;
    }
    for r in 1..=shown + 1 {
        let y = rh * r as f32;
        m.push(Prim::Path { pts: [[0.0, y], [w, y]].into(), closed: false, ink: Ink::line(if r == 1 { INK2 } else { GRID }, 1.0) }.into());
    }
    Ok((m, (shown < left).then_some(from + shown)))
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
        Prim::Rect { x: 0.5, y, w: w - 1.0, h, r: 6.0, ink: Ink { fill: Color(0xFFFF_FFFF), stroke: Color(AXIS), width: 1.0, dash: 0.0 } }.into()
    };
    let mut m = vec![];
    if CONTROLS[i.ty as usize] == "toggle" {
        let (tw, th) = (fs * 2.2, fs * 1.25);
        let y = (h - th) / 2.0;
        let on = val == Cell::Bool(true);
        m.push(bar(0.0, y, tw, th, th / 2.0, if on { SERIES[0] } else { AXIS }));
        let k = th - 4.0;
        let kx = if on { tw - k - 2.0 } else { 2.0 };
        m.push(Prim::Ellipse { x: kx, y: y + 2.0, w: k, h: k, ink: Ink::fill(0xFFFF_FFFF) }.into());
        m.push(label(tw + fs * 0.6, h / 2.0 + fs * 0.35, fit(&i.label, SANS, fs, w - tw - fs), fs, SANS, INK, 0));
        return m;
    }
    let mut top = 0.0;
    if !i.label.is_empty() {
        // A slider shows its value at the end of the same line.
        let taken = if CONTROLS[i.ty as usize] == "slider" { SANS.width(&data.lang().number(val.num().unwrap_or(i.min as f64)), fs) + fs } else { 0.0 };
        m.push(label(0.0, SANS.baseline(fs), fit(&i.label, SANS, fs, (w - taken).max(fs * 2.0)), fs, SANS, INK2, 0));
        top = fs * 1.6;
    }
    let bh = (h - top - 1.0).max(4.0);
    let mid = top + bh / 2.0;
    if CONTROLS[i.ty as usize] == "slider" {
        let v = val.num().unwrap_or(i.min as f64) as f32;
        let f = ((v - i.min) / (i.max - i.min).max(1e-6)).clamp(0.0, 1.0);
        let r = fs * 0.55;
        let x = r + f * (w - 2.0 * r);
        m.push(bar(0.0, mid - 2.0, w, 4.0, 2.0, GRID));
        m.push(bar(0.0, mid - 2.0, x, 4.0, 2.0, SERIES[0]));
        m.push(Prim::Ellipse { x: x - r, y: mid - r, w: 2.0 * r, h: 2.0 * r, ink: Ink { fill: Color(0xFFFF_FFFF), stroke: Color(SERIES[0]), width: 2.0, dash: 0.0 } }.into());
        if !i.label.is_empty() {
            m.push(label(w, SANS.baseline(fs), data.lang().number(v as f64), fs, SANS, INK, 2));
        }
        return m;
    }
    m.push(frame(top, bh));
    let s = val.to_string();
    let select = CONTROLS[i.ty as usize] == "select";
    let shown = if s.is_empty() && select { data.lang().words.all.to_string() } else { s };
    m.push(label(fs * 0.7, mid + fs * 0.35, fit(&shown, SANS, fs, w - fs * 2.4), fs, SANS, INK, 0));
    if select {
        let (x, r) = (w - fs * 1.1, fs * 0.28);
        m.push(Prim::Path { pts: [[x - r, mid - r * 0.5], [x, mid + r * 0.5], [x + r, mid - r * 0.5]].into(), closed: false, ink: Ink::line(INK2, 1.5) }.into());
    }
    m
}
