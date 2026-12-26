//! How each language writes numbers, dates and the few words that Lilavati
//! adds itself. All of it is configuration: `languages.json` comes along, and
//! a document can change any part of it or add a language of its own.
use crate::data::rounded;
use crate::date::{from_days, weekday};
use crate::json::Json;
use std::cmp::Ordering;
use std::rc::Rc;

pub struct Lang {
    pub code: String,
    pub name: String,
    decimal: String,
    group: String,
    /// Numbers from here on are grouped. Smaller ones may be years.
    group_from: f64,
    /// Alone ("December 2026"), beside a day ("24 gruodžio"), and shortened.
    months: [Vec<String>; 3],
    days: [Vec<String>; 2],
    long: String,
    short: String,
    month: String,
    /// Put behind a number of thousands, millions or billions, or what is counted by, such as 10,000.
    big: Vec<(f64, String)>,
    /// How many digits stand between two signs beyond the first three: 2 in 12,34,567.
    group_rest: usize,
    /// Numerals of its own, from 0 to 9.
    digits: Vec<char>,
    /// Where the currency sign goes, such as "{-}{sign}{n}".
    money: String,
    currencies: Json,
    whole: Vec<String>,
    pub words: Words,
    /// Lua that says which form of a word goes with `n`, counted from 1.
    pub plural: String,
    /// Letters of their own in the alphabet, each after the one it follows.
    letters: Vec<(char, char, bool)>,
    /// Everything about the language, and only what the document says of it.
    pub all: Json,
    pub given: Json,
}
pub struct Words {
    pub all: String,
    pub total: String,
    pub none: String,
    pub more: String,
    pub goal: String,
    pub other: String,
    pub scan: String,
}
pub type Langs = Rc<[Rc<Lang>]>;

thread_local! {
    static BUILT_IN: Langs = {
        let j = Json::parse(include_str!("../languages.json")).expect("languages.json is valid");
        let mut out: Vec<Rc<Lang>> = vec![];
        for l in j.arr().expect("a list of languages") {
            let l = Lang::new(l, &out).expect("languages.json is right");
            out.push(Rc::new(l));
        }
        out.into()
    };
}
/// The languages that come along. The first one is used where nothing else is
/// said, and fills what others leave out.
pub fn built_in() -> Langs {
    BUILT_IN.with(Rc::clone)
}
/// By code, such as lt, lt-LT or lt_LT, or by its own name. Languages of the
/// document come first.
pub fn find(own: &[Rc<Lang>], code: &str) -> Option<Rc<Lang>> {
    let c = code.trim().replace('_', "-");
    let short = c.split('-').next()?;
    let short = if short.eq_ignore_ascii_case("no") { "nb" } else { short };
    let come = built_in();
    let all = || own.iter().chain(come.iter());
    all().find(|l| l.code.eq_ignore_ascii_case(&c))
        .or_else(|| all().find(|l| l.code.eq_ignore_ascii_case(short) || l.name.to_lowercase() == c.to_lowercase()))
        .cloned()
}

/// Whether a column or a key of this name holds words of a language: those with
/// rules of their own here, and others. `is`, `he` and `id` are words of tables
/// too, so they need their country, such as he-IL.
pub fn known(c: &str) -> bool {
    const MORE: &str = " ro da el ar bg hr sk sl hu tr ja zh ko th vi ka hy kk az sr bs mk sq ca eu gl ga cy mt fa ur hi bn ta te ms af sw nn no mn ne si km lo lb fo be ";
    let b = c.split(['-', '_']).next().unwrap_or(c);
    if !(2..=3).contains(&b.len()) || c.len() > 10 || !b.bytes().all(|b| b.is_ascii_alphabetic()) { return false }
    let low = b.to_lowercase();
    MORE.contains(&format!(" {low} ")) && c != "No" || matches!(&*low, "is" | "he" | "id") && c.len() > 3 || !matches!(&*low, "is" | "he" | "id") && find(&[], c).is_some_and(|l| l.code.split('-').next() == Some(&low))
}

/// Codes that are words as well, and name a language only where others do.
pub fn maybe(c: &str) -> bool { matches!(c, "he" | "id" | "is") }

