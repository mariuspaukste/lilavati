//! Inline SVG as drawing marks, so icons stay sharp in a PDF. Shapes, paths,
//! groups and transforms are drawn. Gradients, text and filters are not.
use crate::art::{Ink, Mark, Prim};
use crate::css::{color, declarations};
use crate::dom::El;
use crate::model::Color;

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

#[derive(Clone, Copy)]
struct Pen {
    fill: Color,
    stroke: Color,
    width: f32,
    alpha: f32,
}

/// Whether everything in it could be drawn.
pub(crate) fn draw(e: &El, x: f32, y: f32, w: f32, h: f32, ink: Color, out: &mut Vec<Mark>) -> bool {
    let b = Numbers(e.get("viewbox").unwrap_or("").as_bytes()).all();
    let view = if b.len() == 4 && b[2] > 0.0 && b[3] > 0.0 { [b[0], b[1], b[2], b[3]] } else { [0.0, 0.0, w, h] };
    let k = (w / view[2]).min(h / view[3]);
    let m = [k, 0.0, 0.0, k, x + (w - view[2] * k) / 2.0 - view[0] * k, y + (h - view[3] * k) / 2.0 - view[1] * k];
    let pen = Pen { fill: Color(0xff), stroke: Color(0), width: 1.0, alpha: 1.0 };
    walk(e, m, pen, ink, 0, out)
}

fn walk(e: &El, m: Matrix, up: Pen, ink: Color, depth: u32, out: &mut Vec<Mark>) -> bool {
    let mut pen = up;
    let style = e.get("style").map(declarations).unwrap_or_default();
    let get = |k: &str| style.iter().find(|s| s.0 == k).map(|s| &*s.1).or(e.get(k));
    let mut whole = true;
    let mut paint = |k: &str, was: Color| match get(k) {
        None => was,
        Some("currentColor" | "currentcolor") => ink,
        Some(v) => color(v).unwrap_or_else(|| {
            whole = false;
            was
        }),
    };
    (pen.fill, pen.stroke) = (paint("fill", pen.fill), paint("stroke", pen.stroke));
    let num = |k: &str, or: f32| get(k).and_then(|v| Numbers(v.as_bytes()).next()).unwrap_or(or);
    pen.width = num("stroke-width", pen.width);
    pen.alpha *= num("opacity", 1.0).clamp(0.0, 1.0);
    let m = get("transform").map_or(m, |t| times(m, transform(t)));
    let list = |k: &str| Numbers(e.get(k).unwrap_or("").as_bytes()).all().chunks_exact(2).map(|p| [p[0], p[1]]).collect::<Vec<_>>();
    let round = |cx: f32, cy: f32, rx: f32, ry: f32| (0..48).map(|i| (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| [cx + rx * c, cy + ry * s]).collect::<Vec<_>>();
    let shapes: Vec<(Vec<[f32; 2]>, bool)> = match &*e.tag {
        "svg" | "g" | "a" if depth < 20 => {
            for k in e.els() {
                whole &= walk(k, m, pen, ink, depth + 1, out);
            }
            return whole;
        }
        "title" | "desc" | "metadata" => return true,
        "path" => outlines(e.get("d").unwrap_or("")),
        "circle" => vec![(round(num("cx", 0.0), num("cy", 0.0), num("r", 0.0), num("r", 0.0)), true)],
        "ellipse" => vec![(round(num("cx", 0.0), num("cy", 0.0), num("rx", 0.0), num("ry", 0.0)), true)],
        "line" => vec![(vec![[num("x1", 0.0), num("y1", 0.0)], [num("x2", 0.0), num("y2", 0.0)]], false)],
        "polyline" => vec![(list("points"), false)],
        "polygon" => vec![(list("points"), true)],
        "rect" => {
            let (x, y, w, h) = (num("x", 0.0), num("y", 0.0), num("width", 0.0), num("height", 0.0));
            let r = num("rx", num("ry", 0.0)).min(w / 2.0).min(h / 2.0).max(0.0);
            if r > 0.0 {
                let d = format!("M{} {y}h{}a{r} {r} 0 0 1 {r} {r}v{}a{r} {r} 0 0 1 -{r} {r}h{}a{r} {r} 0 0 1 -{r} -{r}v{}a{r} {r} 0 0 1 {r} -{r}z", x + r, w - 2.0 * r, h - 2.0 * r, 2.0 * r - w, 2.0 * r - h);
                outlines(&d)
            } else {
                vec![(vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]], true)]
            }
        }
        _ => return false,
    };
    let shapes: Vec<(Vec<[f32; 2]>, bool)> = shapes.into_iter().filter(|s| s.0.len() > 1).map(|(p, c)| (p.into_iter().map(|p| put(&m, p)).collect(), c)).collect();
    let fade = |c: Color, k: &str| Color(c.0 & 0xFFFF_FF00 | ((c.0 & 255) as f32 * pen.alpha * num(k, 1.0).clamp(0.0, 1.0)).round() as u32);
    let fill = fade(pen.fill, "fill-opacity");
    if fill.visible() && e.tag != "line" {
        // One line through all outlines: the way back cancels out, and holes,
        // which run the other way round, stay open.
        let mut all: Vec<[f32; 2]> = vec![];
        for (p, _) in &shapes {
            all.extend(p);
            all.push(p[0]);
            all.extend(all.first().copied());
        }
        if all.len() > 3 {
            out.push(Prim::Path { pts: all.into(), closed: true, ink: Ink::fill(fill.0) }.into());
        }
    }
    let stroke = fade(pen.stroke, "stroke-opacity");
    let width = pen.width * (m[0] * m[3] - m[1] * m[2]).abs().sqrt();
    if stroke.visible() && width > 0.0 {
        for (p, closed) in shapes {
            out.push(Prim::Path { pts: p.into(), closed, ink: Ink { fill: Color(0), stroke, width, dash: 0.0 } }.into());
        }
    }
    whole
}
