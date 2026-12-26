//! Tables, after chapter 17 of CSS 2.1 and CSS Table 3: rows, groups, columns
//! and captions, borders that are shared or set apart, widths by content, by
//! number or in percent, cells over several columns and rows, tables in cells.
use super::style::{Role, Shape, Show, Style};
use super::{shift, Gap, Page, Spot, Took, ENDLESS};
use crate::art::{Ink, Mark, Prim};
use crate::dom::El;
use crate::model::Color;

/// What a column could use, and what it asks for.
#[derive(Clone, Copy, Default, Debug)]
struct Wish {
    least: f32,
    most: f32,
    /// It has a width of its own.
    fixed: bool,
    share: Option<f32>,
}
struct Cell<'a> {
    e: &'a El,
    st: Style,
    b: Shape,
    /// First column and row, and how many of them.
    col: usize,
    row: usize,
    cols: usize,
    rows: usize,
    /// 0 top to 1 bottom, or on one line with others.
    fall: Option<f32>,
    path: Vec<&'a El>,
}
struct Row<'a> {
    st: Style,
    b: Shape,
    group: Option<(usize, Shape)>,
    path: Vec<&'a El>,
    kids: Vec<&'a El>,
}
/// All that a table consists of, before anything is measured.
struct Parts<'a> {
    rows: Vec<Row<'a>>,
    cells: Vec<Cell<'a>>,
    cols: Vec<(Wish, Color, Shape)>,
    /// How many rows are headings.
    lead: usize,
    n: usize,
}
type Edge = (f32, Color);

/// Divide `room` among columns. First each gets its least, then those with a
/// share in percent get that, then those with a width, then all others up to
/// what they could use. What is still left goes to those without a wish.
fn divide(all: &[Wish], room: f32, whole: f32) -> Vec<f32> {
    let sum = |v: &[f32]| v.iter().sum::<f32>();
    let part = |w: &Wish| w.share.map(|p| (p * whole).max(w.least));
    let steps: [Vec<f32>; 4] = [
        all.iter().map(|w| w.least).collect(),
        all.iter().map(|w| part(w).unwrap_or(w.least)).collect(),
        all.iter().map(|w| part(w).unwrap_or(if w.fixed { w.most } else { w.least })).collect(),
        all.iter().map(|w| part(w).unwrap_or(w.most)).collect(),
    ];
    if sum(&steps[0]) >= room {
        return steps[0].clone();
    }
    for s in steps.windows(2) {
        let (a, b) = (sum(&s[0]), sum(&s[1]));
        if b >= room {
            let k = (room - a) / (b - a).max(1e-6);
            return s[0].iter().zip(&s[1]).map(|(a, b)| a + (b - a) * k).collect();
        }
    }
    more(all, &steps[3], room - sum(&steps[3]))
}
/// Give columns more than they could use.
fn more(all: &[Wish], have: &[f32], left: f32) -> Vec<f32> {
    let kinds: [&dyn Fn(&Wish) -> f32; 5] = [
        &|w| if w.share.is_none() && !w.fixed { w.most } else { 0.0 },
        &|w| (w.share.is_none() && !w.fixed) as u8 as f32,
        &|w| if w.share.is_none() { w.most } else { 0.0 },
        &|w| w.share.unwrap_or(0.0),
        &|_| 1.0,
    ];
    for f in kinds {
        let sum: f32 = all.iter().map(f).sum();
        if sum > 0.0 {
            return all.iter().zip(have).map(|(w, h)| h + left * f(w) / sum).collect();
        }
    }
    have.to_vec()
}
/// A number in an attribute, such as colspan. Older ones may be followed by anything.
fn count(e: &El, k: &str) -> Option<usize> {
    let s = e.get(k)?.trim();
    s[..s.bytes().take_while(u8::is_ascii_digit).count()].parse().ok()
}

