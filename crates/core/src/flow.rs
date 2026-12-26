//! Growing content on wide pages. While viewing, printing and exporting, text,
//! tables and repeated blocks push down what lies below them, hidden rows
//! close up, and whatever no longer fits goes on to new pages or makes the
//! page taller. The document itself keeps the layout its author drew.
use crate::grid::{table, table_height};
use crate::art::{build, place, repeat, Env, Mark, Prim};
use crate::editor::{Editor, FULL};
use crate::model::*;
use crate::props::page_link;
use crate::reflow::{holds, nest};

/// Space kept between grown content and what it pushes.
const GAP: f32 = 16.0;
/// Room above and below on pages that content continues on.
const MARGIN: f32 = 48.0;

struct Strip<'a> {
    from: &'a [Node],
    kids: &'a [Vec<usize>],
    out: Vec<Node>,
    /// Things that got taller than they were drawn.
    grown: Vec<bool>,
    /// Leave the places of hidden things empty.
    keep: bool,
}

/// How a piece may be divided between pages.
#[derive(Clone, Copy, PartialEq)]
enum Cut {
    No,
    /// Table rows, from this one.
    Rows(usize),
    /// Lines of repeated blocks, from this row of data.
    Blocks(usize),
    /// Lines of text.
    Lines,
    /// A plain box, anywhere.
    Box,
}

/// Something that moves as one. Nodes keep their paint order.
struct Piece {
    nodes: Vec<(usize, Node)>,
    cut: Cut,
    /// What it was before any cut. Parts are finished drawings.
    made: Kind,
    /// Its size is known, but it isn't drawn yet. Drawing waits until we know
    /// how much of it goes on a page, or long tables would take forever.
    stale: bool,
}
impl Piece {
    fn y(&self) -> f32 {
        self.nodes[0].1.y
    }
    fn bottom(&self) -> f32 {
        self.nodes[0].1.y + self.nodes[0].1.h
    }
    fn shift(&mut self, d: f32) {
        self.nodes.iter_mut().for_each(|n| n.1.y += d);
    }
    fn beside(&self, o: &Piece) -> bool {
        across(&self.nodes[0].1, &o.nodes[0].1)
    }
}

/// Whether two things share some of their width.
fn across(a: &Node, b: &Node) -> bool {
    a.x < b.x + b.w - 1.0 && b.x < a.x + a.w - 1.0
}

