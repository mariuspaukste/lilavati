//! Phone layout: while viewing on a narrow screen, a wide page is rearranged
//! into one column. Wide components do the same inside. Boxes keep what lies on them, rows wrap, charts and text
//! are laid out again at their new width instead of being shrunk.
use crate::art::{build, Env};
use crate::grid::table_height;
use crate::editor::{Editor, FULL};
use crate::flow::drawn;
use crate::model::*;
use std::rc::Rc;

mod phone;
pub use phone::Groups;

const EDGE: f32 = 16.0;
const GAP: f32 = 12.0;

struct Flow<'a> {
    from: &'a [Node],
    kids: Vec<Vec<usize>>,
    page_w: f32,
    out: Vec<Node>,
}

/// Whether the page can be read as it is on a screen this wide.
fn page_fits(p: &Page, w: f32) -> bool {
    !(280.0..700.0).contains(&w) || p.w < w * 1.2
}

/// Something things can lie on.
pub(crate) fn holds(n: &Node) -> bool {
    n.rot == 0.0 && (matches!(n.kind, Kind::Rect { .. } | Kind::Ellipse | Kind::Image { .. }))
}

/// On a phone a locked drawing is a backdrop too, and is drawn again to fit.
fn backs(n: &Node) -> bool {
    holds(n) || (n.locked && n.rot == 0.0 && matches!(n.kind, Kind::Custom { .. }))
}

/// Lay out the parts of a component made for a wide page in one column. They
/// must have been drawn at the size they were made. Returns the height too.
pub(crate) fn stack(from: &[Node], made: [f32; 2], w: f32, build: &mut dyn FnMut(&mut Node)) -> (Vec<Node>, f32) {
    let page = Page { w: made[0], h: made[1], count: 1, ..Doc::default().page };
    // A colored strip along the side isn't content. It stays and grows along.
    let strip = |n: &Node| matches!(n.kind, Kind::Rect { .. }) && n.rot == 0.0 && n.w <= 12.0 && n.h >= made[1] * 0.6;
    let skip = |n: &Node| !n.shown || strip(n);
    let (kids, roots) = nest(from, &page, backs, skip);
    let mut f = Flow { from, kids, page_w: page.w, out: from.to_vec() };
    let h = f.place(&roots[0], 0.0, w, 0.0, false, build);
    for n in f.out.iter_mut().filter(|n| strip(n)) {
        if n.x > made[0] / 2.0 {
            n.x += w - made[0];
        }
        n.h = (h - (made[1] - n.h)).max(1.0);
        build(n);
    }
    f.out.retain(|n| n.shown);
    (f.out, h)
}

/// What lies on what: the things on each box, and the rest page by page.
pub(crate) fn nest(from: &[Node], page: &Page, holds: fn(&Node) -> bool, skip: impl Fn(&Node) -> bool) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
    let mut kids = vec![vec![]; from.len()];
    let mut roots = vec![vec![]; page.count as usize];
    let boxes: Vec<usize> = (0..from.len()).filter(|j| from[*j].shown && holds(&from[*j]) && !skip(&from[*j])).collect();
    for (i, n) in from.iter().enumerate().filter(|(_, n)| !skip(n)) {
        // Text may have outgrown its box, so go by the size it was drawn with.
        let h = if n.rot == 0.0 { drawn(n) } else { n.h };
        let r = Node { h, art: Rc::new([]), ..n.clone() }.frame().grow(-2.0);
        // The smallest thing beneath that contains it.
        let on = boxes
            .iter()
            .take_while(|j| **j < i)
            .filter(|j| from[**j].frame().contains(&r) && from[**j].w * from[**j].h > n.w * h * 1.02)
            .min_by(|a, b| (from[**a].w * from[**a].h).total_cmp(&(from[**b].w * from[**b].h)));
        match on {
            Some(j) => kids[*j].push(i),
            None => roots[page.at(n.y + h / 2.0) as usize].push(i),
        }
    }
    (kids, roots)
}