/// A list, or one text with spaces between the items.
fn list(j: &Json) -> Vec<String> {
    match j {
        Json::Arr(a) => a.iter().filter_map(Json::str).map(String::from).collect(),
        j => j.str().unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(String::from).collect(),
    }
}
/// Parts of `b` replace those of `a`, also inside words and currencies.
fn over(a: &Json, b: &Json) -> Json {
    let (Json::Obj(a), Json::Obj(b)) = (a, b) else { return b.clone() };
    let mut out = a.clone();
    for (k, v) in b {
        match out.iter_mut().find(|(o, _)| o == k) {
            Some(o) => o.1 = over(&o.1, v),
            None => out.push((k.clone(), v.clone())),
        }
    }
    Json::Obj(out)
}

/// Accents off: the letter that this one is sorted with.
fn base(c: char) -> char {
    const FROM: [(&str, char); 22] = [
        ("àáâãäåāăą", 'a'), ("çćčĉċ", 'c'), ("ďđ", 'd'), ("èéêëēĕėęě", 'e'), ("ĝğġģ", 'g'), ("ìíîïīįıy", 'i'), ("ķ", 'k'), ("ĺļľł", 'l'), ("ñńņň", 'n'),
        ("òóôõöøōő", 'o'), ("ŕŗř", 'r'), ("śşšș", 's'), ("ţťț", 't'), ("ùúûüūůűų", 'u'), ("ýÿ", 'y'), ("źżž", 'z'), ("ß", 's'), ("æ", 'a'), ("œ", 'o'), ("ё", 'е'), ("ґ", 'г'), ("ії", 'и'),
    ];
    if c.is_ascii() || c < 'ß' {
        return c;
    }
    FROM.iter().find(|(s, _)| s.contains(c)).map_or(c, |f| f.1)
}

/// The parts of `b` that `a` doesn't have already.
fn beyond(a: &Json, b: &Json) -> Json {
    let Json::Obj(o) = b else { return b.clone() };
    Json::Obj(o.iter().filter(|(k, v)| k == "code" || k == "like" || a.get(k) != Some(v)).map(|(k, v)| (k.clone(), a.get(k).map_or_else(|| v.clone(), |a| beyond(a, v)))).collect())
}

