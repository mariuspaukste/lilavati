//! Tables: columns as wide as their content needs, cells that cover several
//! columns or rows, and parts of long tables for one page after another.
use crate::art::{label, CellStyle, Ink, Mark, Prim, Script, Tip, BOLD, faint, pen, pen2, SANS, SERIES};
use crate::data::{Cell, Data, Table};
use crate::font::{fit, wrap, Face};
use crate::lang::Lang;
use crate::model::*;
use crate::rich::expand;
use std::rc::Rc;

/// How far back to look for a cell that reaches into this part.
const REACH: usize = 60;

impl TableView {
    /// Height of a row.
    pub fn row(&self) -> f32 {
        (self.size * 1.9).round()
    }
    /// How many lines of headings a part that begins at `from` has.
    pub fn lead(&self, from: usize) -> usize {
        if from > 0 && !self.again { 0 } else { 1 + self.groups.iter().any(|g| !g.is_empty()) as usize }
    }
    /// Whether a reader may sort it: not when cells or pages depend on the order.
    fn sorts(&self) -> bool {
        self.sort && self.merge.is_empty() && self.cut == [0.0; 2] && !self.style.contains("rows")
    }
    /// The column a reader sorted it by, and whether from the greatest down.
    fn order(&self, t: &Table, data: &Data) -> Option<(usize, bool)> {
        let by = data.filter(&format!("sort {}", self.data)).filter(|_| self.sorts())?.to_string();
        let (col, down) = by.strip_prefix('-').map_or((&*by, false), |c| (c, true));
        Some((t.col(col)?, down))
    }
    fn first(&self, from: usize) -> usize {
        from.max(self.cut[0] as usize)
    }
    /// The sum comes below the last row, so only in the last part.
    fn sums(&self) -> bool {
        self.total && self.cut[1] == 0.0
    }
}

/// Height that shows every row from `from` on.
pub fn table_height(v: &TableView, w: f32, data: &Data, script: &mut dyn Script, from: usize) -> f32 {
    let Ok(f) = Frame::new(v, w, data, script) else { return v.row() * 2.0 };
    let from = v.first(from);
    if f.gone(from) {
        return 0.0;
    }
    let rows: f32 = if f.single { v.row() * f.rows.len().saturating_sub(from) as f32 } else { f.measure(script, from, usize::MAX, f32::MAX).1.iter().sum() };
    f.lead(from).iter().sum::<f32>() + rows + if v.sums() { v.row() } else { 0.0 }
}
/// Height of the headings and the first few rows.
pub fn begins(v: &TableView, w: f32, data: &Data, script: &mut dyn Script, rows: usize) -> f32 {
    let Ok(f) = Frame::new(v, w, data, script) else { return v.row() * 2.0 };
    let from = v.first(0);
    f.lead(from).iter().sum::<f32>() + f.measure(script, from, rows, f32::MAX).1.iter().map(|h| if v.lines[1] == DIVIDE && *h > f.tall(LONG) { f.tall(4) } else { *h }).sum::<f32>()
}

/// One cell, which may cover several columns and rows.
#[derive(Clone, Debug)]
pub struct Box {
    pub row: usize,
    pub col: usize,
    pub cols: usize,
    pub rows: usize,
    pub head: bool,
    pub at: [f32; 4],
    lines: Vec<String>,
    look: CellStyle,
}
struct Laid {
    boxes: Vec<Box>,
    /// Row to go on with, if any are left.
    next: Option<usize>,
    /// Lines of that row which are shown here already.
    rest: usize,
    /// Tops of the rows, headings included, and the bottom of the last.
    ys: Vec<f32>,
    /// How many of them are not the sum.
    lines: usize,
    size: f32,
    pad: f32,
    /// Whether numbers in a column line up on the right.
    right: Vec<bool>,
    left: Vec<f32>,
    /// What tapping each heading does, and which one it is sorted by.
    taps: Vec<Option<(Rc<str>, Cell)>>,
    order: Option<(usize, bool)>,
}
/// A cell of the data on its way to a page.
struct Placed {
    row: usize,
    col: usize,
    cols: usize,
    rows: usize,
    text: String,
    look: CellStyle,
}

/// Rows of longer tables with cells made by scripts, and of very long ones,
/// are one line each, or measuring them would take too long.
const STYLED: usize = 2000;
const MOST: usize = 20_000;
/// Distance of lines in a cell, and how many it has at most.
const LEADING: f32 = 1.3;
const TALLEST: usize = 4000;
/// A row with so many lines may be divided between two pages.
const LONG: usize = 12;

/// What all parts of a table have in common.
struct Frame<'a> {
    v: &'a TableView,
    data: &'a Data,
    t: &'a Table,
    /// Its columns in the data, and its rows up to where this part ends.
    idx: Vec<usize>,
    rows: Vec<u32>,
    shape: Rc<Shape>,
}
impl std::ops::Deref for Frame<'_> {
    type Target = Shape;
    fn deref(&self) -> &Shape {
        &self.shape
    }
}
/// How its columns come out. Every part of a table has the same.
struct Shape {
    merged: Vec<bool>,
    heads: Vec<String>,
    groups: Vec<String>,
    /// Edges of the columns.
    x: Vec<f32>,
    pad: f32,
    size: f32,
    right: Vec<bool>,
    big: Vec<bool>,
    /// No cell has more than one line.
    single: bool,
}

