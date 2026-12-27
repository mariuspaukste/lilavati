//! Numbers in the words of a report. One that was typed by hand and that the
//! data doesn't give is either wrong or will be, when the data changes.
use crate::desk::Desk;
use lilavati_core::data::{Cell, Table};
use lilavati_core::json::Json;
use lilavati_core::model::Kind;

/// Everything that a table says by itself: its values, sums, averages, parts of the whole, and changes from one group to the next.
fn known(t: &Table, out: &mut Vec<f64>) {
    let nums: Vec<usize> = (0..t.cols.len()).filter(|c| (0..t.len).any(|r| t.columns[*c].num(r).is_some())).collect();
    out.push(t.len as f64);
    let mut sums = vec![];
    for c in &nums {
        let v: Vec<f64> = (0..t.len).filter_map(|r| t.columns[*c].num(r)).collect();
        let sum: f64 = v.iter().sum();
        sums.push(sum);
        out.extend([sum, sum / v.len() as f64]);
        if t.len <= 5000 { out.extend(&v); }
        if t.len <= 24 { out.extend(v.windows(2).filter(|w| w[0] != 0.0).map(|w| w[1] / w[0] - 1.0)); }
        for g in (0..t.cols.len()).filter(|g| !nums.contains(g)) {
            let (keys, of) = t.columns[g].groups(&(0..t.len as u32).collect::<Vec<_>>());
            if keys.len() > 200 { continue; }
            let mut by = vec![(0.0, 0.0); keys.len()];
            for (r, k) in of.iter().enumerate() { if let (Some(b), Some(n)) = (by.get_mut(*k as usize), t.columns[*c].num(r)) { b.0 += n; b.1 += 1.0; } }
            out.push(keys.len() as f64);
            for b in &by { out.extend([b.0, b.0 / b.1, b.0 / sum]); }
            // From one to the next, as months follow each other, and the last against the first. Not each against each: among so many some number always fits.
            let change = |a: &(f64, f64), b: &(f64, f64)| (b.0 - a.0, if a.0 == 0.0 { f64::NAN } else { b.0 / a.0 - 1.0 });
            for (a, b) in by.windows(2).map(|w| (&w[0], &w[1])).chain(by.first().zip(by.last())) { let (d, r) = change(a, b); out.extend([d, r]); }
            let (mut hi, mut lo) = ((f64::MIN, 0.0), (f64::MAX, 0.0)); for b in &by { if b.0 > hi.0 { hi = *b; } if b.0 < lo.0 { lo = *b; } }
            let (d, r) = change(&lo, &hi); out.extend([d, r]);
        }
    }
    for a in &sums { for b in &sums { if *b != 0.0 && a != b { out.extend([a / b, 1.0 - a / b, a - b]); } } }
}
fn leaves(j: &Json, out: &mut Vec<f64>) {
    match j { Json::Num(n) => out.push(*n), Json::Arr(a) => a.iter().for_each(|v| leaves(v, out)), Json::Obj(o) => o.iter().for_each(|v| leaves(&v.1, out)), Json::Str(s) => out.extend(s.trim().parse::<f64>().ok()), _ => {} }
}

