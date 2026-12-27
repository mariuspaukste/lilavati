//! Moves a report over by itself, as far as data can tell how: the first old PDF gives
//! the shell, the narratives take their places, and payloads of several people show which field
//! is behind each text, number, bar and color. Then everybody is made anew and held
//! against the original, and what is left is told in words that lead to the next step.
use super::pdf;
use super::places::{band, compose, even, key, literal, quoted, Entry, Library, Map};
use lilavati_core::compare::{compare, May};
use lilavati_core::json::Json;
use lilavati_core::pdf::read::typeface::Typeface;
use lilavati_core::pdf::read::{sketch::{self, plain_words, Slot}, trace::{self, Item, Paint, Seg, Shape}};
use std::collections::{BTreeMap, HashMap, HashSet};

pub struct Case { pub name: String, /// Whether the rules were learned from it.
    pub used: bool, pub lang: String, pub payload: Option<Json>, pub pdf: Vec<u8>, shapes: Vec<Vec<(usize, Shape)>>, hidden: usize, faces: Vec<Typeface>, slots: Vec<Slot>, whole: Vec<Slot>, boxes: Vec<Bar>, marks: HashSet<(usize, [i64; 4])> }
/// A plain box: where it begins, how large it is, its color, and which thing on the page it is.
#[derive(Clone)]
struct Bar { page: usize, x: f64, y: f64, w: f64, h: f64, fill: [u8; 3], see: f64, item: usize }
#[derive(Default)]
pub struct Moving { pub cases: Vec<Case>, pub library: Option<Library>, pub round: u32, pub notes: Vec<String>, pub last: Option<(usize, f64)>, pub fonts: Vec<(String, Vec<u8>)>, /// Whom the rules were learned from in calls before this one.
    pub learned: Vec<String> }
/// A paragraph at the foot of a page that goes on at the top of the next, for each person by as many lines as there was no room for.
struct Spill { page: usize, rest: Vec<usize>, id: String, limit: f64, top: f64, lead: f64, gap: f64 }
/// A condition that is true for exactly those that have something, if a field gives one.
fn when(f: &Fields, has: &[Option<bool>], near: &HashSet<String>) -> Option<(String, bool)> {
    let (yes, no) = (has.iter().filter(|h| **h == Some(true)).count(), has.iter().filter(|h| **h == Some(false)).count()); if yes < 2 || no < 2 { return None; }
    let mut c: Vec<(Way, String)> = vec![];
    for w in &f.ways {
        let v: Option<Vec<(&Json, bool)>> = has.iter().zip(&f.all).filter_map(|(h, a)| h.map(|h| a.get(w).map(|v| (v, h)))).collect(); let Some(v) = v else { continue };
        if let Some(n) = v.iter().map(|x| x.0.num().map(|n| (n, x.1))).collect::<Option<Vec<_>>>() {
            let of = |t: bool, a: fn(f64, f64) -> f64, z: f64| n.iter().filter(|x| x.1 == t).map(|x| x.0).fold(z, a);
            let (ylo, yhi, nlo, nhi) = (of(true, f64::min, f64::MAX), of(true, f64::max, f64::MIN), of(false, f64::min, f64::MAX), of(false, f64::max, f64::MIN));
            if nhi < ylo { c.push((w.clone(), format!("({} or 0) > {}", lua(w), pdf_num((nhi + ylo) / 2.0)))); } else if yhi < nlo { c.push((w.clone(), format!("({} or 0) < {}", lua(w), pdf_num((yhi + nlo) / 2.0)))); }
            else { let set = |t: bool| n.iter().filter(|x| x.1 == t).map(|x| format!("{}", x.0)).collect::<std::collections::BTreeSet<_>>(); let (a, b) = (set(true), set(false)); if a.is_disjoint(&b) && a.len() + b.len() < 9 && n.len() > a.len() + b.len() + 3 { c.push((w.clone(), format!("(({{ {} }})[{} or 0] or false)", a.iter().map(|k| format!("[{k}] = true")).collect::<Vec<_>>().join(", "), lua(w)))); } }
        } else {
            let set = |t: bool| v.iter().filter(|x| x.1 == t).filter_map(|x| x.0.str().map(String::from)).collect::<std::collections::BTreeSet<_>>(); let (a, b) = (set(true), set(false));
            if a.is_disjoint(&b) && a.len() + b.len() < 9 && v.len() > a.len() + b.len() + 3 && v.iter().all(|x| x.0.str().is_some()) { c.push((w.clone(), format!("(({{ {} }})[{} or \"\"] or false)", a.iter().map(|k| format!("[{}] = true", quoted(k))).collect::<Vec<_>>().join(", "), lua(w)))); }
        }
    }
    let (w, d) = f.best(c.iter().map(|x| x.0.clone()).collect(), near, None)?; c.into_iter().find(|x| x.0 == w).map(|x| (x.1, d))
}
fn row_mates(slots: &[Slot], i: usize) -> Vec<usize> { (0..slots.len()).filter(|j| slots[*j].page == slots[i].page && (slots[*j].lines[0].y - slots[i].lines[0].y).abs() < 1.0).collect() }
struct Live { page: usize, x: f64, y: f64, h: f64, w: String, fill: Color, see: f64, wide: f64, move_: Option<String> }
#[derive(Clone)]
enum Color { Flat([u8; 3]), Steps(String, Vec<(f64, f64, [u8; 3])>), Kinds(String, Vec<(String, [u8; 3])>, [u8; 3]) }

fn bars(t: &trace::Traced) -> Vec<Bar> {
    let mut o = vec![];
    for (p, s) in t.pages.iter().enumerate() { for (i, x) in s.items.iter().enumerate() { if let Item::Shape(x) = x { if let (Paint::Flat(c), Paint::No, Some(b)) = (&x.fill, &x.line, trace::boxed(&x.segs)) { o.push(Bar { page: p, x: b[0], y: b[1], w: b[2] - b[0], h: b[3] - b[1], fill: *c, see: x.see[0], item: i }); } } } }
    o
}
impl Case {
    pub fn new(name: &str, pdf: Vec<u8>, payload: Option<Json>) -> Result<Case, String> { let t = trace::trace(&pdf).map_err(|e| format!("{name}: {e}"))?; let boxes = bars(&t); let marks = t.pages.iter().enumerate().flat_map(|(p, s)| s.items.iter().filter_map(move |i| if let Item::Shape(s) = i { Some(mark(p, &frame(&s.segs))) } else { None })).collect(); let faces = t.faces.clone(); let all: usize = t.pages.iter().flat_map(|p| &p.items).map(|i| if let Item::Text(l) = i { l.chars.iter().filter(|c| c.0 != ' ').count() } else { 0 }).sum(); let shapes = t.pages.iter().map(|s| s.items.iter().enumerate().filter_map(|(i, x)| if let Item::Shape(x) = x { Some((i, x.clone())) } else { None }).collect()).collect(); let slots = sketch::shell(t).slots; let hidden = all.saturating_sub(slots.iter().flat_map(|s| &s.lines).flat_map(|l| &l.pieces).flat_map(|p| &p.chars).filter(|c| c.0 != ' ').count()); Ok(Case { hidden, whole: slots.clone(), shapes, used: false, lang: String::new(), marks, faces, name: name.into(), payload, slots, boxes, pdf }) }
}
/// Every field with the way to it, as parts of its name.
type Way = Vec<String>;
fn leaves(j: &Json, at: &mut Way, o: &mut BTreeMap<Way, Json>) {
    match j {
        Json::Obj(v) => for (k, x) in v { at.push(k.to_string()); leaves(x, at, o); at.pop(); },
        Json::Arr(v) => {
            for (i, x) in v.iter().enumerate() { at.push(format!("#{i}")); leaves(x, at, o); at.pop(); }
            // Or only those of a kind.
            if v.len() > 2 { if let Some(Json::Obj(f)) = v.first() { for (k, _) in f.iter() {
                let say = |x: &Json| match x.get(k) { Some(Json::Num(n)) if n.fract() == 0.0 => Some(format!("{n}")), Some(Json::Str(s)) => Some(quoted(s)), _ => None };
                let kinds: Vec<Option<String>> = v.iter().map(say).collect(); let few: HashSet<&Option<String>> = kinds.iter().collect(); if few.contains(&None) || few.len() > 6 || few.len() * 3 > v.len() * 2 { continue; }
                for kind in few { let kind = kind.as_ref().unwrap(); at.push(format!("=only(%, {}, {kind})", quoted(k))); for (i, x) in v.iter().filter(|x| say(x).as_ref() == Some(kind)).enumerate() { at.push(format!("#{i}")); if let Json::Obj(o2) = x { for (k2, y) in o2.iter() { if k2 != k && !matches!(y, Json::Obj(_) | Json::Arr(_) | Json::Null) { at.push(k2.to_string()); o.insert(at.clone(), y.clone()); at.pop(); } } } at.pop(); } at.pop(); }
            } } }
            // Reports like to show lists from the highest to the lowest.
            if let (true, Some(Json::Obj(f))) = (v.len() > 2, v.first()) { for (k, _) in f.iter() { if v.iter().all(|x| x.get(k).and_then(Json::num).is_some()) { for down in [true, false] {
                let mut l: Vec<&Json> = v.iter().collect(); l.sort_by(|a, b| { let c = a.get(k).unwrap().num().unwrap().total_cmp(&b.get(k).unwrap().num().unwrap()); if down { c.reverse() } else { c } });
                at.push(format!("@{}{k}", if down { '-' } else { '+' })); for (i, x) in l.into_iter().enumerate() { at.push(format!("#{i}")); if let Json::Obj(o2) = x { for (k, y) in o2.iter() { if !matches!(y, Json::Obj(_) | Json::Arr(_) | Json::Null) { at.push(k.to_string()); o.insert(at.clone(), y.clone()); at.pop(); } } } at.pop(); } at.pop();
            } } } }
        }
        Json::Null => {} _ => { o.insert(at.clone(), j.clone()); }
    }
    derived(j, at, o);
}
/// What reports work out themselves: differences inside of a record, sums of a column, and the difference of sums.
fn derived(j: &Json, at: &mut Way, o: &mut BTreeMap<Way, Json>) {
    let nums = |j: &Json| -> Vec<(String, f64)> { match j { Json::Obj(v) => v.iter().filter_map(|(k, x)| Some((quoted(k), x.num()?))).collect(), Json::Arr(v) => v.iter().enumerate().filter_map(|(i, x)| Some(((i + 1).to_string(), x.num()?))).collect(), _ => vec![] } };
    let mut put = |k: String, v: f64, at: &mut Way| { at.push(k); o.insert(at.clone(), Json::Num(v)); at.pop(); };
    let n = nums(j);
    if n.len() > 1 && n.len() < 5 { for a in &n { for b in &n { if a.0 != b.0 { put(format!("=less(%, {}, {})", a.0, b.0), a.1 - b.1, at); } } } }
    if n.len() > 1 { put("=total(%)".into(), n.iter().map(|x| x.1).sum(), at); }
    if let Json::Arr(v) = j { if !v.is_empty() && v.iter().all(|x| matches!(x, Json::Obj(_) | Json::Arr(_))) {
        let l: Vec<Vec<(String, f64)>> = v.iter().map(nums).collect();
        let sum = |k: &str| l.iter().map(|r| r.iter().find(|x| x.0 == k).map(|x| x.1)).sum::<Option<f64>>();
        let keys: Vec<(String, f64)> = l[0].iter().filter_map(|k| Some((k.0.clone(), sum(&k.0)?))).collect();
        for a in &keys { put(format!("=total(%, {})", a.0), a.1, at); if keys.len() < 5 { for b in &keys { if a.0 != b.0 { put(format!("=(total(%, {}) - total(%, {}))", a.0, b.0), a.1 - b.1, at); } } } }
    } }
}
/// What the script needs to work that out.
const WORKED: &str = "-- What the report works out itself.\nlocal function less(r, a, b) if r and r[a] and r[b] then return r[a] - r[b] end end\nlocal function total(l, k) local s = 0 for _, v in ipairs(l or {}) do s = s + (k == nil and v or type(v) == \"table\" and v[k] or 0) end return s end\nlocal function only(l, k, v) local o = {} for _, x in ipairs(l or {}) do if x[k] == v then o[#o + 1] = x end end return o end\n";
fn lua(w: &Way) -> String { let mut s = String::from("payload"); for (n, p) in w.iter().enumerate() { if let Some(e) = p.strip_prefix('=') { s = e.replace('%', &s); } else if let Some(i) = p.strip_prefix('#') { s += &format!("[{}]", i.parse::<usize>().unwrap_or(0) + 1); if n + 1 < w.len() { s = format!("({s} or {{}})"); } } else if let Some(k) = p.strip_prefix('@') { s = format!("sorted({s}, {}, {})", quoted(&k[1..]), k.starts_with('-')); } else { let k = key(p); if k.starts_with('[') { s += &k; } else { s += "."; s += &k; } } } s }
fn dotted(w: &Way) -> Option<String> { w.iter().all(|p| !p.starts_with(['#', '@', '=']) && !p.contains(['.', '{', '}'])).then(|| w.join(".")) }
fn shown(v: &Json, how: char) -> Option<String> {
    if how == 's' { return match v { Json::Str(s) => Some(s.to_string()), Json::Num(n) => Some(format!("{n}")), _ => None }; }
    let n = v.num()?; let r = (n + 0.5).floor();
    Some(match how { '0' => format!("{r}"), '1' => format!("{n:.1}"), '2' => format!("{n:.2}"), _ => { let d = format!("{}", r.abs()); let mut s = String::new(); for (i, c) in d.chars().enumerate() { if i > 0 && (d.len() - i) % 3 == 0 { s.push(','); } s.push(c); } if r < 0.0 { format!("-{s}") } else { s } } })
}
/// A way that the first person has and this one doesn't is right where the text is missing too.
fn suits(a: &BTreeMap<Way, Json>, w: &Way, said: Option<&str>, how: char) -> bool { match (a.get(w), said) { (_, None) => true, (None, Some(_)) => false, (Some(v), Some(s)) => shown(v, how).as_deref() == Some(s) } }
fn meets(v: &Json, b: &str) -> bool { match (band(b), v.num()) { (Some((a, z)), Some(n)) => { let n = (n + 0.5).floor(); a <= n && n <= z } _ => shown(v, 's').is_some_and(|s| b.split('|').any(|b| s.eq_ignore_ascii_case(b.trim()))) } }

/// A field with few values that each have a name: 1 is always called this, 2 always that.
fn kinds(f: &Fields, said: &[Option<String>], words: &HashSet<String>) -> Option<Way> {
    let names: HashSet<&String> = said.iter().flatten().collect(); let n = said.iter().flatten().count(); if names.iter().any(|n| n.chars().any(|c| c.is_ascii_digit()) || n.chars().count() > 60) || names.len() < 2 || n < names.len() + 3 { return None; }
    let c: Vec<Way> = f.ways.iter().filter(|w| { let mut m: HashMap<String, &String> = HashMap::new(); let mut back: HashMap<&String, String> = HashMap::new(); said.iter().zip(&f.all).all(|(x, a)| { let Some(x) = x else { return true }; let Some(v) = a.get(*w).and_then(|v| shown(v, 's')) else { return false }; !(v.chars().count() > 1 && x.contains(&v)) && **m.entry(v.clone()).or_insert(x) == *x && *back.entry(x).or_insert(v.clone()) == v }) }).cloned().collect();
    f.best(c, words, None).map(|x| x.0)
}
/// A whole number that follows a field in a straight line, for enough people that it can't be chance.
fn scaled<'a>(ways: impl Iterator<Item = &'a Way>, f: &Fields, said: &[Option<String>]) -> Option<(Way, f64, f64)> {
    let v: Vec<Option<f64>> = said.iter().map(|x| x.as_ref().and_then(|x| x.parse::<f64>().ok())).collect();
    if said.iter().zip(&v).any(|(a, b)| a.is_some() && b.is_none()) || v.iter().flatten().any(|x| x.fract() != 0.0) { return None; }
    let kinds: HashSet<i64> = v.iter().flatten().map(|x| *x as i64).collect(); if kinds.len() < 4 { return None; }
    let mut o: Vec<(usize, Way, f64, f64)> = ways.filter_map(|w| { let p: Vec<(f64, f64)> = v.iter().zip(&f.all).filter_map(|(v, a)| v.map(|v| a.get(w).and_then(Json::num).map(|x| (x, v)))).collect::<Option<_>>()?; let (a, b) = line(&p, 0.56)?;
        // A share of something: through nothing, if that fits as well.
        let k = p.iter().map(|q| q.0 * q.1).sum::<f64>() / p.iter().map(|q| q.0 * q.0).sum::<f64>(); let whole = (1..=1000).map(|n| 100.0 / n as f64).find(|h| (h - k).abs() < 0.02 * k.abs().max(0.01) && p.iter().all(|q| ((q.0 * h + 0.5).floor() - q.1).abs() < 0.01));
        let (a, b) = whole.map_or((a, b), |h| (h, 0.0)); if !p.iter().all(|q| ((a * q.0 + b + 0.5).floor() - q.1).abs() < 0.01) { return None; }
        Some((w.len() + if b != 0.0 { 5 } else { 0 }, w.clone(), a, b)) }).collect();
    o.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1))); o.into_iter().next().map(|x| (x.1, x.2, x.3))
}
struct Fields { all: Vec<BTreeMap<Way, Json>>, ways: Vec<Way> }
impl Fields {
    fn new(p: &[&Json]) -> Fields { let all: Vec<BTreeMap<Way, Json>> = p.iter().map(|j| { let mut o = BTreeMap::new(); leaves(j, &mut vec![], &mut o); o }).collect(); let ways = all.first().map_or(vec![], |f| f.keys().cloned().collect()); Fields { all, ways } }
    /// How many of these words name the thing that a field belongs to: a part of its way, or a value beside it.
    fn near(&self, w: &Way, words: &HashSet<String>) -> usize {
        let low = |s: &str| s.to_lowercase();
        let own = w.iter().filter(|p| words.contains(&low(p.trim_start_matches(['@', '-', '+'])))).count();
        let up = &w[..w.len().saturating_sub(1)];
        let beside = if w.iter().any(|p| p.starts_with('#')) { self.all[0].iter().filter(|(k, _)| k.len() == w.len() && k[..k.len() - 1] == *up && *k != w).filter(|(_, v)| v.str().is_some_and(|s| words.contains(&low(s)))).count() } else { 0 };
        own * 2 + beside * 2
    }
    /// The likeliest of several, and whether another is as likely.
    fn best(&self, c: Vec<Way>, words: &HashSet<String>, like: Option<&str>) -> Option<(Way, bool)> {
        let mut v: Vec<(usize, usize, Way)> = c.into_iter().map(|w| { let named = like.is_some_and(|l| w.last().is_some_and(|k| k.eq_ignore_ascii_case(l))) as usize; ((self.near(&w, words) + named) * 4 + 9 - if w.iter().any(|p| p.starts_with(['@', '='])) { 3 } else { 0 }, w.len(), w) }).collect();
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let same = v.len() > 1 && v[0].0 == v[1].0 && v[0].1 == v[1].1 && self.all.iter().any(|a| a.get(&v[0].2) != a.get(&v[1].2));
        v.into_iter().next().map(|x| (x.2, same))
    }
}
/// The same place in another PDF. Words that everybody has, in the same order, divide a page; between them
/// texts belong together that are equally far from the left (or from the right), in the same size, one after another.
fn beside(base: &[Slot], other: &[Slot], common: &HashSet<(usize, String)>, wander: &HashSet<(usize, String)>, still: &HashSet<(usize, String)>) -> Vec<Option<usize>> {
    let mut out = vec![None; base.len()];
    let left = |s: &Slot| (s.lines[0].x.round() as i64, (s.lines[0].pieces[0].size * 5.0).round() as i64);
    let near = |a: (i64, i64), b: (i64, i64)| (a.0 - b.0).abs() <= 1 && a.1 == b.1;
    let right = |s: &Slot| (s.lines[0].end.round() as i64, left(s).1);
    let mid = |s: &Slot| (((s.lines[0].x + s.lines[0].end) / 2.0).round() as i64, left(s).1);
    let order = |v: &[Slot], p: usize| {
        let mut l: Vec<usize> = (0..v.len()).filter(|i| v[*i].page == p && !wander.contains(&(p, even(&v[*i].words)))).collect(); l.sort_by(|a, b| v[*a].lines[0].y.total_cmp(&v[*b].lines[0].y));
        // Cells of one row may begin at other heights.
        let (mut row, mut low, mut o) = (0usize, f64::MIN, vec![]);
        for i in l { let s = &v[i]; let z = s.lines[0].pieces[0].size; if s.lines[0].y - z * 0.6 >= low { row += 1; } low = low.max(s.lines.last().unwrap().y + z * 0.22); o.push((row, i)); }
        o.sort_by(|a, b| a.0.cmp(&b.0).then(v[a.1].lines[0].x.total_cmp(&v[b.1].lines[0].x)).then(v[a.1].lines[0].y.total_cmp(&v[b.1].lines[0].y))); o.into_iter().map(|x| x.1).collect::<Vec<_>>()
    };
    for p in 0..base.iter().map(|s| s.page + 1).max().unwrap_or(0) {
        let (a, b) = (order(base, p), order(other, p));
        // Dividers: pairs with rising places.
        let mut cuts: Vec<(usize, usize)> = vec![]; let mut from = 0;
        for (i, x) in a.iter().enumerate() { let w = even(&base[*x].words); if !common.contains(&(p, w.clone())) { continue; } if let Some(j) = (from..b.len()).find(|j| even(&other[b[*j]].words) == w && (near(left(&base[*x]), left(&other[b[*j]])) || near(right(&base[*x]), right(&other[b[*j]])))) { cuts.push((i, j)); out[*x] = Some(b[j]); from = j + 1; } }
        // The same words in the same place are the same text, whatever the columns say.
        for x in &a { let s = &base[*x]; if out[*x].is_some() { continue; } let w = even(&s.words);
            // A label may go a little to the side with the value beside it.
            if common.contains(&(p, w.clone())) { let alike = |v: &[Slot], l: &[usize]| l.iter().copied().filter(|i| even(&v[*i].words) == w).collect::<Vec<_>>(); let (m, n) = (alike(base, &a), alike(other, &b)); if let ([_], [j]) = (&m[..], &n[..]) { let (l, o) = (&s.lines[0], &other[*j].lines[0]); if (l.y - o.y).abs() < 0.2 && (l.x - o.x).abs() < 40.0 && !out.contains(&Some(*j)) { out[*x] = Some(*j); } } continue; }
            if !still.contains(&(p, w.clone())) { continue; }
            if let Some(j) = b.iter().find(|j| { let o = &other[**j]; near(left(s), left(o)) && (o.lines[0].y - s.lines[0].y).abs() < 1.0 && even(&o.words) == w && !out.contains(&Some(**j)) }) { out[*x] = Some(*j); } }
        cuts.push((a.len(), b.len())); let (mut i0, mut j0) = (0, 0);
        for (i, j) in cuts {
            let (s, t) = (&a[i0..i.max(i0)], &b[j0..j.max(j0)]); let mut taken: HashSet<usize> = out.iter().flatten().copied().collect();
            // A column is where most of the page stands in line: at the left, at the right, or in the middle.
            let keys = [&left as &dyn Fn(&Slot) -> (i64, i64), &right, &mid];
            let mut turn: Vec<(usize, usize, usize)> = s.iter().filter(|x| out[**x].is_none()).flat_map(|x| keys.iter().enumerate().map(|(n, key)| { let k = key(&base[*x]); (a.iter().filter(|y| near(key(&base[**y]), k)).count() + b.iter().filter(|y| near(key(&other[**y]), k)).count(), n, *x) }).collect::<Vec<_>>()).collect();
            turn.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
            for (_, n, x) in turn { if out[x].is_some() { continue; }
                let key = keys[n]; let k = key(&base[x]);
                let (g, h): (Vec<usize>, Vec<usize>) = (s.iter().copied().filter(|y| out[*y].is_none() && near(key(&base[*y]), k)).collect(), t.iter().copied().filter(|y| !taken.contains(y) && near(key(&other[*y]), k)).collect());
                for (m, y) in g.iter().zip(&h) { out[*m] = Some(*y); taken.insert(*y); }
            }
            (i0, j0) = (i + 1, j + 1);
        }
    }
    for (i, s) in base.iter().enumerate() { let w = (s.page, even(&s.words)); if wander.contains(&w) { out[i] = other.iter().position(|o| o.page == w.0 && even(&o.words) == w.1); } }
    out
}

