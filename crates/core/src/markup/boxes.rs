//! Boxes side by side: flexible rows and columns, and grids.
use super::style::{Fit, Place, Shape, Show, Style, Track};
use super::{shift, solid, Page, Spot, Took, ENDLESS};
use crate::art::{Mark, Prim};
use crate::dom::{El, Item};

/// One thing in a row or a grid: an element, or words that stand on their own.
struct Child<'a> {
    e: &'a El,
    text: bool,
    st: Style,
    b: Shape,
}

/// Where the first of some things goes, and how much more there is between them.
fn spread(fit: Fit, free: f32, n: usize) -> (f32, f32) {
    let n = n.max(1) as f32;
    match fit {
        Fit::Center => (free / 2.0, 0.0),
        Fit::End => (free, 0.0),
        Fit::Between if n > 1.0 => (0.0, free.max(0.0) / (n - 1.0)),
        Fit::Around => (free.max(0.0) / n / 2.0, free.max(0.0) / n),
        Fit::Evenly => (free.max(0.0) / (n + 1.0), free.max(0.0) / (n + 1.0)),
        _ => (0.0, 0.0),
    }
}
/// The line that the first words stand on.
pub(super) fn baseline(art: &[Mark]) -> Option<f32> {
    art.iter().find_map(|m| if let Prim::Text { y, .. } = &m.prim { Some(*y) } else { None })
}