impl Lang {
    /// From its configuration. What is missing comes from the language named by
    /// `like`, from the one with the same code, or from the first one.
    pub fn new(given: &Json, known: &[Rc<Lang>]) -> Result<Lang, String> {
        let code = given.get("code").and_then(Json::str).map(str::trim).filter(|c| !c.is_empty()).ok_or("a language needs a code, such as lt")?;
        if code.contains([' ', '.', '"']) {
            return Err(format!("the language code can't be \"{code}\""));
        }
        let named = |c: &str| known.iter().find(|l| l.code.eq_ignore_ascii_case(c));
        let base = match given.get("like").and_then(Json::str) {
            Some(l) => Some(named(l).ok_or_else(|| format!("there is no language \"{l}\" to be like"))?),
            None => named(code).or(known.first()),
        };
        let mut all = base.map_or_else(|| given.clone(), |b| over(&b.all, given));
        if given.get("name").is_none() && base.is_some_and(|b| !b.code.eq_ignore_ascii_case(code)) {
            all = over(&all, &Json::obj().with("name", code));
        }
        const TEXTS: [&str; 14] = ["digits", "code", "name", "decimal", "group", "long", "short", "month", "thousand", "million", "billion", "money", "plural", "like"];
        for (k, v) in if let Json::Obj(o) = given { &o[..] } else { &[] } {
            let right = match &**k {
                "group_from" => v.num().is_some(),
                "group_rest" => v.num().is_some_and(|n| (1.0..=9.0).contains(&n)),
                "units" => list(v).iter().all(|u| u.split_once(':').is_some_and(|u| u.0.parse::<f64>().is_ok_and(|b| b >= 10.0))),
                "words" | "currencies" => matches!(v, Json::Obj(o) if o.iter().all(|(_, v)| v.str().is_some())),
                "months" | "months_with_day" | "months_short" => list(v).len() == 12,
                "weekdays" | "weekdays_short" => list(v).len() == 7,
                "letters" | "whole" => matches!(v, Json::Str(_) | Json::Arr(_)),
                k if TEXTS.contains(&k) => v.str().is_some(),
                _ => return Err(format!("a language has no \"{k}\"")),
            };
            if !right {
                return Err(match &**k {
                    k if k.starts_with("months") => format!("{k} needs 12 names"),
                    k if k.starts_with("weekdays") => format!("{k} needs 7 names, from Monday"),
                    k => format!("{k} is not right"),
                });
            }
        }
        let t = |k: &str| all.get(k).and_then(Json::str).unwrap_or("").to_string();
        let l = |k: &str| all.get(k).map(list).unwrap_or_default();
        let word = |k: &str| all.get("words").and_then(|w| w.get(k)).and_then(Json::str).unwrap_or("").to_string();
        let months = l("months");
        Ok(Lang {
            code: code.into(),
            name: t("name"),
            decimal: t("decimal"),
            group: t("group"),
            group_from: all.get("group_from").and_then(Json::num).unwrap_or(10_000.0),
            months: [months.clone(), if all.get("months_with_day").is_some() { l("months_with_day") } else { months }, l("months_short")],
            days: [l("weekdays"), l("weekdays_short")],
            long: t("long"),
            short: t("short"),
            month: t("month"),
            big: {
                let own: Vec<(f64, String)> = l("units").iter().filter_map(|u| u.split_once(':').and_then(|(b, s)| Some((b.parse().ok()?, s.to_string())))).collect();
                if own.is_empty() { vec![(1e3, t("thousand")), (1e6, t("million")), (1e9, t("billion"))] } else { own }
            },
            group_rest: all.get("group_rest").and_then(Json::num).unwrap_or(3.0) as usize,
            digits: Some(t("digits").chars().collect::<Vec<_>>()).filter(|d| d.len() == 10).unwrap_or_default(),
            money: t("money"),
            currencies: all.get("currencies").cloned().unwrap_or(Json::obj()),
            whole: l("whole"),
            words: Words { all: word("all"), total: word("total"), none: word("none"), more: word("more"), goal: word("goal"), other: word("other"), scan: word("scan") },
            plural: t("plural"),
            letters: l("letters").iter().filter_map(|p| Some((p.chars().next()?, p.chars().last()?, p.contains('=')))).collect(),
            given: base.map_or_else(|| given.clone(), |b| beyond(&b.all, given)),
            all,
        })
    }
    /// Whether a number of this size is grouped, after rounding.
    pub fn groups(&self, n: f64) -> bool {
        n.abs() >= self.group_from - 0.005
    }

