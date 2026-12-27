//! Whether two PDFs say the same, in the same places, in the same letters, with
//! the same lines and fills around. The page, Claude, the server and the
//! command line all ask here. docs/COMPARE.md says what is measured.
use crate::json::Json;
use crate::pdf::read::{read, Is, Read, Thing, Word};
use std::collections::{BTreeMap, HashMap, HashSet};

/// What may differ.
#[derive(Clone, Debug)]
pub struct May { pub tolerance: f64, pub ignore: Vec<String>, pub areas: Vec<[f64; 5]> }
impl Default for May { fn default() -> May { May { tolerance: 2.0, ignore: vec![], areas: vec![] } } }
impl May {
    /// { tolerance, ignore: ["2026-*"], areas: [[page or 0, left, top, width, height]] }
    pub fn from(j: &Json) -> May {
        let list = |k: &str| j.get(k).and_then(Json::arr).unwrap_or(&[]).to_vec();
        May {
            tolerance: j.get("tolerance").and_then(Json::num).unwrap_or(2.0).clamp(0.1, 200.0),
            ignore: list("ignore").iter().filter_map(Json::str).map(Into::into).collect(),
            areas: list("areas").iter().filter_map(|a| { let a: Vec<f64> = a.arr()?.iter().filter_map(Json::num).collect(); a.try_into().ok() }).collect(),
        }
    }
    fn off(&self, page: usize, x: f64, y: f64) -> bool { self.areas.iter().any(|a| (a[0] == 0.0 || a[0] as usize == page) && (a[1]..=a[1] + a[3]).contains(&x) && (a[2]..=a[2] + a[4]).contains(&y)) }
}
/// A word against a pattern: * is anything, # is a digit.
fn like(p: &[char], s: &[char]) -> bool {
    match p.first() { None => s.is_empty(), Some('*') => (0..=s.len()).any(|i| like(&p[1..], &s[i..])), Some('#') => s.first().is_some_and(|c| c.is_numeric()) && like(&p[1..], &s[1..]), Some(c) => s.first() == Some(c) && like(&p[1..], &s[1..]) }
}

/// The letters of a word in one order. Some makers write Hebrew and Arabic as they stand, others as they are read.
fn key(w: &str) -> String {
    if !w.chars().any(|c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}')) { return w.into(); }
    let back: String = w.chars().rev().collect();
    if *back < *w { back } else { w.into() }
}
fn round(n: f64) -> f64 { (n * 10.0).round() / 10.0 }
fn share(a: usize, b: usize) -> f64 { if b == 0 { 100.0 } else { ((10_000.0 * a as f64 / b as f64).round() / 100.0).min(100.0) } }
fn css(c: Option<[u8; 3]>) -> Json { c.map_or(Json::Null, |c| Json::from(format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))) }
fn middle(v: &mut [f64]) -> f64 { v.sort_by(f64::total_cmp); v.get(v.len() / 2).copied().unwrap_or(0.0) }

