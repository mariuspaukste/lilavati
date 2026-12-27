//! Inline SVG as drawing marks, so icons stay sharp in a PDF. Shapes, paths,
//! groups, transforms, gradients, words, styles, copies made with `use`, and
//! clipping by a simple shape are drawn, also shadows, and words at an angle.
//! Other filters, masks and patterns are not: a browser shows those, and gives a picture of them for a PDF.
use crate::art::{between, Ink, Mark, Prim, Shade};
use crate::css::{color, declarations, length, Said};
use crate::dom::{El, Item};
use crate::font::Face;
use crate::color::Color;
use std::collections::HashMap;

/// a b c d e f, as in SVG's matrix().
type Matrix = [f32; 6];

fn times(m: Matrix, n: Matrix) -> Matrix {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}
fn put(m: &Matrix, p: [f32; 2]) -> [f32; 2] {
    [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]]
}

/// Numbers in a list, where "1.5.5-3" is three of them.
struct Numbers<'a>(&'a [u8]);
impl Numbers<'_> {
    fn skip(&mut self) {
        while self.0.first().is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
            self.0 = &self.0[1..];
        }
    }
    fn next(&mut self) -> Option<f32> {
        self.skip();
        let b = self.0;
        let mut i = b.first().is_some_and(|c| b"+-".contains(c)) as usize;
        let (mut dot, mut digits) = (false, 0);
        while let Some(c) = b.get(i) {
            match c {
                b'0'..=b'9' => digits += 1,
                b'.' if !dot => dot = true,
                b'e' | b'E' if digits > 0 && b.get(i + 1).is_some_and(|c| c.is_ascii_digit() || b"+-".contains(c)) => {
                    i += 2;
                    while b.get(i).is_some_and(u8::is_ascii_digit) {
                        i += 1;
                    }
                    break;
                }
                _ => break,
            }
            i += 1;
        }
        let v = std::str::from_utf8(&b[..i]).ok()?.parse::<f32>().ok().filter(|v| v.abs() < 1e6)?;
        self.0 = &b[i..];
        Some(v)
    }
    /// Arc flags may stand without any space around them.
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.0.first().filter(|c| b"01".contains(c))?;
        self.0 = &self.0[1..];
        Some(c == b'1')
    }
    fn all(mut self) -> Vec<f32> {
        std::iter::from_fn(|| self.next()).collect()
    }
}

fn bend(to: &mut Vec<[f32; 2]>, a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) {
    const N: usize = 14;
    for i in 1..=N {
        let t = i as f32 / N as f32;
        let u = 1.0 - t;
        let f = |k: usize| u * u * u * a[k] + 3.0 * u * u * t * b[k] + 3.0 * u * t * t * c[k] + t * t * t * d[k];
        to.push([f(0), f(1)]);
    }
}
fn arc(to: &mut Vec<[f32; 2]>, a: [f32; 2], r: [f32; 2], turn: f32, large: bool, sweep: bool, b: [f32; 2]) {
    let (mut rx, mut ry) = (r[0].abs(), r[1].abs());
    if rx < 1e-6 || ry < 1e-6 || a == b {
        return to.push(b);
    }
    // From end points to a center, as the SVG standard describes.
    let (s, c) = turn.to_radians().sin_cos();
    let (dx, dy) = ((a[0] - b[0]) / 2.0, (a[1] - b[1]) / 2.0);
    let (x, y) = (c * dx + s * dy, c * dy - s * dx);
    let l = (x * x) / (rx * rx) + (y * y) / (ry * ry);
    if l > 1.0 {
        rx *= l.sqrt();
        ry *= l.sqrt();
    }
    let q = rx * rx * y * y + ry * ry * x * x;
    let k = (((rx * rx * ry * ry - q) / q).max(0.0)).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (cx, cy) = (k * rx * y / ry, -k * ry * x / rx);
    let (mx, my) = (c * cx - s * cy + (a[0] + b[0]) / 2.0, s * cx + c * cy + (a[1] + b[1]) / 2.0);
    let from = ((y - cy) / ry).atan2((x - cx) / rx);
    let mut by = ((-y - cy) / ry).atan2((-x - cx) / rx) - from;
    let full = std::f32::consts::TAU;
    if sweep && by < 0.0 {
        by += full;
    } else if !sweep && by > 0.0 {
        by -= full;
    }
    let n = ((by.abs() / full * 48.0).ceil() as usize).clamp(2, 48);
    for i in 1..=n {
        let (s2, c2) = (from + by * i as f32 / n as f32).sin_cos();
        to.push([mx + rx * c2 * c - ry * s2 * s, my + rx * c2 * s + ry * s2 * c]);
    }
}

