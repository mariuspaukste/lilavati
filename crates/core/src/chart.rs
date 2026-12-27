//! Charts: rows of a table grouped, put in order, and drawn.
use crate::art::{bar, dim, label, Ink, Mark, Prim, Script, Tip, axes, BOLD, faint, paper, pen, pen2, SANS, SERIES};
use crate::data::{Cell, Data, Table};
use crate::font::{fit, LINE_HEIGHT};
use crate::lang::Lang;
use crate::model::*;
use crate::rich::expand;
use std::rc::Rc;

const OTHER: u32 = 0x9a9992ff;

struct Agg {
    n: f64,
    sum: f64,
    min: f64,
    max: f64,
}
impl Agg {
    fn get(&self, how: u8) -> f64 {
        match (how, self.n > 0.0) {
            (2, _) => self.n,
            (_, false) => 0.0,
            (0, _) => self.sum,
            (1, _) => self.sum / self.n,
            (3, _) => self.min,
            _ => self.max,
        }
    }
}

type Groups = (Vec<Cell>, Vec<Vec<f64>>, Vec<String>);

fn group(c: &Chart, t: &Table, data: &Data) -> Result<Groups, String> {
    let find = |n: &str| t.col(n).ok_or_else(|| format!("\"{}\" has no column \"{n}\". Columns: {}", t.name, t.cols.join(", ")));
    let xi = find(&c.x)?;
    let yi: Vec<usize> = c.y.iter().map(|y| find(y)).collect::<Result<_, _>>()?;
    let mut names: Vec<String> = c.y.iter().enumerate().map(|(i, y)| c.names.get(i).filter(|n| !n.is_empty()).unwrap_or(y).clone()).collect();
    let rows = data.rows(t, &c.x);
    // Which series each row belongs to, when a column splits them.
    let split = if c.by.is_empty() {
        None
    } else {
        let col = &t.columns[find(&c.by)?];
        // Taken from all rows, so filtering never changes their colors.
        let all = col.distinct();
        if all.len() > SERIES.len() {
            return Err(format!("\"{}\" has more than {} values, too many to tell apart.", c.by, SERIES.len()));
        }
        names = all.iter().map(Cell::to_string).collect();
        let (keys, which) = col.groups(&rows);
        let order: Vec<u32> = keys.iter().map(|k| all.iter().position(|a| a == k).unwrap_or(0) as u32).collect();
        Some(which.into_iter().map(|k| order[k as usize]).collect::<Vec<u32>>())
    };
    let (keys, which) = t.columns[xi].groups(&rows);
    let mut acc: Vec<Agg> = (0..keys.len() * names.len()).map(|_| Agg { n: 0.0, sum: 0.0, min: f64::MAX, max: f64::MIN }).collect();
    for (s, y) in yi.iter().enumerate().take(if split.is_some() { 1 } else { usize::MAX }) {
        let col = &t.columns[*y];
        for (i, r) in rows.iter().enumerate() {
            let r = *r as usize;
            let v = match col.num(r) {
                Some(v) => v,
                None if c.agg == 2 && col.get(r) != Cell::Str("".into()) => 0.0,
                None => continue,
            };
            let s = split.as_ref().map_or(s, |x| x[i] as usize);
            let a = &mut acc[which[i] as usize * names.len() + s];
            a.n += 1.0;
            a.sum += v;
            a.min = a.min.min(v);
            a.max = a.max.max(v);
        }
    }
    let mut rows: Vec<(Cell, Vec<f64>)> = keys.into_iter().zip(acc.chunks(names.len().max(1)).map(|r| r.iter().map(|a| a.get(c.agg)).collect())).collect();
    let l = data.lang();
    let order = |a: &Cell, b: &Cell| match (a, b) {
        (Cell::Num(a), Cell::Num(b)) => a.total_cmp(b),
        (a, b) => l.order(&a.to_string(), &b.to_string()),
    };
    // Time goes from left to right, however the rows come.
    let times: Option<Vec<(i64, bool)>> = rows.iter().map(|r| moment(&r.0)).collect();
    if times.is_some() && c.sort != 1 {
        rows.sort_by_key(|r| moment(&r.0));
    }
    match c.sort {
        1 => rows.sort_by(|a, b| b.1.iter().sum::<f64>().total_cmp(&a.1.iter().sum())),
        2 => rows.sort_by(|a, b| order(&a.0, &b.0)),
        _ => {}
    }
    // A month without bars has an empty place, instead of being left out.
    if times.is_some_and(|t| t.iter().all(|t| t.1)) && c.sort != 1 && c.limit == 0 && ["bar", "stacked"].contains(&CHARTS[c.ty as usize]) {
        let month = |r: &(Cell, Vec<f64>)| r.0.to_string().split_once('-').map_or(0, |(y, m)| y.parse::<i64>().unwrap_or(0) * 12 + m.parse::<i64>().unwrap_or(1) - 1);
        if let (Some(a), Some(b)) = (rows.first().map(month), rows.last().map(month)) {
            if b - a < 120 && (b - a + 1) as usize > rows.len() {
                let mut have = rows.into_iter().peekable();
                rows = (a..=b).map(|n| {
                    have.next_if(|r| month(r) == n).unwrap_or_else(|| (Cell::Str(format!("{:04}-{:02}", n.div_euclid(12), n.rem_euclid(12) + 1).into()), vec![0.0; names.len()]))
                }).collect();
            }
        }
    }
    if c.limit > 0 {
        rows.truncate(c.limit as usize);
    }
    let (keys, vals) = rows.into_iter().unzip();
    Ok((keys, vals, names))
}

