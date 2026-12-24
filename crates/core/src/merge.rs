//! Comparing and merging documents by what they contain, not by lines: an
//! element is the same element wherever it stands in the file, by its id, and
//! a table, setting or component by its name.
use crate::json::Json;
use std::collections::HashMap;

type Object = [(String, Json)];

/// What tells an item of a list from the others.
fn key(j: &Json) -> Option<String> {
    j.get("id").and_then(Json::num).map(|n| n.to_string()).or_else(|| j.get("name").or(j.get("code")).and_then(Json::str).map(String::from))
}
/// Keys of a list, if every item has one of its own.
fn keys(a: &[Json]) -> Option<HashMap<String, usize>> {
    let m: HashMap<String, usize> = a.iter().enumerate().map(|(i, v)| Some((key(v)?, i))).collect::<Option<_>>()?;
    (m.len() == a.len()).then_some(m)
}
fn find<'a>(o: &'a Object, k: &str) -> &'a Json {
    o.iter().find(|(x, _)| x == k).map_or(&Json::Null, |(_, v)| v)
}
fn short(j: &Json) -> String {
    let s = match j {
        Json::Null => "nothing".into(),
        Json::Str(s) => format!("\"{}\"", s.replace('\n', " ")),
        j => j.to_string(),
    };
    if s.chars().count() > 60 { s.chars().take(57).collect::<String>() + "…" } else { s }
}
/// How a person would call an item.
fn title(j: &Json) -> String {
    let get = |k: &str| j.get(k).and_then(Json::str).filter(|s| !s.is_empty());
    let kind = get("kind");
    let name = get("name").or(get("title")).or(get("text")).or(get("use")).or(get("data"));
    let id = j.get("id").and_then(Json::num).map(|n| format!(" {n}")).unwrap_or_default();
    match (kind, name) {
        (Some(k), Some(n)) => format!("{k}{id} {}", short(&n.into())),
        (Some(k), None) => format!("{k}{id}"),
        (None, Some(n)) => format!("\"{n}\""),
        _ => "item".into(),
    }
}
fn at(path: &str, k: &str) -> String {
    if path.is_empty() { k.into() } else { format!("{path}, {k}") }
}

/// Bring together what `a` and `b` each changed since `base`. Where both
/// changed the same thing differently, `a` wins and the place is noted.
pub fn merge(base: &Json, a: &Json, b: &Json) -> (Json, Vec<String>) {
    let mut clash = vec![];
    let j = both(base, a, b, "", &mut clash);
    (j, clash)
}

fn both(base: &Json, a: &Json, b: &Json, path: &str, clash: &mut Vec<String>) -> Json {
    if a == b || b == base {
        return a.clone();
    }
    if a == base {
        return b.clone();
    }
    match (base, a, b) {
        (Json::Obj(_) | Json::Null, Json::Obj(x), Json::Obj(y)) => {
            let o: &Object = if let Json::Obj(o) = base { o } else { &[] };
            let mut out = vec![];
            for (k, _) in x.iter().chain(y.iter().filter(|(k, _)| x.iter().all(|(n, _)| n != k))) {
                match both(find(o, k), find(x, k), find(y, k), &at(path, k), clash) {
                    Json::Null => {}
                    v => out.push((k.clone(), v)),
                }
            }
            Json::Obj(out)
        }
        (_, Json::Arr(x), Json::Arr(y)) => {
            let o: &[Json] = base.arr().unwrap_or(&[]);
            match (keys(o), keys(x), keys(y)) {
                (Some(ko), Some(kx), Some(ky)) if !(x.is_empty() && y.is_empty()) => items((o, &ko), (x, &kx), (y, &ky), path, clash),
                _ => match splice(o, x, y) {
                    Some(v) => Json::Arr(v),
                    None => note(a, b, path, clash),
                },
            }
        }
        (Json::Str(o), Json::Str(x), Json::Str(y)) if o.contains('\n') => {
            // Code and long text, line by line.
            let lines = |s: &str| s.split('\n').map(Json::from).collect::<Vec<_>>();
            match splice(&lines(o), &lines(x), &lines(y)) {
                Some(v) => Json::Str(v.iter().filter_map(Json::str).collect::<Vec<_>>().join("\n")),
                None => note(a, b, path, clash),
            }
        }
        _ => note(a, b, path, clash),
    }
}
fn note(a: &Json, b: &Json, path: &str, clash: &mut Vec<String>) -> Json {
    clash.push(format!("{path}: kept {}, not {}", short(a), short(b)));
    // Something changed is worth more than nothing.
    if *a == Json::Null { b.clone() } else { a.clone() }
}

