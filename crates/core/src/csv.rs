//! Reads CSV files the way people have them: with commas, semicolons or tabs,
//! "1 234,50 €" or "$1,234.50", and dates such as 24.12.2026. How a column is
//! written is decided from the whole column. If its cells disagree or could
//! mean two things, they stay as they are.
use crate::column::Builder;
use crate::data::{Cell, Table};
use crate::date;

/// The cells as they are written, with what separates them. Nothing is made of them.
pub fn raw(src: &str) -> (char, Vec<Vec<String>>) {
    let mut src = src.trim_start_matches('\u{feff}');
    let mut sep = None;
    if let Some(r) = src.strip_prefix("sep=") {
        sep = r.chars().next();
        src = r.split_once('\n').map_or("", |s| s.1);
    }
    let sep = sep.unwrap_or_else(|| guess(src));
    (sep, cells(src, sep))
}

/// The table, and what was understood that wasn't obvious.
pub fn read(name: &str, src: &str) -> Result<(Table, Vec<String>), String> {
    let mut src = src.trim_start_matches('\u{feff}');
    let mut sep = None;
    // Excel may say in the first line what separates the cells.
    if let Some(r) = src.strip_prefix("sep=") {
        sep = r.chars().next();
        src = r.split_once('\n').map_or("", |s| s.1);
    }
    let sep = sep.unwrap_or_else(|| guess(src));
    let mut rows = cells(src, sep).into_iter();
    let head = rows.next().ok_or("the CSV is empty")?;
    let mut notes = vec![];
    let mut cols: Vec<String> = vec![];
    for (i, c) in head.iter().enumerate() {
        let c = if c.trim().is_empty() { format!("column {}", i + 1) } else { c.trim().to_string() };
        // Scripts find columns by name, so no two may share one.
        let own = (1..).map(|k| if k == 1 { c.clone() } else { format!("{c} {k}") }).find(|c| !cols.contains(c)).unwrap();
        if own != c {
            notes.push(format!("the second \"{c}\" is called \"{own}\""));
        }
        cols.push(own);
    }
    let mut all: Vec<Vec<String>> = vec![vec![]; cols.len()];
    let mut long = 0;
    for row in rows {
        long += (row.len() > cols.len() && row[cols.len()..].iter().any(|c| !c.trim().is_empty())) as usize;
        let mut row = row.into_iter();
        all.iter_mut().for_each(|c| c.push(row.next().unwrap_or_default()));
    }
    if long > 0 {
        notes.push(format!("{long} row{} more cells than the heading; the extra ones were left out", if long == 1 { " has" } else { "s have" }));
    }
    let columns = cols
        .iter()
        .zip(&all)
        .map(|(name, cells)| {
            let mut b = Builder::default();
            let (cells, how) = column(cells, sep);
            if let Some(how) = how {
                notes.push(format!("{name}: {how}"));
            }
            cells.into_iter().for_each(|c| b.push(c));
            b.finish()
        })
        .collect();
    Ok((Table::from_columns(name, cols, columns), notes))
}

/// The separator that the heading has most of, outside quotes.
fn guess(src: &str) -> char {
    let head = src.split(['\n', '\r']).find(|l| !l.trim().is_empty()).unwrap_or("");
    let bare: String = head.split('"').step_by(2).collect();
    [';', '\t', '|', ','].into_iter().max_by_key(|s| bare.matches(*s).count()).filter(|s| bare.contains(*s)).unwrap_or(',')
}

fn cells(src: &str, sep: char) -> Vec<Vec<String>> {
    let (mut out, mut row, mut cur, mut quoted) = (vec![], vec![], String::new(), false);
    let mut it = src.chars().peekable();
    let mut end = |row: &mut Vec<String>| {
        let row = std::mem::take(row);
        if row.iter().any(|c| !c.trim().is_empty()) {
            out.push(row);
        }
    };
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                it.next();
                cur.push('"');
            }
            // As programmers write it: \" for a quote inside. At the end of a cell it is just a backslash.
            '\\' if quoted && it.peek() == Some(&'"') && it.clone().nth(1).is_some_and(|n| n != sep && n != '\n' && n != '\r') => {
                it.next();
                cur.push('"');
            }
            '"' if quoted || cur.is_empty() => quoted = !quoted,
            c if quoted => cur.push(c),
            c if c == sep => row.push(std::mem::take(&mut cur)),
            // Old Macs end lines with this alone.
            '\r' if it.peek() == Some(&'\n') => {}
            '\n' | '\r' => {
                row.push(std::mem::take(&mut cur));
                end(&mut row);
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() || !row.is_empty() {
        row.push(cur);
        end(&mut row);
    }
    out
}