impl Editor {
    /// Switch to the phone layout if the screen calls for it.
    /// Show pages as they are, also where a phone's layout would fit better.
    pub fn set_whole(&mut self, on: bool) {
        if self.whole != on {
            self.whole = on;
            self.unflow();
            self.reflow();
            self.mark(FULL);
        }
    }
    pub fn reflow(&mut self) {
        let w = (self.view.w / self.scale).floor();
        if self.viewing && self.wide.is_none() && (self.whole || page_fits(&self.doc.page, w) || self.doc.page.fixed) {
            self.spread(300);
            return;
        }
        if !self.viewing || self.wide.is_some() {
            return;
        }
        let page = self.doc.page;
        let doc = &self.doc;
        // Elements on every page get a copy on each separate screen, and one at
        // the top when pages are joined.
        let mut from: Vec<Node> = vec![];
        let groups = doc.groups.clone().filter(|_| !page.single);
        let mut feet = vec![];
        for n in doc.nodes() {
            // Without pages, what was divided between them is whole again.
            if let Kind::Text(Text { cut, .. }) | Kind::Table(TableView { cut, .. }) | Kind::Html(Web { cut, .. }) = &n.kind {
                if cut[0] > 0.0 {
                    continue;
                }
                if cut[1] > 0.0 {
                    let mut n = n.clone();
                    if let Kind::Text(Text { cut, .. }) | Kind::Table(TableView { cut, .. }) | Kind::Html(Web { cut, .. }) = &mut n.kind {
                        *cut = [0.0; 2];
                    }
                    from.push(n);
                    continue;
                }
            }
            if !n.every {
                from.push(n.clone());
                continue;
            }
            let own = page.at(n.center()[1]);
            if groups.is_some() {
                // Running headers are for pages, and there are none now.
                if n.center()[1] - page.rect(own).y0 < page.h / 2.0 {
                    continue;
                }
                feet.push(from.len());
            }
            for i in 0..if page.single { page.count } else { 1 } {
                let mut c = n.clone();
                c.every = false;
                c.id = if i == 0 { n.id } else { (1 << 30) + from.len() as Id };
                c.y += (i as f32 - own as f32) * page.stride();
                from.push(c);
            }
        }
        let mut f = Flow { from: &from, kids: vec![], page_w: page.w, out: from.clone() };
        // Running headers and page numbers make no sense once pages are joined.
        let skip = |n: &Node| !n.shown || (n.repeat && !page.single && page.count > 1);
        let (kids, roots) = nest(f.from, &page, backs, skip);
        f.kids = kids;
        let (script, mut assets) = (&mut *self.script, doc.assets.clone());
        let grows = page.flow != Flowing::Off;
        // The measures of another program are for its paper, not for a phone.
        crate::fonts::set_like(0);
        let mut build = |n: &mut Node| {
            if let (Kind::Table(t), true) = (&n.kind, grows) {
                if !t.clip {
                    n.h = n.h.max(table_height(t, n.w, &doc.data, &mut *script, 0).min(20_000.0));
                }
            }
            build(n, &mut Env { data: &doc.data, script: &mut *script, assets: &mut assets, components: &doc.components, depth: 0 })
        };
        // Pages follow each other in one long column, unless they are separate screens.
        let mut heights = vec![];
        let mut starts = vec![];
        let mut y = 0.0;
        if let Some(g) = &groups {
            let h = f.grouped(g, &feet, w, &mut build);
            // Where each page of the wide layout begins now, for links to it.
            for i in 0..page.count {
                let first = f.from.iter().zip(&f.out).filter(|(a, b)| b.shown && page.at(a.y + 1.0) == i).map(|(_, b)| b.y).fold(f32::MAX, f32::min);
                starts.push(if first == f32::MAX { h } else if i == 0 { 0.0 } else { (first - 8.0).max(0.0) });
            }
            heights.push(h);
        }
        for r in roots.iter().filter(|_| groups.is_none()) {
            if page.single {
                y = 0.0;
            }
            starts.push(y);
            let h = f.place(r, 0.0, w, y, true, &mut build);
            y = h + if page.single { 0.0 } else { GAP };
            heights.push(h);
        }
        let h = heights.iter().copied().fold(0.0, f32::max) + EDGE;
        if page.single {
            for (i, r) in roots.iter().enumerate() {
                let dy = i as f32 * (h + PAGE_GAP);
                let mut todo = r.clone();
                while let Some(k) = todo.pop() {
                    f.out[k].y += dy;
                    todo.extend(&f.kids[k]);
                }
            }
        }
        let mut phone = Doc::default();
        phone.page = Page { w, h, count: if page.single { page.count } else { 1 }, like: 0, ..page };
        phone.title = doc.title.clone();
        phone.assets = assets;
        phone.components = doc.components.clone();
        let gone: Vec<Id> = f.from.iter().filter(|n| skip(n)).map(|n| n.id).collect();
        let out = std::mem::take(&mut f.out);
        for n in out.into_iter().filter(|n| !gone.contains(&n.id)) {
            phone.push(n);
        }
        phone.data = std::mem::take(&mut self.doc.data);
        self.heights = if page.single { heights } else { vec![h - EDGE] };
        self.starts = starts;
        self.wide = Some(std::mem::replace(&mut self.doc, phone));
        self.mark(FULL);
    }