/// The last shape, and all it was made from.
struct Known {
    t: Rc<Table>,
    v: TableView,
    w: f32,
    rows: Vec<u32>,
    lang: Rc<Lang>,
    fonts: u32,
    shape: Rc<Shape>,
}
thread_local! {
    static KNOWN: std::cell::RefCell<Option<Known>> = const { std::cell::RefCell::new(None) };
}

/// How many rows go on a page, when `n` of the `left` rows fit: at least two
/// go on to the next, the sum isn't left alone, and rows with a cell in
/// common stay together unless that would leave much of the page empty.
fn share(v: &TableView, left: usize, n: usize, sum_fits: bool, on: &dyn Fn(usize) -> bool) -> usize {
    if n >= left && sum_fits {
        return left;
    }
    let mut n = n.min(left);
    if v.clip {
        return if n == left && n > 1 { n - 1 } else { n };
    }
    let least = if v.sums() { 1 } else { 2 };
    if left - n < least && (n > 2 || v.sums() && n > 1) {
        n = left - least;
    }
    let mut back = n;
    while back > 1 && n - back <= n / 3 {
        if !on(back) {
            return back;
        }
        back -= 1;
    }
    n
}

/// Draws rows from `from` on. Returns the row to continue at, if any are left.
pub fn table(v: &TableView, w: f32, h: f32, data: &Data, script: &mut dyn Script, from: usize) -> Result<(Vec<Mark>, Option<usize>), String> {
    part(v, w, h, data, script, from).map(|p| (p.0, p.1))
}
/// The same, and how tall it is.
pub fn part(v: &TableView, w: f32, h: f32, data: &Data, script: &mut dyn Script, from: usize) -> Result<(Vec<Mark>, Option<usize>, f32), String> {
    let l = lay(v, w, h, data, script, from)?;
    Ok((crate::art::lettered(paint(v, w, &l)), l.next, l.ys.last().copied().unwrap_or(0.0)))
}
/// Where a table ends on a page, dividing tall rows: the row to go on with, how
/// many of its lines are shown already, and how tall it is up to there.
pub fn ends(v: &TableView, w: f32, h: f32, data: &Data, script: &mut dyn Script) -> Result<(Option<usize>, usize, f32), String> {
    let v = TableView { lines: [v.lines[0], DIVIDE], ..v.clone() };
    lay(&v, w, h, data, script, 0).map(|l| (l.next, l.rest, l.ys.last().copied().unwrap_or(0.0)))
}
/// Its cells, for those who can't see them.
pub fn cells(v: &TableView, w: f32, h: f32, data: &Data, script: &mut dyn Script, from: usize) -> Vec<Box> {
    lay(v, w, h, data, script, from).map_or(vec![], |l| l.boxes)
}

fn face(look: &CellStyle) -> Face {
    if look.bold { BOLD } else { SANS }
}
/// Width of the longest word.
fn word(s: &str, f: Face, size: f32) -> f32 {
    s.split([' ', '\n', '\u{ad}', '\u{200b}']).map(|w| f.width(w, size)).fold(0.0, f32::max)
}