/// The height something had when it was drawn, as far as we can tell. Only
/// content that comes from data can differ from that.
pub(crate) fn drawn(n: &Node) -> f32 {
    match &n.kind {
        Kind::Text(t) if n.is_live() => n.h.min(t.size * t.leading),
        Kind::Html(_) if n.is_drawn() => n.h.min(20.0),
        Kind::Component(c) if !c.each.is_empty() => n.h.min(8.0),
        Kind::Custom { code } if crate::art::sizes_itself(code) => n.h.min(20.0),
        _ => n.h,
    }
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
/// Divide a drawing at a height. Boxes that reach across are cut in two.
pub(crate) fn split(art: &[Mark], at: f32) -> (Vec<Mark>, Vec<Mark>) {
    let (mut a, mut b) = (vec![], vec![]);
    for m in art {
        let middle = match &m.prim {
            Prim::Text { y, size, .. } => y - size * 0.3,
            Prim::Turned { at, turn, s, size, face, .. } => at[1] + turn.sin() * face.width(s, *size) / 2.0,
            Prim::Path { pts, .. } | Prim::Shade { pts, .. } => pts.iter().map(|p| p[1]).sum::<f32>() / pts.len() as f32,
            Prim::Rect { x, y, w, h, r, ink } if *y < at - 0.5 && y + h > at + 0.5 => {
                let part = |y: f32, h: f32| Mark { prim: Prim::Rect { x: *x, y, w: *w, h, r: *r, ink: *ink }, tip: m.tip.clone() };
                a.push(part(*y, at - y));
                b.push(part(at, y + h - at));
                continue;
            }
            Prim::Rect { y, h, .. } | Prim::Ellipse { y, h, .. } | Prim::Image { y, h, .. } => y + h / 2.0,
        };
        if middle < at { a.push(m.clone()) } else { b.push(m.clone()) }
    }
    (a, b)
}

impl Strip<'_> {
    /// Place `items` in a box that moved by `shift`. Returns their lowest edge.
    fn settle(&mut self, items: &[usize], shift: f32, draw: &mut dyn FnMut(&mut Node)) -> f32 {
        let mut items = items.to_vec();
        items.sort_by(|a, b| self.from[*a].y.total_cmp(&self.from[*b].y));
        // Rows with nothing to show close up.
        let mut closed: Vec<(f32, f32)> = vec![];
        for h in items.iter().map(|i| &self.from[*i]).filter(|n| !n.shown && !self.keep) {
            let end = h.y + drawn(h);
            let rest = || items.iter().map(|i| &self.from[*i]).filter(|n| n.shown);
            if closed.last().is_some_and(|c| h.y < c.1) || rest().any(|n| n.y < end - 1.0 && n.y + drawn(n) > h.y + 1.0) {
                continue;
            }
            let next = rest().map(|n| n.y).filter(|y| *y >= end - 1.0).fold(f32::MAX, f32::min);
            if next < f32::MAX {
                closed.push((h.y, next));
            }
        }
        let up = |y: f32| closed.iter().filter(|c| y >= c.1).map(|c| c.1 - c.0).sum::<f32>();
        items.retain(|i| self.from[*i].shown);

        let mut low = f32::MIN;
        let mut done: Vec<usize> = vec![];
        let mut k = 0;
        while k < items.len() {
            // Things that start together or share a middle line stay level.
            let a = &self.from[items[k]];
            // A tall strip along the side has no say in that.
            let same = |i: &usize| {
                let b = &self.from[*i];
                b.y - a.y <= 12.0 || drawn(a) < drawn(b) * 3.0 && (b.y < a.y + drawn(a) && (b.y + drawn(b) / 2.0 - a.y - drawn(a) / 2.0).abs() <= 8.0)
            };
            let row: Vec<usize> = items[k..].iter().copied().take_while(same).collect();
            k += row.len();
            let mut by = f32::MIN;
            for i in &row {
                let n = &self.from[*i];
                let mut d = f32::MIN;
                for j in &done {
                    let (o, m) = (&self.from[*j], &self.out[*j]);
                    if across(n, o) && o.y + drawn(o) <= n.y + 1.0 {
                        let same = m.y - o.y + up(o.y) - up(n.y);
                        d = d.max(same);
                        if self.grown[*j] && m.y + m.h > n.y + same {
                            d = d.max(m.y + m.h + GAP - n.y);
                        }
                    }
                }
                by = by.max(if d == f32::MIN { shift - up(n.y) } else { d });
            }
            for i in &row {
                self.set(*i, by, draw);
            }
            // Cards beside each other stay equally tall.
            let tall = row.iter().filter(|i| !self.kids[**i].is_empty()).map(|i| self.out[*i].h).fold(0.0, f32::max);
            for i in &row {
                let same = self.from[*i].h == self.from[row[0]].h && self.from[*i].y == self.from[row[0]].y;
                if same && !self.kids[*i].is_empty() && self.out[*i].h < tall {
                    self.out[*i].h = tall;
                    self.grown[*i] = true;
                    draw(&mut self.out[*i]);
                }
                low = low.max(self.out[*i].y + self.out[*i].h);
            }
            done.extend(row);
        }
        low
    }

    fn set(&mut self, i: usize, by: f32, draw: &mut dyn FnMut(&mut Node)) {
        let old = &self.from[i];
        self.out[i].y = old.y + by;
        self.grown[i] |= self.out[i].h > drawn(old) + 0.5;
        if !self.kids[i].is_empty() {
            let kids = self.kids[i].clone();
            let top = kids.iter().map(|k| self.from[*k].y).fold(f32::MAX, f32::min) - old.y;
            let low = kids.iter().map(|k| self.from[*k].y + drawn(&self.from[*k])).fold(0.0, f32::max);
            let pad = (old.y + old.h - low).min(top).clamp(4.0, 32.0);
            let need = self.settle(&kids, by, draw) + pad - self.out[i].y;
            let changed = kids.iter().any(|k| self.grown[*k] || self.out[*k].y - self.from[*k].y > by + 0.5);
            if changed && need > old.h {
                self.out[i].h = need;
                self.grown[i] = true;
                draw(&mut self.out[i]);
            }
        }
    }

    /// `i` and everything on it. Boxes too tall for one page come apart.
    fn pieces(&self, i: usize, room: f32, to: &mut Vec<Piece>) {
        let n = &self.out[i];
        if !n.shown {
            return;
        }
        let kids = &self.kids[i];
        if !kids.is_empty() && n.h > room {
            to.push(Piece { nodes: vec![(i, n.clone())], cut: Cut::Box, made: n.kind.clone(), stale: false });
            for k in kids {
                self.pieces(*k, room, to);
            }
            return;
        }
        let cut = match &n.kind {
            _ if n.rot != 0.0 => Cut::No,
            Kind::Table(t) if !t.clip => Cut::Rows(0),
            Kind::Component(c) if !c.each.is_empty() => Cut::Blocks(0),
            Kind::Text(_) => Cut::Lines,
            Kind::Html(_) if n.is_drawn() => Cut::Lines,
            Kind::Custom { code } if n.h > room && crate::art::sizes_itself(code) => Cut::Lines,
            Kind::Rect { .. } if kids.is_empty() && n.h > room => Cut::Box,
            _ => Cut::No,
        };
        let mut nodes = vec![(i, n.clone())];
        let mut todo = kids.clone();
        while let Some(k) = todo.pop() {
            if self.out[k].shown {
                nodes.push((k, self.out[k].clone()));
            }
            todo.extend(&self.kids[k]);
        }
        to.push(Piece { nodes, cut, made: n.kind.clone(), stale: self.grown[i] && matches!(cut, Cut::Rows(_)) });
    }
}