impl Moving {
    /// The language of a person's report, and the field that says it.
    fn speech(&self, c: &Case) -> (String, Option<Way>) {
        if let Some(j) = &c.payload { let mut o = BTreeMap::new(); leaves(j, &mut vec![], &mut o);
            for (w, v) in &o { if let (Some(k), Some(s)) = (w.last(), v.str()) { if ["lang", "language", "locale", "culture"].contains(&&*k.to_lowercase()) && (2..=7).contains(&s.len()) && !w.iter().any(|p| p.starts_with(['#', '@', '='])) { return (s.to_lowercase().replace('_', "-"), Some(w.clone())); } } } }
        (self.library.as_ref().map_or(String::new(), |l| l.lang(l.tongue(&c.slots.iter().map(|s| even(&s.words)).collect::<Vec<_>>())).to_lowercase()), None)
    }
    /// Headings and labels in the other languages, as the originals have them.
    fn tongues(&self, mut s: String, map: &Map, words: &[(String, String)], open: &mut Vec<String>) -> String {
        let base = &self.cases[0]; let own = if base.lang.is_empty() { "en".to_string() } else { base.lang.clone() };
        let mut langs: Vec<String> = vec![]; for c in &self.cases { if c.lang != base.lang && !c.lang.is_empty() && !langs.contains(&c.lang) { langs.push(c.lang.clone()); } }
        let way = self.speech(base).1;
        if let (Some(w), true) = (&way, !langs.is_empty()) {
            // The page has to know the payload before it chooses.
            if let Some(i) = s.find("page{ ") { if s[i..].starts_with(&format!("page{{ lang = {}, ", quoted(&own))) { s = s.replacen(&format!("page{{ lang = {}, ", quoted(&own)), "page{ ", 1); } }
            if let Some(i) = s.find("texts(\"words\"") { s.insert_str(i, &format!("page{{ lang = string.lower({} or {}) }}\n", lua(w), quoted(&own))); }
        } else if !langs.is_empty() { open.push(format!("there are reports in {}, and no field of the payload says which language to use. Ask how it is known", langs.join(", "))); }
        if langs.is_empty() { return s; }
        let bound = |id: &str| map.values.iter().any(|v| v.0 == id) || map.entries.iter().any(|e| e.at == id);
        let mut cells: HashMap<&str, Vec<String>> = HashMap::new(); let mut missing = 0;
        for l in &langs { let c = self.cases.iter().filter(|c| c.lang == *l).max_by_key(|c| (c.payload.is_some(), c.slots.len())).unwrap(); let at = beside(&base.slots, &c.slots, &HashSet::new(), &HashSet::new(), &HashSet::new());
            let mut all = BTreeMap::new(); if let Some(j) = &c.payload { leaves(j, &mut vec![], &mut all); }
            for (id, w) in words { let mut t = String::new(); if !bound(id) { if let Some(o) = base.slots.iter().position(|s| s.id == *id).and_then(|i| at[i]).map(|j| &c.slots[j]) { t = o.words.clone();
                    // The same names in braces, each in place of what this person has there.
                    let mut rest = &**w; while let Some(i) = rest.find('{') { rest = &rest[i + 1..]; let Some(e) = rest.find('}') else { break }; let n = &rest[..e]; let name = n.rsplit_once('.').filter(|x| x.1.len() == 1 && "012".contains(x.1)).map_or(n, |x| x.0); if let Some(v) = all.iter().find(|(w, _)| w.join(".").replace(['#', '@', '=', '%', '"', '(', ')', ',', ' ', '-', '*', '+'], "") == name || dotted(w).as_deref() == Some(n)).and_then(|x| ['s', '0', '1', '2'].into_iter().filter_map(|h| shown(x.1, h)).find(|v| whole(&t, v))) { t = t.replacen(&v, &format!("{{{n}}}"), 1); } }
                } else { missing += 1; } } cells.entry(id).or_default().push(t); }
        }
        if missing > 0 { open.push(format!("{missing} labels weren't found in the originals of {}. Look at the empty cells of the table \"words\"", langs.join(", "))); }
        // Into the table, a column for each.
        let Some(i) = s.find("texts(\"words\", ") else { return s }; let Some((table, used)) = super::places::string(&s, i + 15) else { return s };
        let mut rows = super::places::rows(&table); if let Some(h) = rows.first_mut() { h.extend(langs.iter().cloned()); let n = h.len() - langs.len(); if let Some(x) = h.get_mut(n - 1) { *x = own.clone(); } }
        for r in rows.iter_mut().skip(1) { let id = r[0].clone(); match cells.get(&*id) { Some(c) => r.extend(c.iter().cloned()), None => r.extend(langs.iter().map(|_| String::new())) } }
        let text = rows.iter().map(|r| r.iter().map(|c| pdf::cell(c)).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("\n");
        s.replace_range(i + 15..used, &pdf::long(&format!("\n{text}"))); s
    }
    /// Files of any kind, told apart by what they are.
    pub fn take(&mut self, files: &[(String, Vec<u8>)], rules: Option<&Json>) -> Result<(), String> {
        let stem = |n: &str| { let f = n.rsplit(['/', '\\']).next().unwrap_or(n); f.rsplit_once('.').map_or(f, |s| s.0).to_string() };
        let pdfs: Vec<String> = files.iter().filter(|f| f.1.starts_with(b"%PDF")).map(|f| stem(&f.0)).chain(self.cases.iter().map(|c| c.name.clone())).collect();
        let mut texts: Vec<(String, Vec<u8>)> = vec![];
        for (n, b) in files.iter().filter(|f| f.1.starts_with(b"%PDF")) { let c = Case::new(&stem(n), b.clone(), None)?; match self.cases.iter_mut().find(|x| x.name == c.name) { Some(x) => { let p = x.payload.take(); *x = Case { payload: p, ..c } } None => self.cases.push(c) } }
        for (n, b) in files.iter().filter(|f| !f.1.starts_with(b"%PDF")) {
            // The real font has every letter. It helps out where the letters of the PDFs end, which know the old distances best.
            if [".ttf", ".otf", ".woff"].iter().any(|e| n.to_lowercase().ends_with(e)) { lilavati_core::fonts::add(b, Some(&format!("whole {}", stem(n)))).map_err(|e| format!("{n}: {e}"))?; self.fonts.push((format!("whole {}", stem(n)), b.clone())); continue; }
            let s = stem(n);
            if n.to_lowercase().ends_with(".json") && pdfs.contains(&s) { let j = Json::parse(&String::from_utf8_lossy(b)).map_err(|e| format!("{n}: {e}"))?; if let Some(c) = self.cases.iter_mut().find(|c| c.name == s) { c.payload = Some(j); } }
            else { texts.push((n.clone(), b.clone())); }
        }
        if !texts.is_empty() {
            let own = if let [(n, b)] = &texts[..] { if n.to_lowercase().ends_with(".csv") && rules.is_none() { Library::read(&String::from_utf8_lossy(b), "library").ok() } else { None } } else { None };
            self.library = Some(match own { Some(l) => l, None => { let r = crate::narrative::read(&texts, rules)?; if rules.is_none() { self.notes.push(format!("the rules for the narratives were guessed: {}. If the texts below aren't found, put them right and give them as rules (help with topic migrate)", r.rules)); } Library::read(&r.csv, "library")? } });
        }
        if self.cases.is_empty() { return Err("an old PDF is needed to begin with".into()); }
        for c in &mut self.cases { if self.learned.contains(&c.name) { c.used = true; } }
        Ok(())
    }
    /// The whole script from what is known now. Second: what couldn't be found out.
    pub fn build(&mut self, stem: &str) -> Result<(String, Vec<(String, Vec<u8>)>, Vec<String>), String> {
        let mut open: Vec<String> = vec![];
        // The one with data and the most words shows most.
        // Rules are learned in one language, that of the most people. The others give their words.
        let speech: Vec<String> = self.cases.iter().map(|c| self.speech(c).0).collect();
        let mut many: BTreeMap<String, usize> = BTreeMap::new(); for (c, l) in self.cases.iter().zip(&speech) { if c.payload.is_some() { *many.entry(l.clone()).or_default() += 1; } }
        for (c, l) in self.cases.iter_mut().zip(speech) { c.lang = l; }
        self.cases.sort_by_key(|c| (c.payload.is_none(), std::cmp::Reverse(many.get(&c.lang).copied().unwrap_or(0)), c.lang.clone(), std::cmp::Reverse(c.slots.len()), std::cmp::Reverse(c.payload.as_ref().map_or(0, |j| { let mut o = BTreeMap::new(); leaves(j, &mut vec![], &mut o); o.keys().flat_map(|w| w.iter().filter(|p| p.starts_with("=only("))).collect::<HashSet<_>>().len() })), c.hidden));
        for c in &mut self.cases { c.used = true; }
        let with: Vec<usize> = (0..self.cases.len()).filter(|i| self.cases[*i].payload.is_some() && self.cases[*i].lang == self.cases[0].lang).collect();
        for c in &mut self.cases { c.slots = c.whole.clone(); }
        let spills = self.spilled();
        let base = &self.cases[0];
        let mut f = Fields::new(&with.iter().map(|i| self.cases[*i].payload.as_ref().unwrap()).collect::<Vec<_>>());
        let once = |c: &Case| -> HashMap<(usize, String), usize> { let mut m: HashMap<(usize, String), usize> = HashMap::new(); for s in &c.slots { *m.entry((s.page, even(&s.words))).or_default() += 1; } m.into_iter().collect() };
        let mut common = once(base); for i in &with { let o = once(&self.cases[*i]); common.retain(|w, n| o.get(w) == Some(n)); }
        let mut common: HashSet<(usize, String)> = common.into_keys().collect();
        // Words that are data can stand in another row.
        { let data: HashSet<String> = f.all.iter().flat_map(|a| a.values()).filter_map(|v| shown(v, 's')).map(|v| even(&v)).collect();
          let spot = |c: &Case, w: &(usize, String)| c.slots.iter().filter(|s| s.page == w.0 && even(&s.words) == w.1).map(|s| (s.lines[0].x, s.lines[0].y)).collect::<Vec<_>>();
          common.retain(|w| !data.contains(&w.1) || { let a = spot(base, w); a.len() == 1 && with.iter().all(|k| { let b = spot(&self.cases[*k], w); b.len() == 1 && (a[0].0 - b[0].0).abs() < 0.5 && (a[0].1 - b[0].1).abs() < 0.5 }) }); }
        // Words that everybody has once, each time somewhere else, as the names of points in a chart.
        let mut wander: HashSet<(usize, String)> = HashSet::new();
        { let sites: Vec<HashMap<(usize, String), Vec<(f64, f64)>>> = with.iter().map(|k| { let mut m: HashMap<_, Vec<_>> = HashMap::new(); for s in self.cases[*k].slots.iter().filter(|s| s.lines.len() == 1) { m.entry((s.page, even(&s.words))).or_default().push(((s.lines[0].x + s.lines[0].end) / 2.0, s.lines[0].y)); } m }).collect();
          if with.len() > 3 { for (w, _) in once(base).into_iter().filter(|x| x.1 == 1) { let v: Vec<(f64, f64)> = sites.iter().filter_map(|m| m.get(&w).filter(|l| l.len() == 1).map(|l| l[0])).collect(); if v.len() * 4 < with.len() * 3 { continue; } let far = |f: &dyn Fn(&(f64, f64)) -> f64| v.iter().map(f).fold(f64::MIN, f64::max) - v.iter().map(f).fold(f64::MAX, f64::min); if far(&|p| p.0) > 4.0 && far(&|p| p.1) > 4.0 { wander.insert(w); } } }
          for p in 0..base.shapes.len() { if wander.iter().filter(|w| w.0 == p).count() < 3 { wander.retain(|w| w.0 != p); } } }
        // Words that not everybody has, but always in one place.
        let still: HashSet<(usize, String)> = { let mut m: HashMap<(usize, String), Vec<(f64, f64)>> = HashMap::new(); for k in &with { for s in &self.cases[*k].slots { m.entry((s.page, even(&s.words))).or_default().push((s.lines[0].x, s.lines[0].y)); } }
            m.into_iter().filter(|(_, v)| v.len() >= 3 && v.len() * 4 >= with.len() && v.iter().all(|p| (p.0 - v[0].0).abs() < 0.5 && (p.1 - v[0].1).abs() < 0.5)).map(|x| x.0).collect() };
        let to: Vec<Vec<Option<usize>>> = with.iter().map(|i| beside(&base.slots, &self.cases[*i].slots, &common, &wander, &still)).collect();
        // How long each list is for each person.
        let lens: Vec<HashMap<String, usize>> = f.all.iter().map(|a| { let mut m: HashMap<String, usize> = HashMap::new(); for w in a.keys() { for (n, q) in w.iter().enumerate() { if let Some(i) = q.strip_prefix('#').and_then(|i| i.parse::<usize>().ok()) { let e = m.entry(lua(&w[..n].to_vec())).or_default(); *e = (*e).max(i + 1); } } } m }).collect();
        let tongues: Vec<usize> = with.iter().map(|i| self.library.as_ref().map_or(0, |l| l.tongue(&self.cases[*i].slots.iter().map(|s| even(&s.words)).collect::<Vec<_>>()))).collect();
        let first = self.library.as_ref().map_or(0, |l| l.tongue(&base.slots.iter().map(|s| even(&s.words)).collect::<Vec<_>>()));
        let mut map = Map { lang: self.library.as_ref().map_or(String::new(), |l| l.lang(first).into()), ..Map::default() };
        let mut slots = base.slots.clone();
        let mut rounded: Vec<(Way, f64, f64)> = vec![]; let mut called: Vec<(usize, Way, Vec<(String, String)>)> = vec![];
        for s in &mut slots { if s.kind == "field" { s.kind = "label"; } s.name.clear(); }
        // A line that ends where the next word had room in somebody's report ends on purpose.
        for (i, s) in slots.iter_mut().enumerate() { if s.lines.len() < 2 || s.words.contains('\n') { continue; }
            let most = to.iter().enumerate().filter_map(|(k, t)| t[i].map(|j| &self.cases[with[k]].slots[j])).flat_map(|o| o.lines.iter().map(|l| l.end - l.x)).fold(0.0, f64::max);
            let count: Vec<usize> = s.lines.iter().map(|l| l.pieces.iter().flat_map(|p| p.chars.iter().map(|c| c.0)).collect::<String>().split_whitespace().count()).collect();
            let mut w = s.words.split(' ').map(String::from).collect::<Vec<_>>(); if w.len() != count.iter().sum::<usize>() { continue; }
            let mut at = 0; for (n, l) in s.lines.iter().enumerate().take(s.lines.len() - 1) { at += count[n]; let next = &s.lines[n + 1]; let long: f64 = next.pieces.iter().flat_map(|p| p.chars.iter().map(|c| c.0)).collect::<String>().split_whitespace().next().map_or(0, |w| w.chars().count()) as f64 * (next.end - next.x) / next.pieces.iter().map(|p| p.chars.len()).sum::<usize>().max(1) as f64; if l.end - l.x + long * 1.15 + l.pieces[0].size * 0.3 < most { w[at - 1] += "\n"; } }
            s.words = w.join(" ").replace("\n ", "\n");
        }
        let row = |s: &Slot| -> HashSet<String> { base.slots.iter().filter(|o| o.page == s.page && (o.lines[0].y - s.lines[0].y).abs() < 14.0).flat_map(|o| { let w = plain_words(&o.words).to_lowercase(); let w = w.trim_end_matches('*').trim().to_string(); let mut v: Vec<String> = w.split_whitespace().next().map(|x| x.to_string()).into_iter().collect(); v.push(w); v }).collect() };
        let mut named: HashMap<usize, HashSet<String>> = HashMap::new();
        let mut used = HashSet::new(); let (mut doubtful, mut nothing) = (0, 0);
        let braces: Vec<String> = self.library.as_ref().map_or(vec![], |l| { let mut o: Vec<String> = l.src.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0.to_string()).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_')).collect(); o.sort(); o.dedup(); o });
        // Narratives: which row of the library stood here, for each person.
        if let Some(l) = &self.library { for (i, s) in base.slots.iter().enumerate() {
            let w = even(&s.words); if w.is_empty() { continue; }
            let hits = l.all(&w, first);
            let Some(h) = hits.iter().find(|h| !used.contains(&(h.row, h.part))).or(hits.first()) else { if s.kind == "narrative" && w.split(' ').count() > 7 { nothing += 1; if let Some((k, r, _, t)) = l.near(&w, first).filter(|n| n.0 > 0.55) { open.push(format!("{} on page {}: nearly ({:.0} %) the narrative {}. Here: \"{}\" There: \"{}\"", s.id, s.page + 1, k * 100.0, l.facts(r).iter().map(|f| format!("{} {}", f.0, f.1)).collect::<Vec<_>>().join(", "), clip(&w), clip(t))); } } continue };
            used.insert((h.row, h.part));
            let facts = l.facts(h.row);
            // The rows that others had in this place, those that agree in most.
            let others: Vec<Option<Vec<(String, String)>>> = to.iter().enumerate().map(|(k, t)| { let o = &self.cases[with[k]].slots[t[i]?]; let v = l.all(&even(&o.words), tongues[k]); v.iter().filter(|x| x.part == h.part).map(|x| l.facts(x.row)).max_by_key(|x| x.iter().filter(|a| facts.contains(a)).count()) }).collect();
            let still: HashSet<String> = facts.iter().filter(|(k, v)| band(v).is_none() && others.iter().flatten().all(|o| o.iter().any(|x| x.0 == *k && x.1 == *v))).map(|x| x.1.to_lowercase()).collect();
            let mut words = row(s); words.extend(still.iter().cloned()); named.insert(i, still.clone());
            let mut e = Entry { at: s.id.clone(), part: h.part, facts: vec![] }; let mut parents: Vec<Way> = vec![];
            for (k, v) in &facts {
                let moves = band(v).is_some() || v.contains('|') || v.parse::<f64>().is_ok() || !still.contains(&v.to_lowercase());
                if !moves || with.is_empty() { e.facts.push((k.clone(), literal(v))); continue; }
                let c: Vec<Way> = f.ways.iter().filter(|w| others.iter().zip(&f.all).all(|(o, a)| o.as_ref().and_then(|o| o.iter().find(|x| x.0 == *k)).is_none_or(|x| a.get(*w).is_some_and(|v| meets(v, &x.1))))).cloned().collect();
                let kin: Vec<Way> = c.iter().filter(|w| parents.contains(&w[..w.len() - 1].to_vec())).cloned().collect(); let c = if kin.is_empty() { c } else { kin };
                match f.best(c, &still, Some(k)) { Some((w, same)) => { if same { doubtful += 1; } parents.push(w[..w.len() - 1].to_vec()); e.facts.push((k.clone(), lua(&w))); } None if band(v).is_none() && others.iter().flatten().all(|o| o.iter().any(|x| x.0 == *k && x.1 == *v)) => e.facts.push((k.clone(), literal(v))), None => { e.facts.push((k.clone(), literal(v))); open.push(format!("{} on page {}: no field of the payload is always within {k} {v}. It is worked out from others: write that in Lua in the table `from`", s.id, s.page + 1)); } }
            }
            // What fills the braces.
            for (n, v) in &h.fills { if map.fills.iter().any(|x| x.0 == *n) || parents.iter().any(|p| { let mut w = p.clone(); w.push(n.clone()); f.ways.contains(&w) }) { continue; }
                let c: Vec<Way> = f.ways.iter().filter(|w| f.all.first().is_some_and(|_| to.iter().enumerate().all(|(k, t)| { let Some(j) = t[i] else { return true }; let o = &self.cases[with[k]].slots[j]; l.all(&even(&o.words), tongues[k]).iter().find_map(|x| x.fills.iter().find(|y| y.0 == *n).map(|y| y.1.clone())).is_none_or(|v| suits(&f.all[k], w, Some(&v), 's')) }))).cloned().collect();
                match f.best(c, &HashSet::new(), Some(n.rsplit('.').next().unwrap_or(n))).filter(|_| !with.is_empty()) { Some((w, _)) => map.fills.push((n.clone(), lua(&w))), None => { map.fills.push((n.clone(), quoted(v))); if !with.is_empty() { open.push(format!("{{{n}}} in the narratives was \"{v}\": no field has it. Write how it is worked out in the table `filled`")); } } }
            }
            // A name in braces can mean another field in each place: that beside the field that chose the text.
            let mut beside_it: Vec<String> = vec![];
            for n in &braces { if let Some(w) = parents.iter().map(|p| { let mut w: Way = p.clone(); w.push(n.clone()); w }).find(|w| f.ways.contains(w)) { beside_it.push(format!("{} = {}", key(n), lua(&w))); } }
            if !beside_it.is_empty() { e.facts.push(("_fill".into(), format!("{{ {} }}", beside_it.join(", ")))); }
            map.entries.push(e);
        } }
        // Braces that only other texts have.
        if let (Some(l), false) = (&self.library, with.is_empty()) { let mut rest = &*l.src; while let Some(i) = rest.find('{') { rest = &rest[i + 1..]; let Some(e) = rest.find('}') else { break }; let n = &rest[..e]; if n.is_empty() || n.len() > 60 || !n.chars().all(|c| c.is_alphanumeric() || "._-".contains(c)) || map.fills.iter().any(|x| x.0 == n) || map.entries.iter().any(|e| e.facts.iter().any(|f| f.0 == "_fill" && f.1.contains(&format!("{} = ", key(n))))) { continue; }
            let last = n.rsplit('.').next().unwrap_or(n); let c: Vec<Way> = f.ways.iter().filter(|w| dotted(w).is_some_and(|d| d == n) || w.last().is_some_and(|k| k.eq_ignore_ascii_case(last))).cloned().collect();
            match f.best(c, &HashSet::new(), Some(last)) { Some((w, _)) => map.fills.push((n.into(), format!("{} or \"\"", lua(&w)))), None => open.push(format!("{{{n}}} is in the narratives, and no field is called that. Write how it is worked out in the table `filled`")) }
        } }
        // Everything else that is another word for another person.
        for (i, s) in slots.iter_mut().enumerate() {
            if map.entries.iter().any(|e| e.at == s.id) || with.is_empty() || wander.contains(&(s.page, even(&s.words))) { continue; }
            let said: Vec<Option<String>> = to.iter().enumerate().map(|(k, t)| t[i].map(|j| even(&self.cases[with[k]].slots[j].words))).collect();
            let own = even(&s.words);
            let moves = said.iter().any(|w| w.as_ref() != Some(&own));
            if !moves && with.len() > 2 { continue; }
            let words = row(&base.slots[i]);
            let mut best: Option<(Way, bool, char)> = None;
            for how in ['s', '0', '1', '2', ','] { if !own.chars().any(|c| c.is_ascii_digit()) && how != 's' { continue; } let c: Vec<Way> = f.ways.iter().filter(|w| said.iter().zip(&f.all).all(|(x, a)| suits(a, w, x.as_deref(), how))).cloned().collect(); if let Some((w, d)) = f.best(c, &words, None) { let sure = f.near(&w, &words); if best.as_ref().is_none_or(|b| f.near(&b.0, &words) < sure) { best = Some((w, d, how)); } } }
            if best.is_none() { if let Some((w, a, b)) = scaled(f.ways.iter(), &f, &said) { rounded.push((w.clone(), a, b)); best = Some((vec![format!("={} * {} + {}", pdf_num4(a), lua(&w), pdf_num4(b))], false, '0')); } }
            if best.is_none() && moves { if let Some(w) = kinds(&f, &said, &words) { let mut t: Vec<(String, String)> = said.iter().zip(&f.all).filter_map(|(x, a)| Some((match a.get(&w)? { Json::Num(n) => format!("{n}"), Json::Str(s) => quoted(s), _ => return None }, x.clone()?))).collect(); t.sort(); t.dedup(); called.push((map.values.len(), w.clone(), t)); best = Some((w, false, 's')); } }
            // One person alone proves little: a number is only taken if its name stands beside it.
            if let Some((w, d, how)) = best.filter(|b| moves || own.chars().any(char::is_alphabetic) && own.len() > 2 || f.near(&b.0, &words) > 0) { if d { doubtful += 1; } map.values.push((s.id.clone(), lua(&w), how)); continue; }
            // A field inside of a sentence.
            let mut all: Vec<Option<String>> = said.clone(); let mut mine = s.words.clone();
            let k0 = with.iter().position(|k| *k == 0);
            let mut ways: Vec<&Way> = f.ways.iter().filter(|w| dotted(w).is_some()).collect();
            ways.sort_by_key(|w| std::cmp::Reverse(f.all[0][*w].str().map_or(0, str::len)));
            for w in ways {
                let Some(name) = dotted(w) else { continue };
                let v: Vec<Option<String>> = f.all.iter().map(|a| a.get(w).and_then(|v| shown(v, 's')).filter(|v| v.chars().count() > 1)).collect();
                if v.iter().any(Option::is_none) || !all.iter().zip(&v).all(|(x, v)| x.as_ref().is_none_or(|x| whole(x, v.as_ref().unwrap()))) { continue; }
                for (x, v) in all.iter_mut().zip(&v) { if let Some(x) = x { *x = x.replace(v.as_ref().unwrap().as_str(), &format!("{{{name}}}")); } }
                if let Some(v) = k0.and_then(|k| v[k].clone()) { mine = mine.replace(&v, &format!("{{{name}}}")); }
            }
            // Single words and numbers of it, each from its own field.
            let cut: Vec<Option<Vec<String>>> = all.iter().map(|a| a.as_ref().map(|a| a.split(' ').map(String::from).collect())).collect();
            let many: HashSet<usize> = cut.iter().flatten().map(Vec::len).collect();
            if many.len() == 1 { let n = *many.iter().next().unwrap(); let mut near = words.clone(); near.extend(own.to_lowercase().split(' ').map(|w| w.trim_matches([':', ',', '.']).to_string())); near.insert(own.to_lowercase().split(':').next().unwrap_or("").into());
                let mut parts: Vec<String> = mine.replace('\n', "\n ").split(' ').map(String::from).collect(); let mut all2 = cut.clone();
                if parts.len() == n { for t in 0..n {
                    let plain = |s: &str| s.trim_matches(['*', '\n', ',', '.', ';', '(', ')']).to_string();
                    // 4.00/5 is a number and what always follows it.
                    let inner = |s: &str| -> Option<(String, String, String)> { let i = s.find(|c: char| c.is_ascii_digit())?; let e = s[i..].find(|c: char| !c.is_ascii_digit() && c != '.').map_or(s.len(), |e| e + i); Some((s[..i].into(), s[i..e].trim_end_matches('.').into(), s[e..].into())) };
                    let shapes: HashSet<Option<(String, String)>> = cut.iter().flatten().map(|c| inner(&plain(&c[t])).map(|x| (x.0, x.2))).collect();
                    let split = shapes.len() == 1 && shapes.iter().next().is_some_and(|x| x.as_ref().is_some_and(|x| !x.0.is_empty() || !x.1.is_empty()));
                    let bare = |s: &str| if split { inner(&plain(s)).map_or(String::new(), |x| x.1) } else { plain(s) };
                    let v: Vec<Option<String>> = cut.iter().map(|c| c.as_ref().map(|c| bare(&c[t]))).collect();
                    let kinds: HashSet<&String> = v.iter().flatten().collect(); if kinds.len() < 2 { continue; }
                    let mut found = None;
                    for how in ['s', '0', '1', '2', ','] { let c: Vec<Way> = f.ways.iter().filter(|w| v.iter().zip(&f.all).all(|(x, a)| suits(a, w, x.as_deref(), how))).cloned().collect(); if let Some((w, d)) = f.best(c, &near, None) { found = Some((w, d, how)); break; } }
                    if found.is_none() { if let Some((w, a, b)) = scaled(f.ways.iter(), &f, &v) { rounded.push((w.clone(), a, b)); found = Some((vec![format!("={} * ({} or 0) + {}", pdf_num4(a), lua(&w), pdf_num4(b))], false, '0')); } }
                    let Some((w, d, how)) = found else { continue }; if d { doubtful += 1; }
                    let name = w.join(".").replace(['#', '@', '=', '%', '"', '(', ')', ',', ' ', '-', '*', '+'], ""); let e = lua(&w);
                    let e = match how { 's' => e, '0' => format!("string.format(\"%.0f\", {e} or 0)"), '1' => format!("string.format(\"%.1f\", {e} or 0)"), '2' => format!("string.format(\"%.2f\", {e} or 0)"), _ => continue };
                    let name = if how == 's' { name } else { format!("{name}.{how}") };
                    if !map.fills.iter().any(|x| x.0 == name) { map.fills.push((name.clone(), format!("{e} or \"\""))); }
                    let b = bare(&parts[t]); parts[t] = parts[t].replacen(&b, &format!("{{{name}}}"), 1);
                    for c in all2.iter_mut().flatten() { c[t] = format!("{{{name}}}"); }
                } }
                all = all2.into_iter().map(|c| c.map(|c| c.join(" "))).collect(); mine = parts.join(" ").replace("\n ", "\n");
            }
            let left: HashSet<&String> = all.iter().flatten().collect();
            if left.len() <= 1 { s.words = mine; } else if moves { open.push(format!("{} on page {} is another text for each person, and neither a field nor a narrative says it: \"{}\"", s.id, s.page + 1, all.iter().flatten().take(3).map(|x| clip(x)).collect::<Vec<_>>().join("\" / \""))); }
        }
        for (i, s) in slots.iter().enumerate() { if wander.contains(&(s.page, even(&base.slots[i].words))) { continue; } let has: Vec<Option<bool>> = to.iter().map(|t| Some(t[i].is_some())).collect(); if has.iter().all(|h| *h == Some(true)) || map.values.iter().any(|v| v.0 == s.id && numbered(&v.1).is_some_and(|(a, n)| lens.iter().any(|l| l.get(&a).copied().unwrap_or(0) < n))) || row_mates(&base.slots, i).iter().any(|j| map.values.iter().any(|v| v.0 == base.slots[*j].id && numbered(&v.1).is_some_and(|(a, n)| lens.iter().any(|l| l.get(&a).copied().unwrap_or(0) < n)))) { continue; }
            // The things that the page speaks of come first.
            let here: HashSet<String> = map.entries.iter().filter(|e| base.slots.iter().any(|o| o.id == e.at && o.page == s.page)).flat_map(|e| e.facts.iter().map(|f| f.1.clone())).chain(map.values.iter().filter(|v| base.slots.iter().any(|o| o.id == v.0 && o.page == s.page)).map(|v| v.1.clone())).collect();
            let only = Fields { all: f.all.clone(), ways: f.ways.iter().filter(|w| here.contains(&lua(w))).cloned().collect() };
            // A text of the library says itself for which values it is.
            if let Some(w) = map.entries.iter().find(|e| e.at == s.id).and_then(|e| { let l = self.library.as_ref()?; let h = l.all(&even(&base.slots[i].words), first).into_iter().next()?; l.facts(h.row).into_iter().find_map(|(k, v)| { if !v.contains('|') { return None; } let x = e.facts.iter().find(|q| q.0 == k)?.1.clone(); let way = f.ways.iter().find(|w| lua(w) == x)?; let set: Vec<String> = v.split('|').map(|b| b.trim().to_string()).collect(); has.iter().zip(&f.all).all(|(h, a)| a.get(way).and_then(|v| shown(v, 's')).is_some_and(|q| set.iter().any(|b| b.eq_ignore_ascii_case(&q)) == h.unwrap_or(false))).then(|| format!("(({{ {} }})[tostring({x} or \"\")] or false)", set.iter().map(|k| format!("[{}] = true", quoted(k))).collect::<Vec<_>>().join(", "))) }) }) { map.whens.push((s.id.clone(), w)); continue; }
            if let Some((w, d)) = when(&only, &has, &row(&base.slots[i])).or_else(|| when(&f, &has, &row(&base.slots[i]))) { if d { doubtful += 1; } map.whens.push((s.id.clone(), w)); } }
        // Names for the values of a field are the same wherever the field is.
        for n in 0..called.len() { let (at, w, mut t) = called[n].clone(); for (_, o, u) in &called { if o.last() == w.last() && u.iter().all(|x| t.iter().all(|y| x.0 != y.0 || x.1 == y.1)) { t.extend(u.iter().cloned()); } } t.sort(); t.dedup(); map.values[at].1 = format!("({{ {} }})[{} or 0]", t.iter().map(|(k, v)| format!("[{k}] = {}", quoted(v))).collect::<Vec<_>>().join(", "), lua(&w)); }
        // The same kind of number is written the same way everywhere: 5 stands for 5.0 if others there have a decimal.
        let ending = |e: &str| e.rsplit(['.', ' ']).next().unwrap_or("").to_string();
        let ways: HashMap<String, char> = map.values.iter().filter(|v| "012,".contains(v.2)).map(|v| (ending(&v.1), v.2)).collect();
        for v in &mut map.values { if v.2 == 's' { if let Some(c) = ways.get(&ending(&v.1)) { let i = base.slots.iter().position(|s| s.id == v.0); let w = i.map(|i| even(&base.slots[i].words)).unwrap_or_default(); let after = w.split_once('.').map_or(0, |x| x.1.len()); if w.parse::<f64>().is_ok() && match c { '1' => after == 1, '2' => after == 2, _ => after == 0 } { v.2 = *c; } } } }
        // Lines end where all originals allow it. Texts in one column share their width.
        let col = |s: &Slot| (s.page, s.lines[0].x.round() as i64, (s.lines[0].pieces[0].size * 5.0).round() as i64);
        let mut rooms: HashMap<(usize, i64, i64), ([f64; 2], f64)> = HashMap::new();
        for c in self.cases.iter() { for s in &c.slots { let e = rooms.entry(col(s)).or_insert(([0.0, f64::MAX], 0.0)); e.0[0] = e.0[0].max(s.room[0]); if s.lines.len() > 1 { e.0[1] = e.0[1].min(s.room[1]); e.1 = s.lead; } } }
        // Between the longest line seen and the first word that had no room, the likeliest width leaves as much room at the right as at the left: of the box around it, or else of the page.
        let sheet = base.boxes.iter().map(|b| b.x + b.w).fold(0.0, f64::max);
        let likely = |s: &Slot, lo: f64, hi: f64| -> f64 { let (x, y) = (s.lines[0].x, s.lines[0].y);
            let mut around: Vec<(f64, f64)> = base.boxes.iter().filter(|b| b.page == s.page && b.w > 40.0 && b.x <= x && b.x + b.w > x + lo && b.y < y && b.y + b.h > y - 2.0).map(|b| (b.w * b.h, 2.0 * (b.x - x) + b.w)).collect(); around.push((f64::MAX, sheet - 2.0 * x)); around.sort_by(|a, b| a.0.total_cmp(&b.0));
            around.into_iter().map(|a| a.1).find(|w| *w > lo + 0.05 && *w < hi - 0.05).unwrap_or((lo + hi) / 2.0) };
        for (i, s) in slots.iter_mut().enumerate() { let (mut r, lead) = rooms[&col(s)];
            if s.lines.len() > 1 { let (mut lo, mut hi) = (s.room[0], s.room[1]); for (k, t) in to.iter().enumerate() { if let Some(j) = t[i] { let o = &self.cases[with[k]].slots[j]; if (o.lines[0].x - s.lines[0].x).abs() < 0.6 { lo = lo.max(o.room[0]); hi = hi.min(o.room[1]); } } } if lo < hi && hi < f64::MAX && !(r[0] < r[1] && r[0] >= lo && r[1] <= hi) { s.wide = likely(s, lo, hi); continue; } if lo > hi + s.lines[0].pieces[0].size * 2.0 && s.words.contains('\n') { r = [lo, f64::MAX]; } else if lo >= hi { continue; } }
            if r[0] < r[1] && r[1] < f64::MAX { s.wide = likely(s, r[0], r[1]); if s.lines.len() == 1 && lead > 0.0 { s.lead = lead; } } else {
            // It was always one line: there is room up to what stands beside it, or to where the texts of the page end.
            let x = s.lines[0].x; let all = || self.cases.iter().flat_map(|c| c.slots.iter()).filter(|o| o.page == s.page);
            let mates: Vec<(usize, f64)> = self.cases.iter().enumerate().flat_map(|(n, c)| c.slots.iter().filter(|o| col(o) == col(s)).map(move |o| (n, o.lines[0].y))).collect();
            let next = self.cases.iter().enumerate().flat_map(|(n, c)| c.slots.iter().map(move |o| (n, o))).filter(|(n, o)| o.page == s.page && o.lines[0].x > x + r[0].min(20.0) && mates.iter().any(|m| m.0 == *n && (m.1 - o.lines[0].y).abs() < 2.0)).map(|(_, o)| o.lines[0].x - 4.0).fold(f64::MAX, f64::min);
            let edge = all().flat_map(|o| &o.lines).map(|l| l.end).fold(0.0, f64::max);
            s.wide = (if next < f64::MAX { next } else { edge.max(x + r[0]) + 2.0 } - x).max(r[0] + 1.0);
        } }
        let mut t = trace::trace(&base.pdf)?;
        // A PDF has only the letters that it needs. Those of the others are put together.
        for c in &self.cases[1..] { for g in &c.faces {
            let fits = |f: &Typeface| { let both: Vec<bool> = g.letters.iter().filter_map(|(k, l)| f.letters.get(k).map(|m| (m.1 - l.1).abs() < 1e-3)).collect(); f.bold == g.bold && f.italic == g.italic && f.weight == g.weight && both.len() > 2 && both.iter().all(|b| *b) };
            if let Some(f) = t.faces.iter_mut().filter(|f| fits(f)).max_by_key(|f| f.letters.len()) { for (k, l) in &g.letters { f.letters.entry(*k).or_insert_with(|| l.clone()); } for (k, v) in &g.pairs { f.pairs.entry(*k).or_insert_with(|| v.clone()); } }
        } }
        // The whole font files have the rest.
        let mut helped = 0;
        for f in &mut t.faces { for (_, b) in &self.fonts { if f.complete(b) { helped += 1; break; } } }
        if !self.fonts.is_empty() && helped == 0 { open.push("none of the font files is a font of these PDFs. Other versions have other widths".into()); }
        // Where a text is held: at its beginning, its end, or its middle.
        let mut held: HashMap<String, char> = HashMap::new();
        for round in 0..2 { for (i, s) in slots.iter().enumerate() { if s.lines.len() != 1 || held.contains_key(&s.id) { continue; }
            let l = &s.lines[0]; let at = |c: char, l: &sketch::Line| match c { 'l' => l.x, 'r' => l.end, _ => (l.x + l.end) / 2.0 };
            let o: Vec<&sketch::Line> = to.iter().enumerate().filter_map(|(k, t)| t[i].map(|j| &self.cases[with[k]].slots[j])).filter(|o| o.lines.len() == 1).map(|o| &o.lines[0]).collect();
            if round == 0 { if o.iter().all(|o| ((o.end - o.x) - (l.end - l.x)).abs() < 0.3) { continue; } let v = |c: char| o.iter().map(|o| (at(c, o) - at(c, l)).abs()).fold(0.0, f64::max); if let Some(c) = ['l', 'r', 'm'].into_iter().find(|c| v(*c) < 0.25) { held.insert(s.id.clone(), c); } }
            else if let Some(c) = slots.iter().filter(|m| m.page == s.page && m.id != s.id && m.lines.len() == 1).filter_map(|m| held.get(&m.id).filter(|c| (at(**c, &m.lines[0]) - at(**c, l)).abs() < 0.1)).next().copied() { if (l.end - l.x) < 60.0 { held.insert(s.id.clone(), c); } }
        } }
        let mut places: HashMap<String, (String, String)> = HashMap::new();
        for (i, s) in slots.iter().enumerate() { if !wander.contains(&(s.page, even(&base.slots[i].words))) { continue; }
            let site: Vec<(usize, (f64, f64))> = to.iter().enumerate().filter_map(|(k, t)| t[i].map(|j| (k, &self.cases[with[k]].slots[j].lines[0]))).map(|(k, l)| (k, ((l.x + l.end) / 2.0, l.y))).collect(); if site.len() < 4 { continue; }
            let own = even(&base.slots[i].words).to_lowercase(); let fit = |a: usize| -> Option<String> { let c: Vec<(Way, f64, f64)> = f.ways.iter().filter_map(|w| { let v: Vec<(f64, f64)> = site.iter().map(|(k, d)| f.all[*k].get(w).and_then(Json::num).map(|x| (x, if a == 0 { d.0 } else { d.1 }))).collect::<Option<_>>()?; let (a, z) = line(&v, 0.9)?; Some((w.clone(), a, z)) }).collect(); let (w, _) = f.best(c.iter().map(|c| c.0.clone()).collect(), &HashSet::from([own.clone()]), None)?; let (_, a, z) = c.iter().find(|c| c.0 == w)?; Some(format!("{{{{ {} * {} + {} }}}}", pdf_num4(*a), lua(&w), pdf_num(*z))) };
            match (fit(0), fit(1)) { (Some(x), Some(y)) => { held.insert(s.id.clone(), 'm'); places.insert(s.id.clone(), (x, y)); } _ => open.push(format!("{} on page {} (\"{}\") stands elsewhere for each person, and no field says where", s.id, s.page + 1, clip(&s.words))) }
        }
        held.retain(|_, c| *c != 'l');
        // A label whose place goes with the text after it, such as Date before a date that ends at the margin.
        let mut leads: Vec<(String, String, f64)> = vec![];
        for (i, s) in slots.iter().enumerate() { if s.lines.len() != 1 || s.lines[0].pieces.len() != 1 || held.contains_key(&s.id) { continue; }
            for (j, m) in slots.iter().enumerate() { if i == j || m.page != s.page || held.get(&m.id) != Some(&'r') || m.lines[0].pieces.len() != 1 || (m.lines[0].y - s.lines[0].y).abs() > 0.1 || m.lines[0].x < s.lines[0].end || m.lines[0].x - s.lines[0].end > 60.0 { continue; }
                let gap = m.lines[0].x - s.lines[0].end; let v: Vec<(f64, f64)> = to.iter().enumerate().filter_map(|(k, t)| { let c = &self.cases[with[k]].slots; let (a, b) = (&c[t[i]?].lines[0], &c[t[j]?].lines[0]); Some((b.x - a.end, a.x)) }).collect();
                if v.len() * 5 >= to.len() * 4 && v.iter().all(|x| (x.0 - gap).abs() < 0.3) && v.iter().any(|x| (x.1 - s.lines[0].x).abs() > 1.0) { leads.push((s.id.clone(), m.id.clone(), gap)); break; } } }
        let mut flow = self.flowing(&slots, &t, &with, &to, &map, &rooms, &lens, &wander, &spills, &mut open);
        self.longer(&mut flow, &mut slots, &mut map, &mut held, &lens);
        // Bars and colors.
        for (w, a, b) in rounded { let k = vec![format!("=math.floor({} * ({} or 0) + {})", pdf_num4(a), lua(&w), pdf_num4(b + 0.5))]; for m in &mut f.all { if let Some(v) = m.get(&w).and_then(Json::num) { m.insert(k.clone(), Json::Num((a * v + b + 0.5).floor())); } } f.ways.push(k); }
        let (live, gone) = self.lively(&f, &with, &named, &flow, &map, &mut open, &mut doubtful);
        let mut t = t;
        // What moves together is drawn together, as long as nothing in between is covered or uncovered by that.
        #[derive(Clone)]
        struct Run { part: usize, items: Vec<Item>, live: String, boxes: Vec<[f64; 4]>, over: Vec<[f64; 4]> }
        let logic = std::mem::take(&mut flow.f.bands);
        let (mut bands, mut sheets): (Vec<pdf::Band>, Vec<trace::Sheet>) = (vec![], vec![]);
        let range = |r: &Run| Some(r.boxes.iter().fold([f64::MAX, f64::MIN], |a, b| [a[0].min(b[1] - 2.0), a[1].max(b[3] + 2.0)]));
        let mut last: Vec<usize> = vec![0; logic.len()]; let mut put: Vec<(String, usize)> = vec![];
        let meets = |a: &[f64; 4], b: &[f64; 4]| a[0] < b[2] + 0.5 && b[0] < a[2] + 0.5 && a[1] < b[3] + 0.5 && b[1] < a[3] + 0.5;
        let looks: HashMap<String, String> = slots.iter().filter(|s| places.contains_key(&s.id)).map(|s| (s.id.clone(), sketch::look(&t, &s.lines[0].pieces[0]))).collect();
        for (p, sheet) in std::mem::take(&mut t.pages).into_iter().enumerate() {
            let mut runs: Vec<Run> = vec![]; let (w, h) = (sheet.w, sheet.h);
            let mut add = |part: usize, b: [f64; 4], item: Option<Item>, text: String| {
                let mut to = None;
                for (n, r) in runs.iter().enumerate().rev() { if r.part == part && (item.is_none() || !r.over.iter().any(|o| meets(o, &b))) { to = Some(n); break; } if r.boxes.iter().any(|o| meets(o, &b)) { break; } }
                let n = to.unwrap_or_else(|| { runs.push(Run { part, items: vec![], live: String::new(), boxes: vec![], over: vec![] }); runs.len() - 1 });
                runs[n].boxes.push(b); match item { Some(i) => runs[n].items.push(i), None => { runs[n].live += &text; runs[n].over.push(b); } }
            };
            for (i, x) in sheet.items.into_iter().enumerate() {
                if let Item::Text(l) = &x { if let Some(((x2, y2), s)) = slots.iter().find(|s| s.page == p && places.contains_key(&s.id) && !flow.f.drawn.contains(&s.id) && (s.lines[0].x - l.m[4]).abs() < 0.1 && (s.lines[0].y - l.m[5]).abs() < 0.1).map(|s| (&places[&s.id], s)) {
                    flow.f.drawn.insert(s.id.clone()); let look = looks[&s.id].replace('"', "'"); add(flow.first(p), [l.m[4], l.m[5] - l.size, l.m[4] + l.end, l.m[5]], None, format!("<text style=\"{look}\" x=\"{x2}\" y=\"{y2}\" text-anchor=\"middle\">{{{{ words(\"{}\") }}}}</text>", s.id)); continue;
                } }
                if let Some(l) = gone.iter().position(|g| *g == (p, i)).map(|n| &live[n]) { flow.f.step |= matches!(l.fill, Color::Steps(..)); add(flow.band(p, l.y), [l.x, l.y, w, l.y + l.h], None, l.svg()); continue; }
                let still = flow.fixed.contains(&(p, i));
                for (y, end, x) in pieces(x, flow.cuts.contains_key(&p)) {
                    let (b, e) = if still { (flow.first(p), flow.first(p)) } else { (flow.band(p, y), flow.band(p, end)) };
                    let wide = if let Item::Shape(s) = &x { let f = frame(&s.segs); [f[0] - s.thick, f[1], f[2] + s.thick, f[3]] } else if let Item::Text(l) = &x { [l.m[4], y, l.m[4] + l.end, l.m[5]] } else { [0.0, y, w, h] };
                    if e != b { if let Some(r) = flow.stretched(p, b, e, &x) { add(b, [wide[0], wide[1], wide[2], h], None, r); continue; } }
                    // The words that aren't in the drawing are over everything.
                    add(b, wide, Some(x), String::new());
                }
            }
            for (g, l) in gone.iter().zip(&live).filter(|(g, _)| g.0 == p && g.1 > usize::MAX / 2) { let _ = g; add(flow.band(p, l.y), [l.x, l.y, l.x + l.wide, l.y + l.h], None, l.svg()); }
            let kept: Vec<Run> = runs; let runs = &kept;
            for r in runs { bands.push(pdf::Band { live: r.live.clone(), range: range(r), ..logic[r.part].clone() }); sheets.push(trace::Sheet { w, h, items: r.items.clone() }); }
            // More rows look as the last one does.
            let mut more: Vec<(pdf::Band, Vec<Item>, Vec<String>)> = vec![];
            for (part, _, at, is, ids) in flow.copies.iter().filter(|c| c.1 == p) { for r in runs.iter().filter(|r| r.part == *part) { more.push((pdf::Band { page: p, at: Some(at.clone()), when: Some(is.clone()), live: r.live.clone(), range: range(r), ..Default::default() }, r.items.clone(), vec![])); } more.push((pdf::Band { page: p, at: Some(at.clone()), when: Some(is.clone()), ..Default::default() }, vec![], ids.clone())); }
            for (n, l) in logic.iter().enumerate().filter(|l| l.1.page == p) { last[n] = bands.len(); bands.push(l.clone()); sheets.push(trace::Sheet { w, h, items: vec![] }); }
            for (b, items, ids) in more { for i in ids { put.push((i, bands.len())); } bands.push(b); sheets.push(trace::Sheet { w, h, items }); }
        }
        flow.f.bands = bands; for v in flow.f.slots.values_mut() { *v = last[*v]; }
        flow.f.slots.extend(put);
        t.pages = sheets;
        let mut sh = sketch::shell(t);
        sh.slots = slots;
        let held_words: Vec<(String, String)> = sh.slots.iter().map(|s| (s.id.clone(), s.words.clone())).collect();
        let notes = sh.t.notes.clone();
        let uses = |w: &str| map.values.iter().any(|v| v.1.contains(w)) || map.fills.iter().any(|v| v.1.contains(w)) || map.entries.iter().any(|e| e.facts.iter().any(|f| f.1.contains(w))) || live.iter().any(|l| l.svg().contains(w));
        let worked = uses("less(") || uses("only(") || uses("total(");
        let lists = map.values.iter().any(|v| v.1.contains("sorted(")) || map.fills.iter().any(|v| v.1.contains("sorted(")) || map.entries.iter().any(|e| e.facts.iter().any(|f| f.1.contains("sorted("))) || live.iter().any(|l| l.svg().contains("sorted("));
        flow.f.held = held; flow.f.leads = leads;
        let p = pdf::make_in(stem, sh, flow.f)?;
        let mut s = p.script;
        if worked { let at = s.find("texts(\"words\"").unwrap_or(0); s.insert_str(at, WORKED); }
        if lists { let at = s.find("texts(\"words\"").unwrap_or(0); s.insert_str(at, "-- A list by one of its values.\nlocal function sorted(l, by, down)\n  local o = {}\n  for i, v in ipairs(l) do o[i] = { v = v, i = i } end\n  table.sort(o, function(a, b) local x, y = a.v[by], b.v[by] if x == y then return a.i < b.i end if down then return x > y end return x < y end)\n  for i, v in ipairs(o) do o[i] = v.v end\n  return o\nend\n"); }
        if let Some(d) = &base.payload { let at = s.find("texts(\"words\"").unwrap_or(0); let at = ["-- A list by one of", "-- What the report works out"].iter().filter_map(|w| s.find(w)).min().unwrap_or(at); s.insert_str(at, &format!("-- What a program sends: here the first person, {}.\nsample({})\n", base.name, value(d))); }
        let s = if self.library.is_some() || !map.whens.is_empty() || !map.values.is_empty() || !map.entries.is_empty() { compose(&s, self.library.as_ref(), &map)? } else { s };
        if doubtful > 0 { open.push(format!("{doubtful} rules fit several fields equally well, and the likeliest was taken. More people with other scores would settle it")); }
        if nothing > 0 && self.library.is_some() { open.push(format!("{nothing} longer texts aren't in the narrative library. They stay in the table \"words\"")); }
        self.notes.extend(notes); self.notes.dedup();
        let fonts = p.fonts;
        let s = self.tongues(s, &map, &held_words, &mut open);
        Ok((s, fonts, open))
    }
    /// Boxes that are wider or in another color for other people, and the field that they follow.
    fn lively(&self, f: &Fields, with: &[usize], named: &HashMap<usize, HashSet<String>>, flow: &Flowing, map: &Map, open: &mut Vec<String>, doubtful: &mut usize) -> (Vec<Live>, Vec<(usize, usize)>) {
        let base = &self.cases[0]; let (mut live, mut gone, mut lost) = (vec![], vec![], 0);
        if with.len() < 3 { if self.cases.len() < 3 { open.push("bars and colors stay as they were for the first person. Three or more people, each with PDF and payload, show what they follow".into()); } return (live, gone); }
        let mut met: HashSet<usize> = HashSet::new();
        for b in &base.boxes {
            let same: Vec<Option<&Bar>> = with.iter().enumerate().map(|(q, k)| { let Some(dy) = flow.moved(b.page, flow.band(b.page, b.y), q) else { return None }; self.cases[*k].boxes.iter().filter(|o| o.page == b.page && (o.x - b.x).abs() < 0.4 && (o.y - b.y - dy).abs() < 0.6 && (o.h - b.h).abs() < 0.4).nth(base.boxes.iter().filter(|o| o.page == b.page && o.item < b.item && (o.x - b.x).abs() < 0.4 && (o.y - b.y).abs() < 0.4 && (o.h - b.h).abs() < 0.4).count()) }).collect();
            if !met.insert(b.item + b.page * 1_000_000) { continue; }
            if same.iter().flatten().count() < 3 { if same.iter().flatten().count() < with.len() { lost += 1; } continue; }
            let known: Vec<(usize, &Bar)> = same.iter().enumerate().filter_map(|(i, s)| Some((i, (*s)?))).collect();
            let wide = known.iter().any(|k| (k.1.w - b.w).abs() > 0.5); let dyed = known.iter().any(|k| k.1.fill != b.fill);
            if !wide && !dyed { continue; }
            // Words that stand on the same height say whose bar it is.
            let mut words: HashSet<String> = HashSet::new();
            for (i, s) in base.slots.iter().enumerate() { if s.page == b.page && s.lines[0].y > b.y - 14.0 && s.lines[0].y < b.y + b.h + 9.0 { let w = plain_words(&s.words).to_lowercase(); let w = w.trim_end_matches(['*', ':']).trim(); words.insert(w.into()); if let Some(x) = w.split_whitespace().next() { words.insert(x.into()); } if let Some(n) = named.get(&i) { words.extend(n.iter().cloned()); } } }
            let nums: Vec<&Way> = f.ways.iter().filter(|w| known.iter().all(|k| f.all[k.0].get(*w).and_then(Json::num).is_some())).collect();
            let val = |w: &Way, i: usize| f.all[i].get(w).and_then(Json::num).unwrap_or(0.0);
            let mut way = None; let mut w = pdf_num(b.w);
            if wide {
                let c: Vec<(Way, f64, f64)> = nums.iter().filter_map(|w| { let (a, z) = line(&known.iter().map(|k| (val(w, k.0), k.1.w)).collect::<Vec<_>>(), 0.55)?; Some(((*w).clone(), a, z)) }).collect();
                match f.best(c.iter().map(|c| c.0.clone()).collect(), &words, None) { Some((p, d)) => { if d { *doubtful += 1; } let (_, a, z) = c.iter().find(|c| c.0 == p).unwrap(); w = format!("{{{{ {} * {} + {} }}}}", pdf_num4(*a), lua(&p), pdf_num(*z)); way = Some(p); } None => { lost += 1; continue; } }
            }
            let fill = if !dyed { Color::Flat(b.fill) } else {
                let runs = |w: &Way| -> Option<Vec<(f64, f64, [u8; 3])>> { let mut v: Vec<(f64, [u8; 3])> = known.iter().map(|k| (val(w, k.0), k.1.fill)).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut o: Vec<(f64, f64, [u8; 3])> = vec![]; for (x, c) in v { match o.last_mut() { Some(l) if l.2 == c => l.1 = x, Some(l) if l.1 == x => return None, _ => o.push((x, x, c)) } } let kinds: HashSet<[u8; 3]> = o.iter().map(|x| x.2).collect(); (o.len() == kinds.len()).then_some(o) };
                let pick = way.clone().filter(|w| runs(w).is_some()).map(|w| (w, false)).or_else(|| f.best(nums.iter().filter(|w| runs(w).is_some()).map(|w| (*w).clone()).collect(), &words, None));
                match pick { Some((p, d)) => { if d { *doubtful += 1; } let r = runs(&p).unwrap(); Color::Steps(lua(&p), r) } None => {
                    // Each value of a field has its color.
                    let table = |w: &Way| -> Option<BTreeMap<String, [u8; 3]>> { let mut m: BTreeMap<String, [u8; 3]> = BTreeMap::new(); for k in &known { let v = match f.all[k.0].get(w)? { Json::Str(s) => quoted(s), Json::Num(n) => format!("{n}"), _ => return None }; if *m.entry(v).or_insert(k.1.fill) != k.1.fill { return None; } } (m.len() < 9 && known.len() > m.len() + 3).then_some(m) };
                    match f.best(f.ways.iter().filter(|w| table(w).is_some()).cloned().collect(), &words, None) { Some((p, d)) => { if d { *doubtful += 1; } let m = table(&p).unwrap(); let mut n: HashMap<[u8; 3], usize> = HashMap::new(); for c in m.values() { *n.entry(*c).or_default() += 1; } let most = n.into_iter().max_by_key(|x| (x.1, x.0)).unwrap().0; Color::Kinds(lua(&p), m.into_iter().collect(), most) } None => { lost += 1; continue; } } } }
            };
            live.push(Live { page: b.page, x: b.x, y: b.y, h: b.h, w, fill, see: b.see, wide: b.w, move_: None }); gone.push((b.page, b.item));
        }
        // Boxes of one size in one column mean the same, so they learn from each other: a score that one of them never had, another did.
        let groups: Vec<(i64, i64, i64)> = live.iter().map(|l| ((l.x * 4.0).round() as i64, (l.h * 4.0).round() as i64, if l.w.contains("{{") { -1 } else { (l.wide * 4.0).round() as i64 })).collect();
        for i in 0..live.len() { let Color::Steps(w, mine) = &live[i].fill else { continue }; let mut r = mine.clone();
            for j in 0..live.len() { let near = |a: i64, b: i64| (a - b).abs() <= 6; if !(near(groups[i].0, groups[j].0) && near(groups[i].1, groups[j].1) && (near(groups[i].2, groups[j].2) && (groups[i].2 < 0) == (groups[j].2 < 0))) || i == j { continue; } let Color::Steps(_, o) = &live[j].fill else { continue };
                let both: Vec<(f64, f64, [u8; 3])> = { let mut v: Vec<(f64, [u8; 3])> = r.iter().chain(o).flat_map(|x| [(x.0, x.2), (x.1, x.2)]).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut q: Vec<(f64, f64, [u8; 3])> = vec![]; for (x, c) in v { match q.last_mut() { Some(l) if l.2 == c => l.1 = x, _ => q.push((x, x, c)) } } q };
                let kinds: HashSet<[u8; 3]> = both.iter().map(|x| x.2).collect(); if kinds.len() == both.len() && both.windows(2).all(|w| w[0].1 < w[1].0) && r.iter().filter(|x| o.iter().any(|y| y.2 == x.2)).count() > 1 { r = both; } }
            let w = w.clone(); live[i].fill = Color::Steps(w, r); }
        // The same for colors that go by a word.
        let field = |w: &str| w.rsplit('.').next().unwrap_or(w).to_string();
        for i in 0..live.len() { let Color::Kinds(w, mine, most) = &live[i].fill else { continue }; let (w, mut m, most) = (w.clone(), mine.clone(), *most);
            for j in 0..live.len() { let Color::Kinds(v, o, _) = &live[j].fill else { continue }; if i == j || (live[i].x - live[j].x).abs() > 1.5 || (live[i].h - live[j].h).abs() > 1.5 || (live[i].wide - live[j].wide).abs() > 1.5 || field(&w) != field(v) { continue; }
                if o.iter().any(|(k, c)| m.iter().any(|(q, d)| q == k && d != c)) || !o.iter().any(|x| m.contains(x)) { continue; } for x in o { if !m.contains(x) { m.push(x.clone()); } } }
            m.sort(); live[i].fill = Color::Kinds(w, m, most); }
        // A box that never changed, while the same box on another page did: its page may only lack the case. The other boxes of both pages show which field stands for which.
        for b in &base.boxes { let at = gone.iter().position(|g| *g == (b.page, b.item)); if at.is_some_and(|n| live[n].w.contains("{{")) { continue; }
            let twin = |l: &&Live, x: f64, y: f64, w: f64, h: f64| !l.w.contains("{{") && (l.x - x).abs() < 0.4 && (l.y - y).abs() < 0.6 && (l.wide - w).abs() < 0.4 && (l.h - h).abs() < 0.4;
            let rule = |l: &Live| match &l.fill { Color::Kinds(w, ..) | Color::Steps(w, _) => Some(w.clone()), Color::Flat(_) => None };
            let mut says: HashSet<String> = HashSet::new(); let mut found = None;
            for l in live.iter().filter(|l| l.page != b.page && twin(l, b.x, b.y, b.w, b.h)) { let Some(w) = rule(l) else { continue }; if match &l.fill { Color::Kinds(_, m, _) => !m.iter().any(|x| x.1 == b.fill), Color::Steps(_, r) => !r.iter().any(|x| x.2 == b.fill), _ => true } { continue; }
                for o in live.iter().filter(|o| o.page == l.page && rule(o).as_ref() == Some(&w)) { for q in live.iter().filter(|q| q.page == b.page && twin(q, o.x, o.y, o.wide, o.h)) { if let Some(v) = rule(q).filter(|v| field(v) == field(&w)) { says.insert(v); found = Some(l.fill.clone()); } } } }
            let (Some(c), 1) = (found, says.len()) else { continue }; let w = says.into_iter().next().unwrap();
            let fill = match c { Color::Kinds(_, m, d) => Color::Kinds(w, m, d), Color::Steps(_, r) => Color::Steps(w, r), c => c };
            if let Some(n) = at { if rule(&live[n]).is_some_and(|v| field(&v) != field(rule(&Live { page: 0, x: 0.0, y: 0.0, h: 0.0, w: String::new(), fill: fill.clone(), see: 1.0, wide: 0.0, move_: None }).as_deref().unwrap_or(""))) { live[n].fill = fill; } continue; }
            live.push(Live { page: b.page, x: b.x, y: b.y, h: b.h, w: pdf_num(b.w), fill, see: b.see, wide: b.w, move_: None }); gone.push((b.page, b.item)); }
        // A mark that stands elsewhere for each person, such as a point in a matrix.
        let sign = |s: &Shape| { let b = frame(&s.segs); (format!("{:?}{:?}", s.fill, s.line), ((b[2] - b[0]) * 5.0).round() as i64, ((b[3] - b[1]) * 5.0).round() as i64, s.segs.len()) };
        let of = |c: &Case, p: usize| -> Vec<(usize, (String, i64, i64, usize), [f64; 4])> { c.shapes[p].iter().map(|(i, s)| (*i, sign(s), frame(&s.segs))).collect() };
        for p in 0..base.shapes.len() { let all: Vec<_> = with.iter().map(|k| self.cases[*k].shapes.get(p).map_or(vec![], |_| of(&self.cases[*k], p))).collect();
            for (n, (i, s, b)) in of(base, p).iter().enumerate() { if gone.contains(&(p, *i)) || flow.cuts.contains_key(&p) && (flow.fixed.contains(&(p, *i)) || (0..with.len()).any(|k| flow.moved(p, flow.band(p, b[3]), k).is_none_or(|d| d.abs() > 0.3))) || all.iter().all(|a| a.iter().any(|x| x.1 == *s && (x.2[0] - b[0]).abs() < 0.5 && (x.2[1] - b[1]).abs() < 0.5)) { continue; }
                let nth = of(base, p)[..n].iter().filter(|x| x.1 == *s).count(); let many = of(base, p).iter().filter(|x| x.1 == *s).count();
                let there: Option<Vec<[f64; 4]>> = all.iter().map(|a| { let l: Vec<_> = a.iter().filter(|x| x.1 == *s).collect(); (l.len() == many).then(|| l[nth].2) }).collect(); let Some(there) = there else { continue };
                let axis = |a: usize| -> Option<String> { let d: Vec<f64> = there.iter().map(|x| x[a] - b[a]).collect(); if d.iter().all(|d| d.abs() < 0.3) { return Some("0".into()); }
                    let c: Vec<(Way, f64, f64)> = f.ways.iter().filter_map(|w| { let v: Vec<(f64, f64)> = d.iter().enumerate().map(|(k, d)| f.all[k].get(w).and_then(Json::num).map(|x| (x, *d))).collect::<Option<_>>()?; let (a, z) = line(&v, 0.8)?; Some((w.clone(), a, z)) }).collect();
                    let (w, _) = f.best(c.iter().map(|c| c.0.clone()).collect(), &HashSet::new(), None)?; let (_, a, z) = c.iter().find(|c| c.0 == w)?; Some(format!("{{{{ {} * {} + {} }}}}", pdf_num4(*a), lua(&w), pdf_num(*z))) };
                let (Some(x), Some(y)) = (axis(0), axis(1)) else { lost += 1; continue };
                let Some((_, shape)) = base.shapes[p].iter().find(|x| x.0 == *i) else { continue };
                live.push(Live { page: p, x: b[0], y: b[1], h: b[3] - b[1], w: String::new(), fill: Color::Flat([0; 3]), see: 1.0, wide: b[2] - b[0], move_: Some(format!("<g transform=\"translate({x} {y})\">{}</g>", drawn_as(shape))) }); gone.push((p, *i));
            }
        }
        // An outline whose corners follow fields, such as a net.
        for p in 0..base.shapes.len() { let sort = |s: &Shape| (format!("{:?}{:?}", s.fill, s.line), s.segs.iter().map(|g| match g { Seg::M(_) => 'M', Seg::L(_) => 'L', Seg::C(..) => 'C', Seg::Z => 'Z' }).collect::<String>());
            for (n, (i, s)) in base.shapes[p].iter().enumerate() { let kind = sort(s); let b3 = frame(&s.segs)[3]; if gone.contains(&(p, *i)) || flow.cuts.contains_key(&p) && (flow.fixed.contains(&(p, *i)) || (0..with.len()).any(|k| flow.moved(p, flow.band(p, b3), k).is_none_or(|d| d.abs() > 0.3))) || !(2..80).contains(&kind.1.len()) || trace::boxed(&s.segs).is_some() { continue; }
                let nth = base.shapes[p][..n].iter().filter(|x| sort(&x.1) == kind).count(); let mates: Option<Vec<&Shape>> = with.iter().map(|k| self.cases[*k].shapes.get(p)?.iter().filter(|x| sort(&x.1) == kind).nth(nth).map(|x| &x.1)).collect(); let Some(mates) = mates else { continue };
                let points = |s: &Shape| -> Vec<(f64, f64)> { s.segs.iter().flat_map(|g| match g { Seg::M(a) | Seg::L(a) => vec![*a], Seg::C(a, b, c) => vec![*a, *b, *c], Seg::Z => vec![] }).collect() };
                let own = points(s); let all: Vec<Vec<(f64, f64)>> = mates.iter().map(|m| points(m)).collect();
                let flat = |g: usize, a: usize| { let of = |p: (f64, f64)| if a == 0 { p.0 } else { p.1 }; all.iter().all(|m| (of(m[g]) - of(own[g])).abs() < 0.5) };
                if (0..own.len()).all(|g| flat(g, 0) && flat(g, 1)) { continue; }
                let near: HashSet<String> = { let b = frame(&s.segs); base.slots.iter().filter(|q| q.page == p && q.lines[0].y > b[1] - 40.0 && q.lines[0].y < b[3] + 9.0 && q.lines[0].x < b[2] + 60.0 && q.lines[0].end > b[0] - 5.0).map(|q| plain_words(&q.words).to_lowercase()).collect() };
                // The number beside it says which field it is, if there is one.
                let read: Vec<String> = base.slots.iter().filter(|q| { let b = frame(&s.segs); q.page == p && (q.lines[0].y - (b[1] + b[3]) / 2.0).abs() < 9.0 && q.lines[0].x > b[0] && q.lines[0].x < b[0] + 200.0 }).flat_map(|q| map.values.iter().filter(move |v| v.0 == q.id).map(|v| v.1.clone())).collect();
                let mut whole = true; let mut said: Vec<String> = vec![];
                for g in 0..own.len() { let (fx, fy) = (flat(g, 0), flat(g, 1)); if fx && fy { said.push(format!("{} {}", pdf_num(own[g].0), pdf_num(own[g].1))); continue; }
                    let c: Vec<(Way, (f64, f64), (f64, f64))> = f.ways.iter().filter_map(|w| { let x: Vec<f64> = f.all.iter().map(|m| m.get(w).and_then(Json::num)).collect::<Option<_>>()?; let of = |a: usize| { let v = all.iter().map(|m| if a == 0 { m[g].0 } else { m[g].1 }); if flat(g, a) { Some((0.0, if a == 0 { own[g].0 } else { own[g].1 })) } else { line(&x.iter().copied().zip(v).collect::<Vec<_>>(), 0.9) } }; Some((w.clone(), of(0)?, of(1)?)) }).collect();
                    let pick = c.iter().find(|c| read.contains(&lua(&c.0))).map(|c| c.0.clone()).or_else(|| f.best(c.iter().map(|c| c.0.clone()).collect(), &near, None).map(|x| x.0));
                    let Some((w, x, y)) = pick.and_then(|w| c.into_iter().find(|c| c.0 == w)) else { whole = false; break };
                    let e = |q: (f64, f64)| if q.0 == 0.0 { pdf_num(q.1) } else { format!("{{{{ {} * {} + {} }}}}", pdf_num4(q.0), lua(&w), pdf_num(q.1)) };
                    said.push(format!("{} {}", e(x), e(y))); }
                let mut d = String::new(); if whole { let mut q = said.into_iter(); for g in &s.segs { match g { Seg::M(_) => d += &format!("M{}", q.next().unwrap()), Seg::L(_) => d += &format!("L{}", q.next().unwrap()), Seg::C(..) => d += &format!("C{} {} {}", q.next().unwrap(), q.next().unwrap(), q.next().unwrap()), Seg::Z => d.push('Z') } } }
                if !whole { lost += 1; continue; } let b = frame(&s.segs); let whole = drawn_as(s); let Some(k) = whole.find("\" fill=") else { continue };
                live.push(Live { page: p, x: b[0], y: b[1], h: b[3] - b[1], w: String::new(), fill: Color::Flat([0; 3]), see: 1.0, wide: b[2] - b[0], move_: Some(format!("<path d=\"{d}{}", &whole[k..])) }); gone.push((p, *i));
            }
        }
        // Drawings that only some have, or one of several in the same place.
        let mut pool: HashMap<((String, Vec<(i64, i64)>), String), (Vec<(f64, bool)>, usize)> = HashMap::new();
        for (round, p) in (0..2).flat_map(|r| (0..base.shapes.len()).map(move |p| (r, p))) {
            let sign = |s: &Shape| (format!("{:?}{:?}{:?}", s.fill, s.line, s.see), { let b = frame(&s.segs); s.segs.iter().flat_map(|g| match g { Seg::M(a) | Seg::L(a) => vec![*a], Seg::C(a, b, c) => vec![*a, *b, *c], Seg::Z => vec![] }).map(|a| (((a.0 - b[0]) * 2.0).round() as i64, ((a.1 - b[1]) * 2.0).round() as i64)).collect::<Vec<_>>() });
            let flows = flow.cuts.contains_key(&p);
            // Where something of another person would stand on the page of the first.
            let back = |k: usize, y: f64| -> Option<f64> { if !flows { return Some(y); } (0..=flow.cuts[&p].len()).find_map(|n| { let b = flow.start[p] + 1 + n; let d = flow.moved(p, b, k)?; (flow.band(p, y - d) == b).then_some(y - d) }) };
            let mut seen: Vec<(Vec<f64>, _, Vec<Option<bool>>, Shape, Option<usize>)> = vec![];
            for (n, k) in with.iter().enumerate() { let Some(l) = self.cases[*k].shapes.get(p) else { continue }; for (i, s) in l { if matches!(s.fill, Paint::Blend(_)) || s.segs.len() > 60 { continue; } let b = frame(&s.segs); let Some(y) = back(n, b[1]) else { continue }; let g = sign(s);
                let at = seen.iter().position(|q| (q.0[0] - b[0]).abs() < 0.6 && (q.0[1] - y).abs() < 0.9 && q.1 == g && q.2[n].is_none()); let e = match at { Some(e) => e, None => { seen.push((vec![b[0], y, b[2], y + b[3] - b[1]], g, vec![None; with.len()], s.clone(), None)); seen.len() - 1 } };
                seen[e].2[n] = Some(true); if *k == 0 { seen[e].4 = Some(*i); } if *k == 0 { seen[e].3 = s.clone(); } else if seen[e].4.is_none() && seen[e].2.iter().flatten().count() == 1 { let mut q = s.clone(); for g in &mut q.segs { let up = |a: &mut (f64, f64)| a.1 += y - b[1]; match g { Seg::M(a) | Seg::L(a) => up(a), Seg::C(a, b, c) => { up(a); up(b); up(c); } Seg::Z => {} } } seen[e].3 = q; } } }
            // Who hasn't got it, although the part of the page is there. One of another size, or somewhere else, is no missing one.
            let mut taken: Vec<Vec<(f64, f64, String)>> = vec![vec![]; with.len()]; for q in &seen { for n in 0..with.len() { if q.2[n].is_some() { taken[n].push((q.0[0], q.0[1], q.1.0.clone())); } } }
            let count = |g: &(String, Vec<(i64, i64)>), n: usize| self.cases[with[n]].shapes.get(p).map_or(0, |l| l.iter().filter(|x| sign(&x.1) == *g).count());
            let steady: Vec<bool> = seen.iter().map(|q| q.2.iter().any(Option::is_none) && { let c = count(&q.1, 0); c > 0 && (1..with.len()).all(|n| count(&q.1, n) == c) }).collect();
            for (e, q) in seen.iter_mut().enumerate() { if steady[e] { q.2.iter_mut().for_each(|h| *h = None); continue; } let band = flow.band(p, q.0[1]); for n in 0..with.len() { if q.2[n].is_none() && flow.moved(p, band, n).is_some() && !taken[n].iter().any(|t| t.2 == q.1.0 && (t.0 - q.0[0]).abs() < 1.5 && (t.1 - q.0[1]).abs() < 1.5) { q.2[n] = Some(false); } } }
            let some: Vec<usize> = (0..seen.len()).filter(|e| seen[*e].2.iter().any(|h| *h == Some(false)) && seen[*e].4.is_none_or(|i| !gone.contains(&(p, i)) && !flow.fixed.contains(&(p, i)))).collect();
            let mut found: Vec<(usize, String)> = vec![];
            for e in some { let q = &seen[e]; if live.iter().any(|l| l.page == p && (l.x - q.0[0]).abs() < 0.6 && (l.y - q.0[1]).abs() < 0.9 && l.move_.is_none()) { continue; }
                let near: HashSet<String> = base.slots.iter().filter(|s| s.page == p && (s.lines[0].y - q.0[3]).abs() < 14.0).map(|s| plain_words(&s.words).to_lowercase()).collect();
                let mate = |i: usize| map.entries.iter().find(|x| x.at == base.slots[i].id).map(|x| x.facts.iter().map(|f| f.1.clone()).collect::<Vec<_>>());
                // The field that chose the text beside it is the likeliest.
                let beside: Vec<String> = (0..base.slots.len()).filter(|i| { let s = &base.slots[*i]; s.page == p && s.lines[0].y - 14.0 < q.0[3] && s.lines.last().unwrap().y + 6.0 > q.0[1] }).filter_map(mate).flatten().filter(|f| f.contains("payload")).collect();
                let only = Fields { all: f.all.clone(), ways: f.ways.iter().filter(|w| beside.contains(&lua(w))).cloned().collect() };
                if let Some((w, d)) = when(&only, &q.2, &near).or_else(|| when(f, &q.2, &near)) { if d && round == 1 { *doubtful += 1; } found.push((e, w)); } else if q.4.is_some() && round == 1 { lost += 1; } }
            // Marks of one kind follow one rule: also where nobody so far has shown the other one.
            let path = |q: &(Vec<f64>, (String, Vec<(i64, i64)>), Vec<Option<bool>>, Shape, Option<usize>)| -> Vec<Way> { (0..base.slots.len()).filter(|i| { let s = &base.slots[*i]; s.page == p && s.lines[0].y - 14.0 < q.0[3] && s.lines.last().unwrap().y + 6.0 > q.0[1] }).filter_map(|i| map.entries.iter().find(|x| x.at == base.slots[i].id)).flat_map(|x| x.facts.iter().map(|f| f.1.clone())).filter_map(|x| f.ways.iter().find(|w| lua(w) == x).cloned()).collect() };
            let kinds: Vec<(String, Vec<(i64, i64)>)> = { let mut k: Vec<_> = found.iter().map(|(e, _)| seen[*e].1.clone()).collect(); k.sort(); k.dedup(); k };
            let mut whole: Vec<((String, Vec<(i64, i64)>), String, bool, f64)> = vec![];
            for g in &kinds { let last: HashSet<String> = found.iter().filter(|(e, _)| seen[*e].1 == *g).flat_map(|(e, _)| path(&seen[*e])).filter_map(|w| w.last().cloned()).collect();
                for l in last { let mut v: Vec<(f64, bool)> = vec![]; let mut places = 0; for q in seen.iter().filter(|q| q.1 == *g) { let Some(w) = path(q).into_iter().find(|w| w.last() == Some(&l)) else { continue }; places += 1; for (h, a) in q.2.iter().zip(&f.all) { if let (Some(h), Some(x)) = (h, a.get(&w).and_then(Json::num)) { v.push((x, *h)); } } }
                    if round == 0 { let e = pool.entry((g.clone(), l.clone())).or_default(); e.0.extend(v); e.1 += places; continue; } if let Some(e) = pool.get(&(g.clone(), l.clone())) { v = e.0.clone(); places = e.1; }
                    let of = |t: bool, a: fn(f64, f64) -> f64, z: f64| v.iter().filter(|x| x.1 == t).map(|x| x.0).fold(z, a); let (ylo, yhi, nlo, nhi) = (of(true, f64::min, f64::MAX), of(true, f64::max, f64::MIN), of(false, f64::min, f64::MAX), of(false, f64::max, f64::MIN));
                    if places < 2 || v.len() < 6 || nlo == f64::MAX { continue; } if nhi < ylo { whole.push((g.clone(), l, true, (nhi + ylo) / 2.0)); break; } else if yhi < nlo { whole.push((g.clone(), l, false, (yhi + nlo) / 2.0)); break; } } }
            if round == 0 { continue; }
            let say = |w: &Way, more: bool, at: f64| format!("({} or 0) {} {}", lua(w), if more { ">" } else { "<" }, pdf_num(at));
            // Two that take turns: how the one lies to the other.
            let mut pairs: Vec<((String, Vec<(i64, i64)>), (f64, f64), Shape, (String, Vec<(i64, i64)>))> = vec![];
            for (a, _) in &found { for (b, _) in &found { let (q, r) = (&seen[*a], &seen[*b]); if q.1 != r.1 && (q.0[0] - r.0[0]).abs() < 4.0 && (q.0[1] - r.0[1]).abs() < 4.0 && !pairs.iter().any(|x| x.0 == q.1) { pairs.push((q.1.clone(), (r.0[0] - q.0[0], r.0[1] - q.0[1]), r.3.clone(), r.1.clone())); } } }
            for (g, l, more, at) in &whole { let list: Vec<usize> = (0..seen.len()).filter(|e| seen[*e].1 == *g).collect(); for e in list { let Some(w) = path(&seen[e]).into_iter().find(|w| w.last() == Some(l)) else { continue };
                if let Some(x) = found.iter_mut().find(|x| x.0 == e) { x.1 = say(&w, *more, *at); continue; }
                if seen[e].4.is_some_and(|i| gone.contains(&(p, i)) || flow.fixed.contains(&(p, i))) { continue; } let swaps = seen[e].2.contains(&Some(false));
                found.push((e, say(&w, *more, *at)));
                if swaps && seen.iter().any(|q| q.1 != *g && (q.0[0] - seen[e].0[0]).abs() < 4.0 && (q.0[1] - seen[e].0[1]).abs() < 4.0) { continue; }
                if let Some((_, d, other, og)) = pairs.iter().find(|x| x.0 == *g) { if let Some((_, _, m2, a2)) = whole.iter().find(|x| x.0 == *og) { let o = frame(&other.segs); let (dx, dy) = (seen[e].0[0] + d.0 - o[0], seen[e].0[1] + d.1 - o[1]); let mut n = other.clone(); for q in &mut n.segs { let up = |a: &mut (f64, f64)| { a.0 += dx; a.1 += dy; }; match q { Seg::M(a) | Seg::L(a) => up(a), Seg::C(a, b, c) => { up(a); up(b); up(c); } Seg::Z => {} } } let b = frame(&n.segs); seen.push((vec![b[0], b[1], b[2], b[3]], og.clone(), vec![None; with.len()], n, None)); found.push((seen.len() - 1, say(&w, *m2, *a2))); } }
            } }
            for (e, w) in &found { let q = &seen[*e]; if q.4.is_none() && flows && !found.iter().any(|(o, _)| seen[*o].4.is_some() && (seen[*o].0[0] - q.0[0]).abs() < 3.0 && (seen[*o].0[1] - q.0[1]).abs() < 3.0) { continue; }
                let svg = format!("<g display=\"{{{{ {w} and \"inline\" or \"none\" }}}}\">{}</g>", drawn_as(&q.3));
                live.push(Live { page: p, x: q.0[0], y: q.0[1], h: q.0[3] - q.0[1], w: String::new(), fill: Color::Flat([0; 3]), see: 1.0, wide: q.0[2] - q.0[0], move_: Some(svg) }); gone.push((p, q.4.unwrap_or(usize::MAX - *e))); }
        }
        if lost > 0 { open.push(format!("{lost} boxes differ between people, and no single field explains them, or they stand elsewhere. Draw them with values of the payload in svg(…), or bring the rows into a loop")); }
        (live, gone)
    }
    /// Everybody anew, against their originals.
    pub fn judge(&self, make: &mut dyn FnMut(Option<&Json>) -> Result<Vec<u8>, String>) -> Vec<(String, Result<Json, String>)> {
        self.cases.iter().enumerate().filter(|(i, c)| *i == 0 || c.payload.is_some()).map(|(_, c)| (c.name.clone(), make(c.payload.as_ref()).and_then(|new| { let (d, l) = drawn(&c.pdf, &new)?; Ok(compare(&c.pdf, &new, &May::from(&Json::obj()))?.with("figures", d).with("spots", l.iter().filter(|s| s.contains(" there, ")).count()).with("figures_off", l.into_iter().take(40).map(Json::from).collect::<Vec<_>>())) }))).collect()
    }
    /// How it stands and what to do next, for somebody who goes on working on it.
    pub fn told(&mut self, r: &[(String, Result<Json, String>)], open: &[String], script: &str) -> String {
        use std::fmt::Write;
        let of = |j: &Json, k: &str| j.get(k).and_then(Json::num).unwrap_or(0.0);
        let is = |x: &Result<Json, String>| x.as_ref().ok().and_then(|j| j.get("is").and_then(Json::str).map(String::from)).unwrap_or("failed".into());
        // A box that is missing is seen by people, and so is a word that went to the next line, so they count here.
        let whole = |x: &Result<Json, String>| is(x) == "same" && x.as_ref().is_ok_and(|j| of(j, "figures") >= 99.0 && of(j, "spots") == 0.0 && ["gone", "added"].iter().all(|k| j.get(k).and_then(Json::arr).is_none_or(|l| l.is_empty())) && j.get("moved").and_then(Json::arr).unwrap_or(&[]).iter().all(|m| { let at = |i: usize| m.arr().and_then(|m| m.get(i)).and_then(Json::num).unwrap_or(0.0); (at(1) - at(3)).abs() < 3.0 && (at(2) - at(4)).abs() < 3.0 }));
        let (n, good) = (r.len(), r.iter().filter(|x| whole(&x.1)).count());
        let mean = r.iter().map(|x| x.1.as_ref().map_or(0.0, |j| of(j, "score"))).sum::<f64>() / n.max(1) as f64;
        let mut o = format!("Round {}: {good} of {n} are the same as their originals", self.round);
        if let Some((g, s)) = self.last { let _ = write!(o, " (before: {g}, average {s:.1} → {mean:.1})"); } else { let _ = write!(o, ", average {mean:.1} of 100"); }
        let fresh: Vec<&String> = self.cases.iter().filter(|c| !c.used && c.payload.is_some()).map(|c| &c.name).collect();
        if !fresh.is_empty() { let m = r.iter().filter(|x| fresh.contains(&&x.0) && whole(&x.1)).count(); let _ = write!(o, ". Of {} that the rules weren't learned from, {m} are the same", fresh.len()); }
        o += ".\n"; self.last = Some((good, mean));
        for (name, x) in r.iter().filter(|x| !whole(&x.1)).take(12) { match x { Ok(j) => { let _ = writeln!(o, "- {name}: {}, words {} %, in place {} %, letters {} %, shapes {} %", is(x), of(j, "text"), of(j, "placed"), of(j, "styled"), of(j, "figures")); } Err(e) => { let _ = writeln!(o, "- {name}: couldn't be made. {e}"); } } }
        // What is wrong in the same place for many people comes first.
        let mut spots: BTreeMap<(usize, String, &str), (usize, String)> = BTreeMap::new();
        for (name, x) in r { let Ok(j) = x else { continue }; for (k, what) in [("gone", "missing"), ("added", "too much"), ("moved", "elsewhere")] { let mut here = HashMap::new(); for w in j.get(k).and_then(Json::arr).unwrap_or(&[]) { let Some(w) = w.arr() else { continue }; let g = |i: usize| w.get(i).and_then(Json::num).unwrap_or(0.0); let page = g(0) as usize; let (x, y) = (g(1), g(2)); let text = w.iter().rev().find_map(Json::str).unwrap_or(""); let at = self.place(page, x, y + 6.0).unwrap_or("?").to_string(); here.entry((page, at)).or_insert_with(Vec::new).push(text.to_string()); } for ((p, at), v) in here { let e = spots.entry((p, at, what)).or_insert_with(|| (0, format!("{name}: \"{}\"", clip(&v.join(" "))))); e.0 += 1; } } }
        let mut s: Vec<_> = spots.into_iter().collect(); s.sort_by_key(|x| std::cmp::Reverse(x.1 .0));
        if !s.is_empty() { o += "Where words differ, the most common first:\n"; for ((p, at, what), (n, such)) in s.iter().take(15) { let line = script.lines().position(|l| l.contains(&format!("(\"{at}\")"))).map_or(String::new(), |l| format!(", script line {}", l + 1)); let _ = writeln!(o, "- page {p}, place {at}{line}: {what} for {n} {}, such as {such}", if *n == 1 { "person" } else { "people" }); } }
        let mut boxes: BTreeMap<String, usize> = BTreeMap::new();
        for (_, x) in r { let Ok(j) = x else { continue }; for t in j.get("figures_off").and_then(Json::arr).unwrap_or(&[]) { *boxes.entry(t.str().unwrap_or("").into()).or_default() += 1; } }
        if good < n && !boxes.is_empty() { let mut b: Vec<_> = boxes.into_iter().collect(); b.sort_by_key(|x| std::cmp::Reverse(x.1)); o += "Drawings that differ, in points from the top left:\n"; for (s, n) in b.iter().take(10) { let _ = writeln!(o, "- {s}, for {n}"); } }
        if !open.is_empty() { o += "What the data didn't explain:\n"; for x in open.iter().take(25) { let _ = writeln!(o, "- {x}"); } if open.len() > 25 { let _ = writeln!(o, "- and {} more", open.len() - 25); } }
        // Letters that no PDF had can't be drawn in the right font.
        let mut lack: BTreeMap<String, String> = BTreeMap::new();
        for c in self.cases.iter().filter(|c| !c.used) { for g in &c.faces { let known: HashSet<u32> = self.cases.iter().filter(|c| c.used).flat_map(|c| &c.faces).filter(|f| f.family == g.family && f.bold == g.bold && f.italic == g.italic).flat_map(|f| f.letters.keys().copied()).collect(); if known.is_empty() { continue; } for k in g.letters.keys().filter(|k| **k < 0xE000 && !known.contains(k)) { if let Some(ch) = char::from_u32(*k) { let e = lack.entry(format!("{}{}", g.family, if g.bold { " bold" } else { "" })).or_default(); if !e.contains(ch) { e.push(ch); } } } } }
        for (f, l) in lack.iter().filter(|_| self.fonts.is_empty()) { let _ = writeln!(o, "Letters that the first PDFs didn't have in {f}: {l}. A PDF brings only the letters that it uses. Ask for the font file, or give more PDFs and build again."); }
        for x in &self.notes { let _ = writeln!(o, "Note: {x}"); }
        let data = self.cases.iter().filter(|c| c.payload.is_some()).count();
        o += &if good == n && data == 0 { "The shell is exact. Next: ask for the payload of each PDF and the narratives, and give them with port. Until then every text can be changed in the table \"words\".".to_string() }
            else if good == n && data < 3 { format!("All {n} are the same. That proves little yet: ask for more people, with low and high scores, long names and each language.") }
            else if good == n && open.is_empty() { format!("All {n} are the same. Try it on people that weren't used here, or run tryout, before you say that it is done.") }
            else if good == n { "All are the same for these people, but rules are open above, so others may differ. Settle them, or ask for people that show them.".to_string() }
            else { "Go on: take the first point, look at the place in both (compare, picture), change the script with edit_script, then call port with do = check. Repair rules, not single people. If two rounds bring nothing, look for a cause that several points share: a font, a line height, a text that is longer for some.".to_string() };
        o
    }
    /// The place on a page, by its name in the table.
    pub fn place(&self, page: usize, x: f64, y: f64) -> Option<&str> { self.cases[0].slots.iter().filter(|s| s.page + 1 == page && s.lines[0].x < x + 2.0 && s.lines[0].y - s.lines[0].pieces[0].size < y + 4.0).max_by(|a, b| a.lines[0].y.total_cmp(&b.lines[0].y).then(a.lines[0].x.total_cmp(&b.lines[0].x))).map(|s| &*s.id) }
}
fn clip(s: &str) -> String { let t: String = s.chars().take(90).collect(); if t.len() < s.len() { t + "…" } else { t } }
fn whole(x: &str, v: &str) -> bool { x.match_indices(v).any(|(i, _)| !x[..i].ends_with(char::is_alphanumeric) && !x[i + v.len()..].starts_with(char::is_alphanumeric)) }
fn pdf_num(v: f64) -> String { let s = format!("{v:.2}"); s.trim_end_matches('0').trim_end_matches('.').into() }
fn pdf_num4(v: f64) -> String { let s = format!("{v:.4}"); s.trim_end_matches('0').trim_end_matches('.').into() }
/// A straight line through points, if all are near it.
fn line(p: &[(f64, f64)], off: f64) -> Option<(f64, f64)> {
    let n = p.len() as f64; let (mx, my) = (p.iter().map(|p| p.0).sum::<f64>() / n, p.iter().map(|p| p.1).sum::<f64>() / n);
    let d: f64 = p.iter().map(|p| (p.0 - mx).powi(2)).sum(); if d < 1e-9 { return None; }
    let a = p.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f64>() / d; let b = my - a * mx;
    p.iter().all(|p| (a * p.0 + b - p.1).abs() < off).then_some((a, b))
}
fn value(j: &Json) -> String { super::word::literal(j, 0) }
/// A shape as SVG, by itself.
fn drawn_as(s: &Shape) -> String {
    let mut d = String::new(); let p = |a: &(f64, f64)| format!("{} {}", pdf_num(a.0), pdf_num(a.1));
    for g in &s.segs { match g { Seg::M(a) => d += &format!("M{}", p(a)), Seg::L(a) => d += &format!("L{}", p(a)), Seg::C(a, b, c) => d += &format!("C{} {} {}", p(a), p(b), p(c)), Seg::Z => d.push('Z') } }
    let of = |x: &Paint| if let Paint::Flat(c) = x { hex(*c) } else { "none".into() };
    format!("<path d=\"{d}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{}/>", of(&s.fill), of(&s.line), pdf_num(s.thick), { let mut x = String::new(); if s.see[0] < 1.0 { x += &format!(" fill-opacity=\"{}\"", pdf_num(s.see[0])); } if s.see[1] < 1.0 { x += &format!(" stroke-opacity=\"{}\"", pdf_num(s.see[1])); } if !s.dash.is_empty() { x += &format!(" stroke-dasharray=\"{}\"", s.dash.iter().map(|d| pdf_num(*d)).collect::<Vec<_>>().join(" ")); } if s.cap > 0 { x += if s.cap == 1 { " stroke-linecap=\"round\"" } else { " stroke-linecap=\"square\"" }; } if s.join == 1 { x += " stroke-linejoin=\"round\""; } x })
}
impl Live {
    fn svg(&self) -> String {
        if let Some(m) = &self.move_ { return m.clone(); }
        let fill = match &self.fill { Color::Flat(c) => hex(*c), Color::Kinds(w, m, most) => format!("{{{{ ({{ {} }})[{w} or \"\"] or \"{}\" }}}}", m.iter().map(|(k, c)| format!("[{k}] = \"{}\"", hex(*c))).collect::<Vec<_>>().join(", "), hex(*most)), Color::Steps(w, r) => { let mut o = String::from("{{ step("); o += w; for (i, x) in r.iter().enumerate() { o += &format!(", \"{}\"", hex(x.2)); if let Some(n) = r.get(i + 1) { o += &format!(", {}", pdf_num((x.1 + n.0) / 2.0)); } } o + ") }}" } };
        format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{fill}\"{}/>", pdf_num(self.x), pdf_num(self.y), self.w, pdf_num(self.h), if self.see < 1.0 { format!(" fill-opacity=\"{}\"", pdf_num(self.see)) } else { String::new() })
    }
}
fn hex(c: [u8; 3]) -> String { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }
fn frame(s: &[Seg]) -> [f64; 4] { let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN]; for g in s { for p in match g { Seg::M(a) | Seg::L(a) => vec![*a], Seg::C(a, c, d) => vec![*a, *c, *d], Seg::Z => vec![] } { b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]; } } b }
/// A drawing in as many parts as may move apart, each with where it begins and ends.
fn pieces(i: Item, split: bool) -> Vec<(f64, f64, Item)> {
    match i {
        Item::Text(l) => { let y = l.m[5]; vec![(y - l.size * 0.7, y - l.size * 0.7, Item::Text(l))] }
        Item::Photo(p) => { let y = [p.m[5], p.m[5] + p.m[1], p.m[5] + p.m[3], p.m[5] + p.m[1] + p.m[3]].into_iter().fold(f64::MAX, f64::min); vec![(y, y, Item::Photo(p))] }
        Item::Shape(s) => {
            let mut parts: Vec<Vec<Seg>> = vec![]; for g in &s.segs { if matches!(g, Seg::M(_)) || parts.is_empty() { parts.push(vec![]); } parts.last_mut().unwrap().push(g.clone()); }
            if !split || s.even || parts.len() == 1 { let b = frame(&s.segs); return vec![(b[1], b[3], Item::Shape(s))]; }
            parts.into_iter().map(|segs| { let b = frame(&segs); (b[1], b[3], Item::Shape(Shape { segs, ..s.clone() })) }).collect()
        }
    }
}
/// The rows of the pages whose texts grow, and what moves with them.
struct Flowing { f: pdf::Flow, cuts: BTreeMap<usize, Vec<f64>>, moves: HashMap<usize, Vec<Vec<Option<f64>>>>, fixed: HashSet<(usize, usize)>, start: Vec<usize>, longer: Vec<(usize, usize, String, Vec<String>)>, copies: Vec<(usize, usize, String, String, Vec<String>)> }
impl Flowing {
    fn first(&self, p: usize) -> usize { self.start[p] }
    /// Which part something belongs to that begins at y.
    fn band(&self, p: usize, y: f64) -> usize { match self.cuts.get(&p) { Some(c) => self.start[p] + 1 + c.iter().filter(|b| **b <= y + 0.7).count(), None => self.start[p] } }
    /// How far a part was moved for one person, or nothing if it wasn't there.
    fn moved(&self, p: usize, band: usize, k: usize) -> Option<f64> { match self.moves.get(&p) { Some(m) if band > self.start[p] => m[k][band - self.start[p] - 1], _ => Some(0.0) } }
    /// A box or an upright line that begins in one part and ends in another.
    fn stretched(&self, p: usize, a: usize, b: usize, x: &Item) -> Option<String> {
        self.pulled(p, a, b, x).or_else(|| {
            // Each point goes with the part of the page that it stands in.
            let Item::Shape(s) = x else { return None }; if s.segs.len() > 80 || matches!(s.fill, Paint::Blend(_)) || matches!(s.line, Paint::Blend(_)) { return None; }
            let d = |k: usize| { let i = k - self.start[p] - 1; if i == 0 { "0".to_string() } else { format!("d{}[{i}]", p + 1) } };
            let q = |v: &(f64, f64)| { let k = self.band(p, v.1).max(a); if k == a { format!("{} {}", pdf_num(v.0), pdf_num(v.1)) } else { format!("{} {{{{ {} + ({} - {}) * 0.75 }}}}", pdf_num(v.0), pdf_num(v.1), d(k), d(a)) } };
            let mut o = String::new(); for g in &s.segs { match g { Seg::M(v) => o += &format!("M{}", q(v)), Seg::L(v) => o += &format!("L{}", q(v)), Seg::C(a, b, c) => o += &format!("C{} {} {}", q(a), q(b), q(c)), Seg::Z => o.push('Z') } }
            let whole = drawn_as(s); let k = whole.find("\" fill=")?; Some(format!("<path d=\"{o}{}", &whole[k..]))
        })
    }
    fn pulled(&self, p: usize, a: usize, b: usize, x: &Item) -> Option<String> {
        let Item::Shape(s) = x else { return None }; let f = frame(&s.segs);
        let d = |k: usize| { let i = k - self.start[p] - 1; if i == 0 { "0".to_string() } else { format!("d{}[{i}]", p + 1) } };
        let more = format!("({} - {}) * 0.75", d(b), d(a));
        match (&s.fill, &s.line) {
            (Paint::Flat(c), Paint::No) if trace::boxed(&s.segs).is_some() => Some(format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{{{{ {} + {more} }}}}\" fill=\"{}\"{}/>", pdf_num(f[0]), pdf_num(f[1]), pdf_num(f[2] - f[0]), pdf_num(f[3] - f[1]), hex(*c), if s.see[0] < 1.0 { format!(" fill-opacity=\"{}\"", pdf_num(s.see[0])) } else { String::new() })),
            (Paint::No, Paint::Flat(c)) if f[2] - f[0] < 0.05 => Some(format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{{{{ {} + {more} }}}}\" fill=\"{}\"/>", pdf_num(f[0] - s.thick / 2.0), pdf_num(f[1]), pdf_num(s.thick), pdf_num(f[3] - f[1]), hex(*c))),
            (l, Paint::Flat(c)) if trace::boxed(&s.segs).is_some() && !matches!(l, Paint::Blend(_)) => Some(format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{{{{ {} + {more} }}}}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>", pdf_num(f[0]), pdf_num(f[1]), pdf_num(f[2] - f[0]), pdf_num(f[3] - f[1]), if let Paint::Flat(c) = l { hex(*c) } else { "none".into() }, hex(*c), pdf_num(s.thick))),
            _ => None,
        }
    }
}
/// The list and the place in it that an expression reads.
fn numbered(e: &str) -> Option<(String, usize)> { let i = e.find("only(").into_iter().chain(e.find("payload")).min()?; if e[..i].contains("sorted(") { return None; } let r = &e[i..]; let mut at = 0; loop { let a = r[at..].find('[')? + at; let z = r[a..].find(']')? + a; if let Ok(n) = r[a + 1..z].parse() { return Some((r[..a].into(), n)); } at = z; } }
impl Moving {
    /// Puts paragraphs together that a page end took apart, and says for each person how much went over.
    fn spilled(&mut self) -> Vec<Spill> {
        let lang = self.cases[0].lang.clone(); let with: Vec<usize> = (0..self.cases.len()).filter(|i| self.cases[*i].payload.is_some() && self.cases[*i].lang == lang).collect(); let mut o = vec![];
        if with.len() < 2 { return o; }
        for p in 0..self.cases[0].shapes.len().saturating_sub(1) {
            let ends = |c: &Case| -> Option<(usize, Option<usize>)> {
                let twice = |s: &Slot, q: usize| c.slots.iter().any(|o| o.page == q && (o.lines[0].y - s.lines[0].y).abs() < 0.5 && (o.lines[0].x - s.lines[0].x).abs() < 0.5 && o.lines.len() == 1);
                let a = (0..c.slots.len()).filter(|i| c.slots[*i].page == p && !twice(&c.slots[*i], p + 1)).max_by(|a, b| c.slots[*a].lines.last().unwrap().y.total_cmp(&c.slots[*b].lines.last().unwrap().y))?;
                let b = (0..c.slots.len()).filter(|i| c.slots[*i].page == p + 1 && !twice(&c.slots[*i], p)).min_by(|a, b| c.slots[*a].lines[0].y.total_cmp(&c.slots[*b].lines[0].y)).filter(|b| { let (a, b) = (&c.slots[a], &c.slots[*b]); (a.lines[0].x - b.lines[0].x).abs() < 0.6 && (a.lines[0].pieces[0].size - b.lines[0].pieces[0].size).abs() < 0.1 });
                Some((a, b)) };
            let all: Option<Vec<(usize, Option<usize>)>> = with.iter().map(|k| ends(&self.cases[*k])).collect(); let Some(all) = all else { continue };
            let said = |n: usize| { let c = &self.cases[with[n]].slots; let a = even(&c[all[n].0].words); let b = all[n].1.map(|b| even(&c[b].words)); (a.clone(), b.map(|b| format!("{a} {b}"))) };
            let said: Vec<(String, Option<String>)> = (0..with.len()).map(said).collect();
            let Some(text) = said.iter().flat_map(|s| [Some(s.0.clone()), s.1.clone()]).flatten().find(|t| said.iter().all(|s| s.0 == *t || s.1.as_ref() == Some(t)) && said.iter().any(|s| s.1.as_ref() == Some(t))) else { continue };
            let mut rest = vec![]; let (mut lo, mut hi, mut lead, mut top) = (0.0f64, f64::MAX, 0.0f64, 0.0);
            for (n, k) in with.iter().enumerate() { let c = &self.cases[*k].slots; let a = &c[all[n].0]; if a.lines.len() > 1 { lead = a.lead; } lo = lo.max(a.lines.last().unwrap().y); }
            if lead == 0.0 { continue; }
            for (n, k) in with.iter().enumerate() { let split = said[n].0 != text; let c = &mut self.cases[*k].slots; let (a, b) = all[n];
                if !split { rest.push(0); continue; }
                let b = b.unwrap(); let more = c[b].lines.clone(); top = more[0].y; hi = hi.min(c[a].lines.last().unwrap().y + lead); rest.push(more.len());
                let mut y = c[a].lines.last().unwrap().y; for mut l in more { y += lead; l.y = y; c[a].lines.push(l); } let w = c[b].words.clone(); c[a].words += " "; c[a].words += &w; c[a].lead = lead; c.remove(b); }
            // How much further down things begin when a paragraph goes on above them.
            let first = |k: usize| self.cases[k].slots.iter().filter(|s| s.page == p + 1).map(|s| s.lines[0].y).fold(f64::MAX, f64::min);
            let (mut with_none, mut with_some) = (vec![], vec![]); for (n, k) in with.iter().enumerate() { if rest[n] == 0 { with_none.push(first(*k)); } else { with_some.push(first(*k) - rest[n] as f64 * lead); } }
            let gap = if with_none.is_empty() { 0.0 } else { with_some[0] - with_none[0] };
            let id = self.cases[with[0]].slots[all[0].0].id.clone();
            o.push(Spill { page: p, rest, id, limit: if hi < f64::MAX && hi > lo { (lo + hi) / 2.0 } else { lo + lead * 0.4 }, top, lead, gap });
        }
        o
    }
    /// Rows for lists that are longer than that of the first person.
    fn longer(&self, flow: &mut Flowing, slots: &mut Vec<Slot>, map: &mut Map, held: &mut HashMap<String, char>, lens: &[HashMap<String, usize>]) {
        for (p, n, a, ids) in flow.longer.clone() {
            let len = |k: usize| lens[k].get(&a).copied().unwrap_or(0); let have = len(0); let most = (0..lens.len()).map(len).max().unwrap_or(0) + 2;
            for k in 1..=most.saturating_sub(have) {
                let (from, to) = (format!("{a}[{have}]"), format!("{a}[{}]", have + k)); let is = format!("{to} ~= nil");
                let mut mine = vec![];
                for id in &ids { let mut s = slots.iter().find(|s| s.id == *id).unwrap().clone(); s.id = format!("{id}_{}", have + k); mine.push(s.id.clone()); if let Some(c) = held.get(id).copied() { held.insert(s.id.clone(), c); } if flow.f.wraps.contains(id) { flow.f.wraps.insert(s.id.clone()); }
                    let v: Vec<_> = map.values.iter().filter(|v| v.0 == *id).map(|v| (s.id.clone(), v.1.replace(&from, &to), v.2)).collect(); map.values.extend(v);
                    let e: Vec<Entry> = map.entries.iter().filter(|e| e.at == *id).map(|e| Entry { at: s.id.clone(), part: e.part, facts: e.facts.iter().map(|f| (f.0.clone(), f.1.replace(&from, &to))).collect() }).collect(); map.entries.extend(e);
                    slots.push(s); }
                if let Some(r) = flow.f.rows.iter_mut().find(|r| r.0 == p) { r.1[n].more.push(is.clone()); }
                flow.copies.push((flow.start[p] + 1 + n, p, format!("\"{}_{k}\"", n + 1), is, mine));
            }
        }
    }
    /// Finds out whether a page moves down where its texts grow, and proves it with every person.
    fn flowing(&self, slots: &[Slot], t: &trace::Traced, with: &[usize], to: &[Vec<Option<usize>>], map: &Map, rooms: &HashMap<(usize, i64, i64), ([f64; 2], f64)>, lens: &[HashMap<String, usize>], wander: &HashSet<(usize, String)>, spills: &[Spill], open: &mut Vec<String>) -> Flowing {
        let mut o = Flowing { f: pdf::Flow::default(), cuts: BTreeMap::new(), moves: HashMap::new(), fixed: HashSet::new(), start: vec![], longer: vec![], copies: vec![] };
        let end = |s: &Slot| s.lines.last().unwrap().y + s.lines[0].pieces[0].size * 0.22;
        'page: for p in 0..t.pages.len() {
            o.start.push(o.f.bands.len()); o.f.bands.push(pdf::Band { page: p, ..Default::default() });
            let here: Vec<usize> = { let mut v: Vec<usize> = (0..slots.len()).filter(|i| slots[*i].page == p && !wander.contains(&(p, even(&self.cases[0].slots[*i].words)))).collect(); v.sort_by(|a, b| slots[*a].lines[0].y.total_cmp(&slots[*b].lines[0].y)); v };
            let dy = |k: usize, i: usize| to[k][i].map(|j| self.cases[with[k]].slots[j].lines[0].y - slots[i].lines[0].y);
            let moving = |i: usize| (0..with.len()).any(|k| dy(k, i).is_some_and(|d| d.abs() > 0.6));
            let missing = |i: usize| (0..with.len()).any(|k| to[k][i].is_none());
            let from = spills.iter().find(|s| s.page + 1 == p); let to_next = spills.iter().find(|s| s.page == p);
            if to_next.is_none() && from.is_none() && !here.iter().any(|i| moving(*i) || missing(*i)) || with.len() < 2 { continue; }
            // Cells whose text stands in the middle of a row of fixed height.
            let mid = |s: &Slot| (s.lines[0].y + s.lines.last().unwrap().y) / 2.0;
            let column = |i: usize| (slots[i].lines[0].x.round() as i64, (slots[i].lines[0].pieces[0].size * 5.0).round() as i64);
            let same = |i: usize| (0..with.len()).all(|k| to[k][i].is_some_and(|j| (mid(&self.cases[with[k]].slots[j]) - mid(&slots[i])).abs() < 0.8));
            let sure: HashSet<(i64, i64)> = here.iter().filter(|i| moving(**i) && same(**i)).map(|i| column(*i)).collect();
            let middle: HashSet<usize> = here.iter().copied().filter(|i| sure.contains(&column(*i)) && same(*i)).collect();
            for i in &middle { o.f.centered.insert(slots[*i].id.clone()); o.f.wraps.insert(slots[*i].id.clone()); }
            let moving = |i: usize| !middle.contains(&i) && moving(i);
            if to_next.is_none() && from.is_none() && !here.iter().any(|i| moving(*i) || missing(*i)) { continue; }
            // Those that stand still although others move, such as the page number.
            let low = here.iter().filter(|i| moving(**i) || missing(**i)).map(|i| slots[*i].lines[0].y).fold(f64::MAX, f64::min);
            let mut firm: HashSet<usize> = HashSet::new();
            'again: loop {
            let still: HashSet<usize> = here.iter().copied().filter(|i| middle.contains(i) || firm.contains(i) || slots[*i].lines[0].y > low && !moving(*i) && (!missing(*i) || (0..with.len()).any(|k| dy(k, *i).is_some() && here.iter().any(|j| slots[*j].lines[0].y < slots[*i].lines[0].y - 1.0 && dy(k, *j).is_some_and(|d| d.abs() > 0.6))))).collect();
            let mut rows: Vec<(f64, f64, Vec<usize>)> = vec![];
            for i in here.iter().copied().filter(|i| !still.contains(i)) { let (a, b) = (slots[i].lines[0].y - slots[i].lines[0].pieces[0].size * 0.6, end(&slots[i])); match rows.last_mut() { Some(r) if a < r.1 => { r.1 = r.1.max(b); r.2.push(i); } _ => rows.push((a, b, vec![i])) } }
            if from.is_some() { rows.insert(0, (0.0, 0.5, vec![])); }
            let pre = |k: usize| from.map_or(0.0, |s| { let of = |n: usize| n as f64 * s.lead + if n > 0 { s.gap } else { 0.0 }; of(s.rest[k]) - of(s.rest[0]) });
            let known = |s: &Slot| s.lines.len() > 1 || rooms[&(s.page, s.lines[0].x.round() as i64, (s.lines[0].pieces[0].size * 5.0).round() as i64)].1 > 0.0;
            let lead: HashMap<usize, f64> = rows.iter().flat_map(|r| r.2.iter().map(|i| { let s = &slots[*i]; (*i, if s.lines.len() > 1 { s.lead } else { let l = r.2.iter().map(|j| &slots[*j]).filter(|o| known(o) && (o.lines[0].pieces[0].size - s.lines[0].pieces[0].size).abs() < 0.1).map(|o| o.lead).fold(f64::MAX, f64::min); if l < f64::MAX { l } else { s.lead } }) }).collect::<Vec<_>>()).collect();
            let tall = |i: usize| slots[i].lines.len() as f64 * lead[&i];
            let grows = |i: usize| map.entries.iter().any(|e| e.at == slots[i].id) || slots[i].kind == "narrative" || to.iter().enumerate().any(|(k, t)| t[i].is_some_and(|j| self.cases[with[k]].slots[j].lines.len() != slots[i].lines.len()));
            let mut need: Vec<bool> = rows.iter().map(|r| r.2.is_empty() || r.2.iter().any(|i| grows(*i)) || r.2.iter().all(|i| missing(*i))).collect();
            for r in 1..rows.len() { if rows[r].2.iter().all(|i| missing(*i)) { need[r - 1] = true; } if to_next.is_some_and(|s| rows[r].2.iter().any(|i| slots[*i].id == s.id)) { need[r - 1] = true; need[r] = true; } }
            // The last rows of lists that are longer for others.
            let mut lists: Vec<(usize, String)> = vec![];
            let len = |k: usize, a: &str| lens[k].get(a).copied().unwrap_or(0);
            let of = |r: usize| -> Vec<(String, usize)> { rows[r].2.iter().flat_map(|i| { let id = &slots[*i].id; map.values.iter().filter(move |v| v.0 == *id).map(|v| v.1.clone()).chain(map.entries.iter().filter(move |e| e.at == *id).flat_map(|e| e.facts.iter().map(|f| f.1.clone()))) }).filter_map(|e| numbered(&e)).collect() };
            for r in 1..rows.len() {
                let before = of(r - 1); let Some((a, _)) = of(r).into_iter().find(|(a, n)| len(0, a) == *n && (*n == 1 || before.contains(&(a.clone(), n - 1)))) else { continue };
                if (0..with.len()).any(|k| len(k, &a) != len(0, &a)) { need[r] = true; need[r - 1] = true; lists.push((r, a)); }
            }
            // From one row of a list to the next, as anybody shows it.
            // Browsers put rows on whole pixels, so the longest list says best how far apart they are.
            let mut steps: HashMap<usize, f64> = HashMap::new(); let mut paces: HashMap<String, f64> = HashMap::new();
            for r in 1..rows.len() { for (a, _) in of(r) { if paces.contains_key(&a) { continue; } let first: Vec<usize> = (0..rows.len()).filter(|q| of(*q).contains(&(a.clone(), 1))).filter_map(|q| rows[q].2.iter().copied().find(|i| map.values.iter().any(|v| v.0 == slots[*i].id && numbered(&v.1).is_some_and(|x| x.0 == a)))).collect(); let Some(i) = first.first().copied() else { continue };
                let mut best: Option<(usize, f64)> = None;
                for k in 0..with.len() { let n = len(k, &a); if n < 2 { continue; } let Some(j) = to[k][i] else { continue }; let c = &self.cases[with[k]].slots; let s0 = &c[j]; let mut l: Vec<f64> = c.iter().filter(|o| o.page == p && (o.lines[0].x - s0.lines[0].x).abs() < 1.0 && (o.lines[0].pieces[0].size - s0.lines[0].pieces[0].size).abs() < 0.1 && o.lines[0].y >= s0.lines[0].y).map(|o| o.lines[0].y - s0.lines[0].y).collect(); l.sort_by(f64::total_cmp); let Some(d) = l.get(n - 1) else { continue }; let even = d / (n - 1) as f64; if l.iter().take(n).enumerate().any(|(q, y)| (y - even * q as f64).abs() > 1.2) { paces.insert(a.clone(), 0.0); break; } let b = best.unwrap_or((0, 0.0)); best = Some((b.0 + n - 1, (b.1 * b.0 as f64 + d) / (b.0 + n - 1) as f64)); }
                if paces.contains_key(&a) { continue; } if let Some((_, d)) = best.filter(|b| b.1 > 1.0 && b.1 < 300.0) { paces.insert(a.clone(), d); } } }
            paces.retain(|_, d| *d > 0.0);
            for (r, a) in &lists { if let Some(d) = paces.get(a) { steps.insert(*r, *d); } }
            let cut: Vec<usize> = (0..rows.len()).filter(|r| need[*r]).collect();
            // What goes when a row goes: seldom just its height, since a list without rows has no edges either.
            let mut loss: HashMap<usize, f64> = HashMap::new();
            for (n, r) in cut.iter().enumerate() { let top = if n > 0 { rows[cut[n - 1]].1 } else { 0.0 }; loss.insert(*r, of(*r).iter().find(|(a, n)| *n > 1 && paces.contains_key(a)).filter(|_| rows[*r].2.iter().all(|i| tall(*i) <= lead[i] * 1.01)).map_or(rows[*r].1 - top, |(a, _)| paces[a])); }
            for round in 0..2 { let _ = round; for (n, r) in cut.iter().enumerate() {
                let gone = |k: usize, r: usize| !rows[r].2.is_empty() && rows[r].2.iter().all(|i| to[k][*i].is_none());
                // The nearest row below that is there, measured from the nearest above.
                let mut seen: Vec<f64> = vec![];
                for k in 0..with.len() { if !gone(k, *r) || *r == 0 || gone(k, r - 1) { continue; } let growth = rows[r - 1].2.iter().map(|i| to[k][*i].map_or(0.0, |j| self.cases[with[k]].slots[j].lines.len() as f64 * lead[i])).fold(0.0, f64::max) - rows[r - 1].2.iter().map(|i| tall(*i)).fold(0.0, f64::max);
                    let Some(next) = (r + 1..rows.len()).find(|x| !gone(k, *x)) else {
                        // Nothing stands below, but the box around it got lower.
                        let Some(up) = rows[r - 1].2.iter().find_map(|i| dy(k, *i)) else { continue }; let others: f64 = (r + 1..rows.len()).filter(|x| cut.contains(x)).map(|x| loss[&x]).sum();
                        if let Some(d) = self.cases[0].boxes.iter().filter(|b| b.page == p && b.y < rows[*r].0 && b.y + b.h > rows[*r].1).min_by(|a, b| a.h.total_cmp(&b.h)).and_then(|b| self.cases[with[k]].boxes.iter().find(|o| o.page == p && o.fill == b.fill && (o.x - b.x).abs() < 0.5 && (o.w - b.w).abs() < 0.5 && (o.y - b.y - up).abs() < 1.0).map(|o| b.h - o.h)) { seen.push(d + growth - others); }
                        continue };
                    let d = |r: usize| rows[r].2.iter().find_map(|i| dy(k, *i)); let (Some(a), Some(b)) = (d(r - 1), d(next)) else { continue };
                    let others: f64 = (r + 1..next).filter(|x| cut.contains(x)).map(|x| loss[&x]).sum(); if (n..cut.len()).any(|m| cut[m] > *r && cut[m] < next && cut[m] == cut[n]) { continue; } seen.push(a - b + growth - others); }
                if !seen.is_empty() && !of(*r).iter().any(|(a, n)| *n > 1 && paces.contains_key(a)) { seen.sort_by(f64::total_cmp); loss.insert(*r, seen[seen.len() / 2]); }
            } }
            // For each person: where every part went.
            let mut m: Vec<Vec<Option<f64>>> = vec![];
            for (k, t) in to.iter().enumerate() {
                let (mut l, mut sum) = (vec![], 0.0);
                for (n, r) in cut.iter().enumerate() {
                    let row = &rows[*r]; if row.2.is_empty() { l.push(Some(sum)); sum += pre(k); continue; } let gone = row.2.iter().all(|i| t[*i].is_none());
                    l.push(if gone { None } else { Some(sum) });
                    let top = if n > 0 { rows[cut[n - 1]].1 } else { 0.0 };
                    if let Some((_, a)) = lists.iter().find(|l| l.0 == *r) { sum += len(k, a).saturating_sub(len(0, a)) as f64 * steps.get(r).copied().unwrap_or(row.1 - top); }
                    sum += if gone { -loss[r] } else { row.2.iter().map(|i| t[*i].map_or(0.0, |j| { let s = &self.cases[with[k]].slots[j]; s.lines.len() as f64 * lead[i] })).fold(0.0, f64::max) - row.2.iter().map(|i| tall(*i)).fold(0.0, f64::max) };
                }
                l.push(Some(sum)); m.push(l);
            }
            let listed: HashSet<usize> = (0..rows.len()).filter(|r| of(*r).iter().any(|(a, _)| paces.contains_key(a) || lists.iter().any(|l| l.1 == *a))).collect();
            let of = |y: f64| cut.iter().filter(|r| rows[**r].1 <= y).count();
            // What never moved although all above it should have pushed it stands on the page, not in the text.
            let more: Vec<usize> = here.iter().copied().filter(|i| !still.contains(i)).filter(|i| { let y = slots[*i].lines[0].y - slots[*i].lines[0].pieces[0].size * 0.6; let v: Vec<(f64, f64)> = m.iter().enumerate().filter_map(|(k, m)| Some((dy(k, *i)?, m[of(y)]?))).collect(); v.iter().all(|x| x.0.abs() < 0.3) && v.iter().any(|x| x.1.abs() > 3.0) }).collect();
            if !more.is_empty() { firm.extend(more); continue 'again; }
            let (mut right, mut all, mut off) = (0, 0, String::new());
            for i in here.iter().filter(|i| !still.contains(i)) { for (k, m) in m.iter().enumerate() { if let (Some(d), Some(w)) = (dy(k, *i), m[of(slots[*i].lines[0].y - slots[*i].lines[0].pieces[0].size * 0.6)]) { all += 1; if (d - w).abs() < 0.8 { right += 1; } else if off.is_empty() { off = format!("{} went {:.1} pt for {}, {:.1} expected", slots[*i].id, d, self.cases[with[k]].name, w); } } } }
            if right * 100 < all * 80 { open.push(format!("page {}: things stand at other heights for other people, and longer texts explain it only for {} % ({off}). Perhaps rows depend on the data, or a page ends elsewhere", p + 1, right * 100 / all.max(1))); continue 'page; }
            if right < all { open.push(format!("page {}: that things move down with longer texts holds for {} % ({off})", p + 1, right * 100 / all)); }
            let mut list = vec![];
            for (n, r) in cut.iter().enumerate() {
                if rows[*r].2.is_empty() { let s = from.unwrap(); let all = s.rest[0] as f64 * s.lead + if s.rest[0] > 0 { s.gap } else { 0.0 }; list.push(pdf::Row { shift: Some(format!("over{0} * {1} + (over{0} > 0 and {2} or 0) - {3}", s.page + 1, pdf_num(s.lead * 4.0 / 3.0), pdf_num(s.gap * 4.0 / 3.0), pdf_num(all * 4.0 / 3.0))), ..Default::default() }); continue; }
                let row = &rows[*r]; let size = row.2.iter().map(|i| tall(*i)).fold(0.0, f64::max);
                let cells: Vec<String> = row.2.iter().filter(|i| grows(**i)).map(|i| slots[*i].id.clone()).collect();
                let least = row.2.iter().filter(|i| !grows(**i)).map(|i| tall(*i)).fold(0.0, f64::max);
                o.f.wraps.extend(cells.iter().cloned());
                let is = if row.2.iter().all(|i| missing(*i)) || listed.contains(r) { row.2.iter().find_map(|i| { let id = &slots[*i].id; map.values.iter().find(|v| v.0 == *id && numbered(&v.1).is_some()).map(|v| v.1.clone()).or_else(|| map.entries.iter().find(|e| e.at == *id).and_then(|e| e.facts.iter().map(|f| f.1.clone()).find(|f| numbered(f).is_some()))) }).map(|w| match numbered(&w) { Some((a, n)) => format!("{a}[{n}] ~= nil"), None => format!("{w} ~= nil") }) } else { None };
                let is = is.or_else(|| row.2.iter().map(|i| map.whens.iter().find(|w| w.0 == slots[*i].id).map(|w| w.1.clone())).collect::<Option<Vec<_>>>().and_then(|w| w.into_iter().next()));
                if is.is_none() && row.2.iter().all(|i| missing(*i)) { open.push(format!("{} on page {} isn't there for everyone, and no field says when", slots[row.2[0]].id, p + 1)); }
                list.push(pdf::Row { base: size, least, room: loss[r], step: steps.get(r).copied().unwrap_or(row.1 - if n > 0 { rows[cut[n - 1]].1 } else { 0.0 }), is, cells, more: vec![], shift: None });
                if let Some((_, a)) = lists.iter().find(|l| l.0 == *r) { o.longer.push((p, n, a.clone(), row.2.iter().map(|i| slots[*i].id.clone()).collect())); }
            }
            for n in 0..=cut.len() { o.f.bands.push(pdf::Band { page: p, below: (n > 0).then_some(n), when: list.get(n).and_then(|r| r.is.clone()), ..Default::default() }); }
            for i in &here { let b = if still.contains(i) { o.start[p] } else { o.start[p] + 1 + of(slots[*i].lines[0].y - slots[*i].lines[0].pieces[0].size * 0.6) }; o.f.slots.insert(slots[*i].id.clone(), b); }
            o.cuts.insert(p, cut.iter().map(|r| rows[*r].1).collect()); o.moves.insert(p, m); o.f.rows.push((p, list));
            // Drawings that are the same for everybody although the page moves.
            for (i, x) in t.pages[p].items.iter().enumerate() { if let Item::Shape(s) = x { let b = frame(&s.segs); let (a, z) = (o.band(p, b[1]), o.band(p, b[3])); let goes = |b: usize| (0..with.len()).any(|k| o.moved(p, b, k).is_none_or(|d| d.abs() > 0.8)); if (goes(a) || goes(z)) && with.iter().all(|k| self.cases[*k].marks.contains(&mark(p, &b))) { o.fixed.insert((p, i)); } } }
            break; }
        }
        // Without a page that moves there is no place to go on.
        for s in spills { if o.cuts.contains_key(&s.page) && o.cuts.contains_key(&(s.page + 1)) { o.f.wraps.insert(s.id.clone()); o.f.spills.push((s.id.clone(), s.page, s.limit, s.top)); } }
        for s in slots { o.f.slots.entry(s.id.clone()).or_insert(o.start[s.page]); }
        o
    }
}
fn mark(p: usize, b: &[f64; 4]) -> (usize, [i64; 4]) { (p, b.map(|v| (v * 5.0).round() as i64)) }
/// The drawings of a page without its words, two dots to a point. Rough at edges, and the same for both.
fn dots(t: &trace::Traced, p: usize, w: usize, h: usize) -> Vec<u32> {
    const K: f64 = 2.0;
    let mut o = vec![0xffffffu32; w * h];
    let Some(s) = t.pages.get(p) else { return o };
    fn flat(s: &[Seg]) -> Vec<Vec<(f64, f64)>> { let mut o: Vec<Vec<(f64, f64)>> = vec![]; for g in s { match g { Seg::M(a) => o.push(vec![*a]), Seg::L(a) => if let Some(l) = o.last_mut() { l.push(*a) }, Seg::C(a, b, c) => if let Some(l) = o.last_mut() { let q = *l.last().unwrap(); for i in 1..=8 { let t = i as f64 / 8.0; let u = 1.0 - t; let f = |q: f64, a: f64, b: f64, c: f64| u * u * u * q + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * c; l.push((f(q.0, a.0, b.0, c.0), f(q.1, a.1, b.1, c.1))); } }, Seg::Z => if let Some(l) = o.last_mut() { let a = l[0]; l.push(a); } } } o }
    let fill = |o: &mut Vec<u32>, l: &[Vec<(f64, f64)>], even: bool, c: [u8; 3], see: f64, clip: [f64; 4]| {
        let (mut top, mut low) = (f64::MAX, f64::MIN); for q in l.iter().flatten() { top = top.min(q.1); low = low.max(q.1); }
        let (top, low) = (top.max(clip[1]), low.min(clip[3])); if top > low { return; }
        // What is thinner than a dot is a dot.
        let (a, z) = ((top * K).round() as i64, ((low * K).round() as i64).max((top * K).round() as i64 + 1));
        for y in a.max(0)..z.min(h as i64) {
            let at = ((y as f64 + 0.5) / K).clamp(top + 1e-6, (low - 1e-6).max(top + 1e-6));
            let mut x: Vec<(f64, i32)> = vec![];
            for q in l { let n = q.len(); for i in 0..n { let (a, b) = (q[i], q[(i + 1) % n]); if (a.1 <= at) != (b.1 <= at) { x.push((a.0 + (at - a.1) * (b.0 - a.0) / (b.1 - a.1), if b.1 > a.1 { 1 } else { -1 })); } } }
            x.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut turn = 0;
            for i in 0..x.len() { let was = turn; turn += x[i].1; let _ = was; let inside = if even { i % 2 == 0 } else { turn != 0 }; if !inside || i + 1 >= x.len() { continue; }
                let (l, r) = (x[i].0.max(clip[0]), x[i + 1].0.min(clip[2])); if r - l < 0.02 { continue; } let (l, r) = ((l * K).round() as i64, ((r * K).round() as i64).max((l * K).round() as i64 + 1));
                for x in l.max(0)..r.min(w as i64) { let d = &mut o[y as usize * w + x as usize]; let m = |sh: u32, v: u8| ((((*d >> sh) & 255) as f64 * (1.0 - see) + v as f64 * see).round() as u32) << sh; *d = m(16, c[0]) | m(8, c[1]) | m(0, c[2]); }
            }
        }
    };
    for i in &s.items { if let Item::Shape(x) = i {
        let mut clip = [0.0, 0.0, s.w, s.h]; for k in &x.clip { let c = trace::boxed(&t.clips[*k].0).unwrap_or(frame(&t.clips[*k].0)); clip = [clip[0].max(c[0]), clip[1].max(c[1]), clip[2].min(c[2]), clip[3].min(c[3])]; }
        let of = |p: &Paint| match p { Paint::No => None, Paint::Flat(c) => Some(*c), Paint::Blend(b) => t.blends.get(*b).and_then(|b| b.stops.first()).map(|s| s.1) };
        // What is cut out by another shape than a box.
        let odd: Vec<usize> = x.clip.iter().copied().filter(|k| trace::boxed(&t.clips[*k].0).is_none()).collect();
        let before = (!odd.is_empty()).then(|| o.clone());
        let l = flat(&x.segs);
        if let Some(c) = of(&x.fill) { fill(&mut o, &l, x.even, c, x.see[0], clip); }
        if let Some(c) = of(&x.line) { let r = (x.thick / 2.0).max(0.2); for q in &l { for e in q.windows(2) { let (a, b) = (e[0], e[1]); let d = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt(); if d < 1e-6 { continue; } let (u, v) = ((b.1 - a.1) / d * r, (a.0 - b.0) / d * r); fill(&mut o, &[vec![(a.0 + u, a.1 + v), (b.0 + u, b.1 + v), (b.0 - u, b.1 - v), (a.0 - u, a.1 - v)]], false, c, x.see[1], clip); } } }
        if let Some(b) = before { for k in odd { let mut m = vec![0xffffffu32; w * h]; fill(&mut m, &flat(&t.clips[k].0), t.clips[k].1, [0, 0, 0], 1.0, [0.0, 0.0, s.w, s.h]); for i in 0..o.len() { if m[i] != 0 { o[i] = b[i]; } } } }
    } }
    o
}
/// How much of the drawings looks the same, and where it doesn't.
fn drawn(old: &[u8], new: &[u8]) -> Result<(f64, Vec<String>), String> {
    let (a, b) = (trace::trace(old)?, trace::trace(new)?);
    let (mut all, mut off, mut spots) = (0usize, 0usize, vec![]);
    for p in 0..a.pages.len().max(b.pages.len()) {
        let q = a.pages.get(p).or(b.pages.get(p)).unwrap(); let (w, h) = ((q.w * 2.0).ceil() as usize, (q.h * 2.0).ceil() as usize);
        let (x, y) = (dots(&a, p, w, h), dots(&b, p, w, h));
        if let Ok(d) = std::env::var("DOTS") { for (n, v) in [("a", &x), ("b", &y)] { let mut o = format!("P6 {w} {h} 255\n").into_bytes(); for c in v { o.extend([(c >> 16) as u8, (c >> 8) as u8, *c as u8]); } let _ = std::fs::write(format!("{d}/{p}{n}.ppm"), o); } }
        let like = |a: u32, b: u32| [16, 8, 0].iter().all(|s| (((a >> s) & 255) as i32 - ((b >> s) & 255) as i32).abs() < 14);
        let near = |v: u32, o: &[u32], i: usize| { let (cx, cy) = (i % w, i / w); (cy.saturating_sub(2)..=(cy + 2).min(h - 1)).any(|yy| (cx.saturating_sub(2)..=(cx + 2).min(w - 1)).any(|xx| like(o[yy * w + xx], v))) };
        let mut here: BTreeMap<(usize, usize), (usize, [usize; 4], u32, u32)> = BTreeMap::new();
        for i in 0..w * h { let (u, v) = (x[i], y[i]); if u == 0xffffff && v == 0xffffff { continue; } all += 1; if like(u, v) || near(u, &y, i) && near(v, &x, i) { continue; } off += 1; let (cx, cy) = (i % w / 2, i / w / 2); let e = here.entry((cy / 40, cx / 80)).or_insert((0, [cx, cy, cx, cy], u, v)); e.0 += 1; e.1 = [e.1[0].min(cx), e.1[1].min(cy), e.1[2].max(cx), e.1[3].max(cy)]; }
        for (_, (n, b, u, v)) in here { if n > 24 { spots.push(format!("page {} from {}, {} to {}, {}: #{u:06x} there, #{v:06x} here", p + 1, b[0], b[1], b[2] + 1, b[3] + 1)); } }
    }
    Ok((((1.0 - off as f64 / all.max(1) as f64) * 1000.0).round() / 10.0, spots))
}