fn blank(s: &str) -> bool {
    matches!(s, "" | "-" | "–" | "—" | "n/a" | "N/A" | "NA" | "#N/A" | "null" | "NULL")
}

fn column(cells: &[String], sep: char) -> (Vec<Cell>, Option<String>) {
    let plain: Vec<Cell> = cells.iter().map(|c| Cell::parse(c)).collect();
    let full = || cells.iter().map(|c| c.trim()).filter(|c| !blank(c));
    if full().next().is_none() || plain.iter().all(|c| c.num().is_some() || *c == Cell::Str("".into())) {
        return (plain, None);
    }
    // Every cell must come through, so that a 31.02. or a slip doesn't vanish.
    let fill = |f: &dyn Fn(&str) -> Option<Cell>| cells.iter().map(|c| c.trim()).map(|c| if blank(c) { Some(Cell::Str("".into())) } else { f(c) }).collect::<Option<Vec<Cell>>>();
    if let Some((comma, unit)) = style(&mut full(), sep) {
        let how = match (comma, unit.as_str()) {
            (Some(true), "") => Some("read with a decimal comma".into()),
            (Some(true), u) => Some(format!("{u}, read with a decimal comma")),
            (_, "") => None,
            (_, u) => Some(format!("numbers in {u}")),
        };
        if let Some(c) = fill(&|c| amount(c)?.value(comma == Some(true)).map(Cell::Num)) {
            return (c, how);
        }
    }
    if let Some(month_first) = order(&mut full()) {
        let how = format!("dates read as {}", if month_first { "month/day/year" } else { "day.month.year" });
        if let Some(c) = fill(&|c| day(c, month_first).map(|d| Cell::Str(d.into()))) {
            return (c, Some(how));
        }
    }
    (plain, None)
}

/// An amount taken apart: sign, digits with their marks, and unit.
struct Amount {
    minus: bool,
    digits: String,
    unit: String,
}

fn amount(s: &str) -> Option<Amount> {
    let gap = |c: char| matches!(c, ' ' | '\u{a0}' | '\u{202f}' | '\u{2009}' | '\'' | '’');
    let (mut s, mut minus) = (s.trim(), false);
    if let Some(r) = s.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        (s, minus) = (r.trim(), true);
    }
    let first = s.find(|c: char| c.is_ascii_digit())?;
    let last = s.rfind(|c: char| c.is_ascii_digit())? + 1;
    let (mut unit, digits) = (String::new(), &s[first..last]);
    for part in [&s[..first], &s[last..]] {
        let mut p = part.trim_matches(gap);
        for m in ['-', '−', '–'] {
            if p.contains(m) {
                // A sign on both sides, or in the middle of a word, isn't one.
                p = p.strip_prefix(m).or_else(|| p.strip_suffix(m)).filter(|_| !minus)?.trim_matches(gap);
                minus = true;
            }
        }
        if !p.is_empty() {
            let money = p.chars().all(|c| matches!(c, '€' | '$' | '£' | '¥' | '₹' | '%')) && p.chars().count() == 1;
            let code = matches!(p, "EUR" | "USD" | "GBP" | "SEK" | "NOK" | "DKK" | "PLN" | "CHF" | "CZK" | "Eur" | "kr" | "zł" | "Kč");
            if !(money || code) || !unit.is_empty() {
                return None;
            }
            unit = p.into();
        }
    }
    // Spaces may only part groups of three, or phone numbers would count.
    let mut groups = digits.split(gap);
    let head = groups.next()?;
    let rest: Vec<&str> = groups.collect();
    if !rest.is_empty() {
        let (tail, mid) = rest.split_last()?;
        let whole = |g: &str| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit());
        if head.len() > 3 || !head.bytes().all(|b| b.is_ascii_digit()) || !mid.iter().all(|g| whole(g)) || !whole(tail.split(['.', ',']).next()?) {
            return None;
        }
    }
    let digits: String = digits.chars().filter(|c| !gap(*c)).collect();
    let code = digits.len() > 1 && digits.starts_with('0') && digits.as_bytes()[1].is_ascii_digit();
    (!code && digits.bytes().all(|b| b.is_ascii_digit() || b == b'.' || b == b',')).then_some(Amount { minus, digits, unit })
}

