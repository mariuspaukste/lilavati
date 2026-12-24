//! Prints what every language makes of the same values, one JSON per line, to
//! compare with the Unicode data that Node carries: see langs.mjs.
use lilavati_core::date::to_days;
use lilavati_core::json::Json;
use lilavati_core::lang::built_in;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    for l in built_in().iter() {
        let each = |f: &dyn Fn(i64) -> String, n: i64| (0..n).map(|i| Json::from(f(i))).collect::<Vec<_>>();
        let mut sorted = words.clone();
        sorted.sort_by(|a, b| l.order(a, b));
        let day = |m: i64| to_days(2026, m + 1, 24);
        println!("{}", Json::obj()
            .with("code", &*l.code)
            .with("alone", each(&|m| l.date(day(m), "MMMM"), 12))
            .with("long", each(&|m| l.date(day(m), "long"), 12))
            .with("short", each(&|m| l.date(day(m), "short"), 12))
            .with("month", each(&|m| l.date(day(m), "month"), 12))
            .with("abbr", each(&|m| l.date(day(m), "MMM"), 12))
            .with("days", each(&|d| l.date(to_days(2026, 12, 21 + d), "dddd"), 7))
            .with("ddd", each(&|d| l.date(to_days(2026, 12, 21 + d), "ddd"), 7))
            .with("number", l.number(1234567.891))
            .with("eur", l.money(-1234567.5, "EUR", None))
            .with("compact", each(&|i| l.short([25000.0, 1.2e6, 3.4e9][i as usize]), 3))
            .with("plural", &*l.plural)
            .with("sorted", sorted.into_iter().map(Json::from).collect::<Vec<_>>()));
    }
}
