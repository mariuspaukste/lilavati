//! Pages as pixels, without a browser: so that Claude can see what it made,
//! and tests can compare the page with the PDF.
use crate::art::{number_pages, Ink, Prim};
use crate::deflate::png;
use crate::editor::Editor;
use crate::font::{u16be, u32be, Font};
use crate::image::{base64, decode, Picture as Photo};
use crate::model::*;
use std::collections::HashMap;

type P = [f32; 2];
/// Rows of samples in each row of pixels. Across, coverage is exact.
const FINE: usize = 5;

struct Canvas {
    w: usize,
    h: usize,
    rgb: Vec<u8>,
    cover: Vec<f32>,
    /// Outlines of letters, in parts of the font size.
    glyphs: HashMap<(usize, u16), Vec<Vec<P>>>,
}

impl Canvas {
    /// Fill shapes that may lie over each other.
    fn fill(&mut self, shapes: &[Vec<P>], c: Color, opacity: f32) {
        let a = (c.0 & 255) as f32 / 255.0 * opacity;
        let c = [24, 16, 8].map(|k| (c.0 >> k & 255) as f32);
        if a > 0.0 {
            self.fill_by(shapes, &|_, _| (c, a));
        }
    }
    /// The same, with a color and how much of it shows for each dot.
    fn fill_by(&mut self, shapes: &[Vec<P>], of: &dyn Fn(f32, f32) -> ([f32; 3], f32)) {
        let (mut top, mut low) = (f32::MAX, f32::MIN);
        for p in shapes.iter().flatten() {
            if !p[0].is_finite() || !p[1].is_finite() {
                return;
            }
            (top, low) = (top.min(p[1]), low.max(p[1]));
        }
        if low <= 0.0 || top >= self.h as f32 {
            return;
        }
        let (y0, y1) = (top.max(0.0) as usize, (low.ceil().max(0.0) as usize).min(self.h));
        // Edges by the row of samples that they begin in.
        let first = y0 * FINE;
        let rows = (y1 - y0) * FINE;
        let mut starts: Vec<Vec<(f32, f32, f32, i32)>> = vec![vec![]; rows + 1];
        for s in shapes {
            for i in 0..s.len() {
                let (p, q) = (s[i], s[(i + 1) % s.len()]);
                let (p, q, d) = if p[1] < q[1] { (p, q, 1) } else { (q, p, -1) };
                // Samples lie in the middle of their rows.
                let a = ((p[1] * FINE as f32 - 0.5).ceil().max(first as f32)) as usize;
                let b = (q[1] * FINE as f32 - 0.5).ceil();
                if b <= a as f32 || a - first >= rows {
                    continue;
                }
                let slope = (q[0] - p[0]) / (q[1] - p[1]);
                starts[a - first].push((p[0] + ((a as f32 + 0.5) / FINE as f32 - p[1]) * slope, slope / FINE as f32, b, d));
            }
        }
        let mut on: Vec<(f32, f32, f32, i32)> = vec![];
        for y in y0..y1 {
            let (mut left, mut right) = (self.w, 0);
            for k in 0..FINE {
                let r = (y - y0) * FINE + k;
                on.retain(|e| e.2 > (first + r) as f32);
                on.append(&mut starts[r]);
                on.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut wind = 0;
                for i in 0..on.len() {
                    let was = wind;
                    wind += on[i].3;
                    if was != 0 {
                        let (a, b) = (on[i - 1].0.clamp(0.0, self.w as f32), on[i].0.clamp(0.0, self.w as f32));
                        if b > a {
                            let (i, j) = (a as usize, (b.ceil() as usize).min(self.w));
                            (left, right) = (left.min(i), right.max(j));
                            for x in i..j {
                                self.cover[x] += (b.min(x as f32 + 1.0) - a.max(x as f32)) / FINE as f32;
                            }
                        }
                    }
                }
                on.iter_mut().for_each(|e| e.0 += e.1);
            }
            for x in left..right {
                let v = std::mem::take(&mut self.cover[x]).min(1.0);
                if v > 0.0 {
                    let (c, a) = of(x as f32 + 0.5, y as f32 + 0.5);
                    let v = v * a;
                    for (o, c) in self.rgb[(y * self.w + x) * 3..][..3].iter_mut().zip(c) {
                        *o = (*o as f32 + (c - *o as f32) * v + 0.5) as u8;
                    }
                }
            }
        }
    }