/// Outlines of a path, and whether each is closed.
fn outlines(d: &str) -> Vec<(Vec<[f32; 2]>, bool)> {
    let mut out: Vec<(Vec<[f32; 2]>, bool)> = vec![];
    let mut n = Numbers(d.as_bytes());
    let (mut at, mut start, mut knob) = ([0.0f32; 2], [0.0f32; 2], [0.0f32; 2]);
    let (mut cmd, mut before) = (b'M', b' ');
    // Bounded, so a broken path can't go on forever.
    for _ in 0..20_000 {
        n.skip();
        let Some(c) = n.0.first() else { break };
        if c.is_ascii_alphabetic() {
            cmd = *c;
            n.0 = &n.0[1..];
        } else if before == b' ' || cmd.eq_ignore_ascii_case(&b'Z') {
            break;
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { at } else { [0.0; 2] };
        let up = cmd.to_ascii_uppercase();
        if up == b'Z' {
            if let Some(l) = out.last_mut() {
                l.1 = true;
            }
            (at, before) = (start, b'Z');
            continue;
        }
        let point = |n: &mut Numbers| Some([n.next()? + base[0], n.next()? + base[1]]);
        if up == b'M' {
            let Some(p) = point(&mut n) else { break };
            (at, start) = (p, p);
            out.push((vec![p], false));
            // More pairs after a move are lines.
            cmd = if rel { b'l' } else { b'L' };
            before = b'M';
            continue;
        }
        if before == b'Z' || out.is_empty() {
            out.push((vec![at], false));
        }
        let to = &mut out.last_mut().unwrap().0;
        let mirror = [2.0 * at[0] - knob[0], 2.0 * at[1] - knob[1]];
        let quad = |to: &mut Vec<[f32; 2]>, a: [f32; 2], q: [f32; 2], e: [f32; 2]| {
            let f = |p: [f32; 2]| [p[0] + 2.0 / 3.0 * (q[0] - p[0]), p[1] + 2.0 / 3.0 * (q[1] - p[1])];
            bend(to, a, f(a), f(e), e);
        };
        let step = (|| {
            Some(match up {
                b'L' => {
                    let p = point(&mut n)?;
                    to.push(p);
                    (p, p)
                }
                b'H' | b'V' => {
                    let v = n.next()?;
                    let p = if up == b'H' { [v + base[0], at[1]] } else { [at[0], v + base[1]] };
                    to.push(p);
                    (p, p)
                }
                b'C' | b'S' => {
                    let a = if up == b'C' { point(&mut n)? } else if b"CS".contains(&before) { mirror } else { at };
                    let (b, e) = (point(&mut n)?, point(&mut n)?);
                    bend(to, at, a, b, e);
                    (e, b)
                }
                b'Q' | b'T' => {
                    let q = if up == b'Q' { point(&mut n)? } else if b"QT".contains(&before) { mirror } else { at };
                    let e = point(&mut n)?;
                    quad(to, at, q, e);
                    (e, q)
                }
                b'A' => {
                    let (r, turn) = ([n.next()?, n.next()?], n.next()?);
                    let (large, sweep) = (n.flag()?, n.flag()?);
                    let e = point(&mut n)?;
                    arc(to, at, r, turn, large, sweep, e);
                    (e, e)
                }
                _ => return None,
            })
        })();
        let Some((e, k)) = step else { break };
        (at, knob, before) = (e, k, up);
    }
    out.retain(|o| o.0.len() > 1);
    out
}

fn transform(s: &str) -> Matrix {
    let mut m = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    for t in s.split(')') {
        let Some((name, v)) = t.split_once('(') else { continue };
        let v = Numbers(v.as_bytes()).all();
        let g = |i: usize, or: f32| v.get(i).copied().unwrap_or(or);
        let by = match name.trim().trim_start_matches(',').trim() {
            "translate" => [1.0, 0.0, 0.0, 1.0, g(0, 0.0), g(1, 0.0)],
            "scale" => [g(0, 1.0), 0.0, 0.0, g(1, g(0, 1.0)), 0.0, 0.0],
            "rotate" => {
                let (s, c) = g(0, 0.0).to_radians().sin_cos();
                let (x, y) = (g(1, 0.0), g(2, 0.0));
                [c, s, -s, c, x - c * x + s * y, y - s * x - c * y]
            }
            "matrix" if v.len() == 6 => [v[0], v[1], v[2], v[3], v[4], v[5]],
            _ => continue,
        };
        m = times(m, by);
    }
    m
}

/// What fills a shape or draws its line.
#[derive(Clone)]
enum Paint {
    Plain(Color),
    /// A gradient, by its id.
    Blend(String),
}

#[derive(Clone)]
struct Pen {
    fill: Paint,
    stroke: Paint,
    width: f32,
    dash: f32,
    alpha: f32,
    fade: [f32; 2],
    size: f32,
    face: Face,
    anchor: u8,
    ink: Color,
    /// How far below its place a line of words stands, in parts of its size.
    drop: f32,
    /// A shadow: where to, how soft, and its color.
    shadow: Option<([f32; 2], f32, Color)>,
}

/// What shapes refer to, and how classes look.
struct Page<'a> {
    ids: HashMap<&'a str, &'a El>,
    looks: Vec<(String, Vec<Said>)>,
    out: &'a mut Vec<Mark>,
    whole: bool,
}
type Clip = Option<Vec<[f32; 2]>>;

/// Whether everything in it could be drawn.
pub(crate) fn draw(e: &El, x: f32, y: f32, w: f32, h: f32, ink: Color, out: &mut Vec<Mark>) -> bool {
    let (k, dx, dy) = fit(e, w, h);
    let mut page = Page { ids: HashMap::new(), looks: vec![], out, whole: true };
    page.learn(e, 0);
    let pen = Pen { fill: Paint::Plain(Color(0xff)), stroke: Paint::Plain(Color(0)), width: 1.0, dash: 0.0, alpha: 1.0, fade: [1.0; 2], size: 16.0, face: Face { font: 0, bold: false, italic: false }, anchor: 0, ink, drop: 0.0, shadow: None };
    page.walk(e, [k[0], 0.0, 0.0, k[1], x + dx, y + dy], &pen, &None, 0);
    page.whole
}
/// Scale and place of what a viewBox shows in a room of this size.
fn fit(e: &El, w: f32, h: f32) -> ([f32; 2], f32, f32) {
    let b = Numbers(e.get("viewbox").unwrap_or("").as_bytes()).all();
    if b.len() != 4 || b[2] <= 0.0 || b[3] <= 0.0 {
        return ([1.0; 2], 0.0, 0.0);
    }
    let (kx, ky) = (w / b[2], h / b[3]);
    let how = e.get("preserveaspectratio").unwrap_or("");
    let k = if how.starts_with("none") { [kx, ky] } else if how.contains("slice") { [kx.max(ky); 2] } else { [kx.min(ky); 2] };
    let at = |min: &str, max: &str, room: f32| if how.contains(min) { 0.0 } else if how.contains(max) { room } else { room / 2.0 };
    (k, at("xMin", "xMax", w - b[2] * k[0]) - b[0] * k[0], at("YMin", "YMax", h - b[3] * k[1]) - b[1] * k[1])
}