/// Make room inside a block `h` tall for text that came out longer than drawn.
pub(crate) fn grow(nodes: Vec<Node>, h: f32, env: &mut Env) -> (Vec<Node>, f32) {
    if !nodes.iter().any(|n| n.shown && n.h > drawn(n) + 0.5) {
        return (nodes, h);
    }
    let page = Page { w: f32::MAX, h: f32::MAX / 4.0, ..Doc::default().page };
    let (kids, roots) = nest(&nodes, &page, holds, |_| false);
    let mut s = Strip { out: nodes.clone(), from: &nodes, kids: &kids, grown: vec![false; nodes.len()], keep: true };
    // Nothing closes up here: a block without a part keeps its shape.
    let low = s.settle(&roots[0], 0.0, &mut |n| build(n, env));
    let was = nodes.iter().filter(|n| n.shown).map(|n| n.y + drawn(n)).fold(0.0, f32::max);
    let tall = (low + (h - was).max(0.0)).max(h);
    (s.out, tall)
}

impl Editor {
    /// Lay out grown content. `most` is how many pages it may take.
    /// Returns whether a stand-in document took the real one's place.
    pub(crate) fn spread(&mut self, most: usize) -> bool {
        let page = self.doc.page;
        if page.flow == Flowing::Off || self.wide.is_some() {
            return false;
        }
        // A script that gives a place means it. Only what doesn't fit on its page goes on.
        if self.doc.scripted && self.doc.nodes().iter().all(|n| !matches!(n.kind, Kind::Table(_)) && (n.every || !n.shown || n.y + n.h <= page.rect(page.at(n.y + 1.0)).y1 + 1.0)) {
            return false;
        }
        let taller = page.flow == Flowing::Taller;
        let doc = &self.doc;
        let from: Vec<Node> = doc.nodes().to_vec();
        // Backgrounds, menus and running lines belong to the page.
        let backdrop = |n: &Node| holds(n) && n.h >= page.h * 0.9;
        let fixed = |n: &Node| n.every || n.repeat || backdrop(n);
        let (kids, roots) = nest(&from, &page, holds, |n| fixed(n));
        let grown = vec![false; from.len()];
        let mut s = Strip { out: from.clone(), from: &from, kids: &kids, grown, keep: false };
        let mut tall = vec![];
        let (script, mut assets) = (&mut *self.script, doc.assets.clone());
        for n in s.out.iter_mut() {
            if let (Kind::Table(t), true) = (&n.kind, n.shown) {
                if !t.clip {
                    // A page that only gets taller must stay a sensible size.
                    let h = table_height(t, n.w, &doc.data, script, 0);
                    let h = n.h.max(if taller { h.min(40_000.0) } else { h });
                    if h > n.h {
                        n.h = h;
                        tall.push(n.id);
                    }
                }
            }
        }
        let mut env = Env { data: &doc.data, script, assets: &mut assets, components: &doc.components, depth: 0 };

        // Pages of the result: what's on each, measured from its top.
        let mut sheets: Vec<Vec<(usize, Node)>> = vec![];
        let mut heights = vec![];
        let mut begins = vec![];
        for (p, items) in roots.iter().enumerate() {
            begins.push(sheets.len());
            let top = page.rect(p as u32).y0;
            s.settle(items, 0.0, &mut |n| build(n, &mut env));
            let own = |n: &&(usize, &Node)| n.1.shown && !n.1.every && fixed(n.1) && page.at(n.1.center()[1]) as usize == p;
            let all: Vec<(usize, &Node)> = from.iter().enumerate().collect();
            let running: Vec<(usize, &Node)> = all.iter().filter(own).copied().collect();
            let body_low = items.iter().filter(|i| s.out[**i].shown).map(|i| s.out[*i].y + s.out[*i].h - top).fold(0.0, f32::max);
            let edge = |up: bool| {
                from.iter()
                    .filter(|n| n.shown && (page.runs(n, p as u32) || (n.repeat && page.at(n.center()[1]) as usize == p)) && n.h < page.h * 0.5)
                    .map(|n| (n.y - page.rect(page.at(n.center()[1])).y0, n.h))
                    .filter(|(y, h)| (y + h / 2.0 < page.h / 2.0) == up)
                    .fold(if up { 0.0f32 } else { page.h }, |e, (y, h)| if up { e.max(y + h) } else { e.min(y) })
            };
            let (head, tail) = (edge(true), edge(false));
            let place = |n: &Node, y: f32| Node { y, ..n.clone() };

            if taller {
                let was = items.iter().map(|i| from[*i].y + drawn(&from[*i]) - top).fold(0.0, f32::max);
                // A page filled to its edge stays so.
                let spare = if (tail - was).abs() < 1.0 { 0.0 } else { (tail - was).clamp(GAP, MARGIN) };
                let extra = (body_low + spare - tail).max(0.0);
                let mut sheet = vec![];
                for (i, n) in running.iter().copied().chain(all.iter().filter(|(_, n)| page.runs(n, p as u32) && n.shown).copied()) {
                    let y = n.y - page.rect(page.at(n.center()[1])).y0;
                    let mut c = place(n, if !backdrop(n) && y + n.h / 2.0 > page.h / 2.0 { y + extra } else { y });
                    if backdrop(n) {
                        c.h += extra;
                        build(&mut c, &mut env);
                    }
                    c.every = false;
                    sheet.push((i, c));
                }
                let mut todo = items.clone();
                while let Some(i) = todo.pop() {
                    let n = &s.out[i];
                    if n.shown {
                        let mut n = n.clone();
                        if tall.contains(&n.id) {
                            build(&mut n, &mut env);
                        }
                        let n = &n;
                        sheet.push((i, place(n, n.y - top)));
                    }
                    todo.extend(&kids[i]);
                }
                sheets.push(sheet);
                heights.push(page.h + extra);
                continue;
            }

            // Whoever drew something near the bottom edge is fine with things there.
            let drew = items.iter().map(|i| from[*i].y + drawn(&from[*i]) - top + 1.0).filter(|y| *y < tail).fold(0.0, f32::max);
            let end = drew.max(if tail < page.h { tail - GAP * 0.5 } else { page.h - MARGIN });
            let room = |first: bool| end - if first { 0.0 } else { if head > 0.0 { head + GAP } else { MARGIN } };
            let start = if head > 0.0 { head + GAP } else { MARGIN };
            let mut rest: Vec<Piece> = vec![];
            for i in items {
                s.pieces(*i, room(false), &mut rest);
            }
            rest.iter_mut().for_each(|q| q.shift(-top));
            // Leave pages alone that still hold what they were drawn with.
            let fits = body_low <= tail && !items.iter().any(|i| s.out[*i].y > from[*i].y + 0.5 || s.out[*i].h > drawn(&from[*i]).max(from[*i].h) + 0.5);
            let mut first = true;
            loop {
                let mut sheet: Vec<(usize, Node)> = running.iter().map(|(i, n)| (*i, place(n, n.y - top))).filter(|(_, n)| first || n.repeat || backdrop(n)).collect();
                rest.sort_by(|a, b| a.y().total_cmp(&b.y()));
                let base = if first { 0.0 } else { rest.first().map_or(0.0, Piece::y) };
                let to = if first { 0.0 } else { start };
                let end = if fits { f32::MAX } else { base + room(first) };
                let next = divide(&mut rest, base, end, &doc.data, &mut env);
                for mut q in std::mem::replace(&mut rest, next) {
                    finish(&mut q, &doc.data, &mut env);
                    q.shift(to - base);
                    sheet.append(&mut q.nodes);
                }
                let over = sheets.len() + 1 >= most;
                if over && !rest.is_empty() {
                    let mut n = crate::props::blank("text").unwrap();
                    if let Kind::Text(t) = &mut n.kind {
                        t.text = "Too long to show here. The PDF has the rest.".into();
                    }
                    (n.x, n.y, n.w) = (MARGIN, page.h - 24.0, page.w - 2.0 * MARGIN);
                    build(&mut n, &mut env);
                    sheet.push((usize::MAX, n));
                }
                sheets.push(sheet);
                first = false;
                if rest.is_empty() || over {
                    break;
                }
            }
            if sheets.len() >= most {
                break;
            }
        }

        let h = heights.iter().copied().fold(page.h, f32::max);
        let mut wide = Doc::default();
        wide.page = Page { h, count: sheets.len().max(1) as u32, ..page };
        wide.title = doc.title.clone();
        wide.assets = assets;
        wide.components = doc.components.clone();
        let same = begins.iter().enumerate().all(|(i, b)| i == *b);
        let mut used = std::collections::HashSet::new();
        let mut spare: Id = 1 << 30;
        let mut nodes: Vec<(usize, Node)> = vec![];
        if !taller {
            nodes.extend(from.iter().enumerate().filter(|(_, n)| n.every).map(|(i, n)| { let own = page.at(n.center()[1]); (i, Node { y: n.y - page.rect(own).y0 + wide.page.rect(begins[own as usize] as u32).y0, ..n.clone() }) }));
        }
        for (k, sheet) in sheets.into_iter().enumerate() {
            let y = wide.page.rect(k as u32).y0;
            nodes.extend(sheet.into_iter().map(|(i, n)| (i, Node { y: n.y + y, ..n })));
        }
        nodes.sort_by_key(|n| n.0);
        for (_, mut n) in nodes {
            if !used.insert(n.id) {
                spare += 1;
                n.id = spare;
            }
            if let (false, Some(p)) = (same, page_link(&n.href)) {
                let of = n.href.split_once(':').map_or(String::new(), |h| format!(":{}", h.1));
                n.href = format!("#{}{of}", begins.get(p as usize).unwrap_or(&0) + 1).into();
            }
            if n.art.iter().any(|m| matches!(&m.prim, Prim::Text { s, .. } if s.contains("{page:"))) {
                n.art = n.art.iter().map(|m| match &m.prim {
                    Prim::Text { x, y, s, size, face, color, align } if s.contains("{page:") => {
                        let mut s = s.to_string();
                        for (i, b) in begins.iter().enumerate() {
                            s = s.replace(&format!("{{page:{}}}", i + 1), &(b + 1).to_string());
                        }
                        Mark { prim: Prim::Text { x: *x, y: *y, s: s.into(), size: *size, face: *face, color: *color, align: *align }, tip: m.tip.clone() }
                    }
                    _ => m.clone(),
                }).collect::<Vec<_>>().into();
            }
            wide.push(n);
        }
        wide.data = std::mem::take(&mut self.doc.data);
        self.heights = heights.iter().map(|h| h - 16.0).collect();
        self.current = self.current.min(wide.page.count - 1);
        self.wide = Some(std::mem::replace(&mut self.doc, wide));
        self.mark(FULL);
        true
    }
}

