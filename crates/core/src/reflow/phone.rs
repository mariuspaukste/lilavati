//! Phone layout for documents made by a script. The script said which things
//! belong together, in rows, cards and columns, so nothing has to be guessed
//! from where they ended up on the wide page.
use super::{longest, shrink, Flow, EDGE, GAP};
use crate::json::Json;
use crate::model::*;
use std::collections::HashMap;

/// How a script grouped its elements, from top to bottom.
#[derive(Clone, PartialEq, Debug)]
pub struct Groups {
    gap: f32,
    margin: f32,
    parts: Vec<Part>,
}
#[derive(Clone, PartialEq, Debug)]
struct Part {
    what: What,
    before: f32,
    /// The narrowest it can be and still be read, if the script knows.
    least: f32,
}
#[derive(Clone, PartialEq, Debug)]
enum What {
    One(Id),
    Card { id: Id, pad: f32, gap: f32, parts: Vec<Part> },
    Row { gap: f32, align: f32, parts: Vec<Part> },
    Column { gap: f32, parts: Vec<Part> },
    Space(f32),
    Break,
}
/// Below this, lines of a paragraph get too short to read well.
const PARAGRAPH: f32 = 190.0;
const WIDE: f32 = 300.0;

impl Groups {
    pub fn read(j: &Json) -> Groups {
        let num = |j: &Json, k: &str| j.get(k).and_then(Json::num).unwrap_or(0.0) as f32;
        fn parts(j: &Json, num: &dyn Fn(&Json, &str) -> f32) -> Vec<Part> {
            j.get("items").and_then(Json::arr).unwrap_or(&[]).iter().map(|c| {
                let id = num(c, "n") as Id;
                let what = match c.get("k").and_then(Json::str) {
                    Some("card") => What::Card { id, pad: num(c, "pad"), gap: num(c, "gap"), parts: parts(c, num) },
                    Some("row") => What::Row { gap: num(c, "gap"), align: match c.get("align").and_then(Json::str) { Some("center") => 0.5, Some("bottom") => 1.0, _ => 0.0 }, parts: parts(c, num) },
                    Some("column") => What::Column { gap: num(c, "gap"), parts: parts(c, num) },
                    Some("space") => What::Space(num(c, "h")),
                    Some("break") => What::Break,
                    _ => What::One(id),
                };
                Part { what, before: num(c, "before"), least: num(c, "least") }
            }).collect()
        }
        let mut all = parts(j, &num);
        // Notes for the feet of pages come at the end.
        for (i, f) in j.get("feet").and_then(Json::arr).unwrap_or(&[]).iter().enumerate() {
            all.push(Part { what: What::One(num(f, "n") as Id), before: if i == 0 { 20.0 } else { -8.0 }, least: 0.0 });
        }
        Groups { gap: num(j, "gap"), margin: num(j, "margin"), parts: all }
    }
}

struct Phone<'f, 'a, 'b> {
    f: &'f mut Flow<'a>,
    at: HashMap<Id, usize>,
    build: &'b mut dyn FnMut(&mut Node),
}

impl Flow<'_> {
    /// Lay everything out `w` wide, `feet` last. Gives the height.
    pub(super) fn grouped(&mut self, g: &Groups, feet: &[usize], w: f32, build: &mut dyn FnMut(&mut Node)) -> f32 {
        let at = self.from.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let page = self.page_w;
        let edge = if g.margin < 1.0 { 0.0 } else { EDGE };
        let mut p = Phone { f: self, at, build };
        let top = if edge > 0.0 { g.margin.clamp(EDGE, 24.0) } else { 0.0 };
        let mut y = top + p.stack(&g.parts, g.gap, [edge, top, w - 2.0 * edge], [g.margin, page - 2.0 * g.margin]);
        // Footers come once, at the end.
        for i in feet {
            if p.f.from[*i].shown {
                y += 24.0;
                y += p.f.set(*i, EDGE, y, w - 2.0 * EDGE, p.build);
            }
        }
        y
    }
}