    fn weight(&self, c: char) -> (char, usize) {
        if let Some(at) = self.letters.iter().position(|l| l.1 == c) {
            let after = self.letters[at].0;
            // "i=y" sorts y among the i's.
            return (after, if self.letters[at].2 { 0 } else { 1 + self.letters[..at].iter().filter(|l| l.0 == after).count() });
        }
        if c == 'є' { ('е', 9) } else { (base(c), 0) }
    }
    /// Order of names in the alphabet. Numbers in them count as numbers, so
    /// "Week 2" comes before "Week 10".
    pub fn order(&self, a: &str, b: &str) -> Ordering {
        let (mut x, mut y) = (a, b);
        while let (Some(p), Some(q)) = (x.chars().next(), y.chars().next()) {
            if p.is_ascii_digit() && q.is_ascii_digit() {
                let cut = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
                let (m, n) = (cut(x), cut(y));
                let (u, v) = (x[..m].trim_start_matches('0'), y[..n].trim_start_matches('0'));
                let o = u.len().cmp(&v.len()).then_with(|| u.cmp(v));
                if o.is_ne() {
                    return o;
                }
                (x, y) = (&x[m..], &y[n..]);
                continue;
            }
            let low = |c: char| c.to_lowercase().next().unwrap_or(c);
            let o = self.weight(low(p)).cmp(&self.weight(low(q)));
            if o.is_ne() {
                return o;
            }
            (x, y) = (&x[p.len_utf8()..], &y[q.len_utf8()..]);
        }
        x.len().cmp(&y.len()).then_with(|| a.to_lowercase().cmp(&b.to_lowercase())).then_with(|| b.cmp(a))
    }
    /// In the numerals of the language.
    fn in_digits(&self, s: String) -> String {
        if self.digits.is_empty() { s } else { s.chars().map(|c| c.to_digit(10).map_or(c, |d| self.digits[d as usize])).collect() }
    }
    /// Up to two decimals. Four digits stay together, so years read as years.
    pub fn number(&self, n: f64) -> String {
        self.grouped(n, self.groups(n))
    }
    /// Like `number`, but the caller decides on grouping, to match a whole column.
    pub fn grouped(&self, n: f64, group: bool) -> String {
        let s = self.fixed(n, 2, group);
        if !self.decimal.is_empty() && s.contains(&self.decimal) { s.trim_end_matches(['0', self.digits.first().copied().unwrap_or('0')]).trim_end_matches(&self.decimal).to_string() } else { s }
    }
    /// With this many decimals.
    pub fn fixed(&self, n: f64, places: usize, group: bool) -> String {
        let s = format!("{:.*}", places, rounded(n, places).abs());
        let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
        let mut out = String::new();
        if n < 0.0 && s.bytes().any(|b| matches!(b, b'1'..=b'9' | b'i')) {
            out.push('-');
        }
        for (i, c) in int.chars().enumerate() {
            let left = int.len() - i;
            if i > 0 && group && (left == 3 || left > 3 && (left - 3) % self.group_rest == 0) {
                out.push_str(&self.group);
            }
            out.push(c);
        }
        if !frac.is_empty() {
            out.push_str(&self.decimal);
            out.push_str(frac);
        }
        self.in_digits(out)
    }
    /// "1.2M", for axes.
    pub fn short(&self, v: f64) -> String {
        let a = v.abs();
        let (by, unit) = self.big.iter().rev().find(|b| a >= b.0 && a >= 1e4).map_or((1.0, ""), |b| (b.0, &*b.1));
        self.number(v / by) + unit
    }
    pub fn money(&self, v: f64, currency: &str, places: Option<usize>) -> String {
        let code = currency.to_uppercase();
        let places = places.unwrap_or(if self.whole.contains(&code) { 0 } else { 2 });
        let sign = self.currencies.get(&code).and_then(Json::str).unwrap_or(currency);
        // Money is never a year, so four digits are grouped too.
        let n = self.fixed(v, places, v.abs() >= 999.995);
        // A code or a word for a currency stays behind the number.
        if sign.chars().all(|c| c.is_alphabetic() || c == '.') && self.money.starts_with("{-}") {
            return format!("{n}\u{a0}{sign}");
        }
        let (minus, n) = match n.strip_prefix('-') {
            Some(r) if self.money.contains("{-}") => ("-", r),
            _ => ("", &*n),
        };
        self.money.replace("{-}", minus).replace("{sign}", sign).replace("{n}", n)
    }

    /// Fills in YYYY, YY, MMMM, MMM, MM, M, DD, D, dddd and ddd. The words
    /// long, short and month stand for what is usual in the language.
    pub fn date(&self, days: i64, f: &str) -> String {
        let f = match f {
            "" | "long" => &*self.long,
            "short" => &*self.short,
            "month" => &*self.month,
            f => f,
        };
        let (y, m, d) = from_days(days);
        let nth = |s: &Vec<String>, n: usize| s.get(n).cloned().unwrap_or_default();
        let beside = f.contains('D') as usize;
        let mut out = String::new();
        let mut rest = f;
        while let Some(c) = rest.chars().next() {
            let run = rest.len() - rest.trim_start_matches(c).len();
            match (c, run) {
                ('Y', 4) => out += &format!("{y:04}"),
                ('Y', 2) => out += &format!("{:02}", y.rem_euclid(100)),
                ('M', 4) => out += &nth(&self.months[beside], m as usize - 1),
                ('M', 3) => out += &nth(&self.months[2], m as usize - 1),
                ('M', 2) => out += &format!("{m:02}"),
                ('M', 1) => out += &m.to_string(),
                ('D', 2) => out += &format!("{d:02}"),
                ('D', 1) => out += &d.to_string(),
                ('d', 4) => out += &nth(&self.days[0], weekday(days)),
                ('d', 3) => out += &nth(&self.days[1], weekday(days)),
                _ => out += &rest[..run],
            }
            rest = &rest[run..];
        }
        self.in_digits(out)
    }
}