/// Keep in `all` what goes above `end`, and return the rest. `base` is where
/// the page starts; whatever begins there stays, or we'd never finish.
fn divide(all: &mut Vec<Piece>, base: f32, end: f32, data: &crate::data::Data, env: &mut Env) -> Vec<Piece> {
    let mut end = end;
    loop {
        let was = end;
        for q in all.iter() {
            if q.y() < end - 4.0 && q.bottom() > end + 0.5 && q.y() > base + 1.0 && !can_cut(q, end - q.y(), env) {
                end = q.y();
            }
        }
        // A heading goes along with what it introduces.
        for (i, q) in all.iter().enumerate() {
            let n = &q.nodes[0].1;
            let head = matches!(&n.kind, Kind::Text(t) if n.h < t.size * t.leading * 1.5 && (t.face.bold || t.size >= 18.0));
            if head && q.bottom() <= end + 0.5 && q.y() > base + 1.0 && q.y() < end - 4.0 {
                let after = |q: &Piece| all[i + 1..].iter().filter(|o| o.y() >= q.bottom() - 1.0 && o.beside(q)).min_by(|a, b| a.y().total_cmp(&b.y()));
                let mut q = q;
                let top = q.y();
                let mut next = after(q);
                // A line or two below the heading belong to it.
                if let Some(o) = next.filter(|o| {
                    let n = &o.nodes[0].1;
                    matches!(&n.kind, Kind::Text(t) if n.h < t.size * t.leading * 3.5) && o.y() - q.bottom() < 20.0 && o.bottom() <= end + 0.5
                }) {
                    if let Some(p) = after(o) {
                        (q, next) = (o, Some(p));
                    }
                }
                if next.is_some_and(|o| o.y() >= end - 4.0 && o.y() - q.bottom() < 40.0) {
                    end = top;
                }
            }
        }
        if end == was {
            break;
        }
    }
    let mut next: Vec<Piece> = vec![];
    let mut stay = vec![];
    let mut late: f32 = 0.0;
    for mut q in all.drain(..) {
        if q.y() >= end - 4.0 && q.y() > base + 1.0 {
            next.push(q);
        } else if q.bottom() <= end + 0.5 {
            stay.push(q);
        } else {
            let was = q.bottom();
            let room = end - q.y();
            if let Some(mut r) = cut(&mut q, room, data, env) {
                let d = end - r.y();
                r.shift(d);
                late = late.max(r.bottom() - was);
                r.nodes[0].1.name = "".into();
                next.push(r);
            }
            stay.push(q);
        }
    }
    // Repeated headings and uneven cuts make the rest a little longer.
    for q in next.iter_mut().filter(|q| q.y() > end + 0.5) {
        q.shift(late.max(0.0));
    }
    *all = stay;
    next
}