impl<'a> Page<'a> {
    /// A table with its captions and its frame. Margins are left to the caller.
    pub(super) fn whole_table(&mut self, e: &'a El, st: &Style, b: &Shape, at: Spot, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> Took {
        let mut y = at.y;
        let mut right = at.x;
        path.push(e);
        let mut names = vec![];
        for k in e.els() {
            let (s, kb) = self.style(k, st, at.w, path);
            if kb.role == Role::Caption && kb.show != Show::None {
                names.push((k, s, kb));
            }
        }
        for low in [false, true] {
            if low {
                path.pop();
                let from = out.len();
                let apart = b.apart(st);
                let mut own = b.clone();
                // Shared borders are drawn with those of the cells.
                if apart.is_none() {
                    (own.border, own.pad) = ([(0.0, Color(0)); 4], [0.0; 4]);
                }
                let [sx, sy] = own.sides();
                let inside = Spot { x: at.x + own.pad[3] + own.border[3].0, y: y + own.pad[0] + own.border[0].0, w: (at.w - sx).max(1.0), h: at.h.or(b.height).map(|h| if b.whole_box && apart.is_some() { h - sy } else { h }) };
                path.push(e);
                let took = self.table(e, st, b, apart, inside, out, path);
                let h = (took.h + sy).max(b.lowest());
                let w = if self.loose { took.right + own.pad[1] + own.border[1].0 - at.x } else { at.w };
                self.frame(&own, at.x, y, w, h, from, out);
                right = right.max(at.x + w);
                y += h;
            }
            for (k, s, kb) in names.iter().filter(|c| c.1.under == low) {
                let top = y;
                let took = self.boxed(k, s, kb, Spot { x: at.x, y: y + kb.margin[0], w: at.w, h: None }, out, path);
                // A long word in it makes the table wider, a long line doesn't.
                if self.loose && at.w < 2.0 {
                    right = right.max(took.right);
                }
                y += took.h + took.below.size() + kb.margin[0] + kb.margin[2];
                if self.quiet == 0 {
                    self.paging.no.push([top - low as u8 as f32, y + (!low) as u8 as f32]);
                }
            }
        }
        path.pop();
        Took { h: y - at.y, right, below: Gap::default() }
    }