type Side<'a> = (&'a [Json], &'a HashMap<String, usize>);

fn items(o: Side, x: Side, y: Side, path: &str, clash: &mut Vec<String>) -> Json {
    let nothing = &Json::Null;
    let of = |s: Side<'_>, k: &str| s.1.get(k).map(|i| s.0[*i].clone());
    let mut fresh = o.0.iter().chain(x.0).chain(y.0).filter_map(|j| j.get("id").and_then(Json::num)).fold(0.0, f64::max);
    // If only the other side changed the order, its order counts.
    let order = |s: Side| s.0.iter().filter_map(key).filter(|k| x.1.contains_key(k) && y.1.contains_key(k) && o.1.contains_key(k)).collect::<Vec<_>>();
    let theirs = order(x) == order(o) && order(y) != order(o);
    let (lead, rest) = if theirs { (y, x) } else { (x, y) };
    let mut out: Vec<(String, Json)> = vec![];
    for j in lead.0 {
        let k = key(j).unwrap();
        let (vo, vx, vy) = (of(o, &k), of(x, &k), of(y, &k));
        let mine = if theirs { &vy } else { &vx };
        let v = match (&vo, &vx, &vy) {
            // Both added something under one number: these are two elements.
            (None, Some(_), Some(_)) if j.get("id").is_some() && vx != vy => mine.clone().unwrap(),
            _ => both(vo.as_ref().unwrap_or(nothing), vx.as_ref().unwrap_or(nothing), vy.as_ref().unwrap_or(nothing), &at(path, &title(j)), clash),
        };
        if v != Json::Null {
            out.push((k, v));
        }
    }
    let mut before: Option<String> = None;
    for j in rest.0 {
        let k = key(j).unwrap();
        let twin = lead.1.get(&k).is_some_and(|i| !o.1.contains_key(&k) && j.get("id").is_some() && lead.0[*i] != *j);
        if twin || !lead.1.contains_key(&k) {
            let mut v = if twin { j.clone() } else {
                let (vo, vx, vy) = (of(o, &k), of(x, &k), of(y, &k));
                both(vo.as_ref().unwrap_or(nothing), vx.as_ref().unwrap_or(nothing), vy.as_ref().unwrap_or(nothing), &at(path, &title(j)), clash)
            };
            if v == Json::Null {
                continue;
            }
            let mut name = k.clone();
            if let (true, Json::Obj(f)) = (twin, &mut v) {
                fresh += 1.0;
                f.iter_mut().filter(|(k, _)| k == "id").for_each(|(_, v)| *v = Json::Num(fresh));
                name = fresh.to_string();
            }
            // Next to the neighbour it had.
            let i = before.as_ref().and_then(|b| out.iter().position(|(k, _)| k == b)).map_or(if before.is_none() { 0 } else { out.len() }, |i| i + 1);
            // After what ours put in the same place.
            let i = i + out[i..].iter().take_while(|(k, _)| !o.1.contains_key(k) && !rest.1.contains_key(k)).count();
            out.insert(i, (name.clone(), v));
            before = Some(name);
        } else {
            before = Some(k);
        }
    }
    Json::Arr(out.into_iter().map(|(_, v)| v).collect())
}

