//! Looks a document over as a reader would meet it: on a page, on a phone and
//! on paper. Finds words that overlap, are hidden, cut off, tiny, faint or
//! missing from the fonts, so that nobody has to look through every page.
use crate::art::{place, Prim};
use crate::editor::Editor;
use crate::json::Json;
use crate::model::*;
use std::collections::HashSet;
use std::rc::Rc;

pub struct Problem {
    pub id: Id,
    /// "page", "phone" or "paper".
    pub layout: &'static str,
    /// Counted from 1.
    pub page: u32,
    pub what: &'static str,
    pub text: String,
}

struct Word {
    at: Rect,
    s: Rc<str>,
    size: f32,
    ink: Color,
    id: Id,
    /// On every page, where a cover may well hide it.
    every: bool,
    /// Place in the order of painting.
    order: usize,
}
struct Shape {
    at: Rect,
    fill: Color,
    order: usize,
}

const MOST: usize = 100;

fn light(c: Color) -> f32 {
    let f = |s: u32| {
        let v = (c.0 >> s & 255) as f32 / 255.0;
        if v <= 0.04 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(24) + 0.7152 * f(16) + 0.0722 * f(8)
}
fn over(top: Color, under: Color) -> Color {
    let a = (top.0 & 255) as f32 / 255.0;
    let mix = |s: u32| (((top.0 >> s & 255) as f32 * a + (under.0 >> s & 255) as f32 * (1.0 - a)).round() as u32) << s;
    Color(mix(24) | mix(16) | mix(8) | 255)
}
/// How well two colors stand apart, 1 to 21, as web guidelines count it.
fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
fn has(j: &Json, key: &str) -> bool {
    match j {
        Json::Arr(a) => a.iter().any(|v| has(v, key)),
        Json::Obj(o) => o.iter().any(|(k, v)| k == key || has(v, key)),
        _ => false,
    }
}
fn area(r: &Rect) -> f32 {
    (r.x1 - r.x0).max(0.0) * (r.y1 - r.y0).max(0.0)
}
fn common(a: &Rect, b: &Rect) -> Rect {
    Rect { x0: a.x0.max(b.x0), y0: a.y0.max(b.y0), x1: a.x1.min(b.x1), y1: a.y1.min(b.y1) }
}

impl Editor {
    /// Everything wrong with the words of this document, in all its layouts.
    pub fn check(&mut self) -> Vec<Problem> {
        let mut out = vec![];
        for t in self.doc.data.tables.iter().filter(|t| !t.error.is_empty()) {
            out.push(Problem { id: 0, layout: "page", page: 1, what: "error", text: format!("table {}: {}", t.name, t.error) });
        }
        self.script.missed();
        self.script.untranslated();
        self.script.failed();
        self.refresh();
        let known = |e: &str| self.doc.data.tables.iter().any(|t| *t.error == *e);
        for e in self.script.failed().into_iter().filter(|e| !known(e)) {
            out.push(Problem { id: 0, layout: "page", page: 1, what: "error", text: e });
        }
        let gaps = self.gaps.clone();
        for w in self.script.untranslated().into_iter().chain(gaps) {
            out.push(Problem { id: 0, layout: "page", page: 1, what: "not translated", text: w });
        }
        if *self.doc.data.payload != Json::Null {
            // A field that some rows have and others don't is no slip.
            let known = |k: &str| has(&self.doc.data.payload, k);
            for k in self.script.missed().into_iter().filter(|k| !known(k)) {
                out.push(Problem { id: 0, layout: "page", page: 1, what: "not in the payload", text: k });
            }
        }
        for n in &self.notes {
            out.push(Problem { id: 0, layout: "page", page: 1, what: "not understood", text: n.clone() });
        }
        let was = (self.view, self.scale, self.viewing, self.current);
        let flowed = self.unflow();
        let spread = self.spread(300);
        self.look_over("page", &mut out);
        if spread {
            self.unflow();
        }
        self.viewing = true;
        self.scale = 1.0;
        // A common phone, and about the smallest.
        for w in [390.0, 330.0] {
            self.view.w = w;
            self.reflow();
            if self.wide.is_some() && !self.doc.page.fixed {
                self.look_over("phone", &mut out);
            }
            self.unflow();
        }
        (self.view, self.scale, self.viewing, self.current) = was;
        let screen = self.to_paper();
        let spread = self.spread(300);
        self.look_over("paper", &mut out);
        if spread {
            self.unflow();
        }
        self.to_screen(screen);
        if flowed {
            self.reflow();
        }
        // What is wrong on the page as well as on paper is said once.
        let mut said = HashSet::new();
        out.retain(|p| said.insert((p.id, p.what, p.text.clone(), p.layout == "phone")));
        out.truncate(MOST);
        out
    }

    fn look_over(&self, layout: &'static str, out: &mut Vec<Problem>) {
        let page = self.doc.page;
        let (mut words, mut shapes) = (vec![], vec![]);
        let mut order = 0;
        for n in self.doc.nodes.iter().filter(|n| n.shown && n.opacity > 0.05 && !matches!(&n.kind, Kind::Html(t) if !t.run.is_empty() || matches!(t.live, 1 | 3) && t.paper.is_empty())) {
            let home = page.at(n.center()[1]) as f32;
            for p in if n.every { home as u32..page.count.min(50) } else { 0..1 } {
                let dy = if n.every { (p as f32 - home) * page.stride() } else { 0.0 };
                let n = Node { y: n.y + dy, ..n.clone() };
                for m in n.art.iter() {
                    order += 1;
                    match place(m, &n).prim {
                        Prim::Text { x, y, s, size, face, color, align } if color.visible() && !s.trim().is_empty() => {
                            // A page number is shorter than its name.
                            let shown = if s.contains("{page") { s.replace("{pages}", "99").replace("{page}", "99") } else { s.to_string() };
                            let w = face.width(&shown, size);
                            let x0 = x - w * align as f32 / 2.0;
                            if let Some(c) = crate::bidi::visual(&shown, face.font()).chars().find(|c| !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}') && !c.is_whitespace() && face.font().glyph(*c) == 0) {
                                // The browser may know the letter. The PDF doesn't.
                                out.push(Problem { id: n.id, layout: "paper", page: page.at(y) + 1, what: "missing letter", text: format!("{c} in {shown}") });
                            }
                            if n.rot == 0.0 {
                                words.push(Word { at: Rect { x0, y0: y - size * 0.7, x1: x0 + w, y1: y }, s: shown.into(), size, ink: color, id: n.id, every: n.every, order });
                            }
                        }
                        Prim::Rect { x, y, w, h, ink, .. } if ink.fill.visible() => shapes.push(Shape { at: Rect { x0: x, y0: y, x1: x + w, y1: y + h }, fill: ink.fill, order }),
                        Prim::Ellipse { x, y, w, h, ink } if ink.fill.visible() => {
                            let (dx, dy) = (w * 0.12, h * 0.12);
                            shapes.push(Shape { at: Rect { x0: x + dx, y0: y + dy, x1: x + w - dx, y1: y + h - dy }, fill: ink.fill, order });
                        }
                        // What lies under words on a picture or a free shape can't be told here.
                        Prim::Shade { pts, by } => {
                            let r = pts.iter().fold(Rect::EMPTY, |r, p| r.union(&Rect::new(*p, *p)));
                            let c = by.at([(r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0]);
                            if c.visible() { shapes.push(Shape { at: r, fill: Color(c.0 & 0xFFFF_FF00 | (c.0 & 255).min(229)), order }) }
                        }
                        Prim::Image { x, y, w, h, .. } => shapes.push(Shape { at: Rect { x0: x, y0: y, x1: x + w, y1: y + h }, fill: Color(0), order }),
                        Prim::Path { pts, ink, closed: true } if ink.fill.visible() => {
                            let r = pts.iter().fold(Rect::EMPTY, |r, p| r.union(&Rect { x0: p[0], y0: p[1], x1: p[0], y1: p[1] }));
                            shapes.push(Shape { at: r, fill: Color(0), order });
                        }
                        _ => {}
                    }
                }
            }
        }
        let mut tell = |w: &Word, what, text: String| {
            if out.len() < MOST * 3 {
                out.push(Problem { id: w.id, layout, page: if layout == "phone" && !page.single { 1 } else { page.at(w.at.y0) + 1 }, what, text });
            }
        };
        words.sort_by(|a, b| a.at.y0.total_cmp(&b.at.y0));
        shapes.sort_by(|a, b| a.at.y0.total_cmp(&b.at.y0));
        let tallest = shapes.iter().map(|s| s.at.y1 - s.at.y0).fold(0.0, f32::max);
        for (i, w) in words.iter().enumerate() {
            let own = area(&w.at).max(1.0);
            let sheet = page.rect(page.at(w.at.y0));
            if w.s.contains("[line ") || w.s.starts_with("echarts: ") || w.s.strip_prefix("line ").is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()) && r.contains(": ")) {
                tell(w, "error", w.s.to_string());
                continue;
            }
            if w.at.x0 < sheet.x0 - 1.0 || w.at.x1 > sheet.x1 + 1.0 || (w.at.y0 < sheet.y0 - 1.0 || w.at.y1 > sheet.y1 + 1.0) && layout != "phone" {
                tell(w, "cut off", w.s.to_string());
            }
            if w.size < if layout == "phone" { 8.5 } else { 7.0 } && !page.fixed && !(w.s.chars().count() < 6 && words.iter().any(|o| o.id == w.id && o.size > w.size * 1.3)) {
                // Raised and lowered signs next to larger words are meant to be small.
                tell(w, "tiny", w.s.to_string());
            }
            for o in words[i + 1..].iter().take_while(|o| o.at.y0 < w.at.y1) {
                let c = common(&w.at, &o.at);
                if c.x1 - c.x0 > 2.5 && c.y1 - c.y0 > 1.5 && area(&c) > 0.04 * own.min(area(&o.at)) {
                    tell(w, "overlap", format!("{} / {}", w.s, o.s));
                }
            }
            // Shapes that start above it and could reach it.
            let to = shapes.partition_point(|s| s.at.y0 <= w.at.y1);
            let from = shapes.partition_point(|s| s.at.y0 < w.at.y0 - tallest);
            let near = || shapes[from..to].iter().filter(|s| s.at.y1 > w.at.y0 && s.at.x0 < w.at.x1 && s.at.x1 > w.at.x0);
            if near().any(|s| s.order > w.order && !w.every && s.fill.0 & 255 > 230 && area(&common(&s.at, &w.at)) > 0.3 * own) {
                tell(w, "covered", w.s.to_string());
                continue;
            }
            let mut under: Vec<&Shape> = near().filter(|s| s.order < w.order && area(&common(&s.at, &w.at)) > 0.6 * own).collect();
            under.sort_by_key(|s| s.order);
            let mut back = Some(over(page.color, Color(0xffff_ffff)));
            for s in under {
                back = if s.fill.0 == 0 { None } else if s.fill.0 & 255 == 255 { Some(s.fill) } else { back.map(|b| over(s.fill, b)) };
            }
            if w.s.chars().any(char::is_alphanumeric) && back.is_some_and(|b| contrast(over(w.ink, b), b) < 2.2) {
                tell(w, "faint", w.s.to_string());
            }
        }
    }
}

impl Problem {
    pub fn json(&self) -> Json {
        let o = Json::obj().with("problem", self.what).with("in", self.layout).with("page", self.page as f64).with("text", &*self.text);
        if self.id > 0 { o.with("id", self.id as f64) } else { o }
    }
}
