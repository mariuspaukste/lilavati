//! Tables: columns as wide as their content needs, cells that cover several
//! columns or rows, and parts of long tables for one page after another.
use crate::art::{label, CellStyle, Ink, Mark, Prim, Script, INK, INK2, SERIES};
use crate::data::{Cell, Data, Table};
use crate::font::{fit, wrap, Face};
use crate::model::*;
use crate::rich::expand;

const GRID: u32 = 0xe4e3deff;
const SANS: Face = Face { font: 0, bold: false, italic: false };
const BOLD: Face = Face { font: 0, bold: true, italic: false };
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
    /// Its rows, as positions in the data, up to where this part ends.
    fn rows(&self, t: &Table, data: &Data) -> Vec<u32> {
        let mut rows = data.rows(t, "").to_vec();
        if self.cut[1] > 0.0 {
            rows.truncate(self.cut[1] as usize);
        }
        rows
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
pub fn table_height(v: &TableView, data: &Data, from: usize) -> f32 {
    let from = v.first(from);
    let mut n = data.table(&v.data).map_or(0, |t| data.rows(t, "").len());
    if v.cut[1] > 0.0 {
        n = n.min(v.cut[1] as usize);
    }
    if v.cut[0] > 0.0 && from >= n {
        return 0.0;
    }
    v.row() * (n.saturating_sub(from) + v.lead(from) + v.sums() as usize) as f32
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
    lines: usize,
    size: f32,
    pad: f32,
    /// Whether numbers in a column line up on the right.
    right: Vec<bool>,
    left: Vec<f32>,
}

/// Whether row `r` belongs to the same cell as the one above, for each merged column.
struct Merged {
    /// Which columns, in the order they are shown.
    cols: Vec<bool>,
}
impl Merged {
    fn new(v: &TableView, t: &Table, idx: &[usize], rows: &[u32]) -> Merged {
        let all = v.merge.iter().any(|m| m == "*");
        let words = |i: usize| rows.iter().take(50).any(|r| t.columns[i].num(*r as usize).is_none());
        Merged { cols: idx.iter().map(|&i| v.merge.iter().any(|m| *m == t.cols[i]) || all && words(i)).collect() }
    }
    /// How many of the columns go on from the row above. A cell never goes
    /// on where one to the left of it ends.
    fn on(&self, t: &Table, idx: &[usize], rows: &[u32], r: usize) -> Vec<bool> {
        let mut same = r > 0 && r < rows.len();
        self.cols.iter().zip(idx).map(|(m, i)| {
            if *m {
                same = same && t.cell(rows[r] as usize, *i) == t.cell(rows[r - 1] as usize, *i);
            }
            *m && same
        }).collect()
    }
}

/// How many of the `left` rows go on a page that has room for `fits`: at
/// least two go on to the next, the sum isn't left alone, and rows with a
/// cell in common stay together unless that would leave much of it empty.
fn share(v: &TableView, left: usize, fits: usize, on: &mut dyn FnMut(usize) -> bool) -> usize {
    if left < fits || left == fits && !v.sums() {
        return left;
    }
    let mut n = left.min(fits);
    if v.clip {
        return n - (v.sums() && left == fits && fits > 1) as usize;
    }
    if left - n < if v.sums() { 1 } else { 2 } && n > 2 {
        n = left - if v.sums() { 1 } else { 2 };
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
    let l = lay(v, w, h, data, script, from)?;
    Ok((paint(v, w, &l), l.next))
}
/// Its cells, for those who can't see them.
pub fn cells(v: &TableView, w: f32, h: f32, data: &Data, script: &mut dyn Script, from: usize) -> Vec<Box> {
    lay(v, w, h, data, script, from).map_or(vec![], |l| l.boxes)
}
/// The row that a page with room for `h` ends before, if not all fit.
pub fn ends(v: &TableView, w: f32, h: f32, data: &Data, script: &mut dyn Script, from: usize) -> Option<usize> {
    lay(v, w, h, data, script, from).ok()?.next
}

fn lay(v: &TableView, w: f32, h: f32, data: &Data, script: &mut dyn Script, from: usize) -> Result<Laid, String> {
    if data.tables.is_empty() {
        return Err("No data yet. Add a table to fill this.".into());
    }
    let name = &*v.data;
    let t = data.table(name).ok_or_else(|| format!("No table \"{name}\"."))?;
    if !t.error.is_empty() {
        return Err(format!("{name}: {}", t.error));
    }
    let find = |c: &String| t.col(c).ok_or_else(|| format!("\"{name}\" has no column \"{c}\"."));
    let idx: Vec<usize> = if v.cols.is_empty() { (0..t.cols.len()).collect() } else { v.cols.iter().map(find).collect::<Result<_, _>>()? };
    for m in v.merge.iter().filter(|m| *m != "*") {
        find(m)?;
    }
    let l = data.lang();
    let all = data.rows(t, "");
    let rows = v.rows(t, data);
    let at = |r: &u32, i: usize| t.cell(*r as usize, i);
    let num = |r: &u32, i: usize| t.columns[i].num(*r as usize);
    let (rh, from, total) = (v.row(), v.first(from), v.sums());
    let lead = v.lead(from);
    let empty = Laid { boxes: vec![], next: None, lines: 0, size: v.size, pad: 0.0, right: vec![], left: vec![] };
    if v.cut[0] > 0.0 && from >= rows.len() {
        return Ok(empty);
    }
    let styled = !v.style.is_empty();
    let reaches = styled && v.style.contains("rows");
    let merged = Merged::new(v, t, &idx, &rows);
    let left = rows.len().saturating_sub(from);
    let fits = ((h / rh + 0.01) as usize).saturating_sub(lead).max(1);

    // Cells of scripts that reach down, for the rows where a page might end.
    let mut wrong = None;
    let mut style = |r: usize, c: usize, script: &mut dyn Script| -> CellStyle {
        if !styled {
            return CellStyle::default();
        }
        script.cell(&v.style, &t.cols[idx[c]], t, rows[r] as usize, data).unwrap_or_else(|e| {
            wrong.get_or_insert(format!("style: {e}"));
            CellStyle::default()
        })
    };
    let shown = share(v, left, fits, &mut |n| {
        let r = from + n;
        merged.on(t, &idx, &rows, r).contains(&true)
            || reaches && (r.saturating_sub(REACH).max(from)..r).any(|b| (0..idx.len()).any(|c| style(b, c, script).rows as usize > r - b))
    });
    let last = shown == left;

    // Share the width by content, sampled so huge tables stay quick.
    let heads: Vec<String> = v.heads.iter().map(|h| expand(h, data, script, false)).collect();
    let head = |c: usize| heads.get(c).filter(|h| !h.is_empty()).unwrap_or(&t.cols[idx[c]]);
    let groups: Vec<String> = v.groups.iter().map(|h| expand(h, data, script, false)).collect();
    let group = |c: usize| groups.get(c).map_or("", |s| s.as_str());
    let mut spans: Vec<(usize, usize, f32)> = vec![];
    let mut want: Vec<f32> = idx
        .iter()
        .enumerate()
        .map(|(c, &i)| {
            let big = all.iter().take(200).any(|r| num(r, i).is_some_and(|v| v.abs() >= 9999.995));
            let raw = |r: &u32| num(r, i).map_or_else(|| at(r, i).to_string(), |v| l.grouped(v, big));
            let mut body = all.iter().take(if styled { 0 } else { 200 }).map(|r| SANS.width(&raw(r), v.size)).fold(0.0, f32::max);
            // Styling may change the words, so ask it for some rows.
            for r in all.iter().take(if styled { 40 } else { 0 }) {
                let st = script.cell(&v.style, &t.cols[i], t, *r as usize, data).unwrap_or_default();
                let need = (if st.bold { BOLD } else { SANS }).width(&st.text.unwrap_or_else(|| raw(r)), v.size);
                if st.cols > 1 {
                    spans.push((c, st.cols as usize, need / st.rows.max(1) as f32));
                } else {
                    // Over several rows, words can go on below.
                    body = body.max(if st.rows > 1 { need / st.rows as f32 * 1.2 } else { need });
                }
            }
            if v.total && all.first().is_some_and(|r| num(r, i).is_some()) {
                body = body.max(BOLD.width(&l.number(all.iter().filter_map(|r| num(r, i)).sum()), v.size));
            }
            body.max(BOLD.width(head(c), v.size)).min(v.size * 24.0)
        })
        .collect();
    for c in 0..idx.len() {
        if !group(c).is_empty() && lead > 1 && (c == 0 || group(c - 1) != group(c)) {
            spans.push((c, (c..idx.len()).take_while(|o| group(*o) == group(c)).count(), BOLD.width(group(c), v.size)));
        }
    }
    // Columns below a wide cell share what it needs.
    for (c, n, need) in spans {
        let end = (c + n).min(idx.len());
        let have = want[c..end].iter().sum::<f32>() + v.size * 0.6 * (end - c - 1) as f32;
        let more = need.min(v.size * 40.0) - have;
        if more > 0.0 {
            want[c..end].iter_mut().for_each(|w| *w += more / (end - c) as f32);
        }
    }
    // When it's tight, first give up space between columns, then text size.
    let inner = want.iter().sum::<f32>();
    let n = idx.len().max(1) as f32;
    let pad = ((w - inner) / (2.0 * n)).clamp(v.size * 0.3, v.size * 0.7);
    let small = ((w - 2.0 * pad * n) / inner.max(1.0)).clamp(0.6, 1.0);
    let fs = v.size * small;
    want.iter_mut().for_each(|v| *v = *v * small + 2.0 * pad);
    let k = w / want.iter().sum::<f32>().max(1.0);
    let mut x = vec![0.0];
    for c in &want {
        x.push(x.last().unwrap() + c * k);
    }
    let right: Vec<bool> = idx.iter().map(|&i| all.iter().take(50).all(|r| num(r, i).is_some() || at(r, i) == Cell::Str("".into())) && !all.is_empty()).collect();
    let big: Vec<bool> = idx.iter().map(|&i| all.iter().take(5000).any(|r| num(r, i).is_some_and(|v| v.abs() >= 9999.995))).collect();

    // Words of a cell. One that covers more has room for more lines.
    let make = |row: usize, col: usize, cols: usize, down: usize, text: &str, look: CellStyle, head: bool| {
        let (cw, face) = (x[col + cols] - x[col] - 2.0 * pad + 0.5, if look.bold { BOLD } else { SANS });
        let most = if head { 1 } else { ((down as f32 * rh - (rh - fs)) / (fs * 1.3)).max(1.0) as usize };
        let mut lines: Vec<String> = vec![];
        if most > 1 && (face.width(text, fs) > cw || text.contains('\n')) {
            let all = wrap(text, face, fs, cw);
            let end = all.len().min(most);
            lines.extend(all[..end].iter().map(|s| s.to_string()));
            if end < all.len() {
                lines[end - 1] = fit(&all[end - 1..].join(" "), face, fs, cw);
            }
        } else if !text.is_empty() {
            lines.push(fit(text, face, fs, cw));
        }
        Box { row, col, cols, rows: down, head, at: [x[col], row as f32 * rh, x[col + cols] - x[col], down as f32 * rh], lines, look }
    };
    let bold = |align: Option<u8>| CellStyle { bold: true, align, ..CellStyle::default() };
    let mut boxes = vec![];
    if lead > 0 {
        let mut c = 0;
        while c < idx.len() && lead > 1 {
            let g = group(c);
            let n = if g.is_empty() { 1 } else { (c..idx.len()).take_while(|o| group(*o) == g).count() };
            if !g.is_empty() {
                boxes.push(make(0, c, n, 1, g, bold(Some(1)), true));
            }
            c += n;
        }
        for c in 0..idx.len() {
            let alone = lead > 1 && group(c).is_empty();
            boxes.push(make(if alone { 0 } else { lead - 1 }, c, 1, if alone { 2 } else { 1 }, head(c), bold(None), true));
        }
    }
    let wide = idx.len();
    let mut taken = vec![false; wide * shown];
    let words = |r: usize, c: usize| num(&rows[r], idx[c]).map_or_else(|| at(&rows[r], idx[c]).to_string(), |v| l.grouped(v, big[c]));
    let put = |r: usize, c: usize, st: &CellStyle, down: usize, taken: &mut Vec<bool>| {
        // As far as nothing else is in the way.
        let cols = (1..(st.cols.max(1) as usize).min(wide - c)).take_while(|i| !taken[r * wide + c + i]).count() + 1;
        let down = down.clamp(1, shown - r);
        for i in 0..down {
            taken[(r + i) * wide + c..(r + i) * wide + c + cols].fill(true);
        }
        (cols, down)
    };
    // What began on the page before and goes on here says so again.
    if reaches && from > 0 {
        for b in from.saturating_sub(REACH)..from {
            for c in 0..wide {
                let st = style(b, c, script);
                let down = (st.rows as usize).saturating_sub(from - b);
                if down > 0 && !taken[c] {
                    let text = st.text.clone().unwrap_or_else(|| words(b, c));
                    let (cols, down) = put(0, c, &st, down, &mut taken);
                    boxes.push(make(lead, c, cols, down, &text, st, false));
                }
            }
        }
    }
    let any = merged.cols.contains(&true);
    // Rows until which each merged cell reaches.
    let mut until = vec![vec![1usize; wide]; if any { shown } else { 0 }];
    if any {
        for r in (1..shown).rev() {
            let on = merged.on(t, &idx, &rows, from + r);
            for c in 0..wide {
                if on[c] {
                    until[r - 1][c] = until[r][c] + 1;
                }
            }
        }
    }
    for r in 0..shown {
        for c in 0..wide {
            if taken[r * wide + c] {
                continue;
            }
            let st = style(from + r, c, script);
            let text = st.text.clone().unwrap_or_else(|| words(from + r, c));
            let down = if any { until[r][c] } else { 1 }.max(st.rows as usize);
            let (cols, down) = put(r, c, &st, down, &mut taken);
            boxes.push(make(lead + r, c, cols, down, &text, st, false));
        }
    }
    if total && last {
        for c in 0..wide {
            let s = if right[c] { l.number(rows.iter().filter_map(|r| num(r, idx[c])).sum()) } else if c == 0 { l.words.total.to_string() } else { String::new() };
            boxes.push(make(lead + shown, c, 1, 1, &s, bold(None), false));
        }
    }
    if let Some(e) = wrong {
        return Err(e);
    }
    let lines = lead + shown;
    Ok(Laid { boxes, next: (!last).then_some(from + shown), lines, size: fs, pad, right, left: x })
}

fn paint(v: &TableView, w: f32, l: &Laid) -> Vec<Mark> {
    let (rh, fs, pad) = (v.row(), l.size, l.pad);
    let mut m: Vec<Mark> = vec![];
    let rect = |x: f32, y: f32, w: f32, h: f32, r: f32, c: u32| Mark::from(Prim::Rect { x, y, w, h, r, ink: Ink::fill(c) });
    for b in &l.boxes {
        let [x, y, bw, bh] = b.at;
        if let Some(f) = b.look.fill {
            m.push(rect(x, y, bw, bh, 0.0, f.0));
        }
        if let Some(k) = b.look.bar {
            m.push(rect(x + 2.0, y + rh * 0.18, (bw - 4.0) * k.clamp(0.0, 1.0), bh - rh * 0.36, 2.0, SERIES[0] & 0xFFFF_FF00 | 0x38));
        }
    }
    for b in &l.boxes {
        let [x, y, bw, bh] = b.at;
        let align = b.look.align.unwrap_or(if l.right[b.col] && b.cols == 1 { 2 } else { 0 });
        let tx = [x + pad, x + bw / 2.0, x + bw - pad][align.min(2) as usize];
        // A heading stands right above its column.
        let top = if b.head { y + bh - rh } else { y } + rh / 2.0 + fs * 0.35;
        let (face, color) = (if b.look.bold { BOLD } else { SANS }, b.look.color.map_or(INK, |c| c.0));
        for (i, s) in b.lines.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
            m.push(label(tx, top + i as f32 * fs * 1.3, s.clone(), fs, face, color, align));
        }
    }
    let mut line = |pts: [[f32; 2]; 2], c: u32| m.push(Prim::Path { pts: pts.into(), closed: false, ink: Ink::line(c, 1.0) }.into());
    let lead = l.boxes.iter().filter(|b| b.head).map(|b| b.row + b.rows).max().unwrap_or(0);
    let bottom = l.boxes.iter().map(|b| b.row + b.rows).max().unwrap_or(0);
    // Between rows, except where a cell covers both.
    for r in (if v.borders || lead == 0 { 0 } else { 1 })..=if v.borders { bottom } else { l.lines } {
        let y = rh * r as f32;
        let color = if r == lead && lead > 0 { INK2 } else { GRID };
        let mut over: Vec<[f32; 2]> = l.boxes.iter().filter(|b| b.row < r && r < b.row + b.rows).map(|b| [b.at[0], b.at[0] + b.at[2]]).collect();
        if r < lead && !v.borders {
            // Under a name for several columns, just as wide as they are.
            for b in l.boxes.iter().filter(|b| b.head && b.row + b.rows == r) {
                line([[b.at[0] + pad * 0.7, y], [b.at[0] + b.at[2] - pad * 0.7, y]], GRID);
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
            let end = bottom as f32 * rh;
            for o in over.iter().chain([&[end, end]]) {
                if o[0] > y + 0.5 {
                    line([[*x, y], [*x, o[0]]], GRID);
                }
                y = y.max(o[1]);
            }
        }
    }
    m
}