    fn stroke(&mut self, line: &[P], closed: bool, ink: &Ink, k: f32, opacity: f32) {
        let r = (ink.width * k / 2.0).max(0.35);
        let mut all: Vec<Vec<P>> = vec![];
        let mut pts = line.to_vec();
        if closed && pts.len() > 1 {
            pts.push(pts[0]);
        }
        let mut lines = vec![pts];
        if ink.dash > 0.0 {
            lines = dashes(&lines[0], ink.dash * k);
        }
        for l in &lines {
            for s in l.windows(2) {
                let (dx, dy) = (s[1][0] - s[0][0], s[1][1] - s[0][1]);
                let n = dx.hypot(dy);
                if n > 1e-4 {
                    let (x, y) = (-dy / n * r, dx / n * r);
                    all.push(vec![[s[0][0] + x, s[0][1] + y], [s[0][0] - x, s[0][1] - y], [s[1][0] - x, s[1][1] - y], [s[1][0] + x, s[1][1] + y]]);
                }
            }
            // Round ends and corners. Dashes are cut straight.
            if ink.dash == 0.0 && r > 0.6 {
                all.extend(l.iter().map(|p| round(p[0], p[1], r, r)));
            }
        }
        // Shapes on top of each other must turn the same way to add up.
        for s in &mut all {
            if (0..s.len()).map(|i| { let (a, b) = (s[i], s[(i + 1) % s.len()]); a[0] * b[1] - b[0] * a[1] }).sum::<f32>() < 0.0 {
                s.reverse();
            }
        }
        self.fill(&all, ink.stroke, opacity);
    }

    fn shape(&mut self, line: Vec<P>, closed: bool, ink: &Ink, k: f32, opacity: f32) {
        if ink.stroke.visible() && ink.width > 0.0 {
            let l = line.clone();
            if ink.fill.visible() {
                self.fill(&[line], ink.fill, opacity);
            }
            self.stroke(&l, closed, ink, k, opacity);
        } else if ink.fill.visible() {
            self.fill(&[line], ink.fill, opacity);
        }
    }