impl Amount {
    /// Whether the comma must be the decimal mark (true), must not (false),
    /// or could be either.
    fn comma(&self) -> Result<Option<bool>, ()> {
        let (dots, commas) = (self.digits.matches('.').count(), self.digits.matches(',').count());
        let after = |c| self.digits.rsplit(c).next().map_or(0, str::len);
        let r = match (dots, commas) {
            (0, 0) => None,
            (1, 0) => if after('.') == 3 { None } else { Some(false) },
            (0, 1) => if after(',') == 3 { None } else { Some(true) },
            (_, 0) => Some(true),
            (0, _) => Some(false),
            _ => Some(self.digits.rfind(',') > self.digits.rfind('.')),
        };
        // The marks must also fit that reading.
        match r {
            Some(c) => self.value(c).map(|_| r).ok_or(()),
            None => Ok(None),
        }
    }
    fn value(&self, comma: bool) -> Option<f64> {
        let (dec, group) = if comma { (',', '.') } else { ('.', ',') };
        let (int, frac) = self.digits.split_once(dec).unwrap_or((&self.digits, ""));
        let mut parts = int.split(group);
        let head = parts.next()?;
        let mut n = head.to_string();
        for p in parts {
            if p.len() != 3 || head.len() > 3 || head.is_empty() {
                return None;
            }
            n += p;
        }
        if frac.contains(['.', ',']) {
            return None;
        }
        let v: f64 = format!("{n}.{frac}0").parse().ok()?;
        Some(if self.minus { -v } else { v })
    }
}

/// How the amounts of a column are written, if all of them agree.
fn style(cells: &mut dyn Iterator<Item = &str>, sep: char) -> Option<(Option<bool>, String)> {
    let (mut comma, mut unit, mut open) = (None, String::new(), false);
    for c in cells {
        let a = amount(c)?;
        if !a.unit.is_empty() {
            if !unit.is_empty() && unit != a.unit {
                return None;
            }
            unit = a.unit.clone();
        }
        match (a.comma().ok()?, comma) {
            (None, _) => open |= a.digits.contains(','),
            (Some(x), None) => comma = Some(x),
            (Some(x), Some(y)) if x != y => return None,
            _ => {}
        }
    }
    // "1,234" alone: files that need the comma for numbers part cells otherwise.
    if comma.is_none() && open {
        comma = Some(sep != ',');
    }
    Some((comma, unit))
}

fn parts(s: &str) -> Option<([i64; 3], &str, char)> {
    let (d, time) = s.split_once(' ').unwrap_or((s, ""));
    let mark = d.chars().find(|c| !c.is_ascii_digit()).filter(|c| matches!(c, '.' | '/' | '-'))?;
    let mut p = d.trim_end_matches('.').split(mark);
    let mut n = |len: std::ops::RangeInclusive<usize>| p.next().filter(|x| len.contains(&x.len()))?.parse::<i64>().ok();
    let r = [n(1..=2)?, n(1..=2)?, n(4..=4)?];
    p.next().is_none().then_some((r, time.trim(), mark))
}
/// Whether the month comes first in a column of dates, if they are dates.
fn order(cells: &mut dyn Iterator<Item = &str>) -> Option<bool> {
    let (mut first, mut second, mut dots) = (0, 0, true);
    for c in cells {
        let ([a, b, _], _, mark) = parts(c)?;
        (first, second, dots) = (first.max(a), second.max(b), dots && mark == '.');
    }
    match (first > 12, second > 12) {
        (true, false) => Some(false),
        (false, true) => Some(true),
        // 04/05/2026 means different days in different places. With dots, the day leads.
        (false, false) if dots => Some(false),
        _ => None,
    }
}
fn day(s: &str, month_first: bool) -> Option<String> {
    let ([a, b, y], time, _) = parts(s)?;
    let (d, m) = if month_first { (b, a) } else { (a, b) };
    let iso = format!("{y:04}-{m:02}-{d:02}");
    date::parse(&iso)?;
    Some(if time.is_empty() { iso } else { format!("{iso} {time}") })
}