    /// Go back to the document as it was made. Returns whether it was rearranged.
    pub fn unflow(&mut self) -> bool {
        let Some(wide) = self.wide.take() else { return false };
        let data = std::mem::take(&mut self.doc.data);
        self.doc = wide;
        crate::fonts::of_page(&self.doc.page);
        self.doc.data = data;
        self.heights.clear();
        self.starts.clear();
        self.mark(FULL);
        true
    }
}

impl Flow<'_> {
    /// Side by side sections, each a heading with something larger below it.
    /// Finds the first group of them in `rows`: which rows, and where each
    /// column begins.
    fn sections(&self, rows: &[(Vec<usize>, f32, f32)]) -> Option<(usize, usize, Vec<f32>)> {
        for (a, (row, y0, _)) in rows.iter().enumerate() {
            let mut heads: Vec<usize> = row.iter().copied().filter(|i| self.heading(*i) && (self.from[*i].y - y0).abs() < 8.0).collect();
            heads.sort_by(|a, b| self.from[*a].x.total_cmp(&self.from[*b].x));
            if heads.len() < 2 {
                continue;
            }
            let mut at: Vec<f32> = heads.iter().map(|i| self.from[*i].x - 2.0).collect();
            at[0] = f32::MIN;
            let crosses = |i: &usize| {
                let r = self.from[*i].frame();
                at[1..].iter().any(|g| r.x0 < *g && r.x1 > *g + 4.0)
            };
            let b = a + rows[a..].iter().take_while(|(row, ..)| !row.iter().any(crosses)).count();
            let column = |i: usize| at.iter().rposition(|g| self.from[i].x >= *g).unwrap_or(0);
            let full = |c: usize| rows[a..b].iter().flat_map(|r| &r.0).any(|i| column(*i) == c && !self.heading(*i) && self.from[*i].h >= 60.0);
            if b > a && (0..at.len()).all(full) {
                return Some((a, b, at));
            }
        }
        None
    }
    /// One line of words.
    fn heading(&self, i: usize) -> bool {
        let n = &self.from[i];
        matches!(n.kind, Kind::Text(_)) && n.h < n.line() * 1.6
    }

    /// Lay out `items` between `x` and `x + w` from `y` down. Returns the bottom.
    fn place(&mut self, items: &[usize], x: f32, w: f32, y: f32, top: bool, build: &mut dyn FnMut(&mut Node)) -> f32 {
        let mut items = items.to_vec();
        items.sort_by(|a, b| self.from[*a].frame().y0.total_cmp(&self.from[*b].frame().y0));
        // Rows: things that share most of their height.
        let mut rows: Vec<(Vec<usize>, f32, f32)> = vec![];
        for i in items {
            let r = self.from[i].frame();
            match rows.last_mut() {
                Some((row, _, y1)) if r.y0 < *y1 - (r.y1 - r.y0).min(*y1 - self.from[row[0]].y) * 0.5 => {
                    row.push(i);
                    *y1 = y1.max(r.y1);
                }
                _ => rows.push((vec![i], r.y0, r.y1)),
            }
        }
        // Sections that stood side by side follow each other whole, so that no
        // heading loses what it is about.
        if let Some((a, b, at)) = self.sections(&rows) {
            let of = |r: &[(Vec<usize>, f32, f32)]| -> Vec<usize> { r.iter().flat_map(|r| r.0.clone()).collect() };
            let mut parts = vec![of(&rows[..a])];
            let mid = of(&rows[a..b]);
            for (k, g) in at.iter().enumerate() {
                let end = at.get(k + 1).copied().unwrap_or(f32::MAX);
                parts.push(mid.iter().copied().filter(|i| (*g..end).contains(&self.from[*i].x)).collect());
            }
            parts.push(of(&rows[b..]));
            let mut y = y;
            for (k, p) in parts.iter().filter(|p| !p.is_empty()).enumerate() {
                y = self.place(p, x, w, if k > 0 && !top { y + GAP } else { y }, top, build);
            }
            return y;
        }
        // A grid of equal cards flows as one row, so lines stay full.
        let mut k = 1;
        while k < rows.len() {
            let size = self.card(rows[k].0[0]);
            if size.is_some() && rows[k - 1].0.len() > 1 && rows[k].0.iter().chain(&rows[k - 1].0).all(|i| self.card(*i) == size) {
                let (mut more, _, y1) = rows.remove(k);
                more.sort_by(|a, b| self.from[*a].x.total_cmp(&self.from[*b].x));
                rows[k - 1].0.sort_by(|a, b| (self.from[*a].y, self.from[*a].x).partial_cmp(&(self.from[*b].y, self.from[*b].x)).unwrap());
                rows[k - 1].0.append(&mut more);
                rows[k - 1].2 = y1;
            } else {
                k += 1;
            }
        }
        let mut y = y;
        let mut last: Option<f32> = None;
        for (mut row, y0, y1) in rows {
            let full = |n: &Node| top && (backs(n) || matches!(&n.kind, Kind::Html(t) if t.live == 3)) && n.w >= self.page_w * 0.95;
            let bleed = row.iter().any(|i| full(&self.from[*i]));
            let gap = match last {
                Some(l) => (y0 - l).clamp(if bleed { 0.0 } else { 6.0 }, 26.0),
                None if top && !bleed => (y0 % (self.from[row[0]].y.abs() + 1.0)).clamp(EDGE, 28.0),
                None => 0.0,
            };
            y += gap;
            last = Some(y1);
            if !row.iter().all(|i| self.card(*i).is_some() && self.card(*i) == self.card(row[0])) {
                row.sort_by(|a, b| self.from[*a].x.total_cmp(&self.from[*b].x));
            }
            let (rx, rw) = if top && !bleed { (x + EDGE, w - 2.0 * EDGE) } else { (x, w) };
            let many = row.len() > 1;
            let mut want: Vec<f32> = row.iter().map(|i| self.width(*i, rw, many)).collect();
            // Matching cards stay matching.
            if many && row.iter().all(|i| self.card(*i).is_some() && self.card(*i) == self.card(row[0])) && want.iter().any(|w| *w == rw) {
                want.fill(rw);
            }
            // A menu that doesn't fit beside the name goes below it.
            let menu = row.len() > 3 && row.iter().all(|i| matches!(self.from[*i].kind, Kind::Text(_))) && want.iter().sum::<f32>() + GAP * (row.len() - 1) as f32 > rw;
            // Fill lines from the left, starting a new one when something doesn't fit.
            let (mut cx, mut line_h) = (rx, 0.0f32);
            let mut line: Vec<usize> = vec![];
            for (k, i) in row.iter().enumerate() {
                let nw = want[k].min(rw);
                if cx > rx && (cx + nw > rx + rw + 0.5 || (menu && k == 1)) {
                    self.level(&line, y, line_h);
                    y += line_h + GAP;
                    (cx, line_h) = (rx, 0.0);
                    line.clear();
                }
                // Things that sat at the right edge stay there if there's room.
                let n = &self.from[*i];
                let right = many && !menu && k + 1 == row.len() && k > 0 && cx > rx && n.x + n.w > self.page_w * 0.8;
                let nx = if right { rx + rw - nw } else { cx };
                let h = self.set(*i, nx, y, nw, build);
                line.push(*i);
                line_h = line_h.max(h);
                cx = nx + nw + GAP;
            }
            self.level(&line, y, line_h);
            y += line_h;
        }
        y
    }

    /// Center things on their line, and make boxes on it equally tall.
    fn level(&mut self, line: &[usize], y: f32, h: f32) {
        for i in line {
            let n = &mut self.out[*i];
            if backs(n) && !self.kids[*i].is_empty() {
                n.h = n.h.max(h);
            } else if line.len() > 1 && n.y == y {
                n.y += (h - n.h) / 2.0;
            }
        }
    }

    /// Size of a box with things on it, if it's narrow enough to sit beside others.
    fn card(&self, i: usize) -> Option<(f32, f32)> {
        let n = &self.from[i];
        (holds(n) && !self.kids[i].is_empty() && n.w < self.page_w * 0.6).then_some((n.w, n.h))
    }
    fn width(&self, i: usize, room: f32, many: bool) -> f32 {
        let n = &self.from[i];
        let half = (room - GAP) / 2.0;
        match &n.kind {
            Kind::Text(t) if many => {
                // The box may be far wider than its words.
                let fits = longest(n) + 2.0;
                if n.h > t.size * 2.0 { room } else { (fits * shrink(t.size) / t.size).min(n.w) }
            }
            Kind::Chart(_) | Kind::Table(_) | Kind::Text(_) => room,
            // A line under a heading stays as wide as the column.
            Kind::Path { .. } if !many && n.h < 1.0 && n.w > self.page_w * 0.25 => room,
            Kind::Custom { .. } | Kind::Input(_) | Kind::Component(_) | Kind::Html(_) | Kind::Video { .. } if n.w > half => room,
            _ if holds(n) && !self.kids[i].is_empty() && many => {
                if n.w <= self.page_w * 0.36 && half >= 140.0 && self.kids[i].iter().all(|k| self.small(*k)) { half } else { room }
            }
            _ if holds(n) && !self.kids[i].is_empty() && n.w > half => room,
            _ => n.w.min(room),
        }
    }
    /// Short enough to read at half width.
    fn small(&self, i: usize) -> bool {
        let n = &self.from[i];
        match &n.kind {
            Kind::Text(t) => n.h < t.size * 2.0 && t.size < 40.0,
            Kind::Chart(_) | Kind::Table(_) => false,
            Kind::Custom { .. } | Kind::Input(_) => n.w <= self.page_w * 0.25,
            _ => self.kids[i].is_empty(),
        }
    }

    /// Put a node at its new place and width. Returns its height.
    fn set(&mut self, i: usize, x: f32, y: f32, w: f32, build: &mut dyn FnMut(&mut Node)) -> f32 {
        let old = &self.from[i];
        let mut n = old.clone();
        (n.x, n.y, n.w) = (x, y, w);
        // Where things go is decided here, not by links made for the wide page.
        n.bind = n.bind.iter().filter(|(k, _)| !["x", "y", "w", "h", "rot", "size"].contains(&&**k)).cloned().collect();
        let k = if old.w > 0.0 { w / old.w } else { 1.0 };
        match &mut n.kind {
            Kind::Text(t) => {
                t.size = shrink(t.size);
                // A number that no longer fits its card gets smaller, not wrapped.
                if old.h < old.line() * 1.5 {
                    let need = n.art.iter().filter_map(|m| if let crate::art::Prim::Text { s, face, .. } = &m.prim { Some(face.width(s, t.size)) } else { None }).fold(0.0, f32::max);
                    if need > w && t.size * w / need >= 12.0 && !t.text.contains('\n') {
                        t.size *= w / need * 0.99;
                    }
                }
            }
            Kind::Chart(_) => n.h = (old.h * k).clamp(old.h.min(220.0), old.h.max(220.0)),
            Kind::Image { .. } | Kind::Path { .. } | Kind::Video { .. } => n.h = old.h * k,
            // Keep a wide block in proportion unless that makes it unreadable.
            Kind::Component(c) if !c.each.is_empty() => {
                // Fewer columns, so each copy stays about as wide as it was made.
                let made = (old.w - c.gap * (c.columns - 1) as f32) / c.columns as f32;
                c.columns = (((w + c.gap) / (made.min(w) * 0.65 + c.gap)) as u32).clamp(1, c.columns);
            }
            Kind::Component(_) if k < 1.0 => n.h = old.h * k.max(0.8),
            _ => {}
        }
        let kids = self.kids[i].clone();
        if !kids.is_empty() {
            let edge = |v: fn(&Rect, &Node) -> f32| kids.iter().map(|c| v(&self.from[*c].frame(), old)).fold(f32::MAX, f32::min);
            let band = w >= old.w.min(self.page_w) || old.w >= self.page_w * 0.95;
            let px = edge(|r, o| r.x0 - o.x).clamp(0.0, if band { EDGE + 2.0 } else { 14.0 }).max(if old.w >= self.page_w * 0.95 { EDGE } else { 0.0 });
            let pt = edge(|r, o| r.y0 - o.y).clamp(0.0, 40.0);
            let low = kids.iter().map(|c| self.from[*c].y + drawn(&self.from[*c])).fold(0.0, f32::max);
            let pb = (old.y + old.h - low).clamp(0.0, pt.max(8.0));
            let bottom = self.place(&kids, x + px, (w - 2.0 * px).max(40.0), y + pt, false, build);
            let need = bottom - y + pb;
            n.h = if matches!(n.kind, Kind::Image { .. }) { n.h.max(need) } else { need };
        }
        build(&mut n);
        let h = n.h;
        self.out[i] = n;
        h
    }
}

/// Width of the longest line, whose words may be drawn apart.
fn longest(n: &Node) -> f32 {
    let mut lines: Vec<[f32; 3]> = vec![];
    for m in n.art.iter() {
        if let crate::art::Prim::Text { x, y, s, size, face, align, .. } = &m.prim {
            let w = face.width(s, *size);
            let x0 = x - w * *align as f32 / 2.0;
            match lines.iter_mut().find(|l| (l[0] - y).abs() < 1.0) {
                Some(l) => (l[1], l[2]) = (l[1].min(x0), l[2].max(x0 + w)),
                None => lines.push([*y, x0, x0 + w]),
            }
        }
    }
    lines.iter().map(|l| l[2] - l[1]).fold(0.0, f32::max)
}

/// Headlines made for a wide page are tamed; body text keeps its size.
fn shrink(size: f32) -> f32 {
    if size > 28.0 { (28.0 * (size / 28.0).sqrt()).min(44.0) } else { size.max(12.0) }
}

impl Node {
    fn line(&self) -> f32 {
        if let Kind::Text(t) = &self.kind { t.size * t.leading } else { 0.0 }
    }
}