type Pairs<'a> = Vec<(&'a Word, &'a Word)>;
/// Words as they are read: line by line, and from left to right.
fn read_order<'a>(l: &[&'a Word]) -> Vec<&'a Word> {
    let mut l = l.to_vec();
    l.sort_by(|a, b| a.foot.total_cmp(&b.foot));
    let mut from = 0;
    for i in 1..=l.len() { if i == l.len() || l[i].foot - l[i - 1].foot > 3.0 { l[from..i].sort_by(|a, b| a.x0.total_cmp(&b.x0)); from = i; } }
    l
}
/// Each old word with the new one of the same letters: the same one in the order of
/// reading where a page has as many, and otherwise the nearest.
fn pair<'a>(old: &[&'a Word], new: &[&'a Word]) -> (Pairs<'a>, Vec<&'a Word>, Vec<&'a Word>) {
    let mut groups: BTreeMap<String, [Vec<&Word>; 2]> = BTreeMap::new();
    for w in old { groups.entry(key(&w.text)).or_default()[0].push(w); }
    for w in new { groups.entry(key(&w.text)).or_default()[1].push(w); }
    let way = |a: &Word, b: &Word| a.page.abs_diff(b.page) as f64 * 1e4 + (a.top - b.top).abs() + (a.x0 - b.x0).abs() / 4.0;
    let (mut pairs, mut gone, mut added) = (vec![], vec![], vec![]);
    for [a, b] in groups.values() {
        let mut pages: BTreeMap<usize, [Vec<&Word>; 2]> = BTreeMap::new();
        for w in a { pages.entry(w.page).or_default()[0].push(w); }
        for w in b { pages.entry(w.page).or_default()[1].push(w); }
        let (mut a, mut b): (Vec<&Word>, Vec<&Word>) = (vec![], vec![]);
        for [p, q] in pages.values() { if p.len() == q.len() { pairs.extend(read_order(p).into_iter().zip(read_order(q))); } else { a.extend(p); b.extend(q); } }
        let mut near: Vec<(f64, usize, usize)> = if a.len() * b.len() < 200_000 { a.iter().enumerate().flat_map(|(i, p)| b.iter().enumerate().map(move |(j, q)| (way(p, q), i, j))).collect() } else { (0..a.len().min(b.len())).map(|i| (0.0, i, i)).collect() };
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let (mut ai, mut bi) = (vec![false; a.len()], vec![false; b.len()]);
        for (_, i, j) in near { if !ai[i] && !bi[j] { ai[i] = true; bi[j] = true; pairs.push((a[i], b[j])); } }
        gone.extend(a.iter().zip(ai).filter(|x| !x.1).map(|x| *x.0));
        added.extend(b.iter().zip(bi).filter(|x| !x.1).map(|x| *x.0));
    }
    // `2 024` against `2024`: neighbors on a line that say the same together.
    let lines = |ws: &[&'a Word]| { let mut o: BTreeMap<(usize, i64), Vec<&Word>> = BTreeMap::new(); for w in ws { o.entry((w.page, (w.top / 4.0).round() as i64)).or_default().push(*w); } o.values_mut().for_each(|v| v.sort_by(|a, b| a.x0.total_cmp(&b.x0))); o };
    let (la, lb) = (lines(&gone), lines(&added));
    let all = |v: &[&Word]| v.iter().map(|w| &*w.text).collect::<String>();
    let mut drop: HashSet<*const Word> = HashSet::new();
    for (k, v) in &la { for d in [0, -1, 1] { if let Some(u) = lb.get(&(k.0, k.1 + d)) { if all(v) == all(u) { drop.extend(v.iter().chain(u).map(|w| *w as *const Word)); break; } } } }
    for l in [&mut gone, &mut added] { l.retain(|w| !drop.contains(&(*w as *const Word))); l.sort_by(|a, b| (a.page, a.top.round() as i64).cmp(&(b.page, b.top.round() as i64)).then(a.x0.total_cmp(&b.x0))); }
    (pairs, gone, added)
}
/// Where on a page everything begins to stand higher or lower than before.
fn steps(pairs: &Pairs, tolerance: f64) -> Vec<Json> {
    let mut by: BTreeMap<usize, Vec<(f64, f64, &str)>> = BTreeMap::new();
    for (a, b) in pairs { if a.page == b.page { by.entry(a.page).or_default().push((a.foot, b.foot - a.foot, &a.text)); } }
    let mut out = vec![];
    for (page, mut l) in by {
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut was = 0.0;
        for i in 0..l.len() {
            let now = middle(&mut l[i..(i + 9).min(l.len())].iter().map(|m| m.1).collect::<Vec<_>>());
            if (now - was).abs() > tolerance && (l[i].1 - now).abs() < tolerance / 2.0 { out.push(Json::obj().with("page", page).with("y", round(l[i].0)).with("word", l[i].2).with("lower", round(now))); was = now; }
        }
    }
    out
}
/// Lines, fills and pictures that have no equal in the other.
fn alone<'a>(a: &[&'a Thing], b: &[&Thing], t: f64) -> Vec<&'a Thing> {
    let near = |p: &Thing, q: &Thing| p.page == q.page && p.is == q.is && (p.x - q.x).abs() <= t && (p.y - q.y).abs() <= t && (p.x + p.w - q.x - q.w).abs() <= t && (p.y + p.h - q.y - q.h).abs() <= t && match (p.color, q.color) { (Some(c), Some(d)) => c.iter().zip(d).all(|(x, y)| x.abs_diff(y) <= 12), _ => true };
    let mut free = vec![true; b.len()];
    a.iter().filter(|p| match b.iter().enumerate().position(|(i, q)| free[i] && near(p, q)) { Some(i) => { free[i] = false; false } None => !b.iter().any(|q| near(p, q)) }).copied().collect()
}

