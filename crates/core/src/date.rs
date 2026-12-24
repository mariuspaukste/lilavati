//! Calendar dates as day numbers counted from 1 January 1970.

fn leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}
fn month_len(y: i64, m: i64) -> i64 {
    match m {
        2 => 28 + leap(y) as i64,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
/// Years start in March here, so the leap day comes last.
pub fn to_days(y: i64, m: i64, d: i64) -> i64 {
    let y = y - (m <= 2) as i64;
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}
pub fn from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}
/// 0 is Monday.
pub fn weekday(days: i64) -> usize {
    (days + 3).rem_euclid(7) as usize
}
/// Reads 2026-12-24, 2026-12 and 2026/12/24, with or without a time after it.
/// Orders such as 04/05/2026 mean different days in different places, so they
/// are refused.
pub fn parse(s: &str) -> Option<i64> {
    let s = s.trim().split(['T', ' ']).next()?;
    let mut p = s.split(['-', '/']);
    let y = p.next().filter(|y| y.len() == 4)?.parse().ok()?;
    let m: i64 = p.next()?.parse().ok()?;
    let d: i64 = match p.next() {
        Some(d) => d.parse().ok()?,
        None => 1,
    };
    ((1..=12).contains(&m) && (1..=month_len(y, m)).contains(&d) && p.next().is_none()).then(|| to_days(y, m, d))
}
pub fn iso(days: i64) -> String {
    let (y, m, d) = from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}
/// Same day some months later, or the last day of a shorter month.
pub fn add_months(days: i64, n: i64) -> i64 {
    let (y, m, d) = from_days(days);
    let k = y * 12 + m - 1 + n;
    let (y, m) = (k.div_euclid(12), k.rem_euclid(12) + 1);
    to_days(y, m, d.min(month_len(y, m)))
}