impl<'a> Page<'a> {
    fn children(&mut self, e: &'a El, st: &Style, w: f32, path: &[&'a El]) -> Vec<Child<'a>> {
        let mut out = vec![];
        for k in &e.kids {
            match k {
                Item::Text(t) if t.trim().is_empty() => {}
                // Words between boxes are a box too. They are found again by where they are.
                Item::Text(_) => out.push(Child { e, text: true, st: st.clone(), b: Shape::new(Show::Block) }),
                Item::El(k) => {
                    let (s, mut b) = self.style(k, st, w, path);
                    if b.show == Show::None {
                        continue;
                    }
                    if b.place == Place::Apart {
                        let at = self.here;
                        self.aside(k, st, path, at);
                        continue;
                    }
                    if b.show == Show::Inline {
                        b.show = Show::Block;
                    }
                    (b.within, b.closed, b.clips) = (false, true, b.closed);
                    out.push(Child { e: k, text: false, st: s, b });
                }
            }
        }
        // Give each its own text by counting.
        let mut texts = e.kids.iter().filter_map(|k| if let Item::Text(t) = k { Some(t).filter(|t| !t.trim().is_empty()) } else { None });
        for c in out.iter_mut().filter(|c| c.text) {
            c.st.mark = texts.next().map_or("".into(), |t| t.as_str().into());
        }
        out.sort_by_key(|c| c.b.order);
        out
    }
    /// Lay out one child at a spot, margins left out.
    fn child(&mut self, c: &Child<'a>, at: Spot, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> Took {
        if c.text {
            let mut bits = vec![];
            self.words(&c.st.mark, &c.st, &mut bits);
            let col = crate::rich::Column { rtl: Some(c.st.rtl), hang: 0.0, x: at.x, width: at.w, align: if self.loose { 0 } else { c.st.align }, tall: c.st.tall, wrap: c.st.wrap };
            if let Some(crate::rich::Bit::Text(s, _)) = bits.last_mut() {
                s.truncate(s.trim_end().len());
            }
            let l = crate::rich::set_lines(bits, &c.st.look, &col, at.y, None, &self.lang, out);
            return Took { h: l.end - at.y, right: l.right, ..Took::default() };
        }
        if solid(c.e) {
            let mut art = vec![];
            let mut b = c.b.clone();
            b.width = b.width.or(Some(at.w).filter(|_| self.loose && c.b.grow > 0.0));
            let [w, h] = self.solid(c.e, &c.st, &b, at.w, &mut art);
            shift(&mut art, at.x, at.y);
            out.extend(art);
            return Took { h, right: at.x + w, ..Took::default() };
        }
        if self.quiet == 0 {
            return self.boxed(c.e, &c.st, &c.b, at, out, path);
        }
        let b = &c.b;
        let bits = |v: f32| v.to_bits();
        let key = (c.e as *const El, [bits(at.w), at.h.map_or(0, bits), bits(b.sides()[0]), bits(b.sides()[1]), b.back.0 ^ b.border[0].1 .0 ^ bits(b.height.unwrap_or(-1.0))], self.loose);
        let (art, took) = match self.done.get(&key) {
            Some(d) => d.clone(),
            None => {
                let mut art = vec![];
                let took = self.boxed(c.e, &c.st, b, Spot { x: 0.0, y: 0.0, ..at }, &mut art, path);
                let d = (std::rc::Rc::new(art), took);
                self.done.insert(key, d.clone());
                d
            }
        };
        let from = out.len();
        out.extend(art.iter().cloned());
        let [dx, dy] = if b.place == Place::Moved { super::moved(b, at.w, at.h) } else { [0.0; 2] };
        shift(&mut out[from..], at.x + dx, at.y + dy);
        Took { right: took.right + at.x, ..took }
    }
    fn child_wants(&mut self, c: &Child<'a>, room: f32, path: &mut Vec<&'a El>) -> f32 {
        if c.text {
            let was = std::mem::replace(&mut self.loose, true);
            let w = self.child(c, Spot { x: 0.0, y: 0.0, w: room, h: None }, &mut vec![], path).right;
            self.loose = was;
            return w;
        }
        self.wants(c.e, &c.st, &c.b, room, path)
    }

    /// CSS Flexible Box Layout: first sizes, then lines, then what is left or missing.
    pub(super) fn flex(&mut self, e: &'a El, st: &Style, b: &Shape, at: Spot, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> Took {
        let mut kids = self.children(e, st, at.w, path);
        // From the other end: the last one first, and what was at the start at the end.
        let turned = b.turned != (st.rtl && !b.upright);
        let other = turned.then(|| Shape { justify: match b.justify { Fit::Start | Fit::Stretch => Fit::End, Fit::End => Fit::Start, j => j }, ..b.clone() });
        if turned {
            kids.reverse();
        }
        let b = other.as_ref().unwrap_or(b);
        self.quiet += 1;
        let took = if b.upright { self.column(&kids, b, at, out, path) } else { self.rows(&kids, b, at, out, path) };
        self.quiet -= 1;
        if self.quiet == 0 {
            self.paging.no.push([at.y, at.y + took.h]);
        }
        took
    }

    fn rows(&mut self, kids: &[Child<'a>], b: &Shape, at: Spot, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> Took {
        // A hair more, so that rounding doesn't break a line.
        let first: Vec<f32> = kids.iter().map(|c| c.b.basis.filter(|_| !self.loose || c.b.basis > Some(0.0)).map(|w| c.b.bound(if c.b.whole_box { w } else { w + c.b.sides()[0] }))
            .unwrap_or_else(|| self.child_wants(c, if self.loose && at.w < ENDLESS / 2.0 { at.w } else { ENDLESS }, path) + 0.02)).collect();
        let side = |c: &Child| c.b.margin[1] + c.b.margin[3];
        // Which of them share a line.
        let mut lines: Vec<std::ops::Range<usize>> = vec![];
        let (mut from, mut used) = (0, 0.0);
        for (i, c) in kids.iter().enumerate() {
            let w = first[i] + side(c);
            if b.wraps && i > from && used + b.gap[1] + w > at.w + 0.1 {
                lines.push(from..i);
                (from, used) = (i, 0.0);
            }
            used += w + if i > from { b.gap[1] } else { 0.0 };
        }
        if from < kids.len() {
            lines.push(from..kids.len());
        }
        let one = lines.len() == 1;
        let (mut y, mut right) = (at.y, at.x);
        for (nr, line) in lines.iter().enumerate() {
            let own = &kids[line.clone()];
            let mut wide = first[line.clone()].to_vec();
            let n = own.len();
            let room = at.w - b.gap[1] * (n - 1) as f32 - own.iter().map(side).sum::<f32>();
            if !self.loose {
                self.share(own, &mut wide, room, path);
            }
            let mut free = if self.loose { 0.0 } else { room - wide.iter().sum::<f32>() };
            // Margins that take what is left come before everything else.
            let autos = own.iter().map(|c| c.b.auto[1] as u32 + c.b.auto[3] as u32).sum::<u32>();
            let each = if autos > 0 { std::mem::take(&mut free).max(0.0) / autos as f32 } else { 0.0 };
            let (start, more) = spread(b.justify, free, n);
            let start = if start < 0.0 && b.justify == Fit::Center { start } else { start.max(if b.justify == Fit::End { free } else { 0.0 }) };
            let mut x = at.x + start;
            let mut done: Vec<(Vec<Mark>, f32, Took, f32)> = vec![];
            for (c, w) in own.iter().zip(&wide) {
                x += c.b.margin[3] + if c.b.auto[3] { each } else { 0.0 };
                let mut art = vec![];
                let took = self.child(c, Spot { x, y: 0.0, w: *w, h: None }, &mut art, path);
                let base = baseline(&art).unwrap_or(took.h);
                done.push((art, x, took, base));
                x += w + c.b.margin[1] + if c.b.auto[1] { each } else { 0.0 } + b.gap[1] + more;
            }
            let how = |c: &Child| c.b.own.unwrap_or(b.items);
            let high = |c: &Child, t: &Took| t.h + c.b.margin[0] + c.b.margin[2];
            // Those on one line of letters may need more room than the tallest.
            let rise = own.iter().zip(&done).filter(|(c, _)| how(c) == Fit::Baseline).map(|(c, d)| d.3 + c.b.margin[0]).fold(0.0, f32::max);
            let drop = own.iter().zip(&done).filter(|(c, _)| how(c) == Fit::Baseline).map(|(c, d)| high(c, &d.2) - d.3 - c.b.margin[0]).fold(0.0, f32::max);
            let mut tall = own.iter().zip(&done).map(|(c, d)| high(c, &d.2)).fold(rise + drop, f32::max);
            if one {
                tall = at.h.unwrap_or(tall).max(b.lowest() - b.sides()[1]);
            }
            for (i, (c, (mut art, x, took, base))) in own.iter().zip(done).enumerate() {
                let free = tall - high(c, &took);
                let top = match how(c) {
                    _ if c.b.auto[0] && c.b.auto[2] => free / 2.0,
                    _ if c.b.auto[0] => free,
                    Fit::Center => free / 2.0,
                    Fit::End => free,
                    Fit::Baseline => rise - base - c.b.margin[0],
                    _ => 0.0,
                } + y + c.b.margin[0];
                right = right.max(x + wide[i] + c.b.margin[1]);
                // Stretched ones are equally tall, and what is in them can go by that.
                if how(c) == Fit::Stretch && c.b.height.is_none() && free > 0.01 && !c.text && !solid(c.e) && !(c.b.auto[0] || c.b.auto[2]) && !self.loose {
                    let from = out.len();
                    if matches!(c.b.show, Show::Flex | Show::Grid) {
                        self.child(c, Spot { x, y: top, w: wide[i], h: Some(took.h + free) }, out, path);
                    } else {
                        // Only the frame is taller.
                        let bare = Shape { back: crate::model::Color(0), border: c.b.border.map(|e| (e.0, crate::model::Color(0))), ..c.b.clone() };
                        let plain = Child { e: c.e, text: false, st: c.st.clone(), b: bare };
                        self.child(&plain, Spot { x, y: top, w: wide[i], h: None }, out, path);
                        self.frame(&c.b, x, top, wide[i], took.h + free, from, out);
                    }
                } else {
                    shift(&mut art, 0.0, top);
                    out.extend(art);
                }
            }
            y += tall + if nr + 1 < lines.len() { b.gap[0] } else { 0.0 };
        }
        Took { h: at.h.unwrap_or(y - at.y).max(y - at.y), right, ..Took::default() }
    }

    /// Free room goes to those that grow, and missing room is taken from those that shrink.
    fn share(&mut self, kids: &[Child<'a>], wide: &mut [f32], room: f32, path: &mut Vec<&'a El>) {
        let first = wide.to_vec();
        let growing = first.iter().sum::<f32>() < room;
        let part = |i: usize| if growing { kids[i].b.grow } else { kids[i].b.shrink * (first[i] - kids[i].b.sides()[0]).max(0.01) };
        // Nothing gets narrower than its longest word, unless it says so.
        let mut least = vec![None; kids.len()];
        let mut set: Vec<bool> = (0..kids.len()).map(|i| part(i) <= 0.0).collect();
        for (i, c) in kids.iter().enumerate().filter(|(i, c)| set[*i] && c.b.basis.is_some() && c.b.least.is_none() && !c.b.clips) {
            wide[i] = wide[i].max(self.child_wants(c, 1.0, path));
        }
        for _ in 0..=kids.len() {
            let left = room - (0..kids.len()).map(|i| if set[i] { wide[i] } else { first[i] }).sum::<f32>();
            let parts: f32 = (0..kids.len()).filter(|i| !set[*i]).map(part).sum();
            if parts <= 0.0 {
                break;
            }
            let left = if growing && parts < 1.0 { left * parts } else { left };
            let mut again = false;
            for i in 0..kids.len() {
                if set[i] {
                    continue;
                }
                let w = first[i] + left * part(i) / parts;
                let c = &kids[i];
                let low = if growing && c.b.basis.is_none() || c.b.least.is_some() || c.b.clips { 0.0 } else {
                    let own = c.b.wide().unwrap_or(f32::MAX);
                    least[i].get_or_insert_with(|| { let b = Shape { width: None, ..c.b.clone() }; self.child_wants(&Child { e: c.e, text: c.text, st: c.st.clone(), b }, 1.0, path) }).min(own)
                };
                wide[i] = c.b.bound(w).max(low);
                if (wide[i] - w).abs() > 0.01 {
                    (set[i], again) = (true, true);
                }
            }
            if !again {
                break;
            }
        }
    }

    fn column(&mut self, kids: &[Child<'a>], b: &Shape, at: Spot, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> Took {
        let mut done = vec![];
        let mut right = at.x;
        for c in kids {
            let room = (at.w - c.b.margin[1] - c.b.margin[3]).max(1.0);
            let how = c.b.own.unwrap_or(b.items);
            let auto = c.b.auto[1] || c.b.auto[3];
            let w = match c.b.wide() {
                Some(w) => w,
                None if how == Fit::Stretch && !auto || self.loose => c.b.bound(room),
                None => self.child_wants(c, ENDLESS, path).min(room) + 0.02,
            };
            let free = if self.loose { 0.0 } else { room - w };
            let x = at.x + c.b.margin[3] + match how {
                _ if c.b.auto[1] && c.b.auto[3] => free / 2.0,
                _ if c.b.auto[3] => free,
                Fit::Center => free / 2.0,
                Fit::End => free,
                _ => 0.0,
            };
            let mut art = vec![];
            let free = Child { e: c.e, text: c.text, st: c.st.clone(), b: Shape { height: c.b.height.filter(|_| c.b.basis.is_none()), ..c.b.clone() } };
            let mut took = self.child(&free, Spot { x, y: 0.0, w, h: None }, &mut art, path);
            if let Some(h) = c.b.basis.filter(|h| *h > 0.0) {
                took.h = took.h.max(h);
            }
            right = right.max(took.right + c.b.margin[1]);
            done.push((art, x, w, took.h));
        }
        let gaps = b.gap[0] * kids.len().saturating_sub(1) as f32;
        let sum: f32 = kids.iter().zip(&done).map(|(c, d)| d.3 + c.b.margin[0] + c.b.margin[2]).sum::<f32>() + gaps;
        let high = at.h.unwrap_or(0.0).max(b.lowest() - b.sides()[1]);
        let mut free = (high - sum).max(0.0);
        let grow: f32 = kids.iter().map(|c| c.b.grow).sum();
        let autos = kids.iter().map(|c| c.b.auto[0] as u32 + c.b.auto[2] as u32).sum::<u32>();
        let mut y = at.y;
        let mut more = 0.0;
        let extra = if grow > 0.0 { std::mem::take(&mut free) / grow.max(1.0) } else { 0.0 };
        let each = if autos > 0 { std::mem::take(&mut free) / autos as f32 } else { 0.0 };
        if free > 0.0 {
            let (start, m) = spread(b.justify, free, kids.len());
            y += start;
            more = m;
        }
        for (i, (c, (mut art, x, w, h))) in kids.iter().zip(done).enumerate() {
            y += c.b.margin[0] + if c.b.auto[0] { each } else { 0.0 } + if i > 0 { b.gap[0] + more } else { 0.0 };
            let tall = h + extra * c.b.grow;
            if tall > h + 0.01 && !c.text && !solid(c.e) {
                self.child(c, Spot { x, y, w, h: Some(tall) }, out, path);
            } else {
                shift(&mut art, 0.0, y);
                out.extend(art);
            }
            y += tall + c.b.margin[2] + if c.b.auto[2] { each } else { 0.0 };
        }
        Took { h: (y - at.y).max(high), right, ..Took::default() }
    }

    /// CSS Grid Layout, without named areas.
    pub(super) fn grid(&mut self, e: &'a El, st: &Style, b: &Shape, at: Spot, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> Took {
        // Percentages are of a column, so they wait until those are known.
        let was = std::mem::replace(&mut self.loose, true);
        let mut kids = self.children(e, st, at.w, path);
        self.loose = was;
        let mut cols = if b.cols.is_empty() { vec![Track::Auto] } else { b.cols.clone() };
        cols.resize(cols.len().max(b.areas.iter().map(Vec::len).max().unwrap_or(0)), Track::Auto);
        for c in kids.iter_mut() {
            let Some(name) = &c.b.area else { continue };
            let rows: Vec<usize> = (0..b.areas.len()).filter(|r| b.areas[*r].contains(name)).collect();
            let (Some(a), Some(z)) = (rows.first(), rows.last()) else { continue };
            let row = &b.areas[*a];
            let (x, w) = (row.iter().position(|n| n == name).unwrap_or(0), row.iter().filter(|n| *n == name).count());
            c.b.cell = [(x as i32 + 1, w), (*a as i32 + 1, z - a + 1)];
        }
        if b.down {
            // Down first, then on in the next column.
            let n = b.rows.len().max(b.areas.len()).max(1);
            for (i, c) in kids.iter_mut().filter(|c| c.b.cell[0].0 == 0 && c.b.cell[1].0 == 0).enumerate() {
                (c.b.cell[0].0, c.b.cell[1].0) = ((i / n) as i32 + 1, (i % n) as i32 + 1);
            }
        }
        let own = cols.len();
        // "-1" is the last line of those that were asked for.
        let line = |v: i32, n: usize| if v > 500 { (n as i32 + v - 1000).max(1) } else { v };
        let place: Vec<[(i32, usize); 2]> = kids.iter().map(|c| {
            let [(x, w), (y, h)] = c.b.cell;
            let (x0, x1) = (line(x, own), line(x + w as i32, own));
            let w = if x > 0 && x <= 500 && x + w as i32 > 500 { (x1 - x0).max(1) as usize } else { w };
            [(x0, w), (line(y, b.rows.len()), h)]
        }).collect();
        for p in &place {
            let need = p[0].0.max(1) as usize - 1 + p[0].1;
            cols.resize(cols.len().max(need.min(200)), Track::Auto);
        }
        let n = cols.len();
        // Those with a row of their own first, the others where there is room.
        let mut taken: Vec<Vec<bool>> = vec![];
        let mut spots = vec![(0usize, 0usize); kids.len()];
        let mut put = |taken: &mut Vec<Vec<bool>>, i: usize, x: usize, y: usize, w: usize, h: usize| {
            taken.resize(taken.len().max(y + h), vec![false; n]);
            taken[y..y + h].iter_mut().for_each(|r| r[x..(x + w).min(n)].fill(true));
            spots[i] = (x, y);
        };
        let (mut cx, mut cy) = (0, 0);
        for fixed in [true, false] {
            for (i, [(x, w), (y, h)]) in place.iter().copied().enumerate() {
                if (x > 0 && y > 0) != fixed {
                    continue;
                }
                let w = w.min(n);
                if fixed {
                    put(&mut taken, i, (x as usize - 1).min(n - 1), y as usize - 1, w, h);
                    continue;
                }
                if y > 0 {
                    (cx, cy) = (0, y as usize - 1);
                }
                loop {
                    if x > 0 {
                        if cx > x as usize - 1 {
                            cy += 1;
                        }
                        cx = x as usize - 1;
                    } else if cx + w > n {
                        (cx, cy) = (0, cy + 1);
                    }
                    let free = (cy..cy + h).all(|y| taken.get(y).is_none_or(|r| !r[cx..(cx + w).min(n)].iter().any(|t| *t)));
                    if free {
                        break;
                    }
                    if x > 0 { cy += 1 } else { cx += 1 }
                }
                put(&mut taken, i, cx, cy, w, h);
                cx += w;
            }
        }
        self.quiet += 1;
        let gap = b.gap;
        // How wide columns are: set, by what is in them, and parts of the rest.
        let mut wide = vec![0.0f32; n];
        for (i, t) in cols.iter().enumerate() {
            if let Track::Fixed(w) = t {
                wide[i] = *w;
            }
        }
        for one in [true, false] {
            for (c, (x, _)) in kids.iter().zip(&spots) {
                let w = c.b.cell[0].1.min(n - x).max(1);
                let own = *x..*x + w;
                let auto: Vec<usize> = own.clone().filter(|i| cols[*i] == Track::Auto || self.loose && matches!(cols[*i], Track::Part(_))).collect();
                if (w == 1) != one || auto.is_empty() || !self.loose && own.clone().any(|i| matches!(cols[i], Track::Part(_))) {
                    continue;
                }
                let need = self.child_wants(c, if self.loose { at.w } else { ENDLESS }, path) + c.b.margin[1] + c.b.margin[3] + 0.02;
                let miss = need - wide[own].iter().sum::<f32>() - gap[1] * (w - 1) as f32;
                if miss > 0.0 {
                    auto.iter().for_each(|i| wide[*i] += miss / auto.len() as f32);
                }
            }
        }
        if !self.loose {
            let room = at.w - gap[1] * (n - 1) as f32;
            let parts: f32 = cols.iter().map(|t| if let Track::Part(p) = t { *p } else { 0.0 }).sum();
            let autos: Vec<usize> = (0..n).filter(|i| cols[*i] == Track::Auto).collect();
            let sum: f32 = wide.iter().sum();
            if sum > room && !autos.is_empty() {
                // Too much: those by content give way down to their longest words.
                let mut least = vec![0.0f32; n];
                for (c, (x, _)) in kids.iter().zip(&spots).filter(|(c, _)| c.b.cell[0].1 == 1) {
                    if cols[*x] == Track::Auto {
                        least[*x] = least[*x].max(self.child_wants(c, 1.0, path) + c.b.margin[1] + c.b.margin[3]);
                    }
                }
                let give: f32 = autos.iter().map(|i| (wide[*i] - least[*i]).max(0.0)).sum();
                let k = if give > 0.0 { ((sum - room) / give).min(1.0) } else { 0.0 };
                autos.iter().for_each(|i| wide[*i] -= (wide[*i] - least[*i]).max(0.0) * k);
            } else if parts > 0.0 {
                let mut least = vec![0.0f32; n];
                for (c, (x, _)) in kids.iter().zip(&spots).filter(|(c, _)| c.b.cell[0].1 == 1 && !c.b.clips) {
                    if matches!(cols[*x], Track::Part(_)) {
                        least[*x] = least[*x].max(self.child_wants(c, 1.0, path) + c.b.margin[1] + c.b.margin[3]);
                    }
                }
                let mut held = vec![false; n];
                loop {
                    let part = |i: usize| if let (Track::Part(p), false) = (cols[i], held[i]) { p } else { 0.0 };
                    let parts: f32 = (0..n).map(part).sum();
                    let left = (room - (0..n).filter(|i| held[*i] || !matches!(cols[*i], Track::Part(_))).map(|i| wide[i]).sum::<f32>()).max(0.0);
                    let short = (0..n).find(|i| part(*i) > 0.0 && left * part(*i) / parts.max(1.0) < least[*i] - 0.01);
                    let Some(i) = short else {
                        for i in 0..n {
                            if part(i) > 0.0 {
                                wide[i] = left * part(i) / parts.max(1.0);
                            }
                        }
                        break;
                    };
                    (held[i], wide[i]) = (true, least[i]);
                }
            } else if !autos.is_empty() && matches!(b.justify, Fit::Start | Fit::Stretch) {
                autos.iter().for_each(|i| wide[*i] += (room - sum) / autos.len() as f32);
            }
        }
        let free = if self.loose { 0.0 } else { at.w - wide.iter().sum::<f32>() - gap[1] * (n - 1) as f32 };
        let (start, more) = spread(b.justify, free, n);
        let left: Vec<f32> = (0..=n).map(|i| at.x + start + wide[..i].iter().sum::<f32>() + (gap[1] + more) * i as f32).collect();
        // Rows are as tall as what is in them.
        let count = taken.len();
        let mut tall: Vec<f32> = (0..count).map(|i| if let Some(Track::Fixed(h)) = b.rows.get(i) { *h } else { 0.0 }).collect();
        let mut done = vec![];
        for (c, (x, y)) in kids.iter_mut().zip(&spots) {
            let (w, h) = (c.b.cell[0].1.min(n - x).max(1), c.b.cell[1].1);
            let room = wide[*x..x + w].iter().sum::<f32>() + (gap[1] + more) * (w - 1) as f32;
            if !self.loose && !c.text {
                let b = self.style(c.e, st, room, path).1;
                c.b = Shape { show: c.b.show, within: false, closed: true, clips: b.closed, ..b };
            }
            let c = &*c;
            let room = (room - c.b.margin[1] - c.b.margin[3]).max(1.0);
            let auto = c.b.auto[1] || c.b.auto[3];
            let bw = match c.b.wide() {
                Some(w) => w,
                None if auto => self.child_wants(c, ENDLESS, path).min(room) + 0.02,
                None => c.b.bound(room),
            };
            let bx = left[*x] + c.b.margin[3] + if c.b.auto[1] && c.b.auto[3] { (room - bw) / 2.0 } else if c.b.auto[3] { room - bw } else { 0.0 };
            let mut art = vec![];
            let took = self.child(c, Spot { x: bx, y: 0.0, w: bw, h: None }, &mut art, path);
            if h == 1 && !matches!(b.rows.get(*y), Some(Track::Fixed(_))) {
                tall[*y] = tall[*y].max(took.h + c.b.margin[0] + c.b.margin[2]);
            }
            done.push((art, bx, bw, took.h));
        }
        for ((c, (_, y)), d) in kids.iter().zip(&spots).zip(&done).filter(|x| x.0 .0.b.cell[1].1 > 1) {
            let h = c.b.cell[1].1;
            let have = tall[*y..y + h].iter().sum::<f32>() + gap[0] * (h - 1) as f32;
            tall[y + h - 1] += (d.3 + c.b.margin[0] + c.b.margin[2] - have).max(0.0);
        }
        let high = at.h.unwrap_or(0.0).max(b.lowest() - b.sides()[1]);
        let sum = tall.iter().sum::<f32>() + gap[0] * count.saturating_sub(1) as f32;
        let loose_rows: Vec<usize> = (0..count).filter(|i| !matches!(b.rows.get(*i), Some(Track::Fixed(_)))).collect();
        if high > sum && !loose_rows.is_empty() {
            loose_rows.iter().for_each(|i| tall[*i] += (high - sum) / loose_rows.len() as f32);
        }
        let top: Vec<f32> = (0..=count).map(|i| at.y + tall[..i].iter().sum::<f32>() + gap[0] * i as f32).collect();
        for ((c, (_, y)), (mut art, x, w, h)) in kids.iter().zip(&spots).zip(done) {
            let room = tall[*y..y + c.b.cell[1].1].iter().sum::<f32>() + gap[0] * (c.b.cell[1].1 - 1) as f32 - c.b.margin[0] - c.b.margin[2];
            let how = c.b.own.unwrap_or(b.items);
            let ty = top[*y] + c.b.margin[0] + match how { Fit::Center => (room - h) / 2.0, Fit::End => room - h, _ => 0.0 };
            if how == Fit::Stretch && c.b.height.is_none() && room > h + 0.01 && !c.text && !solid(c.e) && !self.loose {
                self.child(c, Spot { x, y: ty, w, h: Some(room) }, out, path);
            } else {
                shift(&mut art, 0.0, ty);
                out.extend(art);
            }
        }
        self.quiet -= 1;
        if self.quiet == 0 {
            // Rows stay whole, and pages end between them.
            for y in 0..count {
                self.paging.can.push(top[y]);
                self.paging.no.push([top[y], top[y] + tall[y]]);
            }
            for (c, (_, y)) in kids.iter().zip(&spots) {
                self.paging.no.push([top[*y], top[y + c.b.cell[1].1 - 1] + tall[y + c.b.cell[1].1 - 1]]);
            }
        }
        let right = left[n] - gap[1] - more;
        Took { h: sum.max(high), right, ..Took::default() }
    }
}
