//! Lays a report out for made-up people, few of them, who together get every
//! text to see. Reports multiply with each score and nobody can look at all,
//! but a mistake sits in one text or between two, so it is enough that every
//! band of every score comes up once, or every pair of bands.
use crate::desk::Desk;
use lilavati_core::json::Json;
use std::collections::{HashMap, HashSet};

/// The way to a value in the payload, and what it may become.
#[derive(Clone, Debug, PartialEq)]
pub struct Leaf { pub way: Vec<String>, pub values: Vec<Json> }

pub struct Trial {
    desk: Desk,
    /// Examples to begin with, one for each round, and what may change in it.
    bases: Vec<(Json, Vec<Leaf>)>,
    /// For each person which example it is, and which value each leaf has.
    plan: Vec<(usize, Vec<usize>)>,
    /// Things that the example didn't have and the texts do.
    added: Vec<String>,
    langs: Vec<String>,
    next: usize,
    said: HashSet<(String, usize)>,
    found: Vec<(String, String, usize, usize)>,
    pages: Vec<(usize, usize, usize, usize)>,
}

fn leaves(j: &Json, way: &mut Vec<String>, see: &mut dyn FnMut(&[String], &Json)) {
    match j {
        Json::Arr(a) => for (i, v) in a.iter().enumerate() { way.push(i.to_string()); leaves(v, way, see); way.pop(); },
        Json::Obj(o) => for (k, v) in o { way.push(k.clone()); leaves(v, way, see); way.pop(); },
        v => see(way, v),
    }
}
fn set(j: &mut Json, way: &[String], v: Json) {
    let Some((k, rest)) = way.split_first() else { *j = v; return };
    match j {
        Json::Arr(a) => if let Some(x) = k.parse::<usize>().ok().and_then(|i| a.get_mut(i)) { set(x, rest, v) },
        Json::Obj(o) => match o.iter_mut().find(|x| x.0 == *k) { Some(x) => set(&mut x.1, rest, v), None if rest.is_empty() => o.push((k.clone(), v)), None => {} },
        _ => {}
    }
}

/// So many of them at least stand in one report, or as many as the example has.
const ROOM: usize = 40;
/// An example often has one skill of twelve. Lists of things that texts are
/// written for get those that are not in it, made like the first one. Where
/// the texts know hundreds, each round takes the next ones. Gives how many
/// rounds it takes.
fn fill_up(j: &mut Json, choices: &HashMap<String, Vec<String>>, round: usize, added: &mut Vec<String>) -> usize {
    match j {
        Json::Obj(o) => o.iter_mut().map(|(_, v)| fill_up(v, choices, round, added)).max().unwrap_or(1),
        Json::Arr(a) => {
            let mut rounds = 1;
            if let Some(Json::Obj(first)) = a.first().cloned() {
                let of = |v: &Json| v.str().and_then(|s| choices.values().find(|c| c.len() > 1 && c.iter().any(|c| c.eq_ignore_ascii_case(s))));
                if let Some((k, all)) = first.iter().find_map(|(k, v)| of(v).map(|c| (k.clone(), c))) {
                    let was = first.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
                    let gone: Vec<&String> = all.iter().filter(|c| !a.iter().any(|x| x.get(&k).and_then(Json::str).is_some_and(|s| s.eq_ignore_ascii_case(c)))).collect();
                    let (have, room) = (a.len(), ROOM.max(a.len()));
                    // The first round goes on from what the example has, the others have only new ones.
                    let from = if round == 0 { 0 } else { room - have + (round - 1) * room };
                    let new = gone.iter().skip(from).take(if round == 0 { room - have } else { room });
                    // A name that is the same as the id changes with it.
                    let made: Vec<Json> = new.map(|c| { added.push(c.to_string()); Json::Obj(first.iter().map(|(n, v)| (n.clone(), if *v == was { Json::from(&***c) } else { v.clone() })).collect()) }).collect();
                    if round > 0 && !made.is_empty() { a.clear(); }
                    a.extend(made);
                    rounds = 1 + (gone.len() + have).saturating_sub(room).div_ceil(room);
                }
            }
            a.iter_mut().map(|v| fill_up(v, choices, round, added)).max().unwrap_or(1).max(rounds)
        }
        _ => 1,
    }
}

