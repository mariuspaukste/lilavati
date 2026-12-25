//! Texts chosen by data: a table with one whole sentence a row, columns that
//! say when it is used, and a column for each language. `texts` and `say` in a
//! script read it, people look through it by score, and translators get it as
//! CSV or XLIFF and give it back.
use lilavati_core::csv;
use lilavati_core::json::Json;
use lilavati_core::xml;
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
            When::Is(s) => v.is_some_and(|v| v.trim().to_lowercase() == *s),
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

pub struct Texts {
    pub cols: Vec<String>,
    roles: Vec<Role>,
    pub rows: Vec<Vec<String>>,
    when: Vec<Vec<When>>,
    sep: char,
}

/// Names in { } that a text wants filled.
fn holes(s: &str) -> Vec<&str> {
    s.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0).filter(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')).collect()
}

impl Texts {
    pub fn read(src: &str) -> Result<Texts, String> {
        let (sep, rows) = csv::raw(src);
        let mut rows = rows.into_iter().filter(|r| r.iter().any(|c| !c.trim().is_empty()));
        let cols: Vec<String> = rows.next().ok_or("texts need a heading, such as part,score,en,lt")?.iter().map(|c| c.trim().to_string()).collect();
        let known = |c: &str| { let b = c.split(['-', '_']).next().unwrap_or(c); (2..=3).contains(&b.len()) && lilavati_core::lang::find(&[], c).is_some_and(|l| l.code.split('-').next() == Some(&b.to_lowercase())) };
        let roles: Vec<Role> = cols.iter().map(|c| match &*c.to_lowercase() { "id" => Role::Id, "note" | "notes" | "comment" => Role::Note, _ if known(c) => Role::Language, _ => Role::When }).collect();
        if !roles.contains(&Role::Language) {
            return Err(format!("texts need a column for a language, such as en or lt. There are {}", cols.join(", ")));
        }
        for (i, c) in cols.iter().enumerate() {
            if c.is_empty() || cols[..i].contains(c) {
                return Err(if c.is_empty() { format!("column {} of the texts has no name", i + 1) } else { format!("two columns of the texts are called {c}") });
            }
        }
        let rows: Vec<Vec<String>> = rows.map(|mut r| { r.resize(cols.len(), String::new()); r }).collect();
        let when = rows.iter().map(|r| r.iter().zip(&roles).map(|(c, k)| if *k == Role::When { When::read(c) } else { When::Any }).collect()).collect();
        Ok(Texts { cols, roles, rows, when, sep })
    }
    fn of(&self, role: Role) -> impl Iterator<Item = usize> + '_ {
        self.roles.iter().enumerate().filter(move |r| *r.1 == role).map(|r| r.0)
    }
    pub fn languages(&self) -> Vec<&str> {
        self.of(Role::Language).map(|i| &*self.cols[i]).collect()
    }
    fn language(&self, code: &str) -> Option<usize> {
        let base = |c: &str| c.split(['-', '_']).next().unwrap_or(c).to_lowercase();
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
    /// The rows that fit these facts, the most exact ones first.
    pub fn find(&self, facts: &dyn Fn(&str) -> Option<String>) -> Vec<(usize, f64)> {
        let v: Vec<Option<String>> = self.cols.iter().zip(&self.roles).map(|(c, r)| if *r == Role::When { facts(c) } else { None }).collect();
        let mut out: Vec<(usize, f64)> = self.when.iter().enumerate().filter(|(_, w)| w.iter().zip(&v).all(|(w, v)| w.fits(v.as_deref()))).map(|(i, w)| (i, w.iter().map(When::weight).sum())).collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        out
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
        for k in &kinds {
            for (c, edges) in &scales {
                let mut said = HashSet::new();
                for w in edges.windows(2) {
                    let mid = (w[0] + w[1]) / 2.0;
                    let facts = |n: &str| if n == self.cols[*c] { Some(mid.to_string()) } else { choices.iter().zip(k).find(|(x, _)| self.cols[x.0] == n).map(|x| x.1.clone()).filter(|v| !v.is_empty()) };
                    let all: Vec<usize> = self.find(&facts).into_iter().map(|f| f.0).collect();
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
        let missing = |l: usize| self.rows.iter().zip(&ids).filter(|(r, _)| r[l].trim().is_empty()).map(|(_, id)| Json::from(&**id)).collect::<Vec<_>>();
        let langs: Vec<Json> = self.of(Role::Language).map(|l| Json::obj().with("code", &*self.cols[l]).with("missing", missing(l))).collect();
        // A name that one language fills and another forgets.
        let mut odd = vec![];
        for (r, id) in self.rows.iter().zip(&ids) {
            let of = |l: usize| holes(&r[l]).into_iter().collect::<HashSet<_>>();
            let all: Vec<usize> = self.of(Role::Language).filter(|l| !r[*l].trim().is_empty()).collect();
            for l in all.iter().skip(1) {
                let (a, b) = (of(all[0]), of(*l));
                if a != b {
                    let mut names: Vec<&str> = a.symmetric_difference(&b).copied().collect();
                    names.sort();
                    odd.push(Json::from(format!("{id}: {} and {} don't both have {{{}}}", self.cols[all[0]], self.cols[*l], names.join("}, {"))));
                }
            }
        }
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
            // Powers of ten: how many different reports can come of it.
            .with("reports", many)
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
        Ok(Json::obj().with("changed", changed).with("notes", notes.into_iter().map(Json::from).collect::<Vec<_>>()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = "driver,part,score,gender,en,lt\nGoals,line,9-10,,\"Wants a hard goal, {name} does.\",\"{name} nori sunkaus tikslo.\"\nGoals,line,1-3,,Goals weigh on {name}.,\nGoals,tip,>=7,,Agree on one goal.,Sutarkite dėl vieno tikslo.\nGoals,tip,>=7,,Look at it together.,\n,line,,,Nothing much to say.,\nGoals,line,9-10,f,She wants a hard goal.,Ji nori sunkaus tikslo.\n";
    fn say(t: &Texts, f: &[(&str, &str)]) -> Vec<usize> {
        t.find(&|k| f.iter().find(|x| x.0 == k).map(|x| x.1.to_string())).into_iter().map(|r| r.0).collect()
    }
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
    fn conditions() {
        for (w, yes, no) in [("7-10", "7", "6"), ("-3--1", "-2", "0"), ("7..10", "10.4", "10.6"), ("1.5-2", "1.5", "2.1"), ("<4", "3.9", "4"), ("≤4", "4", "4.1"), ("a|B", "b", "c"), ("!x", "y", "x"), ("5", "5", "6"), ("1-2|9", "9", "5")] {
            let w = When::read(w);
            assert!(w.fits(Some(yes)) && !w.fits(Some(no)), "{w:?}");
        }
        assert!(When::read("").fits(None) && !When::read("3").fits(None));
    }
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
    #[test]
    fn what_is_missing() {
        let j = Texts::read(T).unwrap().report();
        assert_eq!(j.get("languages").unwrap().arr().unwrap()[1].get("missing").unwrap().arr().unwrap().len(), 3);
        let j = Texts::read("driver,score,en\nA,1-3,low\nA,7-10,high\nB,1-10,any\n").unwrap().report();
        assert_eq!(j.get("empty").unwrap().to_string(), r#"["driver A, score 4-6"]"#);
        assert!(Texts::read("a,b\n1,2\n").is_err() && Texts::read("").is_err());
    }
}