/// Room for the headings and two rows.
fn table_begins(t: &TableView, w: f32, env: &mut Env, from: usize) -> f32 {
    let t = TableView { cut: [from.max(t.cut[0] as usize) as f32, t.cut[1]], ..t.clone() };
    crate::grid::begins(&t, w, env.data, env.script, 2)
}
fn can_cut(q: &Piece, room: f32, env: &mut Env) -> bool {
    let n = &q.nodes[0].1;
    match (&q.made, q.cut) {
        (Kind::Table(t), Cut::Rows(from)) => room >= table_begins(t, n.w, env, from),
        (Kind::Component(c), Cut::Blocks(from)) => repeat(c, n.w, 0.0, env, from).is_ok_and(|r| r.1 <= room),
        (_, Cut::Lines) => line_tops(&n.art, false).iter().filter(|y| **y <= room).count() >= 2,
        (_, Cut::Box) => room >= 24.0,
        _ => false,
    }
}

/// Draw what was only measured so far.
fn finish(q: &mut Piece, data: &crate::data::Data, env: &mut Env) {
    for (_, n) in q.nodes[1..].iter_mut().filter(|(_, n)| matches!(n.kind, Kind::Table(_))) {
        build(n, env);
    }
    let n = &mut q.nodes[0].1;
    match (&q.made, q.cut) {
        _ if !q.stale => {}
        (Kind::Table(t), Cut::Rows(from)) => {
            if let Ok((mut art, _)) = table(t, n.w, n.h, data, env.script, from) {
                crate::art::tint(&mut art, n.fill);
                n.art = art.into();
            }
        }
        (Kind::Component(c), Cut::Blocks(from)) => {
            if let Ok((art, ..)) = repeat(c, n.w, f32::MAX, env, from) {
                n.art = art.into();
            }
        }
        _ => {}
    }
}

