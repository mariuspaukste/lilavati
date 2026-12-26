//! What stands on a page, as drawing orders.
use super::tags::Tag;
use super::objects::text_string;
use super::Ctx;
use crate::art::{Ink, Prim};
use crate::font::Face;
use crate::model::*;
use std::fmt::Write;

pub(super) fn rgb(c: Color) -> [f32; 3] {
    [24, 16, 8].map(|s| (c.0 >> s & 255) as f32 / 255.0)
}

impl Ctx {
    pub(super) fn alpha(&mut self, o: &mut String, a: f32) {
        let a = (a * 255.0).round() as u8;
        if !self.alphas.contains(&a) {
            self.alphas.push(a);
        }
        let _ = writeln!(o, "/A{a} gs");
    }
    pub(super) fn paint(&mut self, o: &mut String, ink: &Ink, closed: bool, opacity: f32, path: &str) {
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
    pub(super) fn word(&mut self, o: &mut String, [x, y]: [f32; 2], turn: f32, s: &str, size: f32, face: Face, color: Color, opacity: f32) {
        let (sin, cos) = turn.sin_cos();
        let lean = face.slant();
        let [r, g, b] = rgb(color);
        self.alpha(o, (color.0 & 255) as f32 / 255.0 * opacity);
        let f = face.font();
        if let Some(run) = crate::shape::run(s, f) {
            // The glyphs don't stand in the order of the letters, so the text says itself what it is.
            let _ = write!(o, "/Span <</ActualText{}>> BDC\nBT {r:.3} {g:.3} {b:.3} rg /F{} {size:.3} Tf {:.4} {:.4} {:.4} {:.4} {x:.3} {y:.3} Tm [<", text_string(s), face.file(), cos, sin, lean * cos + sin, lean * sin - cos);
            let (mut pen, mut high) = (0.0, 0.0);
            let used = self.used.entry(face.file()).or_default();
            for p in &run.glyphs {
                if (p.y - high).abs() > 0.0005 { high = p.y; let _ = write!(o, ">] TJ {:.3} Ts [<", high * size); }
                if (p.x - pen).abs() > 0.0005 { let _ = write!(o, "> {:.0} <", (pen - p.x) * 1000.0); }
                used.entry(p.glyph).or_insert(p.from);
                let _ = write!(o, "{:04X}", p.glyph);
                pen = p.x + f.glyph_width(p.glyph);
            }
            o.push_str(">] TJ 0 Ts ET\nEMC\n");
            return;
        }
        let s = &*crate::bidi::visual(s, f);
        // A character that no font has is drawn as a box and says what it is.
        let gone = s.chars().any(|c| f.glyph(c) == 0);
        let mut boxes = vec![];
        if gone {
            let _ = writeln!(o, "/Span <</ActualText{}>> BDC", text_string(s));
        }
        let _ = write!(o, "BT {r:.3} {g:.3} {b:.3} rg /F{} {size:.3} Tf {:.4} {:.4} {:.4} {:.4} {x:.3} {y:.3} Tm [<", face.file(), cos, sin, lean * cos + sin, lean * sin - cos);
        let mut done = 0.0;
        let mut last = '\n';
        for c in s.chars() {
            let g = f.glyph(c);
            let wide = f.advance(c);
            let near = face.between(last, c);
            last = c;
            if near != 0.0 {
                done += near;
                let _ = write!(o, "> {:.0} <", -near * 1000.0);
            }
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
    pub(super) fn prim(&mut self, o: &mut String, p: &Prim, opacity: f32) {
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
pub(super) fn words(art: &[Prim]) -> String {
    let all: Vec<&str> = art.iter().filter_map(|p| if let Prim::Text { s, .. } | Prim::Turned { s, .. } = p { Some(s.trim()).filter(|s| !s.is_empty()) } else { None }).collect();
    all.join(" ")
}

impl Ctx {
    pub(super) fn tag(&mut self, o: &mut String, role: &str) -> u32 {
        let id = self.marked;
        self.marked += 1;
        let _ = writeln!(o, "/{role} <</MCID {id}>> BDC");
        id
    }
    /// Draw an element and say what it is.
    pub(super) fn node(&mut self, o: &mut String, n: &Node, art: &[Prim], head: Option<u8>, page: usize, cells: &[crate::grid::Box]) {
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
