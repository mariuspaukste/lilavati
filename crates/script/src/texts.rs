//! Texts chosen by data: a table with one whole sentence a row, columns that
//! say when it is used, and a column for each language. `texts` and `say` in a
//! script read it, people look through it by score, and translators get it as
//! CSV or XLIFF and give it back.
use lilavati_core::csv;
use lilavati_core::json::Json;
use lilavati_core::xml;
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
enum When {
    Any,
    /// From, to, and whether both ends are whole, so that 6.7 counts as 7.
    Within(f64, f64, bool),
    More(f64, bool),
    Less(f64, bool),
    Is(String),
    Not(Box<When>),
    Or(Vec<When>),
}
fn number(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").parse().ok().filter(|n: &f64| n.is_finite())
}
impl When {
    fn read(s: &str) -> When {
        let s = s.trim();
        if s.is_empty() || s == "*" {
            return When::Any;
        }
        if s.contains('|') {
            return When::Or(s.split('|').map(When::read).collect());
        }
        if let Some(r) = s.strip_prefix('!') {
            return When::Not(Box::new(When::read(r)));
        }
        for (sign, make) in [(">=", (|n| When::More(n, true)) as fn(f64) -> When), ("≥", |n| When::More(n, true)), ("<=", |n| When::Less(n, true)), ("≤", |n| When::Less(n, true)), (">", |n| When::More(n, false)), ("<", |n| When::Less(n, false))] {
            if let Some(n) = s.strip_prefix(sign).and_then(number) {
                return make(n);
            }
        }
        for sign in ["..", "–", "—", " to ", "-"] {
            // The first sign may be a minus.
            let from = s.char_indices().nth(1).map_or(s.len(), |c| c.0);
            if let Some(i) = s[from..].find(sign) {
                if let (Some(a), Some(b)) = (number(&s[..from + i]), number(&s[from + i + sign.len()..])) {
                    return When::Within(a.min(b), a.max(b), a.fract() == 0.0 && b.fract() == 0.0);
                }
            }
        }
        number(s).map_or_else(|| When::Is(s.to_lowercase()), |n| When::Within(n, n, n.fract() == 0.0))
    }
    fn fits(&self, v: Option<&str>) -> bool {
        let n = || v.and_then(number);
        match self {
            When::Any => true,
            When::Within(a, b, whole) => n().is_some_and(|n| { let n = if *whole { n.round() } else { n }; n >= *a && n <= *b }),
            When::More(a, with) => n().is_some_and(|n| n > *a || *with && n == *a),
            When::Less(a, with) => n().is_some_and(|n| n < *a || *with && n == *a),
            When::Is(s) => v.is_some_and(|v| v.trim().chars().flat_map(char::to_lowercase).eq(s.chars())),
            When::Not(w) => v.is_some() && !w.fits(v),
            When::Or(all) => all.iter().any(|w| w.fits(v)),
        }
    }
    /// How much it asks for. Something exact counts for more than a wide range.
    fn weight(&self) -> f64 {
        match self {
            When::Any => 0.0,
            When::Is(_) => 2.0,
            When::Within(a, b, _) => 1.0 + 1.0 / (1.0 + b - a),
            When::Or(all) => all.iter().map(When::weight).fold(2.0, f64::min) * 0.99,
            _ => 1.0,
        }
    }
    /// Where on a scale of numbers it begins or ends to fit.
    fn edges(&self, out: &mut Vec<f64>) {
        match self {
            When::Within(a, b, whole) => { let h = if *whole { 0.5 } else { 0.0 }; out.extend([a - h, b + h]); }
            When::More(a, _) | When::Less(a, _) => out.push(*a),
            When::Not(w) => w.edges(out),
            When::Or(all) => all.iter().for_each(|w| w.edges(out)),
            _ => {}
        }
    }
    fn words(&self, out: &mut Vec<String>) {
        match self { When::Is(s) => if !out.contains(s) { out.push(s.clone()) }, When::Not(w) => w.words(out), When::Or(all) => all.iter().for_each(|w| w.words(out)), _ => {} }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Role { Id, Note, When, Language }

/// Something in a translation that is worth a second look.
pub struct Doubt { pub row: usize, pub lang: usize, pub kind: &'static str, pub more: String }
impl Doubt {
    pub fn told(&self, t: &Texts, ids: &[String]) -> String {
        let (id, l, m) = (&ids[self.row], &t.cols[self.lang], &self.more);
        let first = t.of(Role::Language).next().map_or("", |i| &t.cols[i]);
        match self.kind {
            "names" => format!("{id}: {first} and {l} don't both have {m}"),
            "numbers" => format!("{id}: {first} and {l} have different numbers: {m}"),
            "ending" => format!("{id}: {l} doesn't end as {first} does"),
            "markup" => format!("{id}: bold words, links or tags of {first} and {l} differ"),
            "same" => format!("{id}: {l} is the same as {first}"),
            "length" => format!("{id}: {l} is much longer or shorter than usual, {m} of {first}"),
            _ => format!("{id}: the same words are said in another way elsewhere in {l}: {m}"),
        }
    }
}
/// Numbers without the marks that languages set differently, so that 1,000 is 1.000 and 1 000.
fn numbers(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut inside = 0;
    let c: Vec<char> = s.chars().collect();
    let mut now = String::new();
    for (i, &ch) in c.iter().enumerate() {
        match ch { '{' => inside += 1, '}' => inside -= 1, _ => {} }
        let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
        if inside == 0 && ch.is_ascii_digit() {
            now.push(ch);
        } else if now.is_empty() || !(matches!(ch, ',' | '.' | '\u{a0}' | '\u{202f}' | '\'' | '’') && digit(i + 1) || ch == ' ' && digit(i + 1) && digit(i + 2) && digit(i + 3) && !digit(i + 4)) {
            if !now.is_empty() { out.push(std::mem::take(&mut now)) }
        }
    }
    if !now.is_empty() { out.push(now) }
    out.sort();
    out
}
/// The sign that a sentence ends with, whichever script it is in.
fn ending(s: &str) -> Option<&'static str> {
    let c = s.trim_end_matches(['"', '”', '“', '»', '’', '\'', ')', '*', ' ']).chars().last()?;
    match c { '.' | '。' | '।' => Some("."), '!' | '！' => Some("!"), '?' | '？' | '؟' | ';' => Some("?"), ':' | '：' => Some(":"), _ => None }
}

pub struct Texts {
    pub cols: Vec<String>,
    roles: Vec<Role>,
    pub rows: Vec<Vec<String>>,
    when: Vec<Vec<When>>,
    sep: char,
    named: OnceCell<Vec<String>>,
}

/// Names in { } that a text wants filled.
fn holes(s: &str) -> Vec<&str> {
    s.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0).filter(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')).collect()
}

impl Texts {
    pub fn read(src: &str) -> Result<Texts, String> {
        Texts::with(src, &Json::Null)
    }
    /// `bands` has names for stretches of a scale: { score: { low: "1-3", high: "8-10" } }.
    pub fn with(src: &str, bands: &Json) -> Result<Texts, String> {
        let (sep, rows) = csv::raw(src);
        let mut rows = rows.into_iter().filter(|r| r.iter().any(|c| !c.trim().is_empty()));
        let cols: Vec<String> = rows.next().ok_or("texts need a heading, such as part,score,en,lt")?.iter().map(|c| c.trim().to_string()).collect();
        let known = lilavati_core::lang::known;
        let mut roles: Vec<Role> = cols.iter().map(|c| match &*c.to_lowercase() { "id" | "key" => Role::Id, "note" | "notes" | "comment" => Role::Note, _ if known(c) => Role::Language, _ => Role::When }).collect();
        // Behind a language, he, id and is are languages too.
        if let Some(first) = roles.iter().position(|r| *r == Role::Language) {
            for i in first + 1..cols.len() { if lilavati_core::lang::maybe(&cols[i]) { roles[i] = Role::Language; } }
        }
        if !roles.contains(&Role::Language) {
            return Err(format!("texts need a column for a language, such as en or lt. There are {}", cols.join(", ")));
        }
        for (i, c) in cols.iter().enumerate() {
            if c.is_empty() || cols[..i].contains(c) {
                return Err(if c.is_empty() { format!("column {} of the texts has no name", i + 1) } else { format!("two columns of the texts are called {c}") });
            }
        }
        let rows: Vec<Vec<String>> = rows.map(|mut r| { r.resize(cols.len(), String::new()); r }).collect();
        // An id that comes up again names no row. Then it is what the text is about, such as a skill.
        if let Some(c) = roles.iter().position(|r| *r == Role::Id) {
            let mut met = HashSet::new();
            if rows.iter().map(|r| r[c].trim()).filter(|s| !s.is_empty()).any(|s| !met.insert(s)) { roles[c] = Role::When; }
        }
        // Each condition is read once: a library has many rows and few of these.
        let named: Vec<Vec<(String, String)>> = cols.iter().map(|c| match bands.get(c) { Some(Json::Obj(o)) => o.iter().map(|(k, v)| (k.to_lowercase(), v.str().map_or_else(|| v.to_string(), String::from))).collect(), _ => vec![] }).collect();
        if let Json::Obj(o) = bands {
            if let Some((k, _)) = o.iter().find(|(k, _)| !cols.contains(k)) { return Err(format!("bands are for a column {k}, and there is none")); }
        }
        let read = |c: &str, n: &[(String, String)]| {
            if n.is_empty() || c.trim().is_empty() { return When::read(c); }
            let one = |c: &str| { let c = c.trim(); let (no, w) = c.strip_prefix('!').map_or((false, c), |w| (true, w.trim())); let w = When::read(n.iter().find(|b| b.0 == w.to_lowercase()).map_or(w, |b| &b.1)); if no { When::Not(Box::new(w)) } else { w } };
            if c.contains('|') { When::Or(c.split('|').map(one).collect()) } else { one(c) }
        };
        let when = rows.iter().map(|r| r.iter().zip(&roles).zip(&named).map(|((c, k), n)| if *k == Role::When { read(c, n) } else { When::Any }).collect()).collect();
        Ok(Texts { cols, roles, rows, when, sep, named: OnceCell::new() })
    }
    fn of(&self, role: Role) -> impl Iterator<Item = usize> + '_ {
        self.roles.iter().enumerate().filter(move |r| *r.1 == role).map(|r| r.0)
    }
    pub fn languages(&self) -> Vec<&str> {
        self.of(Role::Language).map(|i| &*self.cols[i]).collect()
    }
    fn language(&self, code: &str) -> Option<usize> {
        let base = |c: &str| { let b = c.split(['-', '_']).next().unwrap_or(c).to_lowercase(); if b == "no" { "nb".into() } else { b } };
        self.of(Role::Language).find(|i| self.cols[*i].eq_ignore_ascii_case(code)).or_else(|| self.of(Role::Language).find(|i| base(&self.cols[*i]) == base(code)))
    }
    /// A name for each row that stays while others come and go: its id, or
    /// when it is used and which one of those it is.
    pub fn ids(&self) -> Vec<String> {
        let own = self.of(Role::Id).next();
        let mut met: HashMap<String, usize> = HashMap::new();
        self.rows.iter().map(|r| {
            if let Some(id) = own.map(|i| r[i].trim()).filter(|s| !s.is_empty()) {
                return id.to_string();
            }
            let base = self.of(Role::When).map(|i| r[i].trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("/");
            let k = met.entry(base.clone()).or_default();
            *k += 1;
            format!("{base}#{k}")
        }).collect()
    }
    /// The same, worked out once, for those who only read.
    pub fn named(&self) -> &[String] {
        self.named.get_or_init(|| self.ids())
    }
    /// The rows that fit these facts, the most exact ones first.
    pub fn find(&self, facts: &dyn Fn(&str) -> Option<String>) -> Vec<(usize, f64)> {
        let v: Vec<Option<String>> = self.cols.iter().zip(&self.roles).map(|(c, r)| if *r == Role::When { facts(c) } else { None }).collect();
        let mut out: Vec<(usize, f64)> = self.when.iter().enumerate().filter(|(_, w)| w.iter().zip(&v).all(|(w, v)| w.fits(v.as_deref()))).map(|(i, w)| (i, w.iter().map(When::weight).sum())).collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        out
    }
    /// The same for a reader of one language. A row that isn't filled in for
    /// it is passed over if another one is, so that a language may have texts
    /// that only it needs, such as one for women. Also gives the rows that
    /// should have been said and lack a translation.
    pub fn told(&self, lang: &str, facts: &dyn Fn(&str) -> Option<String>) -> (Vec<(usize, f64)>, Vec<usize>) {
        let mut all = self.find(facts);
        let (Some(l), Some(a)) = (self.language(lang), self.of(Role::Language).next()) else { return (all, vec![]) };
        let has = |r: usize, l: usize| !self.rows[r][l].trim().is_empty();
        let Some(best) = all.iter().find(|f| has(f.0, l)).map(|f| f.1) else { return (all, vec![]) };
        let lost = all.iter().take_while(|f| f.1 >= best).filter(|f| !has(f.0, l) && has(f.0, a)).map(|f| f.0).collect();
        all.retain(|f| has(f.0, l));
        (all, lost)
    }
    /// A row that says nothing in this language on purpose: the originals
    /// don't have it either, and a more general one is there.
    fn spared(&self, row: usize, l: usize) -> bool {
        let a = self.of(Role::Language).next().unwrap_or(l);
        self.rows[row][a].trim().is_empty() && self.rows.iter().enumerate().any(|(o, r)| o != row && !r[l].trim().is_empty() && self.when[o].iter().zip(&self.when[row]).all(|(g, w)| *g == When::Any || g == w))
    }
    /// The words of a row in a language, or in the first one that has them.
    pub fn text(&self, row: usize, lang: &str) -> (&str, bool) {
        let r = &self.rows[row];
        match self.language(lang).map(|i| r[i].trim()).filter(|s| !s.is_empty()) {
            Some(s) => (s, true),
            None => (self.of(Role::Language).map(|i| r[i].trim()).find(|s| !s.is_empty()).unwrap_or(""), false),
        }
    }
    pub fn csv(&self) -> String {
        let cell = |s: &str| if s.contains([self.sep, '"', '\n', '\r']) || s.starts_with(' ') || s.ends_with(' ') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.into() };
        let line = |r: &[String]| r.iter().map(|c| cell(c)).collect::<Vec<_>>().join(&self.sep.to_string()) + "\n";
        line(&self.cols) + &self.rows.iter().map(|r| line(r)).collect::<String>()
    }

    /// What someone who looks after the texts wants to know: how they fall
    /// into bands, where nothing is said, and what isn't translated.
    pub fn report(&self) -> Json {
        let ids = self.ids();
        let conds: Vec<usize> = self.of(Role::When).collect();
        // A column of numbers is a scale, others are words to choose from.
        let mut scales: Vec<(usize, Vec<f64>)> = vec![];
        let mut choices: Vec<(usize, Vec<String>)> = vec![];
        for &c in &conds {
            let (mut e, mut w) = (vec![], vec![]);
            self.when.iter().for_each(|r| { r[c].edges(&mut e); r[c].words(&mut w); });
            if !e.is_empty() && w.is_empty() {
                e.sort_by(f64::total_cmp);
                e.dedup();
                scales.push((c, e));
            } else if !w.is_empty() {
                // As they are written, in the order in which they come.
                let shown: Vec<String> = w.iter().map(|w| self.rows.iter().flat_map(|r| r[c].split('|')).map(|s| s.trim().trim_start_matches('!')).find(|s| s.to_lowercase() == *w).unwrap_or(w).to_string()).collect();
                choices.push((c, shown));
            }
        }
        // Along each scale, for each choice that anything is said about: where nothing fits.
        let mut empty = vec![];
        let mut kinds: Vec<Vec<String>> = vec![];
        let mut met = HashSet::new();
        for r in &self.rows {
            let k: Vec<String> = choices.iter().map(|(c, _)| r[*c].split('|').next().unwrap_or("").trim().to_string()).collect();
            if met.insert(k.clone()) {
                kinds.push(k);
            }
        }
        let mut many = 0.0f64;
        // Rows with the same choices are asked once, or thousands of texts take seconds.
        let mut alike: Vec<Vec<usize>> = vec![];
        let mut place: HashMap<Vec<&str>, usize> = HashMap::new();
        for (i, r) in self.rows.iter().enumerate() {
            let at = *place.entry(choices.iter().map(|(c, _)| r[*c].trim()).collect()).or_insert_with(|| { alike.push(vec![]); alike.len() - 1 });
            alike[at].push(i);
        }
        for k in &kinds {
            let here: Vec<usize> = alike.iter().filter(|g| choices.iter().zip(k).all(|((c, _), v)| self.when[g[0]][*c].fits((!v.is_empty()).then_some(&**v)))).flatten().copied().collect();
            for (c, edges) in &scales {
                let mut said = HashSet::new();
                for w in edges.windows(2) {
                    let mid = (w[0] + w[1]) / 2.0;
                    let mid = mid.to_string();
                    let all: Vec<usize> = here.iter().copied().filter(|i| scales.iter().all(|(x, _)| self.when[*i][*x].fits((x == c).then_some(&*mid)))).collect();
                    if all.is_empty() {
                        let half = |v: f64| if v.fract().abs() == 0.5 { v } else { f64::NAN };
                        let (a, b) = (if half(w[0]).is_nan() { w[0] } else { w[0] + 0.5 }, if half(w[1]).is_nan() { w[1] } else { w[1] - 0.5 });
                        let place: Vec<String> = choices.iter().zip(k).filter(|x| !x.1.is_empty()).map(|(x, v)| format!("{} {v}", self.cols[x.0])).chain([format!("{} {}", self.cols[*c], if a == b { a.to_string() } else { format!("{a}-{b}") })]).collect();
                        empty.push(Json::from(place.join(", ")));
                    } else {
                        said.insert(all);
                    }
                }
                many += (said.len().max(1) as f64).log10();
            }
        }
        let missing = |l: usize| (0..self.rows.len()).filter(|r| self.rows[*r][l].trim().is_empty() && !self.spared(*r, l)).map(|r| Json::from(&*ids[r])).collect::<Vec<_>>();
        let first = self.of(Role::Language).next().unwrap_or(0);
        let langs: Vec<Json> = self.of(Role::Language).map(|l| {
            let words = self.rows.iter().map(|r| r[l].split_whitespace().count()).sum::<usize>();
            Json::obj().with("code", &*self.cols[l]).with("missing", missing(l)).with("words", words).with("length", (self.usual(first, l) * 100.0).round() as f64)
        }).collect();
        let doubts = self.doubts();
        let odd: Vec<Json> = doubts.iter().filter(|d| d.kind == "names").map(|d| Json::from(d.told(self, &ids))).collect();
        let doubts: Vec<Json> = doubts.iter().map(|d| Json::obj().with("row", d.row).with("lang", &*self.cols[d.lang]).with("kind", d.kind).with("more", &*d.more)).collect();
        let list = |v: &[String]| v.iter().map(|s| Json::from(&**s)).collect::<Vec<_>>();
        Json::obj()
            .with("cols", list(&self.cols))
            .with("when", conds.iter().map(|c| Json::from(&*self.cols[*c])).collect::<Vec<_>>())
            .with("languages", langs)
            .with("scales", scales.iter().map(|(c, e)| Json::obj().with("name", &*self.cols[*c]).with("edges", e.iter().map(|e| Json::from(*e)).collect::<Vec<_>>())).collect::<Vec<_>>())
            .with("choices", choices.iter().map(|(c, v)| Json::obj().with("name", &*self.cols[*c]).with("values", list(v))).collect::<Vec<_>>())
            .with("rows", self.rows.iter().zip(&ids).map(|(r, id)| Json::obj().with("id", &**id).with("cells", list(r))).collect::<Vec<_>>())
            .with("empty", empty)
            .with("odd", odd)
            .with("doubts", doubts)
            // Powers of ten: how many different reports can come of it.
            .with("reports", many)
    }

    /// How long a language usually gets, against the originals: 1.2 is a fifth longer.
    fn usual(&self, from: usize, to: usize) -> f64 {
        let mut all: Vec<f64> = self.rows.iter().filter_map(|r| { let (a, b) = (r[from].trim().chars().count(), r[to].trim().chars().count()); (a >= 20 && b > 0).then(|| b as f64 / a as f64) }).collect();
        all.sort_by(f64::total_cmp);
        all.get(all.len() / 2).copied().unwrap_or(1.0)
    }
    /// What a second reader would ask about the translations. The first
    /// language is the original. Each of these is a question and no verdict.
    pub fn doubts(&self) -> Vec<Doubt> {
        let langs: Vec<usize> = self.of(Role::Language).collect();
        let Some((&a, others)) = langs.split_first() else { return vec![] };
        let mut out = vec![];
        for &l in others {
            let usual = self.usual(a, l);
            let mut same: HashMap<&str, usize> = HashMap::new();
            for (row, r) in self.rows.iter().enumerate() {
                let (was, is) = (r[a].trim(), r[l].trim());
                if was.is_empty() || is.is_empty() {
                    continue;
                }
                let mut ask = |kind: &'static str, more: String| out.push(Doubt { row, lang: l, kind, more });
                let (x, y): (HashSet<&str>, HashSet<&str>) = (holes(was).into_iter().collect(), holes(is).into_iter().collect());
                if x != y {
                    let mut n: Vec<&str> = x.symmetric_difference(&y).copied().collect();
                    n.sort();
                    ask("names", format!("{{{}}}", n.join("}, {")));
                }
                let (x, y) = (numbers(was), numbers(is));
                if x != y {
                    let mut n: Vec<String> = x.iter().filter(|n| !y.contains(n)).chain(y.iter().filter(|n| !x.contains(n))).cloned().collect();
                    n.dedup();
                    if !n.is_empty() { ask("numbers", n.join(", ")) }
                }
                if ending(was) != ending(is) {
                    ask("ending", ending(was).map_or(String::new(), String::from));
                }
                let marks = |s: &str| (s.matches("**").count(), s.matches("](").count(), s.matches('<').count());
                if marks(was) != marks(is) {
                    ask("markup", String::new());
                }
                if was == is && was.split_whitespace().filter(|w| !w.starts_with('{')).count() > 3 {
                    ask("same", String::new());
                }
                let (n, m) = (was.chars().count() as f64, is.chars().count() as f64);
                if n >= 30.0 && self.rows.len() >= 5 && !(0.5..=1.8).contains(&(m / n / usual)) {
                    ask("length", format!("{:.0} %", m / n * 100.0));
                }
                // The same words said in two ways, unless a condition may be the reason.
                match same.get(was) {
                    Some(&o) if self.rows[o][l].trim() != is => ask("twice", self.rows[o][l].trim().to_string()),
                    Some(_) => {}
                    None => { same.insert(was, row); }
                }
            }
        }
        out
    }
    /// What still has to be done for a language, as a small CSV that comes
    /// back through `take`: the id, when it is said, and the original.
    pub fn todo(&self, to: &str) -> Result<String, String> {
        let a = self.of(Role::Language).next().ok_or("there is no language")?;
        let l = self.language(to);
        if l == Some(a) {
            return Err(format!("{to} is the language of the originals"));
        }
        let ids = self.ids();
        let cell = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        let mut out = format!("id,note,original,{to}\n");
        for (r, id) in self.rows.iter().zip(&ids).filter(|(r, _)| !r[a].trim().is_empty() && l.is_none_or(|l| r[l].trim().is_empty())) {
            let about = self.of(Role::Note).map(|c| r[c].trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("; ");
            out += &format!("{},{},{},\n", cell(id), cell(&about), cell(r[a].trim()));
        }
        Ok(out)
    }

    /// For programs that translators use. Names in { } can't be changed there by accident.
    pub fn xliff(&self, name: &str, from: &str, to: &str) -> Result<String, String> {
        let a = self.language(from).ok_or_else(|| format!("there is no column {from}"))?;
        let b = self.language(to);
        let mark = |s: &str| {
            let (mut out, mut rest, mut n) = (String::new(), s, 0);
            for h in holes(s) {
                let h = format!("{{{h}}}");
                let i = rest.find(&h).unwrap_or(0);
                n += 1;
                out += &format!("{}<ph id=\"{n}\">{}</ph>", xml::escape(&rest[..i]), xml::escape(&h));
                rest = &rest[i + h.len()..];
            }
            out + &xml::escape(rest)
        };
        let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff version=\"1.2\" xmlns=\"urn:oasis:names:tc:xliff:document:1.2\">\n<file original=\"{}\" source-language=\"{}\" target-language=\"{}\" datatype=\"plaintext\"><body>\n", xml::escape(name), xml::escape(&self.cols[a]), xml::escape(to));
        for (r, id) in self.rows.iter().zip(self.ids()) {
            if r[a].trim().is_empty() {
                continue;
            }
            let about: Vec<String> = self.of(Role::When).filter(|c| !r[*c].trim().is_empty()).map(|c| format!("{}: {}", self.cols[c], r[c].trim())).chain(self.of(Role::Note).map(|c| r[c].trim().to_string()).filter(|s| !s.is_empty())).collect();
            let old = b.map(|b| r[b].trim()).filter(|s| !s.is_empty());
            out += &format!("<trans-unit id=\"{}\" xml:space=\"preserve\"><source>{}</source>{}<note>{}</note></trans-unit>\n", xml::escape(&id), mark(r[a].trim()), old.map_or(String::new(), |s| format!("<target>{}</target>", mark(s))), xml::escape(&about.join("; ")));
        }
        Ok(out + "</body></file>\n</xliff>\n")
    }

    /// Take translations back, from XLIFF 1.2 or 2, or from CSV with the same
    /// ids. Gives what happened: how many changed, and what to look at.
    pub fn take(&mut self, src: &str) -> Result<Json, String> {
        let ids = self.ids();
        let mut notes: Vec<String> = vec![];
        let mut changed = 0;
        let set = |s: &mut Texts, id: &str, lang: &str, text: &str, source: Option<(&str, &str)>, notes: &mut Vec<String>| -> usize {
            let Some(r) = ids.iter().position(|i| i == id) else { notes.push(format!("{id}: there is no such text any more")); return 0 };
            let has = s.language(lang);
            let l = match has {
                Some(l) => l,
                None => { s.cols.push(lang.into()); s.roles.push(Role::Language); s.rows.iter_mut().for_each(|r| r.push(String::new())); s.when.iter_mut().for_each(|w| w.push(When::Any)); s.cols.len() - 1 }
            };
            if let Some((from, was)) = source {
                if let Some(now) = s.language(from).map(|f| s.rows[r][f].trim().to_string()).filter(|n| n != was.trim()) {
                    notes.push(format!("{id}: the text was changed after it went out. It says now: {now}"));
                }
                let (a, b): (HashSet<_>, HashSet<_>) = (holes(was).into_iter().collect(), holes(text).into_iter().collect());
                if let Some(h) = a.symmetric_difference(&b).next() {
                    notes.push(format!("{id}: {{{h}}} is in only one of the two languages"));
                }
            }
            let new = s.rows[r][l].trim() != text.trim();
            if new { s.rows[r][l] = text.trim().into(); }
            new as usize
        };
        if src.trim_start_matches('\u{feff}').trim_start().starts_with('<') {
            let root = xml::parse(src)?;
            let (mut one, mut two) = (vec![], vec![]);
            root.all("trans-unit", &mut one);
            root.all("unit", &mut two);
            let ask = |k: &str| { let mut f = vec![]; root.all("file", &mut f); root.get(k).map(String::from).or_else(|| f.first().and_then(|f| f.get(k)).map(String::from)) };
            let to = ask("target-language").or(ask("trgLang")).ok_or("the XLIFF doesn't say into which language it was translated")?;
            let from = ask("source-language").or(ask("srcLang")).unwrap_or_default();
            if one.is_empty() && two.is_empty() {
                return Err("there is nothing translated in it".into());
            }
            for u in one.iter().chain(&two) {
                let id = u.get("id").unwrap_or("");
                let part = |n: &str| { let mut p = vec![]; u.all(n, &mut p); p.iter().map(|t| t.text()).collect::<String>() };
                let t = part("target");
                if !t.trim().is_empty() {
                    changed += set(self, id, &to, &t, Some((&from, &part("source"))), &mut notes);
                }
            }
        } else {
            let other = Texts::read(src)?;
            let langs: Vec<usize> = other.of(Role::Language).collect();
            for (r, id) in other.rows.iter().zip(other.ids()) {
                if !ids.contains(&id) {
                    // A row of its own, if it says when it is used.
                    let mut new = vec![String::new(); self.cols.len()];
                    for (c, v) in other.cols.iter().zip(r) {
                        if let Some(i) = self.cols.iter().position(|x| x == c) { new[i] = v.clone(); }
                    }
                    self.when.push(new.iter().zip(&self.roles).map(|(c, k)| if *k == Role::When { When::read(c) } else { When::Any }).collect());
                    self.rows.push(new);
                    changed += 1;
                    continue;
                }
                for l in &langs {
                    if !r[*l].trim().is_empty() {
                        changed += set(self, &id, &other.cols[*l].clone(), &r[*l], None, &mut notes);
                    }
                }
            }
        }
        Ok(Json::obj().with("changed", changed as f64).with("notes", notes.into_iter().map(Json::from).collect::<Vec<_>>()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = "driver,part,score,gender,en,lt\nGoals,line,9-10,,\"Wants a hard goal, {name} does.\",\"{name} nori sunkaus tikslo.\"\nGoals,line,1-3,,Goals weigh on {name}.,\nGoals,tip,>=7,,Agree on one goal.,Sutarkite dėl vieno tikslo.\nGoals,tip,>=7,,Look at it together.,\n,line,,,Nothing much to say.,\nGoals,line,9-10,f,She wants a hard goal.,Ji nori sunkaus tikslo.\n";
    fn say(t: &Texts, f: &[(&str, &str)]) -> Vec<usize> {
        t.find(&|k| f.iter().find(|x| x.0 == k).map(|x| x.1.to_string())).into_iter().map(|r| r.0).collect()
    }
    // spec: texts.exact
    #[test]
    fn the_most_exact_comes_first() {
        let t = Texts::read(T).unwrap();
        assert_eq!(t.languages(), ["en", "lt"]);
        assert_eq!(say(&t, &[("driver", "goals"), ("part", "line"), ("score", "9")]), [0, 4]);
        assert_eq!(say(&t, &[("driver", "Goals"), ("part", "line"), ("score", "8.6"), ("gender", "f")]), [5, 0, 4]);
        assert_eq!(say(&t, &[("driver", "Goals"), ("part", "line"), ("score", "5")]), [4]);
        assert_eq!(say(&t, &[("driver", "Goals"), ("part", "tip"), ("score", "7")]), [2, 3]);
    }
    #[test]
    fn an_id_that_repeats_is_a_condition() {
        let t = Texts::read("id,part,en\ncalm,name,Calm\ncalm,tip,Breathe.\nplan,name,Planning\n").unwrap();
        assert_eq!(say(&t, &[("id", "plan"), ("part", "name")]), [2]);
        assert_eq!(Texts::read("id,part,en\na,name,Calm\nb,name,Planning\n").unwrap().ids(), ["a", "b"]);
    }
    #[test]
    fn he_is_a_language_beside_others() {
        let t = Texts::read("id,is,en,he,id-ID\na,near,One,אחד,Satu\n").unwrap();
        assert_eq!(t.languages(), ["en", "he", "id-ID"]);
        assert_eq!(Texts::read("he,score,en\nx,1,One\n").unwrap().languages(), ["en"]);
    }
    // spec: texts.exact
    #[test]
    fn conditions() {
        for (w, yes, no) in [("7-10", "7", "6"), ("-3--1", "-2", "0"), ("7..10", "10.4", "10.6"), ("1.5-2", "1.5", "2.1"), ("<4", "3.9", "4"), ("≤4", "4", "4.1"), ("a|B", "b", "c"), ("!x", "y", "x"), ("5", "5", "6"), ("1-2|9", "9", "5")] {
            let w = When::read(w);
            assert!(w.fits(Some(yes)) && !w.fits(Some(no)), "{w:?}");
        }
        assert!(When::read("").fits(None) && !When::read("3").fits(None));
    }
    // spec: texts.translator
    #[test]
    fn there_and_back_through_a_translator() {
        let mut t = Texts::read(T).unwrap();
        let x = t.xliff("drivers", "en", "lt").unwrap();
        assert!(x.contains("<ph id=\"1\">{name}</ph>") && x.contains("score: 9-10"));
        let done = x.replace("<source>Look at it together.</source>", "<source>Look at it together.</source><target>Pažiūrėkite kartu.</target>").replace("<source>Goals weigh on <ph id=\"1\">{name}</ph>.</source>", "<source>Goals weigh on <ph id=\"1\">{name}</ph>.</source><target>Tikslai slegia.</target>");
        let r = t.take(&done).unwrap();
        assert_eq!(r.get("changed").and_then(Json::num), Some(2.0));
        assert!(r.get("notes").unwrap().to_string().contains("{name}"));
        assert_eq!(t.text(3, "lt"), ("Pažiūrėkite kartu.", true));
        // A new language, as CSV.
        let r = t.take("id,de\nGoals/tip/>=7#1,Ein Ziel vereinbaren.\nnew,Neu\n").unwrap();
        assert_eq!((r.get("changed").and_then(Json::num), t.languages().len()), (Some(2.0), 3));
        let again = Texts::read(&t.csv()).unwrap();
        assert_eq!((again.rows.clone(), again.csv()), (t.rows.clone(), t.csv()));
    }
    // spec: texts.left
    #[test]
    fn a_second_look() {
        let t = Texts::read("id,en,lt\na,\"{name} has 1,000 points.\",\"{name} turi 1.000 taškų.\"\nb,Ask 3 people.,Paklauskite 4 žmonių.\nc,Is it so?,Taip.\nd,**Now** or later.,Dabar arba vėliau.\ne,This is still in English.,This is still in English.\nf,Ask 3 people.,Paklausk 3 žmonių.\ng,{name} sees it.,Mato.\nh,Of course it is a sentence of a usual length.,Žinoma.\ni,Of course it is a sentence of a usual length too.,\"Žinoma, tai sakinys, kurio ilgis įprastas.\"\nj,In 2026 it is a sentence of a usual length too.,\"Tai 2026 sakinys, kurio ilgis yra įprastas.\"\n").unwrap();
        let got: Vec<(usize, &str, String)> = t.doubts().into_iter().map(|d| (d.row, d.kind, d.more)).collect();
        let want = [(1, "numbers", "3, 4"), (2, "ending", "?"), (3, "markup", ""), (4, "same", ""), (5, "twice", "Paklauskite 4 žmonių."), (6, "names", "{name}"), (7, "length", "16 %")];
        assert_eq!(got.iter().map(|g| (g.0, g.1, &*g.2)).collect::<Vec<_>>(), want);
    }
    // spec: texts.left
    #[test]
    fn only_what_is_left_to_do() {
        let mut t = Texts::read(T).unwrap();
        let out = t.todo("lt").unwrap();
        assert_eq!(out.lines().count(), 4);
        let back = out.replace("\"Look at it together.\",", "\"Look at it together.\",Pažiūrėkite kartu.");
        assert_eq!(t.take(&back).unwrap().get("changed").and_then(Json::num), Some(1.0));
        assert_eq!((t.languages(), t.text(3, "lt")), (vec!["en", "lt"], ("Pažiūrėkite kartu.", true)));
        assert_eq!(t.todo("de").unwrap().lines().count(), 7);
    }
    // spec: texts.left
    #[test]
    fn what_is_missing() {
        let j = Texts::read(T).unwrap().report();
        assert_eq!(j.get("languages").unwrap().arr().unwrap()[1].get("missing").unwrap().arr().unwrap().len(), 3);
        let j = Texts::read("driver,score,en\nA,1-3,low\nA,7-10,high\nB,1-10,any\n").unwrap().report();
        assert_eq!(j.get("empty").unwrap().to_string(), r#"["driver A, score 4-6"]"#);
        assert!(Texts::read("a,b\n1,2\n").is_err() && Texts::read("").is_err());
    }
}