/// The part of `new` that differs from `old`: where, how many went, what came.
fn window<'a>(old: &[Json], new: &'a [Json]) -> (usize, usize, &'a [Json]) {
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    (head, old.len() - head - tail, &new[head..new.len() - tail])
}
/// Apply two changes to one list, if they are in different places.
fn splice(o: &[Json], x: &[Json], y: &[Json]) -> Option<Vec<Json>> {
    let (a, b) = (window(o, x), window(o, y));
    let (first, second) = if (a.0, a.1) <= (b.0, b.1) { (a, b) } else { (b, a) };
    // Two sides adding at the same spot is fine: one after the other, ours first.
    let same = a.0 == b.0 && a.1 == 0 && b.1 == 0;
    let (first, second) = if same { (a, b) } else { (first, second) };
    if !same && first.0 + first.1 > second.0 || (!same && first.0 == second.0) {
        return None;
    }
    let mut out = o[..first.0].to_vec();
    out.extend_from_slice(first.2);
    out.extend_from_slice(&o[first.0 + first.1..second.0]);
    out.extend_from_slice(second.2);
    out.extend_from_slice(&o[second.0 + second.1..]);
    Some(out)
}

/// What changed from one document to the other, a line for each thing.
pub fn diff(old: &Json, new: &Json) -> Vec<String> {
    let mut out = vec![];
    walk(old, new, "", &mut out);
    out
}
fn walk(a: &Json, b: &Json, path: &str, out: &mut Vec<String>) {
    if a == b {
        return;
    }
    match (a, b) {
        (Json::Obj(x), Json::Obj(y)) => {
            for (k, v) in x {
                walk(v, find(y, k), &at(path, k), out);
            }
            for (k, v) in y.iter().filter(|(k, _)| x.iter().all(|(n, _)| n != k)) {
                walk(&Json::Null, v, &at(path, k), out);
            }
        }
        (_, _) if a.arr().or(b.arr()).is_some_and(|l| !l.is_empty()) && [a, b].iter().all(|j| j.arr().is_some() || **j == Json::Null || **j == Json::obj()) => {
            let (x, y) = (a.arr().unwrap_or(&[]), b.arr().unwrap_or(&[]));
            if let (Some(kx), Some(ky)) = (keys(x), keys(y)) {
                for (i, j) in x.iter().enumerate() {
                    match ky.get(&key(j).unwrap()) {
                        Some(k) => walk(&x[i], &y[*k], &at(path, &title(j)), out),
                        None => out.push(format!("- {}", at(path, &title(j)))),
                    }
                }
                y.iter().filter(|j| !kx.contains_key(&key(j).unwrap())).for_each(|j| out.push(format!("+ {}", at(path, &title(j)))));
                let order = |s: &[Json], o: &HashMap<String, usize>| s.iter().filter_map(key).filter(|k| o.contains_key(k)).collect::<Vec<_>>();
                if order(x, &ky) != order(y, &kx) {
                    out.push(format!("~ {path}: order"));
                }
            } else {
                let (head, gone, came) = window(x, y);
                let s = |n: usize| if n == 1 { "" } else { "s" };
                out.push(format!("~ {path}: from {} on, {gone} item{} out, {} in", head + 1, s(gone), came.len()));
            }
        }
        (Json::Str(x), Json::Str(y)) if x.contains('\n') || y.contains('\n') => {
            let (x, y): (Vec<Json>, Vec<Json>) = (x.split('\n').map(Json::from).collect(), y.split('\n').map(Json::from).collect());
            let (head, gone, came) = window(&x, &y);
            out.push(format!("~ {path}: line {}", head + 1));
            x[head..head + gone].iter().take(5).for_each(|l| out.push(format!("    - {}", short(l))));
            came.iter().take(5).for_each(|l| out.push(format!("    + {}", short(l))));
        }
        _ => out.push(format!("~ {path}: {} → {}", short(a), short(b))),
    }
}