/// Few rows in which each value comes up, or with `pairs` each pair of values
/// of two leaves. The greedy way of AETG: of some tries the best is taken.
pub fn plan(sizes: &[usize], pairs: bool, most: usize) -> Vec<Vec<usize>> {
    let once = sizes.iter().copied().max().unwrap_or(1).max(1);
    let mut out: Vec<Vec<usize>> = (0..once.min(most)).map(|k| sizes.iter().enumerate().map(|(i, n)| (k + i) % n.max(&1)).collect()).collect();
    if !pairs || sizes.len() < 2 {
        return out;
    }
    let mut left: HashSet<(usize, usize, usize, usize)> = HashSet::new();
    for i in 0..sizes.len() { for j in i + 1..sizes.len() { for a in 0..sizes[i] { for b in 0..sizes[j] { left.insert((i, a, j, b)); } } } }
    let strike = |row: &[usize], left: &mut HashSet<(usize, usize, usize, usize)>| for i in 0..row.len() { for j in i + 1..row.len() { left.remove(&(i, row[i], j, row[j])); } };
    out.iter().for_each(|r| strike(r, &mut left));
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut dice = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n.max(1) as u64) as usize };
    while !left.is_empty() && out.len() < most {
        // Begin with a pair that is still to come, so that each row is of use.
        let first = *left.iter().min().unwrap();
        let mut best = (0, vec![]);
        for _ in 0..12 {
            let mut row: Vec<Option<usize>> = vec![None; sizes.len()];
            (row[first.0], row[first.2]) = (Some(first.1), Some(first.3));
            let mut order: Vec<usize> = (0..sizes.len()).filter(|i| row[*i].is_none()).collect();
            for i in (1..order.len()).rev() { order.swap(i, dice(i + 1)); }
            for i in order {
                let turn = dice(sizes[i]);
                let new = |v: usize| row.iter().enumerate().filter(|(j, w)| w.is_some_and(|w| left.contains(&if i < *j { (i, v, *j, w) } else { (*j, w, i, v) }))).count();
                row[i] = (0..sizes[i]).map(|v| (v + turn) % sizes[i]).max_by_key(|v| new(*v));
            }
            let row: Vec<usize> = row.into_iter().map(|v| v.unwrap_or(0)).collect();
            let mut n = 0;
            for i in 0..row.len() { for j in i + 1..row.len() { n += left.contains(&(i, row[i], j, row[j])) as usize; } }
            if n > best.0 { best = (n, row); }
        }
        strike(&best.1, &mut left);
        out.push(best.1);
    }
    out
}