impl Phone<'_, '_, '_> {
    fn node(&self, id: Id) -> Option<(usize, &Node)> {
        let i = *self.at.get(&id)?;
        Some((i, &self.f.from[i])).filter(|(_, n)| n.shown)
    }
    /// Left edge and width on the wide page.
    fn span(&self, p: &Part) -> [f32; 2] {
        match &p.what {
            What::One(id) | What::Card { id, .. } => self.node(*id).map_or([0.0; 2], |(_, n)| [n.x, n.w]),
            What::Row { parts, .. } | What::Column { parts, .. } => {
                let (mut a, mut b) = (f32::MAX, f32::MIN);
                for s in parts.iter().map(|p| self.span(p)).filter(|s| s[1] > 0.0) {
                    (a, b) = (a.min(s[0]), b.max(s[0] + s[1]));
                }
                if b > a { [a, b - a] } else { [0.0; 2] }
            }
            _ => [0.0; 2],
        }
    }
    /// The narrowest this can be and still be read. Single lines longer than
    /// `words_from` may wrap.
    fn least(&self, p: &Part, words_from: f32) -> f32 {
        let most = |parts: &[Part]| parts.iter().map(|p| self.least(p, words_from)).fold(0.0, f32::max);
        match &p.what {
            What::One(id) => {
                let Some((_, n)) = self.node(*id) else { return 0.0 };
                if p.least > 0.0 {
                    return p.least.min(n.w);
                }
                match &n.kind {
                    Kind::Text(t) => {
                        let words = longest(n) * shrink(t.size) / t.size + 2.0;
                        if t.size >= 20.0 { words.min(WIDE) } else { words.min(if n.h < n.line() * 1.5 { words_from } else { PARAGRAPH }) }
                    }
                    Kind::Input(_) | Kind::Image { .. } => n.w.min(140.0),
                    Kind::Rect { .. } | Kind::Ellipse | Kind::Path { .. } => n.w.min(40.0),
                    _ => n.w.min(WIDE),
                }
            }
            What::Card { pad, parts, .. } => most(parts) + 2.0 * pad.min(14.0),
            What::Row { parts, .. } | What::Column { parts, .. } => most(parts),
            _ => 0.0,
        }
    }
    /// One below the other. `to` is left, top and width here, `was` left and width on the wide page.
    fn stack(&mut self, parts: &[Part], gap: f32, to: [f32; 3], was: [f32; 2]) -> f32 {
        let (mut y, mut any) = (to[1], false);
        for p in parts {
            match p.what {
                What::Space(h) => y += h.min(28.0),
                What::Break => y += if any { 20.0 } else { 0.0 },
                _ => {
                    let from = if any { y + gap.min(14.0) + p.before.min(14.0) } else { y };
                    let h = self.put(p, [to[0], from, to[2]], was, false);
                    // What is hidden leaves no gap.
                    if h > 0.0 {
                        (y, any) = (from + h, true);
                    }
                }
            }
        }
        y - to[1]
    }
    /// Put something in its place and say how tall it is. `fell` tells that it
    /// stood beside others and is now below them.
    fn put(&mut self, p: &Part, to: [f32; 3], was: [f32; 2], fell: bool) -> f32 {
        let [x, y, w] = to;
        match &p.what {
            What::One(id) => {
                let Some((i, n)) = self.node(*id) else { return 0.0 };
                // Something narrower than its place keeps its width and its side.
                let own = !fell && n.w < was[1] * 0.98;
                let nw = if own { n.w.min(w) } else { w };
                let side = if own { ((n.x - was[0]) / (was[1] - n.w).max(1.0)).clamp(0.0, 1.0) } else { 0.0 };
                let mut h = self.f.set(i, x + (w - nw) * side, y, nw, self.build);
                // There is no right side to stand on any more.
                if let (true, Kind::Text(t)) = (fell, &mut self.f.out[i].kind) {
                    if t.align == 2 {
                        t.align = 0;
                        (self.build)(&mut self.f.out[i]);
                        h = self.f.out[i].h;
                    }
                }
                if self.f.out[i].shown { h } else { 0.0 }
            }
            What::Card { id, pad, gap, parts } => {
                let Some((i, n)) = self.node(*id) else { return 0.0 };
                let was = [n.x + pad, n.w - 2.0 * pad];
                let pad = pad.min(14.0);
                self.f.set(i, x, y, w, self.build);
                let h = self.stack(parts, *gap, [x + pad, y + pad, (w - 2.0 * pad).max(20.0)], was) + 2.0 * pad;
                self.tall(i, h);
                h
            }
            What::Column { gap, parts } => {
                if fell { self.fallen(parts, *gap, to, was) } else { self.stack(parts, *gap, to, self.span_or(p, was)) }
            }
            What::Row { gap, align, parts } => self.row(parts, *gap, *align, to),
            _ => 0.0,
        }
    }
    fn span_or(&self, p: &Part, was: [f32; 2]) -> [f32; 2] {
        let s = self.span(p);
        if s[1] > 0.0 { s } else { was }
    }
    /// A column that stood beside something: its words turn to the left too.
    fn fallen(&mut self, parts: &[Part], gap: f32, to: [f32; 3], was: [f32; 2]) -> f32 {
        let (mut y, mut any) = (to[1], false);
        for p in parts {
            let from = if any { y + gap.min(14.0) + p.before.min(14.0) } else { y };
            let text = matches!(p.what, What::One(id) if self.node(id).is_some_and(|(_, n)| matches!(n.kind, Kind::Text(_))));
            let own = self.span_or(p, was);
            let h = if let What::Space(h) = p.what { h.min(28.0) } else { self.put(p, [to[0], from, to[2]], own, text) };
            if h > 0.0 {
                (y, any) = (from + h, true);
            }
        }
        y - to[1]
    }
    fn tall(&mut self, i: usize, h: f32) {
        self.f.out[i].h = h;
        (self.build)(&mut self.f.out[i]);
    }
    fn row(&mut self, parts: &[Part], gap: f32, align: f32, to: [f32; 3]) -> f32 {
        let [x, y, w] = to;
        let gap = gap.min(GAP);
        let parts: Vec<&Part> = parts.iter().filter(|p| self.span(p)[1] > 0.0).collect();
        // Small cards may wrap a line rather than each take a whole row.
        let cards = parts.len() > 2 && parts.iter().all(|p| matches!(p.what, What::Card { .. }));
        let need: Vec<f32> = parts.iter().map(|p| self.least(p, if cards { 124.0 } else { PARAGRAPH }).max(if cards { 96.0 } else { 0.0 }).min(w)).collect();
        // Which of them still stand side by side.
        let mut lines: Vec<Vec<usize>> = vec![];
        let most = need.iter().copied().fold(0.0, f32::max);
        let fits = ((w + gap) / (most + gap).max(1.0)) as usize;
        if need.iter().sum::<f32>() + gap * (parts.len().max(1) - 1) as f32 <= w {
            lines.push((0..parts.len()).collect());
        } else if parts.len() > 2 && fits >= 2 {
            // Like a grid, without one left over if that can be helped.
            let n = if fits > 2 && parts.len() % fits == 1 { fits - 1 } else { fits };
            lines = (0..parts.len()).collect::<Vec<_>>().chunks(n).map(<[usize]>::to_vec).collect();
        } else {
            let mut used = f32::MAX;
            for (i, n) in need.iter().enumerate() {
                if used + gap + n > w {
                    lines.push(vec![]);
                    used = -gap;
                }
                used += gap + n;
                lines.last_mut().unwrap().push(i);
            }
        }
        let mut at = y;
        for (k, line) in lines.iter().enumerate() {
            if k > 0 {
                at += gap;
            }
            let spare = (w - gap * (line.len() - 1) as f32 - line.iter().map(|i| need[*i]).sum::<f32>()).max(0.0);
            let all: f32 = line.iter().map(|i| self.span(parts[*i])[1]).sum();
            let grid = lines.len() > 1 && line.len() > 1 && parts.len() > 2;
            let mut px = x;
            let mut put = vec![];
            for i in line {
                let span = self.span(parts[*i]);
                let pw = if grid { (w - gap * (line.len() - 1) as f32) / line.len() as f32 } else { need[*i] + spare * span[1] / all.max(1.0) };
                let h = self.put(parts[*i], [px, at, pw], span, line.len() == 1 && parts.len() > 1);
                put.push((*i, px, pw, span, h));
                px += pw + gap;
            }
            let tall = put.iter().map(|p| p.4).fold(0.0, f32::max);
            for (i, px, pw, span, h) in put {
                match &parts[i].what {
                    // Cards side by side end on one line.
                    What::Card { id, .. } => if let Some((i, _)) = self.node(*id) { self.tall(i, tall) },
                    _ if align > 0.0 && h < tall && line.len() > 1 => { self.put(parts[i], [px, at + (tall - h) * align, pw], span, false); }
                    _ => {}
                }
            }
            at += tall;
        }
        at - y
    }
}