/// The day that text such as 2026-03 or 2026-03-14 means, and whether it is a month.
fn moment(c: &Cell) -> Option<(i64, bool)> {
    let Cell::Str(s) = c else { return None };
    let b = s.as_bytes();
    if !matches!(b.len(), 7 | 10) || !b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() }) {
        return None;
    }
    let month = b.len() == 7;
    let day = if month { format!("{s}-01") } else { s.to_string() };
    let n = |a: usize, b: usize| day.get(a..b).and_then(|s| s.parse::<i64>().ok());
    let at = crate::date::to_days(n(0, 4)?, n(5, 7)?, n(8, 10)?);
    // Not for something like 2026-13.
    (crate::date::iso(at) == day).then_some((at, month))
}
/// Names of what is on the axis. Months and days are written the short way.
fn named(keys: &[Cell], l: &Lang) -> Vec<String> {
    let times: Vec<(i64, bool)> = keys.iter().filter_map(moment).collect();
    if times.len() < keys.len() || times.windows(2).any(|t| t[0].1 != t[1].1) {
        return keys.iter().map(|k| k.show(l)).collect();
    }
    let year = |t: &(i64, bool)| l.date(t.0, "YYYY");
    let one = times.iter().all(|t| year(t) == year(&times[0]));
    times.iter().map(|t| match (t.1, one) {
        (true, true) => l.date(t.0, "MMM"),
        (true, false) => l.date(t.0, "MMM YY"),
        (false, true) => l.date(t.0, "D MMM"),
        (false, false) => l.date(t.0, "short"),
    }).collect()
}

/// A row of colored names, on as many lines as it takes. Returns its bottom.
fn legend(m: &mut Vec<Mark>, c: &Chart, names: &[impl AsRef<str>], mut top: f32, w: f32, r: f32) -> f32 {
    let (fs, lh) = (c.size, c.size * LINE_HEIGHT);
    let mut x = 0.0;
    for (s, name) in names.iter().enumerate() {
        let name = fit(name.as_ref(), SANS, fs, (w - fs * 1.2).max(fs * 2.0));
        let nw = SANS.width(&name, fs);
        if x > 0.0 && x + nw + fs * 1.2 > w {
            x = 0.0;
            top += lh;
        }
        m.push(bar(x, top + lh / 2.0 - fs * 0.4, fs * 0.8, fs * 0.8, r, c.color(s)));
        m.push(label(x + fs * 1.2, top + SANS.baseline(fs), name, fs, SANS, pen2(), 0));
        x += nw + fs * 2.4;
    }
    top + lh + fs * 0.5
}

/// Round step so that about `n` of them span `range`.
fn step(range: f64, n: f64) -> f64 {
    let raw = (range / n).max(1e-12);
    let mag = 10f64.powf(raw.log10().floor());
    let f = raw / mag;
    mag * if f <= 1.0 { 1.0 } else if f <= 2.0 { 2.0 } else if f <= 5.0 { 5.0 } else { 10.0 }
}

/// A chart with the expressions in its title, unit and names worked out.
pub(crate) fn worded<'a>(c: &'a Chart, data: &Data, script: &mut dyn Script) -> std::borrow::Cow<'a, Chart> {
    use std::borrow::Cow;
    if ![&c.title, &c.unit].into_iter().chain(c.names.iter()).any(|s| s.contains("{{")) {
        return Cow::Borrowed(c);
    }
    let mut say = |s: &String| expand(s, data, script, false);
    Cow::Owned(Chart { title: say(&c.title), unit: say(&c.unit), names: c.names.iter().map(&mut say).collect(), ..c.clone() })
}