    /// Rows in the order they show: headings first and footers last, wherever they were written.
    fn parts(&mut self, e: &'a El, st: &Style, w: f32, path: &[&'a El]) -> Parts<'a> {
        let mut rows: [Vec<Row<'a>>; 3] = Default::default();
        let mut cols: Vec<(Wish, Color, Shape)> = vec![];
        let mut groups = 0;
        // Things without a row of their own get one, and share it with their neighbors.
        fn loose_ones<'b>(to: &mut Vec<Row<'b>>, k: &'b El, st: &Style, group: &Option<(usize, Shape)>, path: &[&'b El], open: &mut bool) {
            if !*open {
                to.push(Row { st: st.clone(), b: Shape::new(Show::Block), group: group.clone(), path: path.to_vec(), kids: vec![] });
            }
            *open = true;
            to.last_mut().unwrap().kids.push(k);
        }
        let mut open = false;
        let (mut heads, mut foots) = (false, false);
        for k in e.els() {
            let (s, b) = self.style(k, st, w, path);
            if b.show == Show::None || b.role == Role::Caption {
                continue;
            }
            let col = |b: &Shape| (Wish { least: 0.0, most: b.width.unwrap_or(0.0), fixed: b.width.is_some(), share: b.share }, b.back, b.clone());
            match b.role {
                Role::Col => (0..count(k, "span").unwrap_or(1).clamp(1, 1000)).for_each(|_| cols.push(col(&b))),
                Role::Cols => {
                    let mut inside = path.to_vec();
                    inside.push(k);
                    let own: Vec<_> = k.els().collect();
                    for c in &own {
                        let (_, mut cb) = self.style(c, &s, w, &inside);
                        if !cb.back.visible() { cb.back = b.back; }
                        if cb.width.is_none() && cb.share.is_none() { (cb.width, cb.share) = (b.width, b.share); }
                        (0..count(c, "span").unwrap_or(1).clamp(1, 1000)).for_each(|_| cols.push(col(&cb)));
                    }
                    if own.is_empty() {
                        (0..count(k, "span").unwrap_or(1).clamp(1, 1000)).for_each(|_| cols.push(col(&b)));
                    }
                }
                Role::Head | Role::Body | Role::Foot => {
                    open = false;
                    groups += 1;
                    // Only the first of its kind is moved.
                    let to = match b.role { Role::Head if !heads => { heads = true; 0 } Role::Foot if !foots => { foots = true; 2 } _ => 1 };
                    let group = Some((groups, b.clone()));
                    let mut inside = path.to_vec();
                    inside.push(k);
                    let mut one = false;
                    for r in k.els() {
                        let (rs, rb) = self.style(r, &s, w, &inside);
                        if rb.show == Show::None {
                            continue;
                        }
                        if rb.role == Role::Row {
                            one = false;
                            let mut p = inside.clone();
                            p.push(r);
                            rows[to].push(Row { st: rs, b: rb, group: group.clone(), path: p, kids: r.els().collect() });
                        } else {
                            loose_ones(&mut rows[to], r, &s, &group, &inside, &mut one);
                        }
                    }
                }
                Role::Row => {
                    open = false;
                    let mut p = path.to_vec();
                    p.push(k);
                    rows[1].push(Row { st: s, b, group: None, path: p, kids: k.els().collect() });
                }
                _ => loose_ones(&mut rows[1], k, st, &None, path, &mut open),
            }
        }
        let lead = rows[0].len();
        let rows: Vec<Row<'a>> = rows.into_iter().flatten().collect();
        // Cells from rows above take places in the rows they reach into, and don't leave their group.
        let mut cells = vec![];
        let mut busy: Vec<usize> = vec![];
        for (at, r) in rows.iter().enumerate() {
            let mut i = 0;
            let same = rows[at..].iter().take_while(|o| o.group.as_ref().map(|g| g.0) == r.group.as_ref().map(|g| g.0)).count();
            for k in &r.kids {
                let (cs, mut cb) = self.style(k, &r.st, w, &r.path);
                if cb.show == Show::None {
                    continue;
                }
                let wide = count(k, "colspan").unwrap_or(1).clamp(1, 1000);
                // Browsers look for the first free place only and let a wide cell lie on what
                // comes down from above. Here it goes where all of it has room.
                while let Some(n) = (i..i + wide).rev().find(|n| busy.get(*n).is_some_and(|b| *b > at)) {
                    i = n + 1;
                }
                let down = match count(k, "rowspan").unwrap_or(1) { 0 => same, n => n.min(same) };
                if busy.len() < i + wide {
                    busy.resize(i + wide, 0);
                }
                busy[i..i + wide].iter_mut().for_each(|b| *b = (*b).max(at + down));
                // A row's color shows behind its cells, a group's behind its rows, a column's behind that.
                if !cb.back.visible() {
                    cb.back = [Some(r.b.back), r.group.as_ref().map(|g| g.1.back), cols.get(i).map(|c| c.1)].into_iter().flatten().find(|c| c.visible()).unwrap_or(Color(0));
                }
                let ups = [Some(&cb), Some(&r.b), r.group.as_ref().map(|g| &g.1)];
                let fall = ups.into_iter().flatten().find(|b| b.base || b.fall.is_some()).map_or(Some(0.5), |b| b.fall);
                cells.push(Cell { e: k, st: cs, b: cb, col: i, row: at, cols: wide, rows: down, fall, path: r.path.clone() });
                i += wide;
            }
        }
        let n = cells.iter().map(|c| c.col + c.cols).max().unwrap_or(0).max(if cells.is_empty() { 0 } else { cols.len() });
        let n = n.min(2000);
        cells.retain(|c: &Cell| c.col < n);
        Parts { rows, cells, cols, lead, n }
    }

    #[allow(clippy::too_many_arguments)]
    fn table(&mut self, e: &'a El, st: &Style, b: &Shape, apart: Option<[f32; 2]>, at: Spot, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> Took {
        let Spot { x, y, w, h: high } = at;
        let Parts { rows, mut cells, cols, lead, n } = self.parts(e, st, w, path);
        let count = rows.len();
        if n == 0 || path.iter().filter(|p| p.tag == "table").count() > 25 {
            return Took { right: x, ..Took::default() };
        }
        self.quiet += 1;
        // Shared borders: of all that meet at an edge the widest is drawn, and
        // of equal ones that of the cell, the row, the group, the column, the table.
        let none = (0.0, Color(0));
        let (mut down, mut across): (Vec<Edge>, Vec<Edge>) = (vec![], vec![]);
        if apart.is_none() {
            (down, across) = (vec![none; (n + 1) * count], vec![none; n * (count + 1)]);
            // Below zero is `hidden`, and nothing is drawn there.
            let mut wins = |i: usize, vertical: bool, o: Edge| {
                let to = if vertical { &mut down[i] } else { &mut across[i] };
                if to.0 >= 0.0 && (o.0 > to.0 || o.0 < 0.0) { *to = o; }
            };
            let mut inner = vec![[false; 2]; n * count];
            for c in &cells {
                let (r0, r1, c0, c1) = (c.row, c.row + c.rows, c.col, (c.col + c.cols).min(n));
                for r in r0..r1 { for k in c0..c1 { inner[r * n + k] = [r > r0, k > c0]; } }
            }
            let mut frame = |b: &Shape, r0: usize, r1: usize, c0: usize, c1: usize| {
                let b: [Edge; 4] = std::array::from_fn(|i| if b.hidden[i] { (-1.0, Color(0)) } else { b.border[i] });
                for k in c0..c1.min(n) {
                    if r0 == 0 || !inner[r0 * n + k][0] { wins(r0 * n + k, false, b[0]); }
                    if r1 == count || !inner[r1 * n + k][0] { wins(r1 * n + k, false, b[2]); }
                }
                for r in r0..r1 {
                    if c0 == 0 || !inner[r * n + c0][1] { wins(r * (n + 1) + c0, true, b[3]); }
                    let c1 = c1.min(n);
                    if c1 == n || !inner[r * n + c1][1] { wins(r * (n + 1) + c1, true, b[1]); }
                }
            };
            cells.iter().for_each(|c| frame(&c.b, c.row, c.row + c.rows, c.col, c.col + c.cols));
            rows.iter().enumerate().for_each(|(i, r)| frame(&r.b, i, i + 1, 0, n));
            let mut i = 0;
            while i < count {
                let id = rows[i].group.as_ref().map(|g| g.0);
                let end = i + rows[i..].iter().take_while(|r| r.group.as_ref().map(|g| g.0) == id).count();
                if let Some((_, g)) = &rows[i].group { frame(g, i, end, 0, n); }
                i = end;
            }
            cols.iter().take(n).enumerate().for_each(|(i, c)| frame(&c.2, 0, count, i, i + 1));
            frame(b, 0, count, 0, n);
            down.iter_mut().chain(&mut across).filter(|e| e.0 < 0.0).for_each(|e| *e = none);
            // Each cell has room for half of the widest border on each side.
            for c in &mut cells {
                let c1 = (c.col + c.cols).min(n);
                let max = |v: &mut dyn Iterator<Item = Edge>| v.map(|e| e.0).fold(0.0, f32::max) / 2.0;
                c.b.border = [
                    max(&mut (c.col..c1).map(|k| across[c.row * n + k])), max(&mut (c.row..c.row + c.rows).map(|r| down[r * (n + 1) + c1])),
                    max(&mut (c.col..c1).map(|k| across[(c.row + c.rows) * n + k])), max(&mut (c.row..c.row + c.rows).map(|r| down[r * (n + 1) + c.col])),
                ].map(|w| (w, Color(0)));
            }
        }
        let thick = |v: &mut dyn Iterator<Item = &Edge>| v.map(|e| e.0).fold(0.0, f32::max) / 2.0;
        // Room around all cells: half of the outer borders, or the space between cells.
        let [gx, gy] = apart.unwrap_or([0.0; 2]);
        let round = match apart {
            Some([a, b]) => [b, a, b, a],
            None => [thick(&mut across[..n].iter()), thick(&mut down.iter().skip(n).step_by(n + 1)), thick(&mut across[n * count..].iter()), thick(&mut down.iter().step_by(n + 1))],
        };
        // Columns that nothing begins or ends in take no space between them.
        let spare = round[1] + round[3] + gx * (n - 1) as f32;
        let wide = if (b.width.is_some() || b.share.is_some()) && !self.loose { Some((w - spare).max(0.0)) } else { None };
        let mut wish: Vec<Wish> = (0..n).map(|i| cols.get(i).map_or(Wish::default(), |c| c.0)).collect();
        let widths = if let Some(room) = wide.filter(|_| b.steady) {
            // Only the first row and the columns decide.
            for c in cells.iter().filter(|c| c.row == 0) {
                let side = c.b.sides()[0];
                for k in c.col..(c.col + c.cols).min(n) {
                    if wish[k].fixed || wish[k].share.is_some() { continue; }
                    if let Some(p) = c.b.share { wish[k].share = Some(p / c.cols as f32); }
                    else if let Some(v) = c.b.width { (wish[k].fixed, wish[k].most) = (true, ((if c.b.whole_box { v } else { v + side }) - gx * (c.cols - 1) as f32).max(0.0) / c.cols as f32); }
                }
            }
            let mut v: Vec<f32> = wish.iter().map(|c| c.share.map_or(if c.fixed { c.most } else { 0.0 }, |p| p * room)).collect();
            let free = wish.iter().filter(|c| !c.fixed && c.share.is_none()).count();
            let left = room - v.iter().sum::<f32>();
            if free > 0 {
                v.iter_mut().zip(&wish).filter(|c| !c.1.fixed && c.1.share.is_none()).for_each(|c| *c.0 = left.max(0.0) / free as f32);
            } else if left > 0.0 {
                let sum: f32 = v.iter().sum::<f32>().max(0.01);
                v.iter_mut().for_each(|v| *v *= room / sum);
            }
            v
        } else {
            self.measure(&mut wish, &cells, gx);
            let lo: f32 = wish.iter().map(|c| c.least).sum();
            let hi: f32 = wish.iter().map(|c| c.most.max(c.least)).sum();
            let room = match wide {
                Some(v) => v,
                None => {
                    // A share of 25 % for 50 px asks for 200 px in all.
                    // In a cell of another table, shares say nothing about the whole.
                    let free = path.iter().filter(|p| p.tag == "table").count() < 2;
                    let parts: f32 = wish.iter().filter_map(|c| c.share).sum::<f32>().min(1.0);
                    let rest: f32 = wish.iter().filter(|c| c.share.is_none()).map(|c| c.most).sum();
                    let each = wish.iter().filter_map(|c| c.share.map(|p| c.most / p.max(0.001))).fold(0.0, f32::max);
                    let all = if parts <= 0.0 || !free { hi } else if rest > 0.0 && parts >= 1.0 { ENDLESS } else { hi.max(each).max(rest / (1.0 - parts).max(0.001)) };
                    all.min((w - spare).max(0.0)).max(if self.loose { lo } else { 0.0 })
                }
            };
            if lo > room && !self.loose {
                // Too much for the page, so all of it gets narrower and long words are divided.
                for c in &mut cells {
                    c.b.pad[1] *= room / lo;
                    c.b.pad[3] *= room / lo;
                }
                wish.iter().map(|c| c.least * room / lo).collect()
            } else {
                divide(&wish, room, room)
            }
        };
        let mut left = vec![x + round[3]];
        widths.iter().for_each(|v| left.push(left.last().unwrap() + v + gx));
        let right = left[n] - gx + round[1];
        if self.loose {
            // Only the width is asked for.
            self.quiet -= 1;
            return Took { h: 1.0, right, ..Took::default() };
        }
        // Heights: what is in the cells, and lines that several share.
        let mut tall = vec![0.0f32; count];
        let mut base = vec![0.0f32; count];
        let mut drawn: Vec<(Vec<Mark>, f32, f32, f32)> = vec![];
        let mut lines = vec![];
        for c in &cells {
            let end = (c.col + c.cols).min(n);
            let (cx, cw) = (left[c.col], left[end] - gx - left[c.col]);
            let edge = c.b.border.map(|e| e.0);
            let mut m = vec![];
            let mut inner = c.path.clone();
            inner.push(c.e);
            let inside = Spot { x: cx + c.b.pad[3] + edge[3], y: c.b.pad[0] + edge[0], w: (cw - c.b.sides()[0]).max(1.0), h: None };
            let h = self.cell(c, inside, &mut m, &mut inner).h + c.b.sides()[1];
            let line = if c.fall.is_none() { super::boxes::baseline(&m).unwrap_or(h - c.b.pad[2] - edge[2]) } else { 0.0 };
            base[c.row] = base[c.row].max(line);
            drawn.push((m, cx, cw, h));
            lines.push(line);
        }
        // How far each goes down, so that first lines are on one line.
        for (l, c) in lines.iter_mut().zip(&cells) {
            *l = if c.fall.is_none() { base[c.row] - *l } else { 0.0 };
        }
        for (i, c) in cells.iter().enumerate().filter(|c| c.1.rows == 1) {
            let asked = c.b.high().unwrap_or(0.0).max(c.b.lowest());
            tall[c.row] = tall[c.row].max(drawn[i].3 + lines[i]).max(asked);
        }
        for (t, r) in tall.iter_mut().zip(&rows) {
            *t = t.max(r.b.height.unwrap_or(0.0)).max(r.b.low);
        }
        // What a cell over several rows still needs goes to the last of them.
        for (i, c) in cells.iter().enumerate().filter(|c| c.1.rows > 1) {
            let have: f32 = tall[c.row..c.row + c.rows].iter().sum::<f32>() + gy * (c.rows - 1) as f32;
            tall[c.row + c.rows - 1] += (drawn[i].3.max(c.b.high().unwrap_or(0.0)) + lines[i] - have).max(0.0);
        }
        // A table with a height gives what is left to its rows.
        let sum: f32 = tall.iter().sum();
        let over = round[0] + round[2] + gy * count.saturating_sub(1) as f32;
        if let Some(h) = high.map(|h| h - over).filter(|h| *h > sum) {
            // Rows with a height of their own keep it, if there are others.
            let own: Vec<bool> = rows.iter().enumerate().map(|(i, r)| r.b.height.is_some() || cells.iter().any(|c| c.row == i && c.rows == 1 && c.b.height.is_some())).collect();
            let free: f32 = tall.iter().zip(&own).filter(|t| !t.1).map(|t| t.0).sum();
            let some = free > 0.0;
            tall.iter_mut().zip(&own).filter(|t| !(some && *t.1)).for_each(|t| *t.0 += (h - sum) * if some { *t.0 / free } else if sum > 0.0 { *t.0 / sum } else { 1.0 / count as f32 });
        }
        let mut top = vec![y + round[0]];
        tall.iter().for_each(|t| top.push(top.last().unwrap() + t + gy));
        let low = top[count] - gy + round[2];
        // From right to left, the first column is the last.
        let turn = |cx: f32, cw: f32| if st.rtl { x + right - cx - cw } else { cx };
        let mut words = vec![];
        for ((c, (mut m, cx, cw, h)), line) in cells.iter().zip(drawn).zip(lines) {
            let (yy, th) = (top[c.row], top[c.row + c.rows] - gy - top[c.row]);
            let to = turn(cx, cw);
            shift(&mut m, to - cx, yy + c.fall.map_or(line, |f| (th - h) * f));
            if apart.is_some() {
                if !(m.is_empty() && st.hollow) {
                    self.frame(&c.b, to, yy, cw, th, out.len(), out);
                }
            } else if c.b.back.visible() {
                // Colors reach a little under the next cell, or a thin line shows between them.
                let more = if c.b.back.0 & 255 == 255 && c.b.radius == 0.0 && c.b.border[1].0 == 0.0 && to + cw < right - 1.0 { 0.6 } else { 0.0 };
                out.push(Prim::Rect { x: to, y: yy, w: cw + more, h: th, r: c.b.radius, ink: Ink::fill(c.b.back.0) }.into());
            }
            words.extend(m);
        }
        // Lines go over the colors. Equal ones in a row are one line.
        let mut bar = |x: f32, y: f32, w: f32, h: f32, c: Color| out.push(Prim::Rect { x, y, w, h, r: 0.0, ink: Ink::fill(c.0) }.into());
        if apart.is_none() {
            let at = |r: isize, k: usize| if r < 0 || r as usize >= count { 0.0 } else { down[r as usize * (n + 1) + k].0 };
            for r in 0..=count {
                let mut k = 0;
                while k < n {
                    let e = across[r * n + k];
                    let end = k + across[r * n + k..(r + 1) * n].iter().take_while(|o| **o == e).count();
                    if e.0 > 0.0 {
                        // Corners are filled.
                        let (a, z) = (at(r as isize - 1, k).max(at(r as isize, k)) / 2.0, at(r as isize - 1, end).max(at(r as isize, end)) / 2.0);
                        let (from, long) = (left[k] - a, left[end] - left[k] + a + z);
                        // Where a page may end between two rows, each of the pages has the line.
                        for d in if r > 0 && r < count { &[-0.01, 0.01][..] } else { &[0.0][..] } {
                            bar(turn(from, long), top[r] - e.0 / 2.0 + d, long, e.0, e.1);
                        }
                    }
                    k = end;
                }
            }
            for k in 0..=n {
                let mut r = 0;
                while r < count {
                    let e = down[r * (n + 1) + k];
                    let end = r + (r..count).take_while(|r| down[r * (n + 1) + k] == e).count();
                    if e.0 > 0.0 {
                        bar(turn(left[k] - e.0 / 2.0, e.0), top[r], e.0, top[end] - top[r], e.1);
                    }
                    r = end;
                }
            }
        }
        out.extend(words);
        self.quiet -= 1;
        if self.quiet == 0 {
            // Rows stay whole, those with a cell in common stay together, and
            // two of them stay with the headings.
            let end = |i: usize| if i == count { low } else { top[i] - if apart.is_some() { gy / 2.0 } else { 0.0 } };
            for (i, r) in rows.iter().enumerate() {
                let last = cells.iter().filter(|c| c.row == i).map(|c| i + c.rows).max().unwrap_or(i + 1);
                self.paging.no.push([end(i), end(last)]);
                self.paging.can.push(end(i));
                let ask = |b: &Shape, k: usize| [b.before, b.after][k];
                let begins = i > 0 && r.group.as_ref().map(|g| g.0) != rows[i - 1].group.as_ref().map(|g| g.0);
                let group = |r: &Row, k: usize| r.group.as_ref().and_then(|g| ask(&g.1, k));
                let here = [ask(&r.b, 0), if i > 0 { ask(&rows[i - 1].b, 1) } else { None }, if begins { group(r, 0) } else { None }, if begins { group(&rows[i - 1], 1) } else { None }];
                if here.contains(&Some(true)) {
                    self.paging.must.push(end(i));
                } else if i > 0 && here.contains(&Some(false)) {
                    self.paging.no.push([end(i) - 1.0, end(i) + 1.0]);
                }
                if (begins || i == 0) && r.group.as_ref().is_some_and(|g| g.1.whole) {
                    let n = rows[i..].iter().take_while(|o| o.group.as_ref().map(|g| g.0) == r.group.as_ref().map(|g| g.0)).count();
                    self.paging.no.push([end(i), end(i + n)]);
                }
            }
            // As many as lines of a text: two, unless the style says orphans or widows.
            // Other programs let a single row stand alone.
            let lines = if crate::fonts::like() > 0 { [1, 1] } else { st.lines };
            let some = (lead + lines[0] as usize).min(count);
            self.paging.no.push([y, end(some)]);
            self.paging.no.push([end(count.saturating_sub(lines[1] as usize).max(lead.min(count))), low]);
            if lead > 0 && lead < count && end(lead) - y < 200.0 {
                self.paging.heads.push([y, low, end(lead) - y]);
            }
        }
        Took { h: low - y, right, ..Took::default() }
    }

    fn cell(&mut self, c: &Cell<'a>, at: Spot, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> Took {
        match c.b.show {
            Show::Flex => self.flex(c.e, &c.st, &c.b, at, out, path),
            Show::Grid => self.grid(c.e, &c.st, &c.b, at, out, path),
            // Something else in the place of a cell, such as a table without one.
            _ if c.b.role == Role::Table => self.whole_table(c.e, &c.st, &Shape { pad: [0.0; 4], border: [(0.0, Color(0)); 4], ..c.b.clone() }, at, out, path),
            _ if super::solid(c.e) => {
                let mut art = vec![];
                let [w, h] = self.solid(c.e, &c.st, &c.b, at.w, &mut art);
                shift(&mut art, at.x, at.y);
                out.extend(art);
                Took { h, right: at.x + w, ..Took::default() }
            }
            _ => self.fill(c.e, &c.st, at, [false, false], out, path),
        }
    }

    /// The least and the most each column could use.
    fn measure(&mut self, wish: &mut [Wish], cells: &[Cell<'a>], gap: f32) {
        let was = std::mem::replace(&mut self.loose, true);
        let n = wish.len();
        let mut all: Vec<(&Cell<'a>, f32, f32)> = vec![];
        for c in cells {
            let side = c.b.sides()[0];
            let mut need = [0.0f32; 2];
            for (k, room) in [1.0, ENDLESS].into_iter().enumerate() {
                // What is in a cell in a cell is asked only once.
                let key = (c.e as *const El, (-1.0 - k as f32).to_bits(), true);
                need[k] = match self.sizes.get(&key) {
                    Some(v) => *v,
                    None => {
                        let mut path = c.path.clone();
                        path.push(c.e);
                        let foreign = self.foreign;
                        let v = self.cell(c, Spot { x: 0.0, y: 0.0, w: room, h: None }, &mut vec![], &mut path).right.min(ENDLESS / 2.0);
                        self.foreign = foreign;
                        self.sizes.insert(key, v);
                        v
                    }
                };
            }
            let full = |v: f32| if c.b.whole_box { v.max(side) } else { v + side };
            let low = (need[0] + side + 0.02).max(c.b.least.map_or(0.0, full));
            let much = c.b.width.map_or(need[1] + side + 0.02, full).min(c.b.most.map_or(f32::MAX, full)).max(low);
            all.push((c, low, much));
        }
        self.loose = was;
        for c in wish.iter_mut() {
            c.most = c.most.max(c.least);
        }
        for (c, low, much) in all.iter().filter(|c| c.0.cols == 1) {
            let to = &mut wish[c.col];
            to.least = to.least.max(*low);
            let fixed = c.b.width.is_some();
            // The widest number counts, not what other cells would like.
            to.most = if to.fixed && !fixed { to.most } else if fixed && !to.fixed { *much } else { to.most.max(*much) };
            to.fixed |= fixed;
            to.share = match (to.share, c.b.share) { (Some(a), Some(b)) => Some(a.max(b)), (a, b) => a.or(b) };
        }
        for c in wish.iter_mut() {
            c.most = c.most.max(c.least);
        }
        // Shares can't be more than all of it.
        let mut left = 1.0f32;
        for c in wish.iter_mut() {
            if let Some(p) = &mut c.share { *p = p.min(left); left -= *p; }
        }
        // Cells over several columns come last, narrow ones first: they ask only for what is still missing.
        let mut wide: Vec<_> = all.iter().filter(|c| c.0.cols > 1).collect();
        wide.sort_by_key(|c| c.0.cols);
        for (c, low, much) in wide {
            let (a, z) = (c.col, (c.col + c.cols).min(n));
            let gaps = gap * (z - a - 1) as f32;
            let to = &mut wish[a..z];
            if let Some(p) = c.b.share {
                let have: f32 = to.iter().filter_map(|c| c.share).sum();
                let free: Vec<usize> = (0..to.len()).filter(|k| to[*k].share.is_none()).collect();
                let sum: f32 = free.iter().map(|k| to[*k].most).sum();
                if p > have {
                    for k in &free { to[*k].share = Some((p - have) * if sum > 0.0 { to[*k].most / sum } else { 1.0 / free.len() as f32 }); }
                }
            } else if c.b.width.is_some() {
                // A width for several columns is for those that have none of their own.
                let free: Vec<usize> = (0..to.len()).filter(|k| !to[*k].fixed && to[*k].share.is_none()).collect();
                let left = much - gaps - to.iter().filter(|c| c.fixed).map(|c| c.most).sum::<f32>();
                let sum: f32 = free.iter().map(|k| to[*k].least).sum();
                if left >= sum {
                    for k in &free { (to[*k].most, to[*k].fixed) = (to[*k].least + (left - sum) / free.len() as f32, true); }
                }
            }
            let (need, want) = (low - gaps, much - gaps);
            if need > to.iter().map(|c| c.least).sum::<f32>() {
                let v = divide(to, need, need);
                to.iter_mut().zip(v).for_each(|(c, v)| c.least = c.least.max(v));
            }
            to.iter_mut().for_each(|c| c.most = c.most.max(c.least));
            let have: Vec<f32> = to.iter().map(|c| c.most).collect();
            let sum: f32 = have.iter().sum();
            if want > sum {
                let v = more(to, &have, want - sum);
                to.iter_mut().zip(v).for_each(|(c, v)| c.most = v);
            }
        }
    }
}