impl Shape {
    fn new(v: &TableView, w: f32, t: &Table, idx: &[usize], all: &[u32], data: &Data, script: &mut dyn Script) -> Shape {
        let l = data.lang();
        let at = |r: &u32, i: usize| t.cell(*r as usize, i);
        let num = |r: &u32, i: usize| t.columns[i].num(*r as usize);
        let styled = !v.style.is_empty();
        let every = v.merge.iter().any(|m| m == "*");
        let merged: Vec<bool> = idx.iter().map(|&i| v.merge.iter().any(|m| *m == t.cols[i]) || every && all.iter().take(50).any(|r| num(r, i).is_none())).collect();
        let heads: Vec<String> = (0..idx.len()).map(|c| v.heads.get(c).map(|h| expand(h, data, script, false)).filter(|h| !h.is_empty()).unwrap_or_else(|| t.cols[idx[c]].clone())).collect();
        let mut groups: Vec<String> = v.groups.iter().map(|h| expand(h, data, script, false)).collect();
        groups.resize(idx.len(), String::new());
        let right: Vec<bool> = idx.iter().map(|&i| all.iter().take(50).all(|r| num(r, i).is_some() || at(r, i) == Cell::Str("".into())) && all.iter().take(50).any(|r| num(r, i).is_some())).collect();
        let big: Vec<bool> = idx.iter().map(|&i| all.iter().take(5000).any(|r| num(r, i).is_some_and(|v| v.abs() >= 9999.995))).collect();

        // What each column would like to have, and the least that keeps its
        // words whole. Sampled, so huge tables stay quick.
        let mut spans: Vec<(usize, usize, f32)> = vec![];
        let mut full: Vec<f32> = vec![];
        let mut least: Vec<f32> = vec![];
        // Width of each cell in the sample, by column.
        let mut cells: Vec<Vec<f32>> = vec![];
        for (c, &i) in idx.iter().enumerate() {
            let raw = |r: &u32| num(r, i).map_or_else(|| at(r, i).to_string(), |v| l.grouped(v, big[c]));
            let (mut a, mut b) = (word(&heads[c], BOLD, v.size), BOLD.width(&heads[c], v.size));
            let mut own = vec![];
            for r in all.iter().take(if styled { 40 } else { 200 }) {
                let st = if styled { script.cell(&v.style, &t.cols[i], t, *r as usize, data).unwrap_or_default() } else { CellStyle::default() };
                let s = st.text.clone().unwrap_or_else(|| if st.trend.is_empty() { raw(r) } else { String::new() });
                let line = if st.trend.len() > 1 { v.size * 5.5 } else { 0.0 };
                let need = s.split('\n').map(|s| face(&st).width(s, v.size)).fold(0.0, f32::max) + line;
                own.push(if st.cols > 1 || st.rows > 1 || merged[c] { 0.0 } else { need });
                if st.cols > 1 {
                    spans.push((c, st.cols as usize, need / st.rows.max(1) as f32));
                } else {
                    // Over several rows, words can go on below.
                    b = b.max(if st.rows > 1 { need / st.rows as f32 * 1.2 } else { need });
                    a = a.max(if right[c] { need } else { word(&s, face(&st), v.size) });
                }
            }
            if v.total && all.first().is_some_and(|r| num(r, i).is_some()) {
                let sum = BOLD.width(&l.number(all.iter().filter_map(|r| num(r, i)).sum()), v.size);
                (a, b) = (a.max(sum), b.max(sum));
            }
            // A word that long is divided anyway, such as an address.
            cells.push(own);
            least.push(if a > v.size * 14.0 { v.size * 9.0 } else { a });
            full.push(b);
        }
        for c in 0..idx.len() {
            if !groups[c].is_empty() && (c == 0 || groups[c - 1] != groups[c]) {
                spans.push((c, (c..idx.len()).take_while(|o| groups[*o] == groups[c]).count(), BOLD.width(&groups[c], v.size)));
            }
        }
        // Columns below a wide cell share what it needs.
        for (c, n, need) in spans {
            let end = (c + n).min(idx.len());
            let have = full[c..end].iter().sum::<f32>() + v.size * 0.6 * (end - c - 1) as f32;
            let more = need.min(v.size * 40.0) - have;
            if more > 0.0 {
                full[c..end].iter_mut().for_each(|w| *w += more / (end - c) as f32);
            }
        }
        // When it's tight, first give up space between columns.
        let n = idx.len().max(1) as f32;
        let sum = |v: &[f32]| v.iter().sum::<f32>();
        let short: Vec<f32> = full.iter().map(|f| f.min(v.size * 24.0)).collect();
        let room = |pad: f32| (w - 2.0 * pad * n).max(1.0);
        let mut pad = ((w - sum(&short)) / (2.0 * n)).clamp(v.size * 0.3, v.size * 0.7);
        let mut small = (room(pad) / sum(&short).max(1.0)).clamp(0.6, 1.0);
        let folds = v.wrap && !v.clip && all.len() <= if styled { STYLED } else { MOST };
        let mut want = short;
        if folds && (small < 0.93 || sum(&full) > room(pad)) {
            // Then let words go on in another line: short columns stay whole,
            // and long ones share what is left. Smaller letters come last.
            pad = v.size * if sum(&least) > room(v.size * 0.5) { 0.3 } else { 0.5 };
            small = (room(pad) / sum(&least).max(1.0)).clamp(0.6, 1.0);
            let room = room(pad) / small;
            // The most of something that still has room.
            let most = |of: &dyn Fn(f32) -> Vec<f32>, end: f32| {
                let (mut a, mut b) = (0.0, end);
                for _ in 0..24 {
                    let m = (a + b) / 2.0;
                    if sum(&of(m)) > room { b = m } else { a = m }
                }
                of(a)
            };
            let each = |f: &dyn Fn(f32, f32) -> f32| full.iter().zip(&least).map(|(a, b)| f(*a, *b)).collect::<Vec<f32>>();
            let whole = most(&|top| each(&|f, l| f.min(top.max(l)).max(l)), w / small);
            // Or as many lines in one column as in another.
            let even = most(&|part| each(&|f, l| (f * part).max(l)), 1.0);
            // Of these and what is between them, the one with the fewest lines in all.
            let lines = |want: &[f32]| -> f32 {
                let n = cells.first().map_or(0, |c| c.len());
                (0..n).map(|r| cells.iter().zip(want).map(|(c, w)| (c[r] / w * 1.04).ceil().max(1.0)).fold(1.0, f32::max)).sum()
            };
            let mut best = f32::MAX;
            for i in 0..=4 {
                let k = i as f32 / 4.0;
                let some: Vec<f32> = whole.iter().zip(&even).map(|(a, b)| a + (b - a) * k).collect();
                let n = lines(&some);
                // Short columns stay whole unless it is worth it.
                if n < best * 0.85 {
                    (best, want) = (n, some);
                }
            }
        }
        want.iter_mut().for_each(|v| *v = *v * small + 2.0 * pad);
        let k = w / sum(&want).max(1.0);
        let mut x = vec![0.0];
        for c in &want {
            x.push(x.last().unwrap() + c * k);
        }
        let size = v.size * small;
        let long = |c: usize, i: usize| {
            let room = x[c + 1] - x[c] - 2.0 * pad + 0.5;
            !right[c] && match &t.columns[i] {
                crate::column::Column::Text { words, .. } => words.iter().any(|s| s.contains('\n') || SANS.width(s, size) > room),
                _ => all.iter().any(|r| SANS.width(&at(r, i).to_string(), size) > room),
            }
        };
        let single = !folds || !styled && !idx.iter().enumerate().any(|(c, i)| long(c, *i));
        Shape { merged, heads, groups, x, pad, size, right, big, single }
    }
}