pub(crate) fn chart(c: &Chart, w: f32, h: f32, data: &Data) -> Result<Vec<Mark>, String> {
    if data.tables.is_empty() {
        return Err("No data yet. Add a table, then pick its columns here.".into());
    }
    let t = data.table(&c.data).ok_or_else(|| {
        format!("No table \"{}\". Tables: {}", c.data, data.tables.iter().map(|t| &*t.name).collect::<Vec<_>>().join(", "))
    })?;
    if c.y.is_empty() {
        return Err("Pick at least one value column.".into());
    }
    if !t.error.is_empty() {
        return Err(format!("{}: {}", t.name, t.error));
    }
    if t.cols.is_empty() {
        let l = data.lang();
        return Ok([(c.title.as_str(), BOLD, pen()), (l.words.none.as_str(), SANS, pen2())].iter().filter(|s| !s.0.is_empty()).enumerate()
            .map(|(i, (s, face, color))| label(0.0, c.size * (1.2 + 1.7 * i as f32), fit(s, *face, c.size, w), c.size, *face, *color, 0)).collect());
    }
    if CHARTS[c.ty as usize] == "scatter" {
        return scatter(c, t, w, h, data);
    }
    if c.y.len() > SERIES.len() {
        return Err(format!("A chart shows at most {} value columns.", SERIES.len()));
    }
    let l = data.lang();
    let (keys, vals, series) = group(c, t, data)?;
    let said = named(&keys, &l);
    let (fs, lh) = (c.size, c.size * LINE_HEIGHT);
    let mut m: Vec<Mark> = vec![];
    let mut top = 0.0;
    if !c.title.is_empty() {
        m.push(label(0.0, BOLD.baseline(fs * 1.2), fit(&c.title, BOLD, fs * 1.2, w), fs * 1.2, BOLD, pen(), 0));
        top = lh * 1.2 + fs * 0.6;
    }
    if keys.is_empty() {
        m.push(label(0.0, top + fs, l.words.none.as_str(), fs, SANS, pen2(), 0));
        return Ok(m);
    }
    let picked = data.filter(&c.x);
    let on = |k: usize| picked.is_none_or(|p| *p == keys[k]);
    let tip = |k: usize, s: usize, area: Rect| {
        let head = if series.len() > 1 { format!("{} · {}", said[k], series[s]) } else { said[k].clone() };
        Some(Rc::new(Tip {
            text: format!("{head}: {}{}", l.number(vals[k][s]), c.unit).into(),
            pick: Some((c.x.as_str().into(), keys[k].clone())),
            link: "".into(),
            area,
        }))
    };

    if CHARTS[c.ty as usize] == "pie" {
        pie(&mut m, &l, c, top, w, h, &keys, &vals, &on, &tip);
        return Ok(m);
    }

    if series.len() > 1 {
        top = legend(&mut m, c, &series, top, w, 2.0);
    }

    if CHARTS[c.ty as usize] == "radar" {
        radar(&mut m, &l, c, top, w, h, &keys, &vals, &on, &tip);
        return Ok(m);
    }

    let stacked = CHARTS[c.ty as usize] == "stacked";
    let goal = c.goal.map(|g| g as f64);
    if let Some(g) = goal {
        // The line is named above the chart, where no bar can be in the way.
        let s = format!("{} {}{}", l.words.goal, l.number(g), c.unit);
        let need = SANS.width(&s, fs) + fs * 2.0;
        let after = m.last().and_then(|m| if let Prim::Text { x, y, s, size, face, .. } = &m.prim { Some((x + face.width(s, *size), *y)) } else { None });
        let y = match after.filter(|(x, _)| x + fs + need <= w) {
            Some((_, y)) => y,
            None => {
                let y = top + SANS.baseline(fs);
                top += lh + fs * 0.5;
                y
            }
        };
        let x = (w - need).max(0.0);
        for i in 0..2 {
            let at = x + i as f32 * fs * 0.85;
            m.push(Prim::Path { pts: [[at, y - fs * 0.35], [at + fs * 0.55, y - fs * 0.35]].into(), closed: false, ink: Ink::line(pen2(), 1.5) }.into());
        }
        m.push(label(w, y, s, fs, SANS, pen2(), 2));
    }
    let (mut lo, mut hi) = (goal.unwrap_or(0.0).min(0.0), goal.unwrap_or(0.0).max(c.top.unwrap_or(0.0) as f64).max(0.0));
    for row in &vals {
        if stacked {
            lo = lo.min(row.iter().filter(|v| **v < 0.0).sum());
            hi = hi.max(row.iter().filter(|v| **v > 0.0).sum());
        } else {
            lo = row.iter().copied().fold(lo, f64::min);
            hi = row.iter().copied().fold(hi, f64::max);
        }
    }
    // Nothing but zeros still gets an axis with sensible numbers.
    if hi - lo < 1e-9 {
        hi = lo + 1.0;
    }
    // Only short units fit beside every tick; the hover text has them all.
    let unit = if c.unit.chars().count() <= 2 { &*c.unit } else { "" };
    let horizontal = CHARTS[c.ty as usize] == "hbar";
    let span = if horizontal { w } else { h - top } as f64;
    let st = step((hi - lo).max(1e-9), (span / (fs as f64 * if horizontal { 6.0 } else { 4.0 })).clamp(2.0, 8.0));
    let (lo, hi) = ((lo / st).floor() * st, ((hi / st).ceil() * st).max(st));
    let ticks: Vec<f64> = (0..=((hi - lo) / st).round() as usize).map(|i| lo + i as f64 * st).collect();
    let n = keys.len() as f32;
    let ns = series.len() as f32;

    if horizontal {
        let names: Vec<String> = said.iter().map(|k| fit(k, SANS, fs, w * 0.35)).collect();
        let left = names.iter().map(|s| SANS.width(s, fs)).fold(0.0, f32::max) + fs * 0.7;
        let (pw, ph) = ((w - left - fs * 1.5).max(1.0), (h - top - lh).max(1.0));
        let px = |v: f64| left + ((v - lo) / (hi - lo)) as f32 * pw;
        for v in &ticks {
            let x = px(*v);
            m.push(Prim::Path { pts: [[x, top], [x, top + ph]].into(), closed: false, ink: Ink::line(if *v == 0.0 { axes() } else { faint() }, 1.0) }.into());
            m.push(label(x, top + ph + SANS.baseline(fs), tick(&l, *v, st) + unit, fs, SANS, pen2(), 1));
        }
        let band = ph / n;
        let bh = ((band * 0.72) / ns).min(24.0);
        let every = (lh / band).ceil().max(1.0) as usize;
        for k in 0..keys.len() {
            let mid = top + band * (k as f32 + 0.5);
            if k % every == 0 {
                m.push(label(left - fs * 0.6, mid + fs * 0.35, &*names[k], fs, SANS, pen2(), 2));
            }
            for s in 0..series.len() {
                let (a, b) = (px(vals[k][s].min(0.0)), px(vals[k][s].max(0.0)));
                let y = mid - bh * ns / 2.0 + s as f32 * bh;
                let g = if ns > 1.0 { 1.0 } else { 0.0 };
                let mut b1 = bar(a, y + g, b - a, (bh - 2.0 * g).max(1.0), 0.0, dim(c.color(s), on(k)));
                b1.tip = tip(k, s, Rect { x0: left, y0: y, x1: w, y1: y + bh });
                m.push(b1);
            }
        }
        if let Some(g) = goal {
            goal_line(&mut m, [px(g), top], [px(g), top + ph]);
        }
        return Ok(m);
    }

    let left = ticks.iter().map(|v| SANS.width(&(tick(&l, *v, st) + unit), fs)).fold(0.0, f32::max) + fs * 0.7;
    let (pw, ph) = ((w - left).max(1.0), (h - top - lh - fs * 0.4).max(1.0));
    let py = |v: f64| top + ph - ((v - lo) / (hi - lo)) as f32 * ph;
    for v in &ticks {
        let y = py(*v);
        m.push(Prim::Path { pts: [[left, y], [w, y]].into(), closed: false, ink: Ink::line(if *v == 0.0 { axes() } else { faint() }, 1.0) }.into());
        m.push(label(left - fs * 0.6, y + fs * 0.35, tick(&l, *v, st) + unit, fs, SANS, pen2(), 2));
    }
    let band = pw / n;
    let names: Vec<String> = said.clone();
    let widest = names.iter().map(|s| SANS.width(s, fs)).fold(0.0, f32::max);
    // Skip labels rather than overlap them.
    let every = ((widest.min(w * 0.25) + fs * 0.6) / band).ceil().max(1.0) as usize;
    let room = band * every as f32 - fs * 0.4;
    for (k, s) in names.iter().enumerate().step_by(every) {
        m.push(label(left + band * (k as f32 + 0.5), top + ph + fs * 0.4 + SANS.baseline(fs), fit(s, SANS, fs, room), fs, SANS, pen2(), 1));
    }
    let line = |m: &mut Vec<Mark>| {
        if let Some(g) = goal {
            goal_line(m, [left, py(g)], [w, py(g)]);
        }
    };
    if stacked {
        let bw = (band * 0.72).min(24.0);
        for k in 0..keys.len() {
            let (mut up, mut down) = (0.0, 0.0);
            for s in 0..series.len() {
                let v = vals[k][s];
                if v == 0.0 {
                    continue;
                }
                let from = if v > 0.0 { &mut up } else { &mut down };
                let (a, b) = (py((*from + v).max(*from)), py((*from + v).min(*from)));
                *from += v;
                let x = left + band * (k as f32 + 0.5) - bw / 2.0;
                let g = if b - a > 4.0 { 1.0 } else { 0.0 };
                let mut b1 = bar(x, a + g, bw, b - a - g, 0.0, dim(c.color(s), on(k)));
                b1.tip = tip(k, s, Rect { x0: x - 4.0, y0: a, x1: x + bw + 4.0, y1: b });
                m.push(b1);
            }
        }
        line(&mut m);
        return Ok(m);
    }
    if CHARTS[c.ty as usize] == "bar" {
        let bw = (band * 0.72 / ns).min(24.0);
        for k in 0..keys.len() {
            let mid = left + band * (k as f32 + 0.5);
            for s in 0..series.len() {
                let (a, b) = (py(vals[k][s].max(0.0)), py(vals[k][s].min(0.0)));
                let x = mid - bw * ns / 2.0 + s as f32 * bw;
                let g = if ns > 1.0 && bw > 4.0 { 1.0 } else { 0.0 };
                let mut b1 = bar(x + g, a, bw - 2.0 * g, b - a, 0.0, dim(c.color(s), on(k)));
                b1.tip = tip(k, s, Rect { x0: x, y0: top, x1: x + bw, y1: top + ph });
                m.push(b1);
            }
        }
        line(&mut m);
        return Ok(m);
    }
    line(&mut m);
    let at = |k: usize, s: usize| [left + band * (k as f32 + 0.5), py(vals[k][s])];
    for s in 0..series.len() {
        let line: Vec<[f32; 2]> = (0..keys.len()).map(|k| at(k, s)).collect();
        if CHARTS[c.ty as usize] == "area" {
            let mut a = line.clone();
            a.push([line[line.len() - 1][0], py(0.0)]);
            a.push([line[0][0], py(0.0)]);
            m.push(Prim::Path { pts: a.into(), closed: true, ink: Ink::fill(c.color(s) & 0xFFFF_FF00 | 0x1A) }.into());
        }
        m.push(Prim::Path { pts: line.into(), closed: false, ink: Ink::line(c.color(s), 2.0) }.into());
    }
    let slice = band / 2.0;
    for s in 0..series.len() {
        for k in 0..keys.len() {
            let [x, y] = at(k, s);
            // Points double as hover targets; hide them when they would crowd.
            let r = if picked.is_some() && on(k) { 5.0 } else if band > 14.0 { 4.0 } else { 0.0 };
            let ink = Ink { fill: Color(dim(c.color(s), on(k))), stroke: Color(paper()), width: if r > 0.0 { 1.5 } else { 0.0 }, dash: 0.0 };
            let mut p: Mark = Prim::Ellipse { x: x - r, y: y - r, w: 2.0 * r, h: 2.0 * r, ink }.into();
            let (y0, y1) = if ns > 1.0 { (y - 12.0, y + 12.0) } else { (top, top + ph) };
            p.tip = tip(k, s, Rect { x0: x - slice, y0, x1: x + slice, y1 });
            m.push(p);
        }
    }
    Ok(m)
}