/// Everything that two PDFs differ in.
pub fn compare(old: &[u8], new: &[u8], may: &May) -> Result<Json, String> {
    let a = read(old).map_err(|e| format!("The original: {e}"))?;
    let b = read(new)?;
    Ok(both(&a, &b, may, [old.len(), new.len()]))
}
fn both(a: &Read, b: &Read, may: &May, size: [usize; 2]) -> Json {
    let skip: Vec<Vec<char>> = may.ignore.iter().map(|p| p.chars().collect()).collect();
    let words = |r: &'_ Read| -> Vec<usize> { r.words.iter().enumerate().filter(|(_, w)| !may.off(w.page, (w.x0 + w.x1) / 2.0, (w.top + w.foot) / 2.0) && !skip.iter().any(|p| like(p, &w.text.chars().collect::<Vec<_>>()))).map(|x| x.0).collect() };
    let (wa, wb): (Vec<&Word>, Vec<&Word>) = (words(a).into_iter().map(|i| &a.words[i]).collect(), words(b).into_iter().map(|i| &b.words[i]).collect());
    let (pairs, gone, added) = pair(&wa, &wb);
    let mut off: Vec<f64> = pairs.iter().filter(|(p, q)| p.page == q.page).map(|(p, q)| (q.x0 - p.x0).abs().max((q.x1 - p.x1).abs()).max((q.foot - p.foot).abs())).collect();
    let here = off.len();
    let placed = share(off.iter().filter(|d| **d <= may.tolerance).count(), pairs.len());
    let mut odd: HashMap<(i64, bool, Option<[u8; 3]>, i64, bool, Option<[u8; 3]>), (usize, String)> = HashMap::new();
    let mut alike = 0;
    for (p, q) in &pairs {
        let same = (p.size - q.size).abs() < 0.4 && p.bold == q.bold && match (p.color, q.color) { (Some(c), Some(d)) => c.iter().zip(d).all(|(x, y)| x.abs_diff(y) <= 12), _ => true };
        if same { alike += 1 } else { let r = |s: f64| (s * 10.0).round() as i64; odd.entry((r(p.size), p.bold, p.color, r(q.size), q.bold, q.color)).or_insert_with(|| (0, p.text.clone())).0 += 1; }
    }
    let styled = share(alike, pairs.len());
    let text = if gone.is_empty() && added.is_empty() { 100.0 } else { share(2 * pairs.len(), wa.len() + wb.len()).min(99.99) };
    let seen = |r: &'_ Read| -> Vec<usize> { r.things.iter().enumerate().filter(|(_, t)| !may.off(t.page, t.x + t.w / 2.0, t.y + t.h / 2.0)).map(|x| x.0).collect() };
    let (ta, tb): (Vec<&Thing>, Vec<&Thing>) = (seen(a).into_iter().map(|i| &a.things[i]).collect(), seen(b).into_iter().map(|i| &b.things[i]).collect());
    let t = may.tolerance.max(2.0) * 1.5;
    let (ga, gb) = (alone(&ta, &tb, t), alone(&tb, &ta, t));
    // What only stands elsewhere, because all around it moved, isn't gone.
    let mut found = vec![false; gb.len()];
    let ga: Vec<&Thing> = ga.into_iter().filter(|p| match gb.iter().enumerate().find(|(i, q)| !found[*i] && p.page == q.page && p.is == q.is && (p.w - q.w).abs() <= 1.5 && (p.h - q.h).abs() <= 1.5 && p.color == q.color && (p.x - q.x).abs() < 120.0 && (p.y - q.y).abs() < 200.0) { Some((i, _)) => { found[i] = true; false } None => true }).collect();
    let went = found.iter().filter(|f| **f).count();
    let gb: Vec<&Thing> = gb.into_iter().zip(&found).filter(|x| !x.1).map(|x| x.0).collect();
    let drawn = share((ta.len() + tb.len()).saturating_sub(ga.len() + gb.len() + 2 * went), ta.len() + tb.len());
    let sizes = a.pages.len() == b.pages.len() && a.pages.iter().zip(&b.pages).all(|(p, q)| (p[0] - q[0]).abs() < 1.0 && (p[1] - q[1]).abs() < 1.0);
    let is = if sizes && gone.is_empty() && added.is_empty() && placed >= 99.0 && styled >= 99.0 { "same" } else if a.pages.len() == b.pages.len() && text >= 99.0 && placed >= 90.0 { "close" } else { "different" };
    let word = |w: &&Word| Json::from(vec![Json::from(w.page), Json::from(round(w.x0)), Json::from(round(w.top)), Json::from(round(w.x1 - w.x0)), Json::from(round(w.foot - w.top)), Json::from(&*w.text)]);
    let thing = |t: &&Thing| Json::obj().with("page", t.page).with("is", match t.is { Is::Line => "line", Is::Fill => "fill", Is::Picture => "picture" }).with("x", round(t.x)).with("y", round(t.y)).with("w", round(t.w)).with("h", round(t.h)).with("color", css(t.color));
    let list = |l: &[&Word]| l.iter().take(300).map(word).collect::<Vec<_>>();
    let things = |l: &[&Thing]| { let mut l = l.to_vec(); l.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h))); l.iter().take(60).map(thing).collect::<Vec<_>>() };
    let mut odd: Vec<_> = odd.into_iter().collect();
    odd.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then(a.1 .1.cmp(&b.1 .1)));
    let style = |s: i64, b: bool, c| Json::obj().with("size", s as f64 / 10.0).with("bold", b).with("color", css(c));
    let moved: Vec<Json> = { let mut m: Vec<_> = pairs.iter().filter(|(p, q)| p.page == q.page).map(|(p, q)| ((q.x0 - p.x0).abs().max((q.x1 - p.x1).abs()).max((q.foot - p.foot).abs()), p, q)).filter(|m| m.0 > may.tolerance).collect(); m.sort_by(|a, b| (a.1.page, a.1.top.round() as i64).cmp(&(b.1.page, b.1.top.round() as i64)).then(a.1.x0.total_cmp(&b.1.x0))); m.into_iter().take(300).map(|(_, p, q)| Json::from(vec![Json::from(p.page), Json::from(round(p.x0)), Json::from(round(p.top)), Json::from(round(q.x0)), Json::from(round(q.top)), Json::from(round(q.x1 - q.x0)), Json::from(round(q.foot - q.top)), Json::from(&*p.text)])).collect() };
    let facts = |r: &Read, n: usize| Json::obj().with("title", &*r.title).with("maker", &*r.maker).with("fonts", r.fonts.iter().map(|f| Json::from(&**f)).collect::<Vec<_>>()).with("size", n);
    Json::obj()
        .with("is", is)
        .with("score", round(0.45 * text + 0.3 * placed + 0.1 * styled + 0.15 * drawn))
        .with("pages", vec![Json::from(a.pages.len()), Json::from(b.pages.len())])
        .with("sizes", vec![a, b].into_iter().map(|r| Json::from(r.pages.iter().map(|p| Json::from(vec![Json::from(round(p[0])), Json::from(round(p[1]))])).collect::<Vec<_>>())).collect::<Vec<_>>())
        .with("same_size", sizes)
        .with("words", vec![Json::from(wa.len()), Json::from(wb.len())])
        .with("text", text).with("placed", placed).with("styled", styled).with("drawn", drawn)
        .with("off", round(middle(&mut off)))
        .with("gone", list(&gone)).with("added", list(&added)).with("moved", moved)
        .with("other_page", pairs.len() - here)
        .with("steps", steps(&pairs, may.tolerance).into_iter().take(40).collect::<Vec<_>>())
        .with("styles", odd.into_iter().take(12).map(|(k, (n, w))| Json::obj().with("words", n).with("such_as", w).with("old", style(k.0, k.1, k.2)).with("new", style(k.3, k.4, k.5))).collect::<Vec<_>>())
        .with("moved_things", went)
        .with("gone_things", things(&ga)).with("added_things", things(&gb))
        .with("old", facts(a, size[0])).with("new", facts(b, size[1]))
}