/// The part of an outline on the side of a line where `side` isn't negative.
fn cut(p: &[[f32; 2]], side: impl Fn([f32; 2]) -> f32) -> Vec<[f32; 2]> {
    let mut out = Vec::with_capacity(p.len() + 2);
    for (i, a) in p.iter().enumerate() {
        let b = p[(i + 1) % p.len()];
        let (da, db) = (side(*a), side(b));
        if da >= 0.0 {
            out.push(*a);
        }
        if (da < 0.0) != (db < 0.0) {
            let t = da / (da - db);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}
/// The part of an outline inside another one, which has no dents.
fn inside(p: &[[f32; 2]], by: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let turn: f32 = by.iter().enumerate().map(|(i, a)| { let b = by[(i + 1) % by.len()]; a[0] * b[1] - b[0] * a[1] }).sum();
    let mut out = p.to_vec();
    for (i, a) in by.iter().enumerate() {
        let b = by[(i + 1) % by.len()];
        if (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 1e-4 {
            continue;
        }
        out = cut(&out, |q| ((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) * turn.signum());
        if out.len() < 3 {
            return vec![];
        }
    }
    out
}
fn dented(p: &[[f32; 2]]) -> bool {
    let n = p.len();
    let turns: Vec<f32> = (0..n).map(|i| { let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]); (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]) }).filter(|t| t.abs() > 0.02).collect();
    turns.iter().any(|t| *t > 0.0) && turns.iter().any(|t| *t < 0.0)
}
fn number(v: &str) -> Option<f32> {
    let n = Numbers(v.as_bytes()).next()?;
    Some(if v.trim_end().ends_with('%') { n / 100.0 } else { n })
}
fn round(c: [f32; 2], r: [f32; 2], n: usize) -> Vec<[f32; 2]> {
    (0..n).map(|i| (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos()).map(|(s, k)| [c[0] + r[0] * k, c[1] + r[1] * s]).collect()
}
/// Shapes with a dot where one outline ends and the next begins.
type Lines = Vec<(Vec<[f32; 2]>, bool)>;

impl<'a> Page<'a> {
    fn learn(&mut self, e: &'a El, depth: u32) {
        if let Some(id) = e.get("id") {
            self.ids.entry(id).or_insert(e);
        }
        if e.tag == "style" {
            for r in e.text().split('}') {
                if let Some((names, d)) = r.split_once('{') {
                    for n in names.split(',') {
                        self.looks.push((n.trim().to_string(), declarations(d)));
                    }
                }
            }
        }
        if depth < 40 {
            e.els().for_each(|k| self.learn(k, depth + 1));
        }
    }
    /// What is said of an element: in its style, by its class, or as an attribute.
    fn said(&self, e: &El, k: &str) -> Option<String> {
        if let Some(v) = e.get("style").and_then(|s| declarations(s).iter().rev().find(|s| s.0 == k).map(|s| s.1.to_string())) {
            return Some(v);
        }
        let class = e.get("class").unwrap_or("");
        let fits = |n: &str| match n.as_bytes().first() {
            Some(b'.') => class.split_whitespace().any(|c| c == &n[1..]),
            Some(b'#') => e.get("id") == Some(&n[1..]),
            _ => n == "*" || n.eq_ignore_ascii_case(&e.tag),
        };
        let rank = |n: &str| match n.as_bytes().first() { Some(b'#') => 2, Some(b'.') => 1, _ => 0 };
        let best = self.looks.iter().enumerate().filter(|(_, l)| fits(&l.0)).filter_map(|(i, l)| Some((rank(&l.0), i, l.1.iter().rev().find(|s| s.0 == k)?))).max_by_key(|b| (b.0, b.1));
        best.map(|b| b.2 .1.to_string()).or_else(|| e.get(k).map(String::from))
    }
    fn paint(&mut self, v: Option<String>, was: &Paint, ink: Color) -> Paint {
        let Some(v) = v else { return was.clone() };
        let v = v.trim();
        if v.eq_ignore_ascii_case("currentcolor") {
            return Paint::Plain(ink);
        }
        if let Some((id, or)) = v.strip_prefix("url(").and_then(|r| r.split_once(')')) {
            let id = id.trim_matches(['"', '\'', '#', ' ']);
            if self.ids.get(id).is_some_and(|g| g.tag.ends_with("gradient")) {
                return Paint::Blend(id.into());
            }
            self.whole = false;
            return color(or.trim()).map_or(Paint::Plain(Color(0)), Paint::Plain);
        }
        color(v).map_or_else(|| { self.whole = v == "inherit" && self.whole; was.clone() }, Paint::Plain)
    }

    /// The font that an element asks for.
    fn letters(&self, e: &El, pen: &mut Pen) {
        if let Some((before, size, name)) = self.said(e, "font").as_deref().and_then(|f| {
            // All about letters in one: "italic bold 12px/1.4 Arial".
            let at = f.split(' ').position(|p| p.starts_with(|c: char| c.is_ascii_digit()) && length(p.split('/').next().unwrap_or(""), 0.0, 0.0).is_some() && p.contains(|c: char| c.is_ascii_alphabetic() || c == '%'))?;
            let p: Vec<&str> = f.split(' ').collect();
            Some((p[..at].join(" "), length(p[at].split('/').next()?, pen.size, pen.size)?, p[at + 1..].join(" ")))
        }) {
            pen.size = size;
            pen.face = Face { font: family(&name), bold: before.contains("bold") || before.split(' ').any(|w| w.parse::<u32>().is_ok_and(|w| w >= 600)), italic: before.contains("italic") };
        }
        pen.size = self.said(e, "font-size").and_then(|v| length(&v, pen.size, pen.size)).unwrap_or(pen.size);
        if let Some(f) = self.said(e, "font-family") {
            pen.face.font = family(&f);
        }
        if let Some(w) = self.said(e, "font-weight") {
            pen.face.bold = w.starts_with("bold") || w.parse::<u32>().is_ok_and(|w| w >= 600);
        }
        if let Some(w) = self.said(e, "font-style") {
            pen.face.italic = w == "italic" || w == "oblique";
        }
    }

    fn walk(&mut self, e: &'a El, m: Matrix, up: &Pen, clip: &Clip, depth: u32) {
        if self.said(e, "display").as_deref() == Some("none") || self.said(e, "visibility").as_deref() == Some("hidden") {
            return;
        }
        let mut pen = up.clone();
        if let Some(c) = self.said(e, "color").and_then(|c| color(&c)) {
            pen.ink = c;
        }
        let v = self.said(e, "fill");
        pen.fill = self.paint(v, &up.fill, pen.ink);
        let v = self.said(e, "stroke");
        pen.stroke = self.paint(v, &up.stroke, pen.ink);
        let num = |s: &Self, k: &str, or: f32| s.said(e, k).and_then(|v| number(&v)).unwrap_or(or);
        pen.width = num(self, "stroke-width", pen.width);
        if let Some(d) = self.said(e, "stroke-dasharray") {
            pen.dash = number(&d).unwrap_or(0.0);
        }
        pen.alpha *= num(self, "opacity", 1.0).clamp(0.0, 1.0);
        pen.fade = [num(self, "fill-opacity", pen.fade[0]).clamp(0.0, 1.0), num(self, "stroke-opacity", pen.fade[1]).clamp(0.0, 1.0)];
        if let Some(b) = self.said(e, "dominant-baseline") {
            // As far as in the fonts of browsers.
            pen.drop = match &*b { "central" => 0.3465, "middle" => 0.26, "hanging" => 0.724, "text-before-edge" | "text-top" => 0.905, "text-after-edge" | "text-bottom" | "ideographic" => -0.212, _ => 0.0 };
        }
        self.letters(e, &mut pen);
        if let Some(a) = self.said(e, "text-anchor") {
            pen.anchor = match &*a { "middle" => 1, "end" => 2, _ => 0 };
        }
        let mut m = self.said(e, "transform").map_or(m, |t| times(m, transform(&t)));
        pen.shadow = None;
        if let Some(f) = self.said(e, "filter").filter(|v| v != "none") {
            let id = f.trim_start_matches("url(").trim_end_matches(')').trim_matches(['"', '\'', '#', ' ']).to_string();
            let parts: Vec<&El> = self.ids.get(&*id).map(|g| g.els().collect()).unwrap_or_default();
            match &parts[..] {
                [d] if d.tag == "fedropshadow" && !matches!(&*e.tag, "g" | "svg" | "use" | "text" | "a") => {
                    let n = |k: &str, or: f32| self.said(d, k).and_then(|v| Numbers(v.as_bytes()).next()).unwrap_or(or);
                    let c = self.said(d, "flood-color").and_then(|c| color(&c)).unwrap_or(Color(0xff));
                    pen.shadow = Some(([n("dx", 2.0), n("dy", 2.0)], n("stddeviation", 2.0), faded(c, n("flood-opacity", 1.0) * pen.alpha)));
                }
                _ => self.whole = false,
            }
        }
        if self.said(e, "mask").is_some_and(|v| v != "none") {
            self.whole = false;
        }
        let mut clip = clip.clone();
        if let Some(c) = self.said(e, "clip-path").filter(|c| c != "none") {
            let id = c.trim_start_matches("url(").trim_end_matches(')').trim_matches(['"', '\'', '#', ' ']).to_string();
            let shapes: Vec<&'a El> = self.ids.get(&*id).map(|g| g.els().collect()).unwrap_or_default();
            let mut by = match &shapes[..] {
                [one] => self.outline(one).map(|(l, _)| l).unwrap_or_default().into_iter().map(|l| l.0).next().unwrap_or_default(),
                _ => vec![],
            };
            let own = shapes.first().and_then(|s| s.get("transform")).map_or(m, |t| times(m, transform(t)));
            by.iter_mut().for_each(|p| *p = put(&own, *p));
            if by.len() < 3 || dented(&by) {
                self.whole = false;
            } else {
                clip = Some(clip.map_or(by.clone(), |c| inside(&c, &by)));
            }
        }
        match &*e.tag {
            "svg" | "g" | "a" | "symbol" | "switch" if depth < 20 => {
                if e.tag == "svg" && depth > 0 {
                    let (w, h) = (num(self, "width", 100.0), num(self, "height", 100.0));
                    let (k, dx, dy) = fit(e, w, h);
                    m = times(m, [k[0], 0.0, 0.0, k[1], num(self, "x", 0.0) + dx, num(self, "y", 0.0) + dy]);
                }
                for k in e.els() {
                    self.walk(k, m, &pen, &clip, depth + 1);
                }
            }
            "use" if depth < 20 => {
                let id = e.get("href").or(e.get("xlink:href")).unwrap_or("").trim_start_matches('#').to_string();
                let Some(of) = self.ids.get(&*id).copied() else { self.whole = false; return };
                m = times(m, [1.0, 0.0, 0.0, 1.0, num(self, "x", 0.0), num(self, "y", 0.0)]);
                if of.tag == "symbol" && of.get("viewbox").is_some() {
                    let b = Numbers(of.get("viewbox").unwrap_or("").as_bytes()).all();
                    let (k, dx, dy) = fit(of, num(self, "width", b.get(2).copied().unwrap_or(1.0)), num(self, "height", b.get(3).copied().unwrap_or(1.0)));
                    m = times(m, [k[0], 0.0, 0.0, k[1], dx, dy]);
                }
                self.walk(of, m, &pen, &clip, depth + 1);
            }
            "title" | "desc" | "metadata" | "defs" | "style" | "symbol" | "clippath" | "lineargradient" | "radialgradient" | "marker" | "filter" | "mask" | "pattern" => {}
            "text" => {
                let mut at = [0.0, 0.0];
                self.words(e, &m, &pen, &mut at, true);
            }
            _ => match self.outline(e) {
                Some((shapes, line)) => self.shapes(shapes, line, &m, &pen, &clip),
                None => self.whole = false,
            },
        }
    }

    /// The outlines of a shape, and whether it is only a line.
    fn outline(&self, e: &El) -> Option<(Lines, bool)> {
        let num = |k: &str, or: f32| self.said(e, k).and_then(|v| number(&v)).unwrap_or(or);
        let list = |k: &str| Numbers(e.get(k).unwrap_or("").as_bytes()).all().chunks_exact(2).map(|p| [p[0], p[1]]).collect::<Vec<_>>();
        Some((match &*e.tag {
            "path" => outlines(&self.said(e, "d").unwrap_or_default()),
            "circle" => vec![(round([num("cx", 0.0), num("cy", 0.0)], [num("r", 0.0); 2], 48), true)],
            "ellipse" => vec![(round([num("cx", 0.0), num("cy", 0.0)], [num("rx", 0.0), num("ry", 0.0)], 48), true)],
            "line" => return Some((vec![(vec![[num("x1", 0.0), num("y1", 0.0)], [num("x2", 0.0), num("y2", 0.0)]], false)], true)),
            "polyline" => vec![(list("points"), false)],
            "polygon" => vec![(list("points"), true)],
            "rect" => {
                let (x, y, w, h) = (num("x", 0.0), num("y", 0.0), num("width", 0.0), num("height", 0.0));
                let r = num("rx", num("ry", 0.0)).min(w / 2.0).min(h / 2.0).max(0.0);
                if w <= 0.0 || h <= 0.0 {
                    vec![]
                } else if r > 0.0 {
                    outlines(&format!("M{} {y}h{}a{r} {r} 0 0 1 {r} {r}v{}a{r} {r} 0 0 1 -{r} {r}h{}a{r} {r} 0 0 1 -{r} -{r}v{}a{r} {r} 0 0 1 {r} -{r}z", x + r, w - 2.0 * r, h - 2.0 * r, 2.0 * r - w, 2.0 * r - h))
                } else {
                    vec![(vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]], true)]
                }
            }
            _ => return None,
        }, false))
    }

    fn shapes(&mut self, own: Lines, line: bool, m: &Matrix, pen: &Pen, clip: &Clip) {
        let shapes: Lines = own.iter().filter(|s| s.0.len() > 1).map(|(p, c)| (p.iter().map(|p| put(m, *p)).collect(), *c)).collect();
        if !line {
            // One line through all outlines: the way back cancels out, and holes,
            // which run the other way round, stay open.
            // Those that lie apart are filled one by one: a bridge would show as a hair between them.
            // So are those that only touch, as the borders of a table do, and those that run the same way round and are opaque.
            let full = pen.fade[0] * match &pen.fill { Paint::Plain(c) => (c.0 & 255) as f32 / 255.0, _ => 1.0 };
            let solid = matches!(pen.fill, Paint::Plain(_)) && full * pen.alpha >= 0.999;
            let known: Vec<([f32; 4], bool)> = shapes.iter().map(|(p, _)| (bounds(p), (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); (a[0] - p[0][0]) * (b[1] - p[0][1]) - (b[0] - p[0][0]) * (a[1] - p[0][1]) }).sum::<f32>() > 0.0)).collect();
            let mut group: Vec<usize> = (0..shapes.len()).collect();
            fn root(g: &mut [usize], mut i: usize) -> usize { while g[i] != i { g[i] = g[g[i]]; i = g[i]; } i }
            for i in 0..shapes.len() { for k in 0..i {
                let ((a, x), (b, y)) = (known[i], known[k]);
                if a[2].min(b[2]) - a[0].max(b[0]) <= 0.05 || a[3].min(b[3]) - a[1].max(b[1]) <= 0.05 || solid && x == y { continue; }
                let (p, q) = (root(&mut group, i), root(&mut group, k)); group[p.max(q)] = p.min(q);
            } }
            let mut parts: Vec<Vec<usize>> = vec![vec![]; shapes.len()];
            for i in 0..shapes.len() { let r = root(&mut group, i); parts[r].push(i); }
            parts.retain(|p| !p.is_empty());
            if let (Some((by, soft, c)), Some((p, _))) = (pen.shadow, shapes.first()) {
                self.shadow(p, [m[0] * by[0] + m[2] * by[1], m[1] * by[0] + m[3] * by[1]], soft * (m[0] * m[3] - m[1] * m[2]).abs().sqrt(), faded(c, full));
            }
            for part in parts {
            let mut all: Vec<[f32; 2]> = vec![];
            for i in part {
                let p = &shapes[i].0;
                all.extend(p);
                all.push(p[0]);
                all.extend(all.first().copied());
            }
            if let Some(c) = clip {
                all = if all.len() > 3 { inside(&all, c) } else { vec![] };
            }
            if all.len() > 2 {
                match &pen.fill {
                    Paint::Plain(c) => self.area(all, faded(*c, pen.alpha * pen.fade[0])),
                    Paint::Blend(id) => {
                        let pts: Vec<[f32; 2]> = own.iter().flat_map(|s| s.0.iter().copied()).collect();
                        self.blend(&id.clone(), all, bounds(&pts), m, pen.alpha * pen.fade[0]);
                    }
                }
            }
            }
        }
        let k = (m[0] * m[3] - m[1] * m[2]).abs().sqrt();
        let alpha = pen.alpha * pen.fade[1];
        if pen.width * k <= 0.0 {
            return;
        }
        // A thick line that is cut keeps its cut: its whole width ends at the edge.
        let mut shapes = shapes;
        if let (Some(c), Paint::Plain(ink), true) = (clip, &pen.stroke, pen.width * k > 1.5 && pen.dash == 0.0) {
            let (r, edge) = (pen.width * k / 2.0, bounds(c));
            let mut rest: Lines = vec![];
            for (p, closed) in std::mem::take(&mut shapes) {
                let b = bounds(&p);
                let mut l: Vec<[f32; 2]> = vec![];
                for v in p.iter().chain(closed.then(|| &p[0])) { if l.last().is_none_or(|o: &[f32; 2]| (o[0] - v[0]).hypot(o[1] - v[1]) > 0.01) { l.push(*v); } }
                if l.len() < 2 || b[0] - r >= edge[0] && b[1] - r >= edge[1] && b[2] + r <= edge[2] && b[3] + r <= edge[3] { rest.push((p, closed)); continue; }
                let wide = [[edge[0] - r, edge[1] - r], [edge[2] + r, edge[1] - r], [edge[2] + r, edge[3] + r], [edge[0] - r, edge[3] + r]];
                let whole = within(&l, &wide);
                let ring = closed && whole.len() == 1 && whole[0].len() == l.len();
                for l in whole {
                let l: Vec<[f32; 2]> = l.iter().enumerate().filter(|(i, v)| *i == 0 || (l[i - 1][0] - v[0]).hypot(l[i - 1][1] - v[1]) > 1e-4).map(|x| *x.1).collect();
                if l.len() < 2 { continue; }
                let n = l.len();
                let out = |i: usize| { let (a, b) = (l[i], l[i + 1]); let d = (b[0] - a[0]).hypot(b[1] - a[1]); [(b[1] - a[1]) / d, (a[0] - b[0]) / d] };
                let beside = |i: usize, by: f32| { let ring = ring && n > 3; let (a, b) = (out(if i > 0 { i - 1 } else if ring { n - 2 } else { 0 }), out(if i + 1 < n { i } else if ring { 0 } else { n - 2 })); let t = by * r / (1.0 + a[0] * b[0] + a[1] * b[1]).max(0.5); [l[i][0] + (a[0] + b[0]) * t, l[i][1] + (a[1] + b[1]) * t] };
                let area: Vec<[f32; 2]> = (0..n).map(|i| beside(i, 1.0)).chain((0..n).rev().map(|i| beside(i, -1.0))).collect();
                self.area(inside(&area, c), faded(*ink, alpha));
                }
            }
            shapes = rest;
        }
        // Only what is inside of a shape that cuts things off.
        let shapes: Lines = match clip { Some(c) => shapes.into_iter().flat_map(|(mut p, closed)| { if closed { p.push(p[0]); } within(&p, c) }).map(|p| (p, false)).collect(), None => shapes };
        let ink = |stroke: Color| Ink { fill: Color(0), stroke, width: pen.width * k, dash: pen.dash * k };
        match &pen.stroke {
            Paint::Plain(c) => {
                let c = faded(*c, alpha);
                if c.visible() {
                    self.out.extend(shapes.into_iter().map(|(p, closed)| Prim::Path { pts: p.into(), closed, ink: ink(c) }.into()));
                }
            }
            // A line in many short pieces, each with its color.
            Paint::Blend(id) => {
                let pts: Vec<[f32; 2]> = own.iter().flat_map(|s| s.0.iter().copied()).collect();
                let Some(at) = self.ramp(id, bounds(&pts), m) else { return };
                for (mut p, closed) in shapes {
                    if closed {
                        p.push(p[0]);
                    }
                    let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
                    let piece = (p.windows(2).map(|w| far(w[0], w[1])).sum::<f32>() / 60.0).max(2.0);
                    let mut now: Option<(Color, Vec<[f32; 2]>)> = None;
                    for w in p.windows(2) {
                        let n = (far(w[0], w[1]) / piece).ceil().max(1.0) as usize;
                        let on = |i: usize| { let t = i as f32 / n as f32; [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t] };
                        for i in 0..n {
                            let (a, b) = (on(i), on(i + 1));
                            let c = faded(at([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]), alpha);
                            match &mut now {
                                Some((d, line)) if *d == c => line.push(b),
                                _ => {
                                    if let Some((d, line)) = now.replace((c, vec![a, b])) {
                                        self.out.push(Prim::Path { pts: line.into(), closed: false, ink: ink(d) }.into());
                                    }
                                }
                            }
                        }
                    }
                    if let Some((d, line)) = now {
                        self.out.push(Prim::Path { pts: line.into(), closed: false, ink: ink(d) }.into());
                    }
                }
            }
        }
    }
    /// The color of a linear gradient at a point of the page. In the middle of
    /// others, one color for all.
    fn ramp(&self, id: &str, b: [f32; 4], m: &Matrix) -> Option<impl Fn([f32; 2]) -> Color> {
        let stops = self.stops(id, 0);
        let g = *self.ids.get(id)?;
        let num = |k: &str, or: f32| g.get(k).and_then(number).unwrap_or(or);
        let to = if g.get("gradientunits") == Some("userSpaceOnUse") { *m } else { times(*m, [b[2] - b[0], 0.0, 0.0, b[3] - b[1], b[0], b[1]]) };
        let (p, q) = (put(&to, [num("x1", 0.0), num("y1", 0.0)]), put(&to, [num("x2", 1.0), num("y2", 0.0)]));
        let (d, middle) = ([q[0] - p[0], q[1] - p[1]], stops.get(stops.len() / 2)?.1);
        let long = d[0] * d[0] + d[1] * d[1];
        let flat = g.tag != "lineargradient" || long < 1e-6;
        Some(move |v: [f32; 2]| if flat { middle } else { between(&stops, ((v[0] - p[0]) * d[0] + (v[1] - p[1]) * d[1]) / long) })
    }
    /// A soft shadow, as thin areas that reach further and further.
    fn shadow(&mut self, p: &[[f32; 2]], by: [f32; 2], soft: f32, c: Color) {
        let b = bounds(p);
        let mut line: Vec<[f32; 2]> = vec![];
        for v in p {
            if line.last().is_none_or(|l| (l[0] - v[0]).hypot(l[1] - v[1]) > 0.05) {
                line.push(*v);
            }
        }
        while line.len() > 1 && (line[0][0] - line[line.len() - 1][0]).hypot(line[0][1] - line[line.len() - 1][1]) < 0.05 {
            line.pop();
        }
        let n = line.len();
        if n < 3 || !c.visible() {
            return;
        }
        let round = (0..n).map(|i| { let (a, b) = (line[i], line[(i + 1) % n]); a[0] * b[1] - b[0] * a[1] }).sum::<f32>().signum();
        let edge = |i: usize| { let (a, b) = (line[i % n], line[(i + 1) % n]); let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6); [(b[1] - a[1]) / l * round, (a[0] - b[0]) / l * round] };
        // Where an even share of a blurred edge lies.
        const SHARES: [f32; 6] = [1.38, 0.67, 0.21, -0.21, -0.67, -1.38];
        let small = (b[2] - b[0]).min(b[3] - b[1]) * 0.4;
        let thin = 1.0 - (1.0 - (c.0 & 255) as f32 / 255.0).powf(1.0 / SHARES.len() as f32);
        for s in SHARES {
            let d = (s * soft).max(-small);
            let pts = (0..n).map(|i| {
                let (a, b) = (edge(i + n - 1), edge(i));
                let k = d / (1.0 + a[0] * b[0] + a[1] * b[1]).max(0.5);
                [line[i][0] + (a[0] + b[0]) * k + by[0], line[i][1] + (a[1] + b[1]) * k + by[1]]
            }).collect();
            self.area(pts, faded(Color(c.0 | 255), thin));
        }
    }
    fn area(&mut self, pts: Vec<[f32; 2]>, c: Color) {
        if c.visible() && pts.len() > 2 {
            self.out.push(Prim::Path { pts: pts.into(), closed: true, ink: Ink::fill(c.0) }.into());
        }
    }

    /// Colors of a gradient with their places. One may take them from another.
    fn stops(&self, id: &str, deep: u32) -> Vec<(f32, Color)> {
        let Some(g) = self.ids.get(id) else { return vec![] };
        let mut last = 0.0f32;
        let own: Vec<_> = g.els().filter(|s| s.tag == "stop").map(|s| {
            last = self.said(s, "offset").and_then(|v| number(&v)).unwrap_or(0.0).clamp(last, 1.0);
            let a = self.said(s, "stop-opacity").and_then(|v| number(&v)).unwrap_or(1.0);
            (last, faded(self.said(s, "stop-color").and_then(|c| color(&c)).unwrap_or(Color(0xff)), a))
        }).collect();
        if own.is_empty() && deep < 5 { g.get("href").or(g.get("xlink:href")).map_or(vec![], |h| self.stops(h.trim_start_matches('#'), deep + 1)) } else { own }
    }
    /// Fills an outline with a gradient. It is laid down as plain areas, each
    /// over the one before it, so that no seams show between them.
    fn blend(&mut self, id: &str, all: Vec<[f32; 2]>, b: [f32; 4], m: &Matrix, alpha: f32) {
        let stops = self.stops(id, 0);
        let g = self.ids[id];
        let (Some(first), Some(last)) = (stops.first().copied(), stops.last().copied()) else { return };
        let ask = |k: &str| { let mut at = g; for _ in 0..5 { if let Some(v) = at.get(k) { return Some(v.to_string()); } at = self.ids.get(at.get("href").or(at.get("xlink:href"))?.trim_start_matches('#'))?; } None };
        let num = |k: &str, or: f32| ask(k).and_then(|v| number(&v)).unwrap_or(or);
        // From its own measures to the page.
        let mut to = if ask("gradientunits").as_deref() == Some("userSpaceOnUse") { *m } else { times(*m, [b[2] - b[0], 0.0, 0.0, b[3] - b[1], b[0], b[1]]) };
        if let Some(t) = ask("gradienttransform") {
            to = times(to, transform(&t));
        }
        let color_at = |t: f32| faded(between(&stops, t), alpha);
        // As many steps as there are shades between the colors.
        let far: u32 = stops.windows(2).map(|w| (0..4).map(|i| ((w[0].1 .0 >> (8 * i) & 255) as i32 - (w[1].1 .0 >> (8 * i) & 255) as i32).unsigned_abs()).max().unwrap_or(0)).sum();
        let n = (far / 3).clamp(2, 72);
        let seen = stops.iter().all(|s| s.1 .0 & 255 == 255) && alpha > 0.995;
        let step = |i: u32| first.0 + (last.0 - first.0) * i as f32 / n as f32;
        if g.tag == "lineargradient" {
            let (p, q) = (put(&to, [num("x1", 0.0), num("y1", 0.0)]), put(&to, [num("x2", 1.0), num("y2", 0.0)]));
            // Lines of one color stay at right angles to it only before a shape is stretched.
            let across = put(&to, [num("x1", 0.0) - (num("y2", 0.0) - num("y1", 0.0)), num("y1", 0.0) + (num("x2", 1.0) - num("x1", 0.0))]);
            let normal = [across[1] - p[1], p[0] - across[0]];
            let whole = (q[0] - p[0]) * normal[0] + (q[1] - p[1]) * normal[1];
            if whole.abs() < 1e-6 {
                return self.area(all, color_at(last.0));
            }
            // To the place at right angles to the lines of one color.
            let far = whole / (normal[0] * normal[0] + normal[1] * normal[1]);
            self.shade(all, Shade { from: p, to: [p[0] + normal[0] * far, p[1] + normal[1] * far], round: false, stops }, alpha);
        } else {
            let (c, r) = ([num("cx", 0.5), num("cy", 0.5)], num("r", 0.5));
            let (o, x, y) = (put(&to, c), put(&to, [c[0] + r, c[1]]), put(&to, [c[0], c[1] + r]));
            let (a, b) = ((x[0] - o[0]).hypot(x[1] - o[1]), (y[0] - o[0]).hypot(y[1] - o[1]));
            // A circle stays one unless it is stretched.
            if (a - b).abs() < 0.01 * a.max(b) {
                return self.shade(all, Shade { from: o, to: x, round: true, stops }, alpha);
            }
            if !seen {
                self.whole = false;
            }
            self.area(all.clone(), color_at(last.0));
            for i in (0..n).rev() {
                let k = step(i + 1);
                if k > 0.0 {
                    let by: Vec<_> = round(c, [r * k; 2], 40).into_iter().map(|p| put(&to, p)).collect();
                    self.area(inside(&all, &by), color_at((step(i) + k) / 2.0));
                }
            }
        }
    }

    fn shade(&mut self, pts: Vec<[f32; 2]>, by: Shade, alpha: f32) {
        self.out.push(Prim::Shade { pts: pts.into(), by: std::rc::Rc::new(by.moved(|p| p, alpha)) }.into());
    }

    /// Words, one after another, also those in a tspan.
    fn words(&mut self, e: &'a El, m: &Matrix, up: &Pen, at: &mut [f32; 2], first: bool) {
        let place = |s: &Self, k: &str| s.said(e, k).and_then(|v| length(&v, up.size, 0.0));
        for (i, (k, d)) in [("x", "dx"), ("y", "dy")].into_iter().enumerate() {
            at[i] = place(self, k).unwrap_or(at[i]) + place(self, d).unwrap_or(0.0);
        }
        let mut pen = up.clone();
        if !first {
            let v = self.said(e, "fill");
            pen.fill = self.paint(v, &up.fill, pen.ink);
            self.letters(e, &mut pen);
            if let Some(a) = self.said(e, "text-anchor") {
                pen.anchor = match &*a { "middle" => 1, "end" => 2, _ => 0 };
            }
        }
        let k = m[2].hypot(m[3]);
        // Words may be turned, but not mirrored or slanted.
        if m[0] * m[3] - m[1] * m[2] <= 0.0 || (m[0] * m[2] + m[1] * m[3]).abs() > 0.02 * k * k {
            self.whole = false;
            return;
        }
        let turn = m[1].atan2(m[0]);
        let ink = match &pen.fill { Paint::Plain(c) => *c, Paint::Blend(id) => { let s = self.stops(id, 0); s.get(s.len() / 2).map_or(Color(0), |s| s.1) } };
        let ink = faded(ink, pen.alpha * pen.fade[0]);
        // Where a line is centered, all of it counts.
        let runs: Vec<(String, Option<&'a El>)> = e.kids.iter().map(|i| match i { Item::Text(t) => (t.clone(), None), Item::El(c) => (c.text(), Some(c)) }).collect();
        let n = runs.len();
        let tidy = |i: usize, s: &str| { let mut t = s.split_whitespace().collect::<Vec<_>>().join(" "); if t.is_empty() { return if i > 0 && i + 1 < n && !s.is_empty() { " ".into() } else { t }; } if i > 0 && s.starts_with(char::is_whitespace) { t.insert(0, ' '); } if i + 1 < n && s.ends_with(char::is_whitespace) { t.push(' '); } t };
        let wide: f32 = runs.iter().enumerate().take_while(|(i, r)| *i == 0 || r.1.is_none_or(|c| c.get("x").is_none())).map(|(i, r)| { let mut p = pen.clone(); let mut gap = 0.0; if let Some(c) = r.1 { self.letters(c, &mut p); gap = self.said(c, "dx").and_then(|v| length(&v, pen.size, 0.0)).unwrap_or(0.0); } gap + p.face.width(&tidy(i, &r.0), p.size) }).sum();
        if first || self.said(e, "x").is_some() {
            at[0] -= wide * pen.anchor as f32 / 2.0;
        }
        for (i, (s, of)) in runs.iter().enumerate() {
            if let Some(c) = of {
                if c.tag == "tspan" || c.tag == "a" { let mut p = pen.clone(); if c.get("x").is_none() { p.anchor = 0; } self.words(c, m, &p, at, false); } else if c.tag != "title" { self.whole = false; }
                continue;
            }
            let t = tidy(i, s);
            if t.trim().is_empty() {
                at[0] += pen.face.width(&t, pen.size);
                continue;
            }
            let lead = t.len() - t.trim_start().len();
            let p = put(m, [at[0] + pen.face.width(&t[..lead], pen.size), at[1] + pen.drop * pen.size]);
            let (s, size): (std::rc::Rc<str>, f32) = (t.trim().into(), pen.size * k);
            self.out.push(if turn.abs() < 1e-3 { Prim::Text { x: p[0], y: p[1], s, size, face: pen.face, color: ink, align: 0 } } else { Prim::Turned { at: p, turn, s, size, face: pen.face, color: ink } }.into());
            at[0] += pen.face.width(&t, pen.size);
        }
    }
}
/// Which of the fonts here is nearest to a list of names.
fn family(f: &str) -> u8 {
    if let Some(f) = crate::fonts::among(f) { return f; }
    if f.contains("mono") || f.contains("Courier") { 2 } else if f.contains("serif") && !f.contains("sans") || f.contains("Times") || f.contains("Georgia") { 1 } else { 0 }
}
/// The parts of a line inside of an outline without dents.
fn within(p: &[[f32; 2]], by: &[[f32; 2]]) -> Vec<Vec<[f32; 2]>> {
    let turn: f32 = (0..by.len()).map(|i| { let (a, b) = (by[i], by[(i + 1) % by.len()]); a[0] * b[1] - b[0] * a[1] }).sum();
    let mut out: Vec<Vec<[f32; 2]>> = vec![];
    let mut on = false;
    for w in p.windows(2) {
        let (mut from, mut to) = (0.0f32, 1.0f32);
        for i in 0..by.len() {
            let (a, b) = (by[i], by[(i + 1) % by.len()]);
            let side = |v: [f32; 2]| ((b[0] - a[0]) * (v[1] - a[1]) - (b[1] - a[1]) * (v[0] - a[0])) * turn.signum();
            let (s, e) = (side(w[0]), side(w[1]));
            if s < 0.0 && e < 0.0 { to = -1.0; } else if s < 0.0 { from = from.max(s / (s - e)); } else if e < 0.0 { to = to.min(s / (s - e)); }
        }
        if from > to {
            on = false;
            continue;
        }
        let at = |t: f32| [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
        if !(on && from == 0.0) {
            out.push(vec![at(from)]);
        }
        out.last_mut().unwrap().push(at(to));
        on = to == 1.0;
    }
    out
}
fn faded(c: Color, k: f32) -> Color {
    Color(c.0 & 0xFFFF_FF00 | ((c.0 & 255) as f32 * k).round() as u32)
}
fn bounds(p: &[[f32; 2]]) -> [f32; 4] {
    p.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

#[cfg(test)]
mod tests {
    use super::*;
    fn made(s: &str) -> (Vec<Mark>, bool) {
        let mut out = vec![];
        let e = crate::dom::parse(s);
        let whole = draw(e.els().next().unwrap(), 0.0, 0.0, 100.0, 100.0, Color(0xff), &mut out);
        (out, whole)
    }
    // spec: document.svg
    #[test]
    fn styles_copies_and_words() {
        let (m, whole) = made(r##"<svg viewBox="0 0 10 10"><style>.a{fill:#ff0000} rect{fill:#00ff00}</style><defs><rect id="r" class="a" width="2" height="2"/></defs><use href="#r" x="3"/><rect width="1" height="1"/><text x="5" y="5" text-anchor="middle" font-size="2">Hi <tspan font-weight="bold">you</tspan></text></svg>"##);
        assert!(whole);
        let Prim::Path { pts, ink, .. } = &m[0].prim else { panic!() };
        assert_eq!((pts[0], ink.fill.0), ([30.0, 0.0], 0xff00_00ff));
        let Prim::Path { ink, .. } = &m[1].prim else { panic!() };
        assert_eq!(ink.fill.0, 0x00ff_00ff);
        let t: Vec<_> = m.iter().filter_map(|m| if let Prim::Text { x, s, face, .. } = &m.prim { Some((*x, &**s, face.bold)) } else { None }).collect();
        assert_eq!((t[0].1, t[1].1, t[1].2), ("Hi", "you", true));
        assert!(t[0].0 > 18.0 && t[0].0 < 25.0 && t[1].0 > 44.0, "{t:?}");
    }
    // spec: document.svg
    #[test]
    fn gradients_stay_gradients() {
        let (m, whole) = made(r##"<svg viewBox="0 0 10 10"><linearGradient id="g"><stop offset="0" stop-color="#000"/><stop offset="100%" stop-color="#fff"/></linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>"##);
        let Prim::Shade { by, .. } = &m[0].prim else { panic!() };
        assert!(whole && m.len() == 1 && !by.round);
        assert_eq!((by.at([0.0, 50.0]).0, by.at([50.0, 0.0]).0, by.at([100.0, 9.0]).0), (0xff, 0x8080_80ff, 0xffff_ffff));
        let (m, whole) = made(r##"<svg viewBox="0 0 10 10"><radialGradient id="g"><stop stop-color="red"/><stop offset="1" stop-color="blue"/></radialGradient><circle r="5" cx="5" cy="5" fill="url(#g)"/></svg>"##);
        assert!(whole && matches!(&m[0].prim, Prim::Shade { by, .. } if by.round && by.from == [50.0, 50.0]));
        assert!(!made(r##"<svg><rect filter="url(#f)" width="9" height="9"/></svg>"##).1);
        // A line takes on the colors that it goes through.
        let (m, _) = made(r##"<svg viewBox="0 0 10 10"><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="0" x2="10"><stop stop-color="#000"/><stop offset="1" stop-color="#fff"/></linearGradient><path d="M0 5H10" fill="none" stroke="url(#g)"/></svg>"##);
        assert!(m.len() > 20);
    }
    // spec: document.svg
    #[test]
    fn turned_words_and_shadows() {
        let (m, whole) = made(r##"<svg viewBox="0 0 100 100"><text transform="translate(50 50) rotate(90)" style="font: bold 10px serif" dominant-baseline="central" fill="lightsteelblue">Up</text></svg>"##);
        let Prim::Turned { at, turn, size, face, color, .. } = &m[0].prim else { panic!() };
        assert!(whole && (turn - std::f32::consts::FRAC_PI_2).abs() < 1e-3 && (at[0] - 46.5).abs() < 0.1 && *size == 10.0);
        assert_eq!((face.bold, face.font, color.0), (true, 1, 0xb0c4_deff));
        assert!(!made(r##"<svg><text transform="scale(-1 1)">Mirror</text></svg>"##).1);
        let (m, whole) = made(r##"<svg viewBox="0 0 100 100"><filter id="f"><feDropShadow dx="0" dy="4" stdDeviation="3" flood-color="#000" flood-opacity=".4"/></filter><circle cx="50" cy="50" r="20" fill="red" filter="url(#f)"/></svg>"##);
        assert!(whole && m.len() == 7);
    }
    // spec: document.svg
    #[test]
    fn a_label_goes_with_the_value_beside_it() {
        // Both end where they are held, though each has a size of its own.
        let at = |label: &str| { let (m, whole) = made(&format!(r##"<svg viewBox="0 0 100 100"><text x="90" y="50" text-anchor="end" font-size="10"><tspan font-size="5">{label}</tspan><tspan dx="7">12.10.2026</tspan></text></svg>"##)); assert!(whole);
            m.iter().filter_map(|m| if let Prim::Text { x, size, face, s, .. } = &m.prim { Some((*x, x + face.width(s, *size))) } else { None }).collect::<Vec<_>>() };
        let (a, b) = (at("Date"), at("Date of birth"));
        assert!((a[1].1 - 90.0).abs() < 0.1 && (b[1].1 - 90.0).abs() < 0.1, "{a:?} {b:?}");
        assert!((a[1].0 - a[0].1 - 7.0).abs() < 0.1 && (a[0].1 - b[0].1).abs() < 0.1 && b[0].0 < a[0].0);
    }
    #[test]
    fn a_corner_that_is_left_of_a_shape() {
        let (m, _) = made(r##"<svg viewBox="0 0 10 10"><clipPath id="c"><rect width="10" height="10"/></clipPath><g clip-path="url(#c)"><path d="M5 5L15 15L5 15Z" fill="#ff0000"/></g></svg>"##);
        assert_eq!(m.len(), 1);
    }
    #[test]
    fn borders_that_touch_are_filled_one_by_one() {
        // A frame of four strips, and a ring whose hole stays with it.
        let (m, _) = made(r##"<svg viewBox="0 0 10 10"><path d="M0 0h1v10h-1zM1 0h8v1h-8zM9 0h1v10h-1zM1 9h8v1h-8z"/></svg>"##);
        assert_eq!(m.len(), 4);
        let (m, _) = made(r##"<svg viewBox="0 0 10 10"><path d="M0 0h10v10h-10zM2 2v6h6v-6z"/></svg>"##);
        assert_eq!(m.len(), 1);
    }
    #[test]
    fn clipped() {
        let (m, whole) = made(r##"<svg viewBox="0 0 10 10"><clipPath id="c"><rect width="10" height="4"/></clipPath><g clip-path="url(#c)"><circle cx="5" cy="5" r="5"/></g></svg>"##);
        let Prim::Path { pts, .. } = &m[0].prim else { panic!() };
        assert!(whole && pts.iter().all(|p| p[1] <= 40.01));
        let (m, whole) = made(r##"<svg viewBox="0 0 10 10"><clipPath id="c"><rect width="10" height="4"/></clipPath><path clip-path="url(#c)" d="M1 2L5 9L9 2" fill="none" stroke="red"/></svg>"##);
        assert!(whole && m.len() == 2, "a line that leaves and comes back is two lines");
    }
}