/// Numbers of a text that claim something: with %, money, thousands or decimals. (as written, value, half of its last digit)
fn claims(s: &str) -> Vec<(String, f64, f64)> {
    let c: Vec<char> = s.chars().collect();
    let gap = |x: char| matches!(x, ' ' | '\u{a0}' | '\u{202f}' | ',' | '.' | '’' | '\'');
    let money = |x: char| matches!(x, '€' | '$' | '£' | '¥' | '₹');
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() {
        if !c[i].is_ascii_digit() || i > 0 && (c[i - 1].is_alphanumeric() || matches!(c[i - 1], '-' | '/' | ':' | '.' | '#' | '_')) { i += 1; continue; }
        let from = i;
        while i < c.len() && (c[i].is_ascii_digit() || gap(c[i]) && c.get(i + 1).is_some_and(char::is_ascii_digit) && (!c[i].is_whitespace() || c[i + 1..].iter().take_while(|d| d.is_ascii_digit()).count() == 3)) { i += 1; }
        let raw: String = c[from..i].iter().collect();
        if c.get(i).is_some_and(|x| matches!(x, '-' | '/' | ':' | '–')) && c.get(i + 1).is_some_and(char::is_ascii_digit) { while i < c.len() && !c[i].is_whitespace() { i += 1; } continue; }
        // The last sign is that of decimals, unless three digits follow and nothing speaks against thousands.
        let last = raw.rfind([',', '.']);
        let (whole, part) = match last { Some(p) if raw.len() - p - 1 != 3 || raw[..p].contains(|x| x != raw.as_bytes()[p] as char && gap(x)) => (&raw[..p], &raw[p + 1..]), _ => (&raw[..], "") };
        let digits: String = whole.chars().filter(char::is_ascii_digit).collect();
        let Ok(v) = format!("{digits}.{part}0").parse::<f64>() else { continue };
        let mut j = i; while c.get(j).is_some_and(|x| matches!(x, ' ' | '\u{a0}' | '\u{202f}')) { j += 1; }
        let after: String = c[j..].iter().take(9).collect::<String>().to_lowercase();
        let percent = after.starts_with('%');
        let paid = from > 0 && money(c[from - 1]) || after.starts_with(money);
        let times = if after.starts_with("million") || c.get(i) == Some(&'M') || c.get(j) == Some(&'M') && !c.get(j + 1).is_some_and(|x| x.is_alphabetic()) { 1e6 } else if after.starts_with("thousand") || matches!(c.get(i), Some('k' | 'K')) { 1e3 } else if after.starts_with("billion") { 1e9 } else { 1.0 };
        if !(percent || paid || times > 1.0 || !part.is_empty() || digits.len() > 4 || whole.len() > digits.len()) { continue; }
        let half = 0.5 * 10f64.powi(-(part.len() as i32)) * times;
        let shown: String = c[if paid && from > 0 && money(c[from - 1]) { from - 1 } else { from }..if percent { j + 1 } else { i }].iter().collect();
        out.push(if percent { (shown, v / 100.0, half / 100.0) } else { (shown, v * times, half) });
    }
    out
}