/// Shorten a piece to `room` and return what's left of it.
fn cut(q: &mut Piece, room: f32, data: &crate::data::Data, env: &mut Env) -> Option<Piece> {
    let ord = q.nodes[0].0;
    let n = &mut q.nodes[0].1;
    let mut rest = n.clone();
    let done = Kind::Custom { code: "".into() };
    let kind = q.made.clone();
    let left = match (&kind, q.cut) {
        (Kind::Table(t), Cut::Rows(from)) => {
            let (mut art, next, h) = crate::grid::part(t, n.w, room.max(t.row() * (t.lead(from) + 1) as f32), data, env.script, from).ok()?;
            let next = next?;
            crate::art::tint(&mut art, n.fill);
            q.stale = false;
            n.h = h;
            n.art = art.into();
            n.kind = done;
            rest.kind = n.kind.clone();
            rest.h = table_height(t, n.w, data, env.script, next);
            Cut::Rows(next)
        }
        (Kind::Component(c), Cut::Blocks(from)) => {
            let (art, h, next) = repeat(c, n.w, room, env, from).ok()?;
            let next = next?;
            q.stale = false;
            n.h = h;
            n.art = art.into();
            n.kind = done;
            rest.kind = n.kind.clone();
            rest.h -= h + c.gap;
            Cut::Blocks(next)
        }
        (_, Cut::Lines) => {
            // Better after a heading than not at all.
            let last = |of: &[f32]| of.iter().copied().filter(|y| *y <= room && *y > 1.0).next_back();
            let good = line_tops(&n.art, false);
            // Two lines at least go on, on the next page.
            let at = last(&good[..good.len().saturating_sub(1)]).or_else(|| last(&good)).or_else(|| last(&line_tops(&n.art, true)))?;
            let (a, b) = split(&n.art, at);
            n.art = a.into();
            n.kind = done;
            rest.kind = n.kind.clone();
            rest.art = b
                .into_iter()
                .map(|m| place(&m, &Node { y: -at, x: 0.0, rot: 0.0, opacity: 1.0, ..rest.clone() }))
                .collect::<Vec<Mark>>()
                .into();
            rest.h = n.h - at;
            n.h = at;
            Cut::Lines
        }
        (_, Cut::Box) => {
            let h = room.max(24.0);
            rest.h = n.h - h;
            n.h = h;
            if rest.h < 1.0 {
                return None;
            }
            build(n, env);
            build(&mut rest, env);
            Cut::Box
        }
        _ => return None,
    };
    Some(Piece { nodes: vec![(ord, rest)], cut: left, made: kind, stale: !matches!(left, Cut::Lines | Cut::Box) })
}