    fn prim(&mut self, p: &Prim, at: &dyn Fn(P) -> P, k: f32, opacity: f32, assets: &[std::rc::Rc<str>]) {
        match p {
            Prim::Rect { x, y, w, h, r, ink } => {
                let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
                let line: Vec<P> = if r < 0.01 {
                    vec![[*x, *y], [x + w, *y], [x + w, y + h], [*x, y + h]]
                } else {
                    let q = round(0.0, 0.0, r, r);
                    let n = q.len() / 4;
                    // round() starts at the right and goes down.
                    [[x + w - r, y + h - r], [x + r, y + h - r], [x + r, y + r], [x + w - r, y + r]].iter().enumerate().flat_map(|(i, c)| (0..=n).map(|j| { let p = q[(i * n + j) % q.len()]; [c[0] + p[0], c[1] + p[1]] }).collect::<Vec<_>>()).collect()
                };
                self.shape(line.into_iter().map(at).collect(), true, ink, k, opacity);
            }
            Prim::Ellipse { x, y, w, h, ink } => self.shape(round(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0).into_iter().map(at).collect(), true, ink, k, opacity),
            Prim::Path { pts, closed, ink } => self.shape(pts.iter().map(|p| at(*p)).collect(), *closed, ink, k, opacity),
            Prim::Text { x, y, s, size, face, color, align } => {
                let f = face.font();
                let mut x = x - [0.0, 0.5, 1.0][*align as usize] * face.width(s, *size);
                let slant = face.slant();
                let mut all = vec![];
                let mut last = '\n';
                let run = crate::shape::run(s, f);
                for p in run.iter().flat_map(|r| &r.glyphs) {
                    let o = self.glyphs.entry((face.file(), p.glyph)).or_insert_with(|| outline(f, p.glyph, 0));
                    all.extend(o.iter().map(|l| l.iter().map(|q| at([x + (p.x + q[0] + (q[1] + p.y) * slant) * size, y - (q[1] + p.y) * size])).collect::<Vec<P>>()));
                }
                for c in if run.is_some() { "".into() } else { crate::bidi::visual(s, f) }.chars() {
                    x += face.between(last, c) * size;
                    last = c;
                    let g = f.glyph(c);
                    if g == 0 && !c.is_whitespace() {
                        // The fonts don't have it. A browser may.
                        all.extend([vec![at([x + size * 0.08, y - size * 0.7]), at([x + size * 0.5, y - size * 0.7]), at([x + size * 0.5, *y]), at([x + size * 0.08, *y])]]);
                    } else {
                        let o = self.glyphs.entry((face.file(), g)).or_insert_with(|| outline(f, g, 0));
                        all.extend(o.iter().map(|l| l.iter().map(|p| at([x + (p[0] + p[1] * slant) * size, y - p[1] * size])).collect::<Vec<P>>()));
                    }
                    x += f.advance(c) * size;
                }
                self.fill(&all, *color, opacity);
            }
            Prim::Turned { at: o, turn, s, size, face, color } => {
                let (sin, cos) = turn.sin_cos();
                let text = Prim::Text { x: 0.0, y: 0.0, s: s.clone(), size: *size, face: *face, color: *color, align: 0 };
                self.prim(&text, &|p| at([o[0] + cos * p[0] - sin * p[1], o[1] + sin * p[0] + cos * p[1]]), k, opacity, assets);
            }
            Prim::Shade { pts, by } => {
                let by = by.moved(at, opacity);
                self.fill_by(&[pts.iter().map(|p| at(*p)).collect()], &|x, y| { let c = by.at([x, y]); ([24, 16, 8].map(|k| (c.0 >> k & 255) as f32), (c.0 & 255) as f32 / 255.0) });
            }
            Prim::Image { x, y, w, h, asset } => {
                let src = assets.get(*asset as usize).map_or("", |s| &**s);
                let frame = [[*x, *y], [x + w, *y], [x + w, y + h], [*x, y + h]].map(at);
                let Some(Photo::Raw { w: iw, h: ih, rgb, alpha }) = decode(&base64(src.split_once(',').map_or("", |s| s.1))) else {
                    // A photo, which only browsers and PDF readers unpack here.
                    self.fill(&[frame.to_vec()], Color(0xC9CF_DBFF), opacity);
                    self.stroke(&[frame[0], frame[2]], false, &Ink::line(0xFFFF_FFFF, 2.0), k, opacity);
                    self.stroke(&[frame[1], frame[3]], false, &Ink::line(0xFFFF_FFFF, 2.0), k, opacity);
                    return;
                };
                let (o, u, v) = (frame[0], [frame[1][0] - frame[0][0], frame[1][1] - frame[0][1]], [frame[3][0] - frame[0][0], frame[3][1] - frame[0][1]]);
                let det = u[0] * v[1] - u[1] * v[0];
                if det.abs() < 1e-6 {
                    return;
                }
                let of = |i: usize| frame.iter().map(move |p| p[i]);
                let lo = [0, 1].map(|i| of(i).fold(f32::MAX, f32::min).max(0.0) as usize);
                let hi = [(0, self.w), (1, self.h)].map(|(i, m)| (of(i).fold(0.0, f32::max).ceil() as usize).min(m));
                // Average what falls into one pixel, or a shrunk picture gets rough.
                let n = ((iw as f32 / u[0].hypot(u[1])).max(ih as f32 / v[0].hypot(v[1])).ceil() as i32).clamp(1, 6);
                for py in lo[1]..hi[1] {
                    for px in lo[0]..hi[0] {
                        let (mut sum, mut a) = ([0.0f32; 3], 0.0);
                        for i in 0..n * n {
                            let d = [px as f32 + ((i % n) as f32 + 0.5) / n as f32 - o[0], py as f32 + ((i / n) as f32 + 0.5) / n as f32 - o[1]];
                            let (s, t) = ((d[0] * v[1] - d[1] * v[0]) / det, (u[0] * d[1] - u[1] * d[0]) / det);
                            if !(0.0..1.0).contains(&s) || !(0.0..1.0).contains(&t) {
                                continue;
                            }
                            let q = (t * ih as f32) as usize * iw as usize + (s * iw as f32) as usize;
                            let w = alpha.as_ref().map_or(1.0, |a| a[q] as f32 / 255.0);
                            a += w;
                            (0..3).for_each(|c| sum[c] += rgb[q * 3 + c] as f32 * w);
                        }
                        if a > 0.0 {
                            let v = a / (n * n) as f32 * opacity;
                            for (o, c) in self.rgb[(py * self.w + px) * 3..][..3].iter_mut().zip(sum) {
                                *o = (*o as f32 + (c / a - *o as f32) * v + 0.5) as u8;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn round(x: f32, y: f32, rx: f32, ry: f32) -> Vec<P> {
    let n = ((rx.max(ry).max(1.0) * 6.0).sqrt() as usize * 4).clamp(12, 160);
    (0..n).map(|i| { let (s, c) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos(); [x + rx * c, y + ry * s] }).collect()
}
fn dashes(l: &[P], d: f32) -> Vec<Vec<P>> {
    let (mut out, mut left, mut on, mut now) = (vec![], d.max(0.5), true, vec![l[0]]);
    for s in l.windows(2) {
        let n = (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]);
        let mut at = 0.0;
        while n - at > left && out.len() < 20_000 {
            at += left;
            let p = [s[0][0] + (s[1][0] - s[0][0]) * at / n, s[0][1] + (s[1][1] - s[0][1]) * at / n];
            if on {
                now.push(p);
                out.push(std::mem::take(&mut now));
            } else {
                now = vec![p];
            }
            (on, left) = (!on, d.max(0.5));
        }
        left -= n - at;
        if on {
            now.push(s[1]);
        }
    }
    if on && now.len() > 1 {
        out.push(now);
    }
    out
}

/// The outline of a letter, curves as short lines, in parts of the font size.
pub fn outline(f: &Font, g: u16, depth: u8) -> Vec<Vec<P>> {
    let (loca, glyf) = (f.table(b"loca"), f.table(b"glyf"));
    let at = |g: usize| if u16be(f.table(b"head"), 50) == 1 { u32be(loca, g * 4) as usize } else { u16be(loca, g * 2) as usize * 2 };
    let b = &glyf[at(g as usize)..at(g as usize + 1)];
    let i16 = |o: usize| u16be(b, o) as i16 as f32;
    if b.len() < 10 {
        return vec![];
    }
    let mut out = vec![];
    if i16(0) < 0.0 {
        // Accented letters are put together from others.
        let mut i = 10;
        loop {
            let (flags, part) = (u16be(b, i), u16be(b, i + 2));
            i += 4;
            let (dx, dy) = if flags & 1 != 0 { i += 4; (i16(i - 4), i16(i - 2)) } else { i += 2; (b[i - 2] as i8 as f32, b[i - 1] as i8 as f32) };
            let two = |o: usize| i16(o) / 16384.0;
            let m = if flags & 8 != 0 { i += 2; [two(i - 2), 0.0, 0.0, two(i - 2)] } else if flags & 0x40 != 0 { i += 4; [two(i - 4), 0.0, 0.0, two(i - 2)] } else if flags & 0x80 != 0 { i += 8; [two(i - 8), two(i - 6), two(i - 4), two(i - 2)] } else { [1.0, 0.0, 0.0, 1.0] };
            if depth < 4 {
                for l in outline(f, part, depth + 1) {
                    out.push(l.into_iter().map(|p| [p[0] * m[0] + p[1] * m[2] + dx / f.units, p[0] * m[1] + p[1] * m[3] + dy / f.units]).collect());
                }
            }
            if flags & 0x20 == 0 {
                return out;
            }
        }
    }
    let ends: Vec<usize> = (0..u16be(b, 0) as usize).map(|k| u16be(b, 10 + k * 2) as usize).collect();
    let n = ends.last().map_or(0, |e| e + 1);
    let mut i = 10 + ends.len() * 2;
    i += 2 + u16be(b, i) as usize;
    let mut flags = vec![];
    while flags.len() < n {
        let v = b[i];
        i += 1;
        flags.push(v);
        if v & 8 != 0 {
            flags.extend(std::iter::repeat_n(v, b[i] as usize));
            i += 1;
        }
    }
    let mut axis = |short: u8, same: u8| -> Vec<f32> {
        let mut v = 0.0;
        flags[..n].iter().map(|f| {
            if f & short != 0 {
                v += if f & same != 0 { b[i] as f32 } else { -(b[i] as f32) };
                i += 1;
            } else if f & same == 0 {
                v += i16(i);
                i += 2;
            }
            v
        }).collect()
    };
    let (xs, ys) = (axis(2, 16), axis(4, 32));
    let mut from = 0;
    for e in ends {
        let c: Vec<(P, bool)> = (from..=e).map(|k| ([xs[k] / f.units, ys[k] / f.units], flags[k] & 1 == 1)).collect();
        from = e + 1;
        if c.len() < 2 {
            continue;
        }
        let mid = |a: P, b: P| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let mut now = if c[0].1 { c[0].0 } else if c[c.len() - 1].1 { c[c.len() - 1].0 } else { mid(c[0].0, c[c.len() - 1].0) };
        let mut line = vec![now];
        for k in 0..c.len() {
            let (p, on) = c[k];
            if on {
                line.push(p);
                now = p;
            } else {
                let (q, solid) = c[(k + 1) % c.len()];
                let end = if solid { q } else { mid(p, q) };
                for t in 1..=5 {
                    let t = t as f32 / 5.0;
                    let u = 1.0 - t;
                    line.push([u * u * now[0] + 2.0 * u * t * p[0] + t * t * end[0], u * u * now[1] + 2.0 * u * t * p[1] + t * t * end[1]]);
                }
                now = end;
            }
        }
        out.push(line);
    }
    out
}

/// What to make a picture of.
#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Page,
    Phone,
    Paper,
}
/// A page as a PNG, how tall all of it is, and how many pages there are.
pub struct Shot {
    pub png: Vec<u8>,
    pub from: f32,
    pub to: f32,
    pub tall: f32,
    pub pages: u32,
    /// Web content that only a browser draws in full.
    pub web: bool,
}

pub struct Tile { w: usize, h: usize, rgb: Vec<u8> }
/// Pictures beside and below each other, each with its name above it.
pub fn sheet(tiles: &[(String, Tile)], cols: usize) -> Vec<u8> {
    const GAP: usize = 18;
    const HEAD: usize = 30;
    let cols = cols.clamp(1, tiles.len().max(1));
    let wide = tiles.iter().map(|t| t.1.w).max().unwrap_or(1);
    let rows: Vec<usize> = tiles.chunks(cols).map(|r| r.iter().map(|t| t.1.h).max().unwrap_or(0) + HEAD + GAP).collect();
    let (w, h) = (cols * (wide + GAP) + GAP, rows.iter().sum::<usize>() + GAP);
    let mut c = Canvas { w, h, rgb: [0xd4, 0xd9, 0xe1].repeat(w * h), cover: vec![0.0; w + 1], glyphs: HashMap::new() };
    for (i, (name, t)) in tiles.iter().enumerate() {
        let (x, y) = (GAP + i % cols * (wide + GAP), GAP + rows[..i / cols].iter().sum::<usize>());
        let words = Prim::Text { x: 0.0, y: 0.0, s: name.as_str().into(), size: 17.0, face: crate::art::BOLD, color: Color(0x1b2230ff), align: 0 };
        c.prim(&words, &|q: P| [q[0] + x as f32, q[1] + y as f32 + 19.0], 1.0, 1.0, &[]);
        for r in 0..t.h { let to = ((y + HEAD + r) * w + x) * 3; c.rgb[to..to + t.w * 3].copy_from_slice(&t.rgb[r * t.w * 3..(r + 1) * t.w * 3]); }
    }
    png(w, h, &c.rgb)
}

impl Editor {
    /// Page `page` (from 0), `width` pixels wide, from `top` on and at most `most` pixels tall.
    pub fn shot(&mut self, view: View, page: u32, width: f32, top: f32, most: f32) -> Shot {
        let (t, from, to, tall, pages, web) = self.tile(view, page, width, top, most);
        Shot { png: png(t.w, t.h, &t.rgb), from, to, tall, pages, web }
    }
    /// The same as dots, to put several beside each other.
    pub fn tile(&mut self, view: View, page: u32, width: f32, top: f32, most: f32) -> (Tile, f32, f32, f32, u32, bool) {
        let was = (self.view, self.scale, self.viewing, self.current);
        let flowed = self.unflow();
        let paper = (view == View::Paper).then(|| self.to_paper());
        if view == View::Phone {
            (self.viewing, self.scale, self.view.w) = (true, 1.0, 390.0);
            self.reflow();
        } else {
            self.spread(300);
        }
        let p = self.doc.page;
        let page = page.min(p.count.max(1) - 1);
        let r = p.rect(page);
        let tall = self.heights.get(page as usize).map_or(p.h, |h| h + 16.0);
        let k = width / p.w;
        let top = top.clamp(0.0, (tall - 20.0).max(0.0));
        let end = tall.min(top + most / k);
        let (w, h) = (width.round().max(1.0) as usize, ((end - top) * k).round().max(1.0) as usize);
        let back = if p.color.visible() { p.color.0 } else { 0xFFFF_FFFF };
        let mut c = Canvas { w, h, rgb: [24, 16, 8].map(|s| (back >> s) as u8).repeat(w * h), cover: vec![0.0; w + 1], glyphs: HashMap::new() };
        let mut web = false;
        let nodes = self.doc.nodes.iter().zip(&self.doc.bounds).filter(|(n, b)| n.shown && (p.runs(n, page) || !n.every && b.hits(&Rect { y1: r.y0 + tall, ..r })));
        for (n, _) in nodes {
            web |= matches!(&n.kind, Kind::Html(t) if t.live == 1 || t.live == 3 || !t.run.is_empty());
            let y0 = if n.every { p.rect(p.at(n.center()[1])).y0 } else { r.y0 };
            let at = |q: P| { let q = n.to_world(q); [(q[0]) * k, (q[1] - y0 - top) * k] };
            for m in n.art.iter() {
                let own = number_pages(&m.prim, page + 1, p.count);
                c.prim(own.as_ref().unwrap_or(&m.prim), &at, k, n.opacity, &self.doc.assets);
            }
        }
        self.unflow();
        if let Some(s) = paper {
            self.to_screen(s);
        }
        (self.view, self.scale, self.viewing, self.current) = was;
        if flowed {
            self.reflow();
        }
        (Tile { w, h, rgb: c.rgb }, top, end, tall, p.count, web)
    }
}