impl Desk {
    /// Numbers that were typed into the script and that nothing in the data gives: (line, number, the words around it).
    pub fn typed(&self) -> Vec<(u32, String, String)> {
        let Some(src) = self.script.as_ref() else { return vec![] };
        let mut all = vec![];
        leaves(&self.sent(), &mut all);
        for t in self.ed.doc.data.tables.iter().filter(|t| t.len > 0) { known(t, &mut all); }
        // Without data there is nothing to hold them against.
        if all.len() < 6 { return vec![]; }
        let mut out: Vec<(u32, String, String)> = vec![];
        for n in self.ed.doc.nodes() {
            let Kind::Text(t) = &n.kind else { continue };
            for (shown, v, half) in claims(&t.text) {
                if !src.contains(&*shown) || out.iter().any(|o| o.1 == shown) { continue; }
                // A little more than rounding, for sums of rounded numbers.
                if all.iter().any(|k| (k.abs() - v).abs() <= half * 1.02 + v * 1e-9) { continue; }
                let line = self.lines.iter().find(|l| l.0 == n.id).map_or(0, |l| l.1);
                if self.ed.doc.data.tables.iter().any(|t| (0..t.cols.len()).any(|c| (0..t.len.min(5000)).any(|r| matches!(t.cell(r, c), Cell::Str(s) if s.contains(&*shown))))) { continue; }
                out.push((line, shown, t.text.chars().take(90).collect()));
            }
        }
        out
    }
    /// What the tables hold, a line for each column: enough to know what can be shown.
    pub fn profile(&self) -> String {
        use std::fmt::Write;
        let mut s = String::new();
        let l = self.ed.doc.data.lang();
        for t in self.ed.doc.data.tables.iter().filter(|t| t.name.chars().next() != Some('_')) {
            let _ = writeln!(s, "table {}: {} rows{}", t.name, t.len, if t.error.is_empty() { String::new() } else { format!(", ERROR {}", t.error) });
            for (i, c) in t.cols.iter().enumerate().take(40) {
                let v: Vec<f64> = (0..t.len).filter_map(|r| t.columns[i].num(r)).collect();
                let empty = (0..t.len).filter(|r| t.cell(*r, i).to_string().is_empty()).count();
                let _ = write!(s, "  {c}: ");
                if !v.is_empty() {
                    let (lo, hi, sum) = v.iter().fold((f64::MAX, f64::MIN, 0.0), |a, x| (a.0.min(*x), a.1.max(*x), a.2 + x));
                    let _ = write!(s, "{} to {}, sum {}, average {}", l.number(lo), l.number(hi), l.number(sum), l.number((sum / v.len() as f64 * 100.0).round() / 100.0));
                } else {
                    let all = t.columns[i].distinct();
                    let say = |c: &Cell| c.to_string().chars().take(24).collect::<String>();
                    if all.len() <= 8 { let _ = write!(s, "{}", all.iter().map(say).collect::<Vec<_>>().join(", ")); }
                    else { let mut a: Vec<String> = all.iter().map(say).collect(); a.sort(); let _ = write!(s, "{} different, {} … {}", a.len(), a[0], a[a.len() - 1]); }
                }
                let _ = writeln!(s, "{}", if empty > 0 { format!(", {empty} empty") } else { String::new() });
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // spec: help.typed
    #[test]
    fn numbers_as_people_write_them() {
        let of = |s: &str| claims(s).into_iter().map(|c| (c.0, (c.1 * 1e6).round() / 1e6)).collect::<Vec<_>>();
        for (s, want) in [
            ("grew by 12% to $412,000.", vec![("12%", 0.12), ("$412,000", 412000.0)]), ("€1 234 567,50 in all", vec![("€1 234 567,50", 1234567.5)]), ("3.5 of 5", vec![("3.5", 3.5)]), ("4.2 M", vec![("4.2", 4.2e6)]), ("12,5 %", vec![("12,5 %", 0.125)]),
            ("In 2026, 3 of 4 on 2026-12-24 at 10:30, page 12", vec![]), ("ISO-9001 and v1.2.3 and 5-7 days", vec![]), ("1.234.567", vec![("1.234.567", 1234567.0)]),
        ] { assert_eq!(of(s), want.into_iter().map(|w| (w.0.to_string(), w.1)).collect::<Vec<_>>(), "{s}"); }
    }
    // spec: help.typed
    #[test]
    fn only_what_the_data_does_not_give() {
        let mut d = Desk::default();
        assert!(d.write("data(\"s\", [[region,month,amount,cost\nNorth,1,100,60\nSouth,1,300,150\nNorth,2,150,80\nSouth,2,450,260]])\ntext(\"In all 1,000.0, South 75% of it, North 250.0. Up by 50% in February, a margin of 45%.\")\ntext(\"Grew by 12% to $412,000.\")\ntext(money(sum(s.amount), \"USD\") .. \" and \" .. fmt(33.3, 1))"));
        assert_eq!(d.typed().iter().map(|t| (t.0, &*t.1)).collect::<Vec<_>>(), [(7, "12%"), (7, "$412,000"), (8, "33.3")]);
        assert!(d.profile().contains("amount: 100 to 450, sum 1000, average 250") && d.profile().contains("region: North, South"), "{}", d.profile());
        assert!(d.write("text(\"Grew by 12%\")") && d.typed().is_empty());
    }
}