/// What differs in words, the most useful first, for somebody who will change the script.
pub fn told(j: &Json) -> String {
    use std::fmt::Write;
    let mut o = String::new();
    let n = |k: &str| j.get(k).and_then(Json::num).unwrap_or(0.0);
    let arr = |k: &str| j.get(k).and_then(Json::arr).unwrap_or(&[]);
    let at = |a: &Json, i: usize| a.arr().and_then(|a| a.get(i)).cloned().unwrap_or(Json::Null);
    let of = |a: &Json, k: &str| a.get(k).cloned().unwrap_or(Json::Null);
    let s = |a: Json| match a { Json::Str(s) => s, a => a.to_string() };
    let _ = writeln!(o, "{}: {} % of the words alike, {} % in place, {} % in the same letters, {} % of lines, fills and pictures alike. Pages {} → {}.", j.get("is").and_then(Json::str).unwrap_or(""), n("text"), n("placed"), n("styled"), n("drawn"), s(at(&of(j, "pages"), 0)), s(at(&of(j, "pages"), 1)));
    if j.get("same_size") == Some(&Json::Bool(false)) { let first = |i| s(at(&at(&of(j, "sizes"), i), 0)); let _ = writeln!(o, "The pages have another size or number. First page {} → {} points.", first(0), first(1)); }
    for (k, what) in [("gone", "Only in the original"), ("added", "Only in the new one")] {
        let l = arr(k);
        if l.is_empty() { continue; }
        // Words that follow each other are told together.
        let mut runs: Vec<(String, f64, f64, f64, String)> = vec![];
        for w in l { let (p, x, y, wide, t) = (s(at(w, 0)), at(w, 1).num().unwrap_or(0.0), at(w, 2).num().unwrap_or(0.0), at(w, 3).num().unwrap_or(0.0), s(at(w, 5))); match runs.last_mut() { Some(r) if r.0 == p && (r.2 - y).abs() < 2.0 && x - r.3 < 12.0 => { r.4 += " "; r.4 += &t; r.3 = x + wide; } _ => runs.push((p, x, y, x + wide, t)) } }
        let _ = writeln!(o, "{what}, {} words:", l.len());
        for r in runs.iter().take(25) { let _ = writeln!(o, "- page {}, {} from the left, {} from the top: “{}”", r.0, r.1, r.2, r.4); }
        if runs.len() > 25 { let _ = writeln!(o, "- and {} more places", runs.len() - 25); }
    }
    if n("other_page") > 0.0 { let _ = writeln!(o, "{} words are on another page.", n("other_page")); }
    for x in arr("steps").iter().take(15) { let l = of(x, "lower").num().unwrap_or(0.0); let _ = writeln!(o, "Page {}: from “{}” on, {} points from the top, everything is {} points {} than in the original.", s(of(x, "page")), s(of(x, "word")), s(of(x, "y")), l.abs(), if l > 0.0 { "lower" } else { "higher" }); }
    if arr("steps").is_empty() && !arr("moved").is_empty() { for m in arr("moved").iter().take(15) { let _ = writeln!(o, "Page {}: “{}” stands at {}, {} instead of {}, {}.", s(at(m, 0)), s(at(m, 7)), s(at(m, 3)), s(at(m, 4)), s(at(m, 1)), s(at(m, 2))); } }
    let style = |a: Json| format!("{} pt{} {}", s(of(&a, "size")), if of(&a, "bold") == Json::Bool(true) { " bold" } else { "" }, s(of(&a, "color")));
    for x in arr("styles").iter().take(8) { let _ = writeln!(o, "{} words, such as “{}”, are {} instead of {}.", s(of(x, "words")), s(of(x, "such_as")), style(of(x, "new")), style(of(x, "old"))); }
    for (k, what) in [("gone_things", "Only in the original"), ("added_things", "Only in the new one")] { for t in arr(k).iter().take(12) { let _ = writeln!(o, "{what}: a {} on page {}, {} wide and {} high at {}, {}{}.", s(of(t, "is")), s(of(t, "page")), s(of(t, "w")), s(of(t, "h")), s(of(t, "x")), s(of(t, "y")), of(t, "color").str().map_or(String::new(), |c| format!(", {c}"))); } }
    o + "Places are points from the top left of the page. A point is 1.333 of the units in the script."
}