impl Trial {
    /// `only`: names of fields that may change, all that look like a score if there are none.
    pub fn new(desk: &Desk, pairs: bool, only: &[String], most: usize) -> Result<Trial, String> {
        let sent = desk.sent();
        if !matches!(sent, Json::Obj(_) | Json::Arr(_)) {
            return Err("there is no payload to change. Put an example into the script, such as sample{ scores = { calm = 7 } }".into());
        }
        let (mut scales, mut choices): (Vec<Vec<f64>>, HashMap<String, Vec<String>>) = (vec![], HashMap::new());
        for t in desk.texts.arr().unwrap_or(&[]) {
            let r = desk.library(t.get("name").and_then(Json::str).unwrap_or(""))?.1.report();
            for s in r.get("scales").and_then(Json::arr).unwrap_or(&[]) { scales.push(s.get("edges").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::num).collect()); }
            for c in r.get("choices").and_then(Json::arr).unwrap_or(&[]) { choices.entry(c.get("name").and_then(Json::str).unwrap_or("").into()).or_default().extend(c.get("values").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::str).map(String::from)); }
        }
        let (mut added, mut bases, mut people) = (vec![], vec![], vec![]);
        let rounds = fill_up(&mut sent.clone(), &choices, 0, &mut vec![]);
        for round in 0..rounds.min(100) {
            let mut base = sent.clone();
            fill_up(&mut base, &choices, round, &mut added);
            let mut all = vec![];
            leaves(&base, &mut vec![], &mut |way, v| {
                let named = |n: &String| way.iter().any(|w| w == n);
                if !only.is_empty() && !only.iter().any(named) { return; }
                let mut values: Vec<Json> = vec![];
                match v {
                    Json::Num(n) => {
                        let whole = n.fract() == 0.0;
                        let mut mids: Vec<f64> = scales.iter().filter(|e| e.len() > 1 && *n >= e[0] && *n <= e[e.len() - 1]).flat_map(|e| e.windows(2).map(|w| (w[0] + w[1]) / 2.0)).map(|m| if whole { m.round() } else { (m * 10.0).round() / 10.0 }).collect();
                        // Scores that the script turns into the ones of its texts, such as 82 of 100.
                        if mids.is_empty() && (0.0..=100.0).contains(n) && (!only.is_empty() || !scales.is_empty()) { mids = if *n <= 10.0 && scales.is_empty() { vec![1.0, 3.0, 5.0, 7.0, 9.0] } else { vec![5.0, 25.0, 50.0, 75.0, 95.0] }; }
                        // Amounts, if someone names them: less, as it is, and more.
                        if mids.is_empty() && !only.is_empty() { mids = [0.7, 1.0, 1.3].map(|f| if whole { (n * f).round() } else { n * f }).to_vec(); }
                        mids.sort_by(f64::total_cmp);
                        mids.dedup();
                        values = mids.into_iter().map(Json::from).collect();
                    }
                    Json::Str(s) => if let Some(c) = way.last().and_then(|k| choices.get(k)).filter(|c| c.iter().any(|c| c.eq_ignore_ascii_case(s))) { values = c.iter().map(|c| Json::from(&**c)).collect(); },
                    _ => {}
                }
                // What names a thing, such as { id = "calm", score = 7 }, stays: otherwise two would be one.
                if values.len() > 1 && !(matches!(v, Json::Str(_)) && way.iter().any(|w| w.parse::<usize>().is_ok())) && all.len() < 200 { all.push(Leaf { way: way.to_vec(), values }); }
            });
            if all.is_empty() {
                return Err("nothing in the payload looks like a score that texts are chosen by. Name the fields with vary".into());
            }
            let sizes: Vec<usize> = all.iter().map(|l| l.values.len()).collect();
            people.extend(plan(&sizes, pairs, most.clamp(1, 500)).into_iter().map(|p| (round, p)));
            bases.push((base, all));
        }
        let langs = desk.told.get("langs").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::str).map(String::from).collect::<Vec<_>>();
        Ok(Trial { desk: desk.twin()?, bases, added, plan: people, langs: if langs.is_empty() { vec![String::new()] } else { langs }, next: 0, said: HashSet::new(), found: vec![], pages: vec![] })
    }
    pub fn runs(&self) -> usize { self.plan.len() * self.langs.len() }
    pub fn left(&self) -> usize { self.runs() - self.next }
    /// What the person of this run would have sent.
    pub fn person(&self, run: usize) -> Json {
        let (round, values) = &self.plan[run / self.langs.len()];
        let (base, leaves) = &self.bases[*round];
        let mut p = base.clone();
        for (l, v) in leaves.iter().zip(values) { set(&mut p, &l.way, l.values[*v].clone()); }
        let lang = &self.langs[run % self.langs.len()];
        if !lang.is_empty() {
            let own = ["language", "lang", "locale"].into_iter().find(|k| p.get(k).and_then(Json::str).is_some());
            let upper = own.and_then(|k| p.get(k)).and_then(Json::str).is_some_and(|s| s.chars().all(|c| !c.is_lowercase()));
            if let Json::Obj(_) = p { set(&mut p, &[own.unwrap_or("language").to_string()], Json::from(if upper { lang.to_uppercase() } else { lang.clone() })); }
        }
        p
    }
    pub fn go(&mut self, runs: usize) {
        for _ in 0..runs {
            if self.left() == 0 { return; }
            let (run, which) = (self.next, self.next % self.langs.len());
            self.next += 1;
            self.desk.ed.doc.data.reader = self.langs[which].as_str().into();
            let mut found = vec![];
            match self.desk.send(self.person(run)) {
                Err(e) => found.push(("error".to_string(), e)),
                Ok(()) => {
                    for s in self.desk.told.get("said").and_then(Json::arr).unwrap_or(&[]) {
                        if let Some([n, r]) = s.arr() { self.said.insert((n.str().unwrap_or("").into(), r.num().unwrap_or(0.0) as usize)); }
                    }
                    let n = self.desk.ed.doc.page.count as usize;
                    self.pages.push((which, n, self.desk.ed.doc.nodes().iter().map(|n| n.y as f64 + n.h as f64).fold(0.0, f64::max) as usize, run));
                    // On paper and on the page. What a phone does with it is the same for everybody.
                    found.extend(self.desk.ed.check().into_iter().filter(|p| p.layout != "phone").map(|p| (p.what.to_string(), p.text)));
                }
            }
            found.sort();
            found.dedup();
            for (what, text) in found {
                match self.found.iter_mut().find(|f| f.0 == what && f.1 == text) { Some(f) => f.2 += 1, None => if self.found.len() < 400 { self.found.push((what, text, 1, run)) } }
            }
        }
    }
    pub fn report(&self) -> Json {
        let (mut never, mut of) = (vec![], 0);
        for t in self.desk.texts.arr().unwrap_or(&[]) {
            let name = t.get("name").and_then(Json::str).unwrap_or("");
            // Words are not chosen by data.
            if name.starts_with("words") { continue; }
            let Ok((_, t, _)) = self.desk.library(name) else { continue };
            of += t.rows.len();
            never.extend(t.ids().into_iter().enumerate().filter(|(i, _)| !self.said.contains(&(name.to_string(), *i))).map(|(i, id)| Json::obj().with("library", name).with("row", i).with("id", id)));
        }
        let mut found: Vec<_> = self.found.iter().collect();
        found.sort_by_key(|f| std::cmp::Reverse(f.2));
        let pages: Vec<Json> = self.langs.iter().enumerate().filter_map(|(i, l)| {
            let mine = || self.pages.iter().filter(|p| p.0 == i);
            let (short, long) = (mine().min_by_key(|p| (p.1, p.2))?, mine().max_by_key(|p| (p.1, p.2))?);
            Some(Json::obj().with("lang", &**l).with("fewest", short.1).with("most", long.1).with("shortest", short.3).with("longest", long.3))
        }).collect();
        Json::obj().with("runs", self.next).with("left", self.left()).with("people", self.plan.len()).with("added", self.added.iter().map(|a| Json::from(&**a)).collect::<Vec<_>>()).with("vary", self.bases[0].1.iter().map(|l| Json::from(l.way.join("."))).collect::<Vec<_>>())
            .with("texts", of).with("said", of - never.len()).with("never", never).with("pages", pages)
            .with("found", found.iter().map(|f| Json::obj().with("what", &*f.0).with("text", &*f.1).with("times", f.2).with("run", f.3)).collect::<Vec<_>>())
    }
    /// The same in words.
    pub fn told(&self) -> String {
        let r = self.report();
        let n = |j: &Json, k: &str| j.get(k).and_then(Json::num).unwrap_or(0.0);
        let s = |j: &Json, k: &str| j.get(k).and_then(Json::str).unwrap_or("").to_string();
        let list = |k: &str| r.get(k).and_then(Json::arr).unwrap_or(&[]).to_vec();
        let mut o = format!("{} made-up people, {} reports laid out, {} left. {} of {} texts were said.\n", n(&r, "people"), n(&r, "runs"), n(&r, "left"), n(&r, "said"), n(&r, "texts"));
        if !self.added.is_empty() { o += &format!("The example lacks these, so they were added: {}{}\n", self.added[..self.added.len().min(20)].join(", "), if self.added.len() > 20 { format!(" and {} more", self.added.len() - 20) } else { String::new() }); }
        for p in list("pages") { o += &format!("{}{} to {} pages. Run {} is the shortest and run {} the longest.\n", if s(&p, "lang").is_empty() { String::new() } else { s(&p, "lang") + ": " }, n(&p, "fewest"), n(&p, "most"), n(&p, "shortest"), n(&p, "longest")); }
        let never = list("never");
        for t in never.iter().take(20) { o += &format!("never said: {} {}\n", s(t, "library"), s(t, "id")); }
        if never.len() > 20 { o += &format!("and {} more that are never said\n", never.len() - 20); }
        for f in list("found").iter().take(30) { o += &format!("{}: {} ({} of the reports, first in run {})\n", s(f, "what"), s(f, "text").chars().take(120).collect::<String>(), n(f, "times"), n(f, "run")); }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // spec: script.pairs
    #[test]
    fn few_rows_have_every_pair() {
        for sizes in [vec![3, 3, 3, 3], vec![5; 18], vec![2, 5, 3, 1, 4], vec![5; 35]] {
            let p = plan(&sizes, true, 500);
            for i in 0..sizes.len() { for j in i + 1..sizes.len() {
                let met: HashSet<(usize, usize)> = p.iter().map(|r| (r[i], r[j])).collect();
                assert_eq!(met.len(), sizes[i] * sizes[j], "{sizes:?} {i} {j}");
            } }
            assert!(p.len() <= 80, "{} rows for {sizes:?}", p.len());
        }
        assert_eq!(plan(&[5; 18], false, 500).len(), 5);
    }
}