/// Ticks need enough decimals to differ from each other.
fn tick(l: &Lang, v: f64, st: f64) -> String {
    if st < 0.01 { l.fixed(v, (-st.log10()).ceil().clamp(0.0, 9.0) as usize, false) } else { l.short(v) }
}

fn goal_line(m: &mut Vec<Mark>, a: [f32; 2], b: [f32; 2]) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let n = (dx.hypot(dy) / 10.0).clamp(1.0, 400.0) as usize;
    for i in 0..n {
        let at = |f: f32| [a[0] + dx * (i as f32 + f) / n as f32, a[1] + dy * (i as f32 + f) / n as f32];
        m.push(Prim::Path { pts: [at(0.0), at(0.6)].into(), closed: false, ink: Ink::line(pen2(), 1.5) }.into());
    }
}

fn scatter(c: &Chart, t: &Table, w: f32, h: f32, data: &Data) -> Result<Vec<Mark>, String> {
    let find = |n: &str| t.col(n).ok_or_else(|| format!("\"{}\" has no column \"{n}\".", t.name));
    let l = data.lang();
    let (xi, yi) = (find(&c.x)?, find(&c.y[0])?);
    let by = if c.by.is_empty() { None } else { Some(find(&c.by)?) };
    let names: Vec<String> = by.map_or(vec![], |b| t.columns[b].distinct().iter().map(Cell::to_string).collect());
    if names.len() > SERIES.len() {
        return Err(format!("\"{}\" has more than {} values, too many to tell apart.", c.by, SERIES.len()));
    }
    // Name points by their first text column.
    let title = t.columns.iter().find(|c| matches!(c, crate::column::Column::Text { .. }));
    let pts: Vec<(f64, f64, usize, String)> = data
        .rows(t, "")
        .into_iter()
        .filter_map(|r| {
            let r = r as usize;
            let (a, b) = (t.columns[xi].num(r)?, t.columns[yi].num(r)?);
            let s = by.map_or(0, |b| names.iter().position(|n| *n == t.cell(r, b).to_string()).unwrap_or(0));
            Some((a, b, s, title.map_or(String::new(), |c| format!("{}: ", c.get(r)))))
        })
        .take(5000)
        .collect();
    let (fs, lh) = (c.size, c.size * LINE_HEIGHT);
    let mut m = vec![];
    let mut top = 0.0;
    if !c.title.is_empty() {
        m.push(label(0.0, BOLD.baseline(fs * 1.2), fit(&c.title, BOLD, fs * 1.2, w), fs * 1.2, BOLD, pen(), 0));
        top = lh * 1.2 + fs * 0.6;
    }
    if !names.is_empty() {
        top = legend(&mut m, c, &names, top, w, fs * 0.4);
    }
    if pts.is_empty() {
        m.push(label(0.0, top + fs, "No numbers to plot", fs, SANS, pen2(), 0));
        return Ok(m);
    }
    // Unlike bars, points may start their axis away from zero.
    let axis = |v: &dyn Fn(&(f64, f64, usize, String)) -> f64, n: f64| {
        let (lo, hi) = pts.iter().map(v).fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v), a.1.max(v)));
        let st = step(if hi > lo { hi - lo } else { hi.abs().max(1.0) }, n);
        ((lo / st).floor() * st, ((hi / st).ceil() * st).max((lo / st).floor() * st + st), st)
    };
    let (y0, y1, ys) = axis(&|p| p.1, ((h - top) as f64 / (fs as f64 * 4.0)).clamp(2.0, 8.0));
    let (x0, x1, xs) = axis(&|p| p.0, (w as f64 / (fs as f64 * 7.0)).clamp(2.0, 8.0));
    let yt: Vec<f64> = (0..=((y1 - y0) / ys).round() as usize).map(|i| y0 + i as f64 * ys).collect();
    let left = yt.iter().map(|v| SANS.width(&tick(&l, *v, ys), fs)).fold(0.0, f32::max) + fs * 0.7;
    let (pw, ph) = ((w - left - fs * 1.2).max(1.0), (h - top - lh * 2.2).max(1.0));
    let px = |v: f64| left + ((v - x0) / (x1 - x0)) as f32 * pw;
    let py = |v: f64| top + ph - ((v - y0) / (y1 - y0)) as f32 * ph;
    for v in &yt {
        let y = py(*v);
        m.push(Prim::Path { pts: [[left, y], [left + pw, y]].into(), closed: false, ink: Ink::line(if *v == y0 { axes() } else { faint() }, 1.0) }.into());
        m.push(label(left - fs * 0.6, y + fs * 0.35, tick(&l, *v, ys), fs, SANS, pen2(), 2));
    }
    for i in 0..=((x1 - x0) / xs).round() as usize {
        let v = x0 + i as f64 * xs;
        m.push(label(px(v), top + ph + fs * 0.4 + SANS.baseline(fs), tick(&l, v, xs), fs, SANS, pen2(), 1));
    }
    m.push(label(left + pw, h - fs * 0.25, format!("{} across, {} up", c.x, c.y[0]), fs, SANS, pen2(), 2));
    for (a, b, s, n) in &pts {
        let (x, y) = (px(*a), py(*b));
        let ink = Ink { fill: Color(SERIES[*s] & 0xFFFF_FF00 | 0xCC), stroke: Color(paper()), width: 1.0, dash: 0.0 };
        let mut p: Mark = Prim::Ellipse { x: x - 4.5, y: y - 4.5, w: 9.0, h: 9.0, ink }.into();
        p.tip = Some(Rc::new(Tip { text: format!("{n}{}, {}{}", l.number(*a), l.number(*b), c.unit).into(), pick: None, link: "".into(), area: Rect { x0: x - 9.0, y0: y - 9.0, x1: x + 9.0, y1: y + 9.0 } }));
        m.push(p);
    }
    Ok(m)
}