impl<'a> Frame<'a> {
    fn new(v: &'a TableView, w: f32, data: &'a Data, script: &mut dyn Script) -> Result<Frame<'a>, String> {
        if data.tables.is_empty() {
            return Err("No data yet. Add a table to fill this.".into());
        }
        let name = &*v.data;
        let t = data.table(name).ok_or_else(|| format!("No table \"{name}\"."))?;
        if !t.error.is_empty() {
            return Err(format!("{name}: {}", t.error));
        }
        if t.cols.is_empty() {
            return Err(data.lang().words.none.clone());
        }
        let find = |c: &String| t.col(c).ok_or_else(|| format!("\"{name}\" has no column \"{c}\"."));
        let idx: Vec<usize> = if v.cols.is_empty() { (0..t.cols.len()).collect() } else { v.cols.iter().map(find).collect::<Result<_, _>>()? };
        for m in v.merge.iter().filter(|m| *m != "*") {
            find(m)?;
        }
        let l = data.lang();
        // Widths come from all rows, so that every part has the same.
        let mut all = data.rows(t, "").to_vec();
        let order = v.order(t, data);
        if let Some((i, down)) = order {
            let (num, cell) = (|r: &u32| t.columns[i].num(*r as usize), |r: &u32| t.cell(*r as usize, i).to_string());
            all.sort_by(|a, b| {
                let o = match (num(a), num(b)) {
                    (Some(a), Some(b)) => a.total_cmp(&b),
                    // What is missing comes last, either way.
                    (Some(_), None) => return std::cmp::Ordering::Less,
                    (None, Some(_)) => return std::cmp::Ordering::Greater,
                    _ => l.order(&cell(a), &cell(b)),
                };
                if down { o.reverse() } else { o }
            });
        }
        let mut rows = all.clone();
        if v.cut[1] > 0.0 {
            rows.truncate(v.cut[1] as usize);
        }
        // Scripts and live words may give something else each time.
        let steady = v.style.is_empty() && !v.heads.iter().chain(v.groups.iter()).any(|h| h.contains("{{"));
        let whole = TableView { cut: [0.0; 2], ..v.clone() };
        let old = KNOWN.with_borrow(|k| k.as_ref().filter(|k| steady && k.w == w && k.fonts == crate::fonts::rev() && Rc::ptr_eq(&k.t, t) && Rc::ptr_eq(&k.lang, &l) && k.v == whole && k.rows == all).map(|k| k.shape.clone()));
        let shape = old.unwrap_or_else(|| {
            let shape = Rc::new(Shape::new(v, w, t, &idx, &all, data, script));
            if steady {
                KNOWN.set(Some(Known { t: t.clone(), v: whole, w, rows: all, lang: l, fonts: crate::fonts::rev(), shape: shape.clone() }));
            }
            shape
        });
        Ok(Frame { v, data, t, idx, rows, shape })
    }
    fn gone(&self, from: usize) -> bool {
        self.v.cut[0] > 0.0 && from >= self.rows.len()
    }
    /// Words of a cell in lines, at most `most` of them.
    fn fold(&self, text: &str, f: Face, col: usize, cols: usize, most: usize) -> Vec<String> {
        let w = self.x[col + cols] - self.x[col] - 2.0 * self.pad + 0.5;
        if text.is_empty() {
            return vec![];
        }
        if most < 2 || f.width(text, self.size) <= w && !text.contains('\n') || cols == 1 && self.right[col] && !text.contains(' ') {
            return vec![fit(&text.replace('\n', " "), f, self.size, w)];
        }
        // A word too long for the column is divided at a syllable.
        let lang = &self.data.lang().code;
        let soft = if word(text, f, self.size) > w { crate::hyphen::soft(text, lang) } else { text.to_string() };
        let all = wrap(&soft, f, self.size, w, lang);
        let end = all.len().min(most);
        let mut lines: Vec<String> = all[..end].iter().map(|s| crate::font::hyphens(s).into_owned()).collect();
        if end < all.len() {
            lines[end - 1] = fit(&all[end - 1..].iter().fold(String::new(), |a, l| if a.is_empty() || a.ends_with('\u{ad}') { a + l } else { a + " " + l }).replace('\u{ad}', ""), f, self.size, w);
        }
        lines
    }
    /// Which lines of a row are shown here, if it is divided.
    fn share_of(&self, r: usize, n: usize) -> std::ops::Range<usize> {
        let [skip, end] = self.v.lines.map(|n| n as usize);
        let a = if r == self.v.first(0) { skip.min(n) } else { 0 };
        let z = if r + 1 == self.rows.len() && end > 0 && self.v.lines[1] != DIVIDE { end.min(n) } else { n };
        a..z.max(a)
    }
    /// Height that so many lines need.
    fn tall(&self, lines: usize) -> f32 {
        self.v.row() + lines.saturating_sub(1) as f32 * self.size * LEADING
    }
    /// Heights of the lines of headings.
    fn lead(&self, from: usize) -> Vec<f32> {
        let n = self.v.lead(from);
        if n == 0 {
            return vec![];
        }
        let folds = self.v.wrap && !self.v.clip;
        let most = self.heads.iter().enumerate().map(|(c, h)| if folds { self.fold(h, BOLD, c, 1, 6).len() } else { 1 }).max().unwrap_or(1);
        let mut out = vec![self.v.row(); n];
        out[n - 1] = self.tall(most);
        if n > 1 && folds {
            let wide = |c: usize| self.groups[c..].iter().take_while(|g| **g == self.groups[c]).count();
            let first = |c: &usize| !self.groups[*c].is_empty() && (*c == 0 || self.groups[c - 1] != self.groups[*c]);
            let most = (0..self.groups.len()).filter(first).map(|c| self.fold(&self.groups[c], BOLD, c, wide(c), 6).len()).max().unwrap_or(1);
            out[0] = self.tall(most);
        }
        out
    }
    /// How far the merged cell in `col` that begins at `r` reaches. It never
    /// goes on where one to the left of it ends.
    fn reach(&self, r: usize, col: usize) -> usize {
        if !self.merged[col] {
            return 1;
        }
        let same = |a: usize, b: usize| (0..=col).filter(|c| self.merged[*c]).all(|c| {
            let i = self.idx[c];
            self.t.cell(self.rows[a] as usize, i) == self.t.cell(self.rows[b] as usize, i)
        });
        1 + (r + 1..self.rows.len()).take_while(|n| same(r, *n)).take(REACH * 8).count()
    }
    /// Cells of the rows from `from` on, and how tall the rows are, until
    /// there are `most` or they take more than `room`.
    fn measure(&self, script: &mut dyn Script, from: usize, most: usize, room: f32) -> (Vec<Placed>, Vec<f32>, Option<String>) {
        let (v, t, wide) = (self.v, self.t, self.idx.len());
        let l = self.data.lang();
        let styled = !v.style.is_empty();
        let mut wrong = None;
        let mut style = |r: usize, c: usize| -> CellStyle {
            if !styled {
                return CellStyle::default();
            }
            script.cell(&v.style, &t.cols[self.idx[c]], t, self.rows[r] as usize, self.data).unwrap_or_else(|e| {
                wrong.get_or_insert(format!("style: {e}"));
                CellStyle::default()
            })
        };
        let words = |r: usize, c: usize, st: &CellStyle| st.text.clone().unwrap_or_else(|| {
            if !st.trend.is_empty() {
                return String::new();
            }
            let (r, i) = (self.rows[r] as usize, self.idx[c]);
            t.columns[i].num(r).map_or_else(|| t.cell(r, i).to_string(), |v| l.grouped(v, self.big[c]))
        });
        let left = self.rows.len().saturating_sub(from);
        // Row in which each column is free again, and what is still needed by then.
        let mut busy = vec![0usize; wide];
        let mut owed: Vec<(usize, f32)> = vec![];
        let (mut out, mut heights, mut sum): (Vec<Placed>, Vec<f32>, f32) = (vec![], vec![], 0.0);
        let mut place = |r: usize, c: usize, look: CellStyle, rows: usize, text: String, busy: &mut Vec<usize>| -> (usize, usize, f32) {
            // As far as nothing else is in the way.
            let cols = (1..(look.cols.max(1) as usize).min(wide - c)).take_while(|i| busy[c + i] <= r).count() + 1;
            let rows = rows.clamp(1, left - r);
            busy[c..c + cols].fill(r + rows);
            let need = if self.single { v.row() } else { {
                let n = self.fold(&text, face(&look), c, cols, TALLEST).len();
                self.tall(self.share_of(from + r, n).len())
            } };
            out.push(Placed { row: r, col: c, cols, rows, text, look });
            (cols, rows, need)
        };
        // What began on the page before and goes on here says so again.
        if styled && v.style.contains("rows") && from > 0 && left > 0 {
            for b in from.saturating_sub(REACH)..from {
                for c in 0..wide {
                    let st = style(b, c);
                    let rows = (st.rows as usize).saturating_sub(from - b);
                    if rows > 0 && busy[c] == 0 {
                        let text = words(b, c, &st);
                        let (_, rows, need) = place(0, c, st, rows, text, &mut busy);
                        owed.push((rows, need));
                    }
                }
            }
        }
        for r in 0..left.min(most) {
            let mut h = v.row();
            for c in 0..wide {
                if busy[c] > r {
                    continue;
                }
                let st = style(from + r, c);
                let text = words(from + r, c, &st);
                let rows = self.reach(from + r, c).max(st.rows as usize);
                let (_, rows, need) = place(r, c, st, rows, text, &mut busy);
                if rows == 1 { h = h.max(need) } else { owed.push((r + rows, sum + need)) }
            }
            // What a cell over several rows still needs goes to the last of them.
            for o in owed.iter().filter(|o| o.0 == r + 1) {
                h = h.max(o.1 - sum);
            }
            owed.retain(|o| o.0 > r + 1);
            sum += h;
            heights.push(h);
            if sum > room {
                break;
            }
        }
        (out, heights, wrong)
    }
}

