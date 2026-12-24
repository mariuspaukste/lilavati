//! Turns nodes into drawing primitives. The screen and the PDF writer draw
//! nothing but these, so every widget works in both.
use crate::data::{grouped, number, Cell, Data};
use crate::font::{fit, wrap, Face, LINE_HEIGHT};
use crate::model::*;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Ink {
    pub fill: Color,
    pub stroke: Color,
    pub width: f32,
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

/// Hover text, and what tapping filters by. Web only.
#[derive(Clone, PartialEq, Debug)]
pub struct Tip {
    pub text: Rc<str>,
    pub pick: Option<(Rc<str>, Cell)>,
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
    fn draw(&mut self, code: &str, w: f32, h: f32, data: &Data) -> Result<Vec<Mark>, String>;
}

pub struct NoScript;
impl Script for NoScript {
    fn eval(&mut self, _: &str, _: &Data) -> Result<Cell, String> {
        Err("no script engine".into())
    }
    fn draw(&mut self, _: &str, _: f32, _: f32, _: &Data) -> Result<Vec<Mark>, String> {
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

fn label(x: f32, y: f32, s: impl Into<Rc<str>>, size: f32, face: Face, color: u32, align: u8) -> Mark {
    Prim::Text { x, y, s: s.into(), size, face, color: Color(color), align }.into()
}
fn bar(x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) -> Mark {
    Prim::Rect { x, y, w, h, r, ink: Ink::fill(c) }.into()
}
fn dim(c: u32, on: bool) -> u32 {
    if on { c } else { c & 0xFFFF_FF00 | 0x48 }
}

/// Recompute a node's derived parts. Text boxes also take the height of their text.
pub fn build(n: &mut Node, data: &Data, script: &mut dyn Script) {
    n.shown = n.show.is_empty()
        || match script.eval(&n.show, data) {
            Ok(Cell::Bool(b)) => b,
            Ok(Cell::Str(s)) => !s.is_empty(),
            Ok(_) => true,
            // A broken condition must not make things vanish.
            Err(_) => true,
        };
    let ink = Ink { fill: n.fill, stroke: n.stroke, width: n.stroke_w };
    let (w, h) = (n.w, n.h);
    let marks: Vec<Mark> = match &n.kind {
        Kind::Rect { radius } => vec![Prim::Rect { x: 0.0, y: 0.0, w, h, r: *radius, ink }.into()],
        Kind::Ellipse => vec![Prim::Ellipse { x: 0.0, y: 0.0, w, h, ink }.into()],
        Kind::Path { pts, closed } => {
            let pts = pts.iter().map(|p| [p[0] * w, p[1] * h]).collect();
            vec![Prim::Path { pts, closed: *closed, ink }.into()]
        }
        Kind::Image { asset } => vec![Prim::Image { x: 0.0, y: 0.0, w, h, asset: *asset }.into()],
        Kind::Text(t) => {
            let s = expand(&t.text, data, script);
            let lines = wrap(&s, t.face, t.size, w);
            let lh = t.size * LINE_HEIGHT;
            n.h = lh * lines.len() as f32;
            let base = t.face.baseline(t.size);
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
        Kind::Chart(c) => match chart(c, w, h, data) {
            Ok(m) => m,
            Err(e) => notice(&e, w, h),
        },
        Kind::Table { data: name, cols, size, total } => match table(name, cols, *size, *total, w, h, data, 0) {
            Ok((m, _)) => m,
            Err(e) => notice(&e, w, h),
        },
        Kind::Custom { code } => match script.draw(code, w, h, data) {
            Ok(m) => m,
            Err(e) => notice(&e, w, h),
        },
        Kind::Input(i) => control(i, w, h, data),
    };
    n.art = marks.into();
}

/// Replace each {{ expression }} with its value.
fn expand(s: &str, data: &Data, script: &mut dyn Script) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some((a, b)) = rest.split_once("{{") {
        let Some((e, after)) = b.split_once("}}") else { break };
        out.push_str(a);
        match script.eval(e, data) {
            Ok(v) => out.push_str(&v.to_string()),
            Err(e) => {
                out.push_str("⟨");
                out.push_str(&e);
                out.push_str("⟩");
            }
        }
        rest = after;
    }
    out.push_str(rest);
    out.replace('⟨', "[").replace('⟩', "]")
}

fn notice(msg: &str, w: f32, h: f32) -> Vec<Mark> {
    let mut m = vec![Prim::Rect { x: 0.0, y: 0.0, w, h, r: 4.0, ink: Ink { fill: Color(0xf4f3efff), stroke: Color(AXIS), width: 1.0 } }.into()];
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

fn group(c: &Chart, t: &Table2, data: &Data) -> Result<(Vec<Cell>, Vec<Vec<f64>>), String> {
    let missing = |n: &str| format!("\"{}\" has no column \"{n}\". Columns: {}", t.name, t.cols.join(", "));
    let xi = t.col(&c.x).ok_or_else(|| missing(&c.x))?;
    let yi: Vec<usize> = c.y.iter().map(|y| t.col(y).ok_or_else(|| missing(y))).collect::<Result<_, _>>()?;
    let mut keys: Vec<Cell> = vec![];
    let mut index = std::collections::HashMap::<String, usize>::new();
    let mut acc: Vec<Vec<Agg>> = vec![];
    for r in data.rows(t, &c.x) {
        let k = *index.entry(format!("{:?}", r[xi])).or_insert_with(|| {
            keys.push(r[xi].clone());
            acc.push(yi.iter().map(|_| Agg { n: 0.0, sum: 0.0, min: f64::MAX, max: f64::MIN }).collect());
            keys.len() - 1
        });
        for (a, i) in acc[k].iter_mut().zip(&yi) {
            let v = match &r[*i] {
                Cell::Num(v) => *v,
                Cell::Str(s) if s.is_empty() => continue,
                _ if c.agg == 2 => 0.0,
                _ => continue,
            };
            a.n += 1.0;
            a.sum += v;
            a.min = a.min.min(v);
            a.max = a.max.max(v);
        }
    }
    Ok((keys, acc.iter().map(|r| r.iter().map(|a| a.get(c.agg)).collect()).collect()))
}
use crate::data::Table as Table2;

/// Round step so that about `n` of them span `range`.
fn step(range: f64, n: f64) -> f64 {
    let raw = (range / n).max(1e-12);
    let mag = 10f64.powf(raw.log10().floor());
    let f = raw / mag;
    mag * if f <= 1.0 { 1.0 } else if f <= 2.0 { 2.0 } else if f <= 5.0 { 5.0 } else { 10.0 }
}

fn short(v: f64) -> String {
    let a = v.abs();
    if a >= 1e9 {
        format!("{}B", number(v / 1e9))
    } else if a >= 1e6 {
        format!("{}M", number(v / 1e6))
    } else if a >= 1e4 {
        format!("{}k", number(v / 1e3))
    } else {
        number(v)
    }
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
    if c.y.len() > SERIES.len() {
        return Err(format!("A chart shows at most {} value columns.", SERIES.len()));
    }
    let (keys, vals) = group(c, t, data)?;
    let (fs, lh) = (c.size, c.size * LINE_HEIGHT);
    let mut m: Vec<Mark> = vec![];
    let mut top = 0.0;
    if !c.title.is_empty() {
        m.push(label(0.0, BOLD.baseline(fs * 1.2), fit(&c.title, BOLD, fs * 1.2, w), fs * 1.2, BOLD, INK, 0));
        top = lh * 1.2 + fs * 0.6;
    }
    if keys.is_empty() {
        m.push(label(0.0, top + fs, "No rows match", fs, SANS, INK2, 0));
        return Ok(m);
    }
    let picked = data.filter(&c.x);
    let on = |k: usize| picked.is_none_or(|p| *p == keys[k]);
    let tip = |k: usize, s: usize, area: Rect| {
        let head = if c.y.len() > 1 { format!("{} · {}", keys[k], c.y[s]) } else { keys[k].to_string() };
        Some(Rc::new(Tip {
            text: format!("{head}: {}", number(vals[k][s])).into(),
            pick: Some((c.x.as_str().into(), keys[k].clone())),
            area,
        }))
    };

    if CHARTS[c.ty as usize] == "pie" {
        pie(&mut m, c, top, w, h, &keys, &vals, &on, &tip);
        return Ok(m);
    }

    if c.y.len() > 1 {
        let mut x = 0.0;
        for (s, name) in c.y.iter().enumerate() {
            let nw = SANS.width(name, fs);
            if x > 0.0 && x + nw + fs * 1.4 > w {
                x = 0.0;
                top += lh;
            }
            m.push(bar(x, top + lh / 2.0 - fs * 0.4, fs * 0.8, fs * 0.8, 2.0, SERIES[s]));
            m.push(label(x + fs * 1.2, top + SANS.baseline(fs), &**name, fs, SANS, INK2, 0));
            x += nw + fs * 2.4;
        }
        top += lh + fs * 0.5;
    }

    let all = || vals.iter().flatten().copied();
    let (lo, hi) = (all().fold(0.0, f64::min), all().fold(0.0, f64::max));
    let horizontal = CHARTS[c.ty as usize] == "hbar";
    let span = if horizontal { w } else { h - top } as f64;
    let st = step((hi - lo).max(1e-9), (span / (fs as f64 * if horizontal { 6.0 } else { 4.0 })).clamp(2.0, 8.0));
    let (lo, hi) = ((lo / st).floor() * st, ((hi / st).ceil() * st).max(st));
    let ticks: Vec<f64> = (0..=((hi - lo) / st).round() as usize).map(|i| lo + i as f64 * st).collect();
    let n = keys.len() as f32;
    let ns = c.y.len() as f32;

    if horizontal {
        let names: Vec<String> = keys.iter().map(|k| fit(&k.to_string(), SANS, fs, w * 0.35)).collect();
        let left = names.iter().map(|s| SANS.width(s, fs)).fold(0.0, f32::max) + fs * 0.7;
        let (pw, ph) = ((w - left - fs * 1.5).max(1.0), (h - top - lh).max(1.0));
        let px = |v: f64| left + ((v - lo) / (hi - lo)) as f32 * pw;
        for v in &ticks {
            let x = px(*v);
            m.push(Prim::Path { pts: [[x, top], [x, top + ph]].into(), closed: false, ink: Ink::line(if *v == 0.0 { AXIS } else { GRID }, 1.0) }.into());
            m.push(label(x, top + ph + SANS.baseline(fs), short(*v), fs, SANS, INK2, 1));
        }
        let band = ph / n;
        let bh = ((band * 0.72) / ns).min(24.0);
        let every = (lh / band).ceil().max(1.0) as usize;
        for k in 0..keys.len() {
            let mid = top + band * (k as f32 + 0.5);
            if k % every == 0 {
                m.push(label(left - fs * 0.6, mid + fs * 0.35, &*names[k], fs, SANS, INK2, 2));
            }
            for s in 0..c.y.len() {
                let (a, b) = (px(vals[k][s].min(0.0)), px(vals[k][s].max(0.0)));
                let y = mid - bh * ns / 2.0 + s as f32 * bh;
                let g = if ns > 1.0 { 1.0 } else { 0.0 };
                let mut b1 = bar(a, y + g, b - a, (bh - 2.0 * g).max(1.0), 0.0, dim(SERIES[s], on(k)));
                b1.tip = tip(k, s, Rect { x0: left, y0: y, x1: w, y1: y + bh });
                m.push(b1);
            }
        }
        return Ok(m);
    }

    let left = ticks.iter().map(|v| SANS.width(&short(*v), fs)).fold(0.0, f32::max) + fs * 0.7;
    let (pw, ph) = ((w - left).max(1.0), (h - top - lh - fs * 0.4).max(1.0));
    let py = |v: f64| top + ph - ((v - lo) / (hi - lo)) as f32 * ph;
    for v in &ticks {
        let y = py(*v);
        m.push(Prim::Path { pts: [[left, y], [w, y]].into(), closed: false, ink: Ink::line(if *v == 0.0 { AXIS } else { GRID }, 1.0) }.into());
        m.push(label(left - fs * 0.6, y + fs * 0.35, short(*v), fs, SANS, INK2, 2));
    }
    let band = pw / n;
    let names: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
    let widest = names.iter().map(|s| SANS.width(s, fs)).fold(0.0, f32::max);
    // Skip labels rather than overlap them.
    let every = ((widest.min(w * 0.25) + fs * 0.6) / band).ceil().max(1.0) as usize;
    let room = band * every as f32 - fs * 0.4;
    for (k, s) in names.iter().enumerate().step_by(every) {
        m.push(label(left + band * (k as f32 + 0.5), top + ph + fs * 0.4 + SANS.baseline(fs), fit(s, SANS, fs, room), fs, SANS, INK2, 1));
    }
    if CHARTS[c.ty as usize] == "bar" {
        let bw = (band * 0.72 / ns).min(24.0);
        for k in 0..keys.len() {
            let mid = left + band * (k as f32 + 0.5);
            for s in 0..c.y.len() {
                let (a, b) = (py(vals[k][s].max(0.0)), py(vals[k][s].min(0.0)));
                let x = mid - bw * ns / 2.0 + s as f32 * bw;
                let g = if ns > 1.0 && bw > 4.0 { 1.0 } else { 0.0 };
                let mut b1 = bar(x + g, a, bw - 2.0 * g, b - a, 0.0, dim(SERIES[s], on(k)));
                b1.tip = tip(k, s, Rect { x0: x, y0: top, x1: x + bw, y1: top + ph });
                m.push(b1);
            }
        }
        return Ok(m);
    }
    let at = |k: usize, s: usize| [left + band * (k as f32 + 0.5), py(vals[k][s])];
    for s in 0..c.y.len() {
        let line: Vec<[f32; 2]> = (0..keys.len()).map(|k| at(k, s)).collect();
        if CHARTS[c.ty as usize] == "area" {
            let mut a = line.clone();
            a.push([line[line.len() - 1][0], py(0.0)]);
            a.push([line[0][0], py(0.0)]);
            m.push(Prim::Path { pts: a.into(), closed: true, ink: Ink::fill(SERIES[s] & 0xFFFF_FF00 | 0x1A) }.into());
        }
        m.push(Prim::Path { pts: line.into(), closed: false, ink: Ink::line(SERIES[s], 2.0) }.into());
    }
    let slice = band / 2.0;
    for s in 0..c.y.len() {
        for k in 0..keys.len() {
            let [x, y] = at(k, s);
            // Points double as hover targets; hide them when they would crowd.
            let r = if picked.is_some() && on(k) { 5.0 } else if band > 14.0 { 4.0 } else { 0.0 };
            let ink = Ink { fill: Color(dim(SERIES[s], on(k))), stroke: Color(0xFFFF_FFFF), width: if r > 0.0 { 1.5 } else { 0.0 } };
            let mut p: Mark = Prim::Ellipse { x: x - r, y: y - r, w: 2.0 * r, h: 2.0 * r, ink }.into();
            let (y0, y1) = if ns > 1.0 { (y - 12.0, y + 12.0) } else { (top, top + ph) };
            p.tip = tip(k, s, Rect { x0: x - slice, y0, x1: x + slice, y1 });
            m.push(p);
        }
    }
    Ok(m)
}

#[allow(clippy::too_many_arguments)]
fn pie(
    m: &mut Vec<Mark>, c: &Chart, top: f32, w: f32, h: f32, keys: &[Cell], vals: &[Vec<f64>],
    on: &dyn Fn(usize) -> bool, tip: &dyn Fn(usize, usize, Rect) -> Option<Rc<Tip>>,
) {
    let (fs, lh) = (c.size, c.size * LINE_HEIGHT);
    // Colors run out after eight slices, so the rest are drawn as one.
    let mut slices: Vec<(String, f64, Option<usize>)> = vec![];
    for (k, key) in keys.iter().enumerate() {
        let v = vals[k][0].max(0.0);
        if k < 7 || keys.len() <= 8 {
            slices.push((key.to_string(), v, Some(k)));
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
        let color = if k.is_some() { SERIES[i] } else { OTHER };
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
        let ink = Ink { fill: Color(color), stroke: Color(0xFFFF_FFFF), width: if *v < total { 2.0 } else { 0.0 } };
        let mut p: Mark = Prim::Path { pts: pts.into(), closed: true, ink }.into();
        p.tip = match k {
            Some(k) => tip(*k, 0, area),
            None => Some(Rc::new(Tip { text: format!("Other: {}", number(*v)).into(), pick: None, area })),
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

/// Draws rows from `from` on. Returns the row to continue at, if any are left.
#[allow(clippy::too_many_arguments)]
pub fn table(name: &str, cols: &[String], fs: f32, total: bool, w: f32, h: f32, data: &Data, from: usize) -> Result<(Vec<Mark>, Option<usize>), String> {
    if data.tables.is_empty() {
        return Err("No data yet. Add a table to fill this.".into());
    }
    let t = data.table(name).ok_or_else(|| format!("No table \"{name}\"."))?;
    let idx: Vec<usize> = if cols.is_empty() {
        (0..t.cols.len()).collect()
    } else {
        cols.iter().map(|c| t.col(c).ok_or_else(|| format!("\"{name}\" has no column \"{c}\"."))).collect::<Result<_, _>>()?
    };
    let rows: Vec<_> = data.rows(t, "").collect();
    let rh = (fs * 1.9).round();
    let fits = ((h / rh + 0.01) as usize).saturating_sub(1).max(1);
    let left = rows.len().saturating_sub(from);
    // The totals row needs a line of its own on the last part.
    let mut shown = left.min(fits);
    if total && shown == left && left == fits && fits > 1 {
        shown -= 1;
    }
    let last = shown == left;
    // Share the width by content, sampled so huge tables stay quick.
    let want: Vec<f32> = idx
        .iter()
        .map(|&i| {
            let body = rows.iter().take(200).map(|r| SANS.width(&r[i].to_string(), fs)).fold(0.0, f32::max);
            body.max(BOLD.width(&t.cols[i], fs)).min(fs * 24.0) + fs * 1.4
        })
        .collect();
    let k = w / want.iter().sum::<f32>().max(1.0);
    let pad = fs * 0.7;
    let base = rh / 2.0 + fs * 0.35;
    let mut m = vec![];
    let mut x = 0.0;
    for (c, &i) in idx.iter().enumerate() {
        let cw = want[c] * k;
        let right = rows.iter().take(50).all(|r| matches!(&r[i], Cell::Num(_)) || r[i] == Cell::Str("".into())) && !rows.is_empty();
        let (tx, al) = if right { (x + cw - pad, 2) } else { (x + pad, 0) };
        let big = rows.iter().take(5000).any(|r| r[i].num().is_some_and(|v| v.abs() >= 9999.995));
        m.push(label(tx, base, fit(&t.cols[i], BOLD, fs, cw - pad * 1.5), fs, BOLD, INK, al));
        for (r, row) in rows[from.min(rows.len())..].iter().take(shown).enumerate() {
            let s = row[i].num().map_or_else(|| row[i].to_string(), |v| grouped(v, big));
            if !s.is_empty() {
                m.push(label(tx, base + rh * (r + 1) as f32, fit(&s, SANS, fs, cw - pad * 1.5), fs, SANS, INK, al));
            }
        }
        if total && last {
            let y = base + rh * (shown + 1) as f32;
            if right {
                let sum: f64 = rows.iter().filter_map(|r| r[i].num()).sum();
                m.push(label(tx, y, number(sum), fs, BOLD, INK, al));
            } else if c == 0 {
                m.push(label(tx, y, "Total", fs, BOLD, INK, al));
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
            for r in &t.rows {
                if out.len() < 500 && !out.contains(&r[c]) {
                    out.push(r[c].clone());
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
        Prim::Rect { x: 0.5, y, w: w - 1.0, h, r: 6.0, ink: Ink { fill: Color(0xFFFF_FFFF), stroke: Color(AXIS), width: 1.0 } }.into()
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
        m.push(label(0.0, SANS.baseline(fs), fit(&i.label, SANS, fs, w), fs, SANS, INK2, 0));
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
        m.push(Prim::Ellipse { x: x - r, y: mid - r, w: 2.0 * r, h: 2.0 * r, ink: Ink { fill: Color(0xFFFF_FFFF), stroke: Color(SERIES[0]), width: 2.0 } }.into());
        if !i.label.is_empty() {
            m.push(label(w, SANS.baseline(fs), number(v as f64), fs, SANS, INK, 2));
        }
        return m;
    }
    m.push(frame(top, bh));
    let s = val.to_string();
    let select = CONTROLS[i.ty as usize] == "select";
    let shown = if s.is_empty() && select { "All".to_string() } else { s };
    m.push(label(fs * 0.7, mid + fs * 0.35, fit(&shown, SANS, fs, w - fs * 2.4), fs, SANS, INK, 0));
    if select {
        let (x, r) = (w - fs * 1.1, fs * 0.28);
        m.push(Prim::Path { pts: [[x - r, mid - r * 0.5], [x, mid + r * 0.5], [x + r, mid - r * 0.5]].into(), closed: false, ink: Ink::line(INK2, 1.5) }.into());
    }
    m
}