#[allow(clippy::too_many_arguments)]
fn pie(
    m: &mut Vec<Mark>,
    l: &Lang, c: &Chart, top: f32, w: f32, h: f32, keys: &[Cell], vals: &[Vec<f64>],
    on: &dyn Fn(usize) -> bool, tip: &dyn Fn(usize, usize, Rect) -> Option<Rc<Tip>>,
) {
    let (fs, lh) = (c.size, c.size * LINE_HEIGHT);
    // Colors run out after eight slices, so the rest are drawn as one.
    let mut slices: Vec<(String, f64, Option<usize>)> = vec![];
    for (k, key) in keys.iter().enumerate() {
        let v = vals[k][0].max(0.0);
        if k < 7 || keys.len() <= 8 {
            slices.push((key.show(&l), v, Some(k)));
        } else if k == 7 {
            slices.push(("Other".into(), v, None));
        } else {
            slices[7].1 += v;
        }
    }
    let total: f64 = slices.iter().map(|s| s.1).sum();
    if total <= 0.0 {
        m.push(label(0.0, top + fs, "Nothing to show", fs, SANS, pen2(), 0));
        return;
    }
    let wide = w > (h - top) * 1.35;
    let legend_h = if wide { 0.0 } else { lh * slices.len() as f32 + fs };
    let d = (h - top - legend_h).min(if wide { w * 0.5 } else { w }).max(20.0);
    let (r, inner) = (d / 2.0, d / 2.0 * 0.58);
    let (cx, cy) = (if wide { r } else { w / 2.0 }, top + r);
    let mut a = -std::f64::consts::FRAC_PI_2;
    for (i, (name, v, k)) in slices.iter().enumerate() {
        let color = if k.is_some() { c.color(i) } else { OTHER };
        let color = dim(color, k.is_none_or(on));
        let sweep = v / total * std::f64::consts::TAU;
        let steps = ((sweep * r as f64 / 3.0).ceil() as usize).clamp(2, 200);
        let arc = |rad: f32, t: usize| {
            let (s, co) = (a + sweep * t as f64 / steps as f64).sin_cos();
            [cx + rad * co as f32, cy + rad * s as f32]
        };
        let mut pts: Vec<[f32; 2]> = (0..=steps).map(|t| arc(r, t)).collect();
        pts.extend((0..=steps).rev().map(|t| arc(inner, t)));
        let area = pts.iter().fold(Rect::EMPTY, |b, p| b.union(&Rect::new(*p, *p)));
        let ink = Ink { fill: Color(color), stroke: Color(paper()), width: if *v < total { 2.0 } else { 0.0 }, dash: 0.0 };
        let mut p: Mark = Prim::Path { pts: pts.into(), closed: true, ink }.into();
        p.tip = match k {
            Some(k) => tip(*k, 0, area),
            None => Some(Rc::new(Tip { text: format!("{}: {}", l.words.other, l.number(*v)).into(), pick: None, link: "".into(), area })),
        };
        m.push(p);
        a += sweep;
        let (lx, ly) = if wide {
            (d + fs * 1.5, top + (h - top - lh * slices.len() as f32) / 2.0 + i as f32 * lh)
        } else {
            (0.0, top + d + fs + i as f32 * lh)
        };
        m.push(bar(lx, ly + lh / 2.0 - fs * 0.4, fs * 0.8, fs * 0.8, 2.0, color));
        let pct = format!("{}%", (v / total * 100.0).round());
        let pw = SANS.width("100% ", fs);
        m.push(label(lx + fs * 1.2, ly + SANS.baseline(fs), pct, fs, SANS, pen(), 0));
        m.push(label(lx + fs * 1.2 + pw, ly + SANS.baseline(fs), fit(name, SANS, fs, w - lx - pw - fs * 1.2), fs, SANS, pen2(), 0));
    }
}