fn lay(v: &TableView, w: f32, h: f32, data: &Data, script: &mut dyn Script, from: usize) -> Result<Laid, String> {
    let f = Frame::new(v, w, data, script)?;
    let from = v.first(from);
    if f.gone(from) {
        return Ok(Laid { boxes: vec![], next: None, rest: 0, ys: vec![0.0], lines: 0, size: f.size, pad: 0.0, right: vec![], left: vec![], taps: vec![], order: None });
    }
    let (heads, wide) = (f.lead(from), f.idx.len());
    let lead = heads.len();
    let room = h - heads.iter().sum::<f32>() + v.row() * 0.01;
    let (placed, tall, wrong) = f.measure(script, from, usize::MAX, room);
    if let Some(e) = wrong {
        return Err(e);
    }
    let left = f.rows.len().saturating_sub(from);
    let mut sum = 0.0;
    let fits = tall.iter().take_while(|t| { sum += **t; sum <= room }).count().max(1).min(left);
    // A tall row that doesn't fit goes on, on the next page, unless it shares a cell with others.
    let whole = tall.iter().scan(0.0, |s, t| { *s += t; Some(*s) }).take_while(|s| *s <= room).count();
    let before: f32 = tall[..whole.min(tall.len())].iter().sum();
    if v.lines[1] == DIVIDE && whole < left && whole < tall.len() && !placed.iter().any(|p| p.rows > 1 && p.row <= whole && whole < p.row + p.rows) {
        let line = f.size * LEADING;
        let total = ((tall[whole] - v.row()) / line).round() as usize + 1;
        let n = ((room - before - v.row()) / line).floor() as i32 + 1;
        if total >= LONG && n >= 3 {
            let n = (n as usize).min(total - 2);
            let skip = if whole == 0 { v.lines[0] as usize } else { 0 };
            let part = TableView { cut: [v.cut[0], (from + whole + 1) as f32], lines: [v.lines[0], (skip + n) as u32], ..v.clone() };
            let l = lay(&part, w, f32::MAX, data, script, from)?;
            return Ok(Laid { next: Some(from + whole), rest: skip + n, ..l });
        }
    }
    let all: f32 = tall[..fits].iter().sum::<f32>() + if v.sums() { v.row() } else { 0.0 };
    let shown = share(v, left, fits, all <= room || fits < 2, &|n| placed.iter().any(|p| p.row < n && n < p.row + p.rows));
    let last = shown == left;

    let mut ys = vec![0.0];
    for t in heads.iter().chain(&tall[..shown]) {
        ys.push(ys.last().unwrap() + t);
    }
    let lines = ys.len() - 1;
    if v.sums() && last {
        ys.push(ys[lines] + v.row());
    }
    let make = |row: usize, col: usize, cols: usize, down: usize, text: &str, look: CellStyle, head: bool| {
        let at = [f.x[col], ys[row], f.x[col + cols] - f.x[col], ys[row + down] - ys[row]];
        let most = (((at[3] - v.row()) / (f.size * LEADING) + 0.02).max(0.0) as usize + 1).min(TALLEST);
        let r = from + row.saturating_sub(lead);
        let divided = !head && row >= lead && r < f.rows.len() && (v.lines[0] > 0 && r == v.first(0) || v.lines[1] > 0 && v.lines[1] != DIVIDE && r + 1 == f.rows.len());
        let lines = if divided { let all = f.fold(text, face(&look), col, cols, TALLEST); all[f.share_of(r, all.len())].to_vec() } else { f.fold(text, face(&look), col, cols, most) };
        Box { row, col, cols, rows: down, head, at, lines, look }
    };
    let bold = |align: Option<u8>| CellStyle { bold: true, align, ..CellStyle::default() };
    let mut boxes = vec![];
    if lead > 0 {
        let mut c = 0;
        while c < wide && lead > 1 {
            let g = &f.groups[c];
            let n = if g.is_empty() { 1 } else { f.groups[c..].iter().take_while(|o| *o == g).count() };
            if !g.is_empty() {
                boxes.push(make(0, c, n, 1, g, bold(Some(1)), true));
            }
            c += n;
        }
        for c in 0..wide {
            let alone = lead > 1 && f.groups[c].is_empty();
            boxes.push(make(if alone { 0 } else { lead - 1 }, c, 1, if alone { 2 } else { 1 }, &f.heads[c], bold(None), true));
        }
    }
    for p in placed.into_iter().filter(|p| p.row < shown) {
        boxes.push(make(lead + p.row, p.col, p.cols, p.rows.min(shown - p.row), &p.text, p.look, false));
    }
    if v.sums() && last {
        let l = data.lang();
        for c in 0..wide {
            let s = if f.right[c] { l.number(f.rows.iter().filter_map(|r| f.t.columns[f.idx[c]].num(*r as usize)).sum()) } else if c == 0 { l.words.total.to_string() } else { String::new() };
            boxes.push(make(lines, c, 1, 1, &s, bold(None), false));
        }
    }
    // First the greatest numbers, but words from A; then the other way; then as it was.
    let order = v.order(&f.t, data).and_then(|(i, down)| Some((f.idx.iter().position(|c| *c == i)?, down)));
    let taps = (0..if v.sorts() && f.rows.len() > 1 { wide } else { 0 }).map(|c| {
        let starts = f.right[c];
        let down = order.filter(|o| o.0 == c).map_or(starts, |_| !starts);
        let name = &f.t.cols[f.idx[c]];
        Some((format!("sort {}", v.data).into(), Cell::Str(if down { format!("-{name}") } else { name.clone() }.into())))
    }).collect();
    Ok(Laid { taps, order, boxes, next: (!last).then_some(from + shown), rest: 0, ys, lines, size: f.size, pad: f.pad, right: f.right.clone(), left: f.x.clone() })
}