impl Chart {
    fn color(&self, i: usize) -> u32 {
        self.colors.get(i).map_or(SERIES[i % SERIES.len()], |c| c.0)
    }
}

/// One spoke for each key, and an outline for each series.
#[allow(clippy::too_many_arguments)]
fn radar(
    m: &mut Vec<Mark>,
    l: &Lang, c: &Chart, top: f32, w: f32, h: f32, keys: &[Cell], vals: &[Vec<f64>],
    on: &dyn Fn(usize) -> bool, tip: &dyn Fn(usize, usize, Rect) -> Option<Rc<Tip>>,
) {
    let (fs, lh) = (c.size, c.size * LINE_HEIGHT);
    let n = keys.len();
    if n < 3 {
        m.push(label(0.0, top + fs, "A radar chart needs at least three groups", fs, SANS, pen2(), 0));
        return;
    }
    let most = vals.iter().flatten().copied().fold(c.top.unwrap_or(0.0) as f64, f64::max).max(1e-9);
    let st = step(most, 5.0);
    let most = (most / st - 1e-6).ceil() * st;
    // Room for names beside the circle, two lines at most.
    let side = (w * 0.24).min(fs * 11.0);
    let names: Vec<Vec<String>> = keys.iter().map(|k| crate::font::wrap(&k.show(&l), SANS, fs, side, &l.code).into_iter().take(2).map(String::from).collect()).collect();
    let side = names.iter().flatten().map(|s| SANS.width(s, fs)).fold(0.0, f32::max);
    let r = (w / 2.0 - side - fs).min((h - top) / 2.0 - lh * if names.iter().any(|n| n.len() > 1) { 2.2 } else { 1.3 }).max(20.0);
    let (cx, cy) = (w / 2.0, top + (h - top) / 2.0);
    let at = |k: usize, v: f64| {
        let (s, co) = (k as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
        let d = (v / most) as f32 * r;
        [cx + d * s, cy - d * co]
    };
    let ring = |v: f64| (0..n).map(|k| at(k, v)).collect::<Vec<_>>();
    let steps = (most / st).round() as usize;
    for i in 1..=steps {
        m.push(Prim::Path { pts: ring(i as f64 * st).into(), closed: true, ink: Ink::line(if i == steps { axes() } else { faint() }, 1.0) }.into());
    }
    for (k, name) in names.iter().enumerate() {
        let e = at(k, most);
        m.push(Prim::Path { pts: [[cx, cy], e].into(), closed: false, ink: Ink::line(faint(), 1.0) }.into());
        let (dx, dy) = ((e[0] - cx) / r, (e[1] - cy) / r);
        let al = if dx > 0.12 { 0 } else if dx < -0.12 { 2 } else { 1 };
        let tall = name.len() as f32 * lh;
        let y = e[1] + dy * fs * 0.9 - tall * (1.0 - dy) / 2.0;
        for (i, l) in name.iter().enumerate() {
            m.push(label(e[0] + dx * fs * 0.8, y + i as f32 * lh + SANS.baseline(fs), &**l, fs, SANS, pen2(), al));
        }
    }
    for i in 1..=steps {
        m.push(label(cx + fs * 0.3, at(0, i as f64 * st)[1] + fs * 0.35, tick(l, i as f64 * st, st), fs * 0.8, SANS, pen2(), 0));
    }
    let series = vals.first().map_or(0, Vec::len);
    for s in 0..series {
        let pts: Vec<[f32; 2]> = (0..n).map(|k| at(k, vals[k][s].max(0.0))).collect();
        let col = c.color(s);
        let ink = Ink { fill: Color(col & 0xFFFF_FF00 | if s == 0 { 0x30 } else { 0x14 }), stroke: Color(col), width: 2.0, dash: 0.0 };
        m.push(Prim::Path { pts: pts.clone().into(), closed: true, ink }.into());
        for (k, p) in pts.iter().enumerate() {
            let d = 3.0;
            let mut dot: Mark = Prim::Ellipse { x: p[0] - d, y: p[1] - d, w: 2.0 * d, h: 2.0 * d, ink: Ink::fill(dim(col, on(k))) }.into();
            dot.tip = tip(k, s, Rect { x0: p[0] - 9.0, y0: p[1] - 9.0, x1: p[0] + 9.0, y1: p[1] + 9.0 });
            m.push(dot);
        }
    }
}

pub use crate::grid::{table, table_height};