fn paint(v: &TableView, w: f32, l: &Laid) -> Vec<Mark> {
    let (rh, fs, pad) = (v.row(), l.size, l.pad);
    let mut m: Vec<Mark> = vec![];
    let rect = |x: f32, y: f32, w: f32, h: f32, r: f32, c: u32| Mark::from(Prim::Rect { x, y, w, h, r, ink: Ink::fill(c) });
    // Bars end before the numbers, in every row at the same place.
    let mut spare = vec![0.0f32; l.right.len()];
    for b in l.boxes.iter().filter(|b| b.look.bar.is_some()) {
        let words = b.lines.iter().map(|s| face(&b.look).width(s, fs)).fold(0.0, f32::max);
        if words + 2.0 * pad < b.at[2] * 0.6 && b.look.align.map_or(l.right[b.col], |a| a == 2) {
            spare[b.col] = spare[b.col].max(words + 1.6 * pad);
        }
    }
    let lead = l.boxes.iter().filter(|b| b.head).map(|b| b.row + b.rows).max().unwrap_or(0);
    if v.head.visible() && lead > 0 { m.push(rect(0.0, 0.0, w, l.ys[lead], 0.0, v.head.0)); }
    if v.zebra.visible() { for r in (lead + 1..l.lines).step_by(2) { m.push(rect(0.0, l.ys[r], w, l.ys[r + 1] - l.ys[r], 0.0, v.zebra.0)); } }
    let on_head = if v.head.visible() { let c = v.head.0; if (c >> 24) * 299 + (c >> 16 & 255) * 587 + (c >> 8 & 255) * 114 < 150_000 { 0xffffffff } else { 0x191919ff } } else { pen() };
    for b in &l.boxes {
        let [x, y, bw, bh] = b.at;
        if let Some(f) = b.look.fill {
            m.push(rect(x, y, bw, bh, 0.0, f.0));
        }
        if let Some(k) = b.look.bar {
            m.push(rect(x + 2.0, y + rh * 0.18, (bw - 4.0 - spare[b.col]) * k.clamp(0.0, 1.0), bh - rh * 0.36, 2.0, SERIES[0] & 0xFFFF_FF00 | 0x38));
        }
    }
    for b in &l.boxes {
        let [x, y, bw, bh] = b.at;
        let align = b.look.align.unwrap_or(if l.right[b.col] && b.cols == 1 { 2 } else { 0 });
        let tx = [x + pad, x + bw / 2.0, x + bw - pad][align.min(2) as usize];
        // A heading stands right above its column.
        let top = if b.head { y + bh - rh - b.lines.len().saturating_sub(1) as f32 * fs * LEADING } else { y } + rh / 2.0 + fs * 0.35;
        let (face, color) = (if b.look.bold { BOLD } else { SANS }, b.look.color.map_or(if b.head { on_head } else { pen() }, |c| c.0));
        let tap = l.taps.get(b.col).cloned().flatten().filter(|_| b.head && b.cols == 1);
        for (i, s) in b.lines.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
            let mut words = label(tx, top + i as f32 * fs * LEADING, s.clone(), fs, face, color, align);
            words.tip = tap.as_ref().map(|t| Rc::new(Tip { text: "".into(), pick: Some(t.clone()), link: "".into(), area: Rect { x0: x, y0: y, x1: x + bw, y1: y + bh } }));
            m.push(words);
        }
        if let Some((_, down)) = l.order.filter(|o| b.head && b.cols == 1 && o.0 == b.col) {
            // A small arrow in the space beside the heading.
            let (cx, cy, r) = (if align == 2 { x + pad * 0.45 } else { x + bw - pad * 0.45 }, y + bh - rh / 2.0, fs * 0.22);
            let d = if down { r } else { -r };
            m.push(Prim::Path { pts: [[cx - r * 1.2, cy - d], [cx + r * 1.2, cy - d], [cx, cy + d]].into(), closed: true, ink: Ink::fill(if v.head.visible() { on_head } else { pen2() }) }.into());
        }
        if b.look.trend.len() > 1 {
            let words = b.lines.iter().map(|s| face.width(s, fs)).fold(0.0, f32::max);
            let gap = if words > 0.0 { words + pad } else { 0.0 };
            let (x0, x1) = if align == 2 { (x + pad, x + bw - pad - gap) } else { (x + pad + gap, x + bw - pad) };
            // Not longer than the eye can compare.
            let wide = (x1 - x0).min(fs * 11.0);
            let (x0, x1) = if align == 1 { ((x0 + x1 - wide) / 2.0, (x0 + x1 + wide) / 2.0) } else { (x0, x0 + wide) };
            let (lo, hi) = b.look.trend.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
            let (n, high) = (b.look.trend.len() as f32 - 1.0, rh * 0.52);
            let at = |i: usize, v: f32| [x0 + (x1 - x0 - 3.0) * i as f32 / n, y + rh * 0.24 + high * if hi > lo { 1.0 - (v - lo) / (hi - lo) } else { 0.5 }];
            if x1 - x0 > 8.0 {
                let pts: Vec<[f32; 2]> = b.look.trend.iter().enumerate().map(|(i, v)| at(i, *v)).collect();
                let (c, end) = (b.look.color.map_or(SERIES[0], |c| c.0), pts[pts.len() - 1]);
                m.push(Prim::Path { pts: pts.into(), closed: false, ink: Ink::line(c, 1.5) }.into());
                m.push(Prim::Ellipse { x: end[0] - 2.2, y: end[1] - 2.2, w: 4.4, h: 4.4, ink: Ink::fill(c) }.into());
            }
        }
    }
    let mut line = |pts: [[f32; 2]; 2], c: u32| m.push(Prim::Path { pts: pts.into(), closed: false, ink: Ink::line(c, 1.0) }.into());
    let bottom = l.boxes.iter().map(|b| b.row + b.rows).max().unwrap_or(0);
    // Between rows, except where a cell covers both.
    for r in (if v.borders || lead == 0 { 0 } else { 1 })..=if v.borders { bottom } else { l.lines } {
        let y = l.ys[r];
        let color = if r == lead && lead > 0 { pen2() } else { faint() };
        let mut over: Vec<[f32; 2]> = l.boxes.iter().filter(|b| b.row < r && r < b.row + b.rows).map(|b| [b.at[0], b.at[0] + b.at[2]]).collect();
        if r < lead && !v.borders {
            // Under a name for several columns, just as wide as they are.
            for b in l.boxes.iter().filter(|b| b.head && b.row + b.rows == r) {
                line([[b.at[0] + pad * 0.7, y], [b.at[0] + b.at[2] - pad * 0.7, y]], faint());
            }
            continue;
        }
        over.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut x = 0.0;
        for o in over.iter().chain([&[w, w]]) {
            if o[0] > x + 0.5 {
                line([[x, y], [o[0], y]], color);
            }
            x = x.max(o[1]);
        }
    }
    if v.borders {
        for x in &l.left {
            let mut y = 0.0;
            let mut over: Vec<[f32; 2]> = l.boxes.iter().filter(|b| b.at[0] < x - 0.5 && *x < b.at[0] + b.at[2] - 0.5).map(|b| [b.at[1], b.at[1] + b.at[3]]).collect();
            over.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let end = l.ys[bottom];
            for o in over.iter().chain([&[end, end]]) {
                if o[0] > y + 0.5 {
                    line([[*x, y], [*x, o[0]]], faint());
                }
                y = y.max(o[1]);
            }
        }
    }
    m
}
