//! What helps while a script is written: its names and where each is used, words
//! that nobody knows, options and fields that are spelled wrong, each with a
//! change that mends it, and what a name holds while the script runs.
use crate::build::{fill, look_inside, meant_among, words};
use crate::desk::Desk;
use lilavati_core::json::Json;
use lilavati_lua::names::{look, Fix, Names, Use};
use std::collections::HashMap;

/// Places as an editor counts them: line and column from 0, in UTF-16.
struct Map<'a> { src: &'a str, lines: Vec<usize> }
impl<'a> Map<'a> {
    fn new(src: &'a str) -> Map<'a> { Map { src, lines: std::iter::once(0).chain(src.match_indices('\n').map(|m| m.0 + 1)).collect() } }
    fn at(&self, b: u32) -> [u32; 2] {
        let b = (b as usize).min(self.src.len());
        let l = self.lines.partition_point(|s| *s <= b) - 1;
        [l as u32, self.src.get(self.lines[l]..b).map_or(0, |s| s.encode_utf16().count()) as u32]
    }
    fn byte(&self, line: usize, col: usize) -> u32 {
        let Some(from) = self.lines.get(line) else { return self.src.len() as u32 };
        let mut n = 0;
        for (i, c) in self.src[*from..].char_indices() { if n >= col || c == '\n' { return (from + i) as u32; } n += c.len_utf16(); }
        self.src.len() as u32
    }
    fn json(&self, b: u32) -> Json { let [l, c] = self.at(b); vec![Json::from(l), Json::from(c)].into() }
    fn list(&self, v: &[u32]) -> Json { v.iter().filter(|b| **b != u32::MAX).map(|b| self.json(*b)).collect::<Vec<_>>().into() }
}

pub struct Tip {
    /// 2 stops the script, 1 is most likely a slip, 0 is only worth knowing.
    pub level: u8,
    pub at: u32,
    pub to: u32,
    pub line: u32,
    pub what: String,
    pub title: String,
    pub fix: Option<Fix>,
}

/// The options of each word of the guide.
fn options() -> &'static HashMap<&'static str, Vec<&'static str>> {
    static ALL: std::sync::OnceLock<HashMap<&'static str, Vec<&'static str>>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let all = crate::guide::entries();
        let own = |id: &str| all.iter().find(|e| e.id == id).map(|e| e.body.lines().filter_map(|l| Some(l.strip_prefix("- `")?.split_once("` (")?.0)).collect::<Vec<_>>()).unwrap_or_default();
        all.iter().map(|e| {
            let mut o = own(e.id);
            for m in e.body.lines().filter_map(|l| l.strip_prefix("+ ")).flat_map(|l| l.split(", ")) { o.extend(own(m)); }
            (e.id, o)
        }).collect()
    })
}

impl Desk {
    /// Everything worth telling about the script, the worst first.
    pub fn tips(&self) -> Vec<Tip> { let src = self.text(); self.tips_of(&src, &look(&src, Some(fill))) }
    fn tips_of(&self, src: &str, (n, wrong): &(Names, Option<(String, Option<Fix>)>)) -> Vec<Tip> {
        let mut out: Vec<Tip> = vec![];
        if !self.scripted() { return out; }
        let map = Map::new(src);
        let whole = |line: u32| { let from = map.lines.get(line.saturating_sub(1) as usize).copied().unwrap_or(0); let l = src[from..].lines().next().unwrap_or(""); ((from + l.len() - l.trim_start().len()) as u32, (from + l.trim_end().len()) as u32) };
        let word = |at: u32, name: &str| (at, at + name.len() as u32);
        if let Some((e, fix)) = wrong {
            let (line, what) = e.strip_prefix("line ").and_then(|r| r.split_once(": ")).and_then(|(n, m)| Some((n.parse().ok()?, m))).unwrap_or((0, e));
            let title = fix.as_ref().map_or(String::new(), |f| match f.put.trim() { "" => "Take it out".into(), p => format!("Put {p}") });
            let (at, to) = whole(line);
            out.push(Tip { level: 2, at, to, line, what: what.into(), title, fix: fix.clone() });
        }
        // Words that nobody knows.
        let mut known: Vec<&str> = words().iter().map(|s| &**s).chain(self.known.iter().map(|s| &**s)).collect();
        known.extend(n.globals.iter().filter(|g| matches!(g.how, Use::Write | Use::Function)).map(|g| &*g.name));
        known.extend(self.tables.iter().map(|t| &*t.name));
        // Tables are known by the line that makes them, also when the script stops before or after it.
        known.extend(src.match_indices("data").filter(|(i, _)| !src[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '_')).filter_map(|(i, _)| { let r = src[i + 4..].trim_start().trim_start_matches(['(', '{']).trim_start(); let q = r.chars().next().filter(|c| matches!(c, '"' | '\''))?; r[1..].split(q).next().filter(|n| n.len() < 60) }));
        known.sort_unstable();
        known.dedup();
        let mut told = None;
        // What another document gives isn't known before that one is here.
        let waits = self.mistake.as_ref().is_some_and(|m| m.what.contains("isn't here yet")) || self.known.is_empty() && !crate::uses(src).is_empty();
        for g in n.globals.iter().filter(|g| !waits && matches!(g.how, Use::Read | Use::Call) && g.at != u32::MAX && !g.name.starts_with('_') && known.binary_search(&&*g.name).is_err()) {
            if out.len() > 60 { break; }
            let near = n.all.iter().filter(|b| b.after <= g.at && g.at < b.to).map(|b| &*b.name);
            let other = match &*g.name { "null" | "undefined" | "None" | "NULL" => Some("nil"), "True" => Some("true"), "False" => Some("false"), w => meant_among(w, &mut near.chain(known.iter().copied().filter(|k| !k.starts_with('_')))) };
            let (at, to) = word(g.at, &g.name);
            let stops = g.how == Use::Call && self.mistake.as_ref().is_some_and(|m| m.line == g.line);
            if stops { told = Some(g.line); }
            let what = format!("there is no {} {}.{}", if g.how == Use::Call { "word" } else { "value" }, g.name, other.map_or(String::new(), |o| format!(" Did you mean {o}?")));
            out.push(Tip { level: if stops { 2 } else { 1 }, at, to, line: g.line, what, title: other.unwrap_or("").into(), fix: other.map(|o| Fix { at, to, put: o.into() }) });
        }
        if let (None, Some(m)) = (wrong, self.mistake.as_ref().filter(|m| m.line > 0 && Some(m.line) != told)) {
            let (at, to) = whole(m.line);
            // A nil on this line that is a name spelled wrong is told there already.
            match out.iter_mut().find(|t| t.line == m.line) { Some(t) => t.level = 2, None => out.push(Tip { level: 2, at, to, line: m.line, what: m.what.clone(), title: String::new(), fix: None }) }
        }
        // Options of our own words.
        for (f, k, at) in &n.options {
            let Some(all) = options().get(&**f).filter(|a| !a.is_empty() && !a.contains(&&**k)) else { continue };
            if n.globals.iter().any(|g| g.name == *f && matches!(g.how, Use::Write | Use::Function)) || *at == u32::MAX { continue; }
            let unused = self.ed.notes.iter().any(|s| s.contains(&format!("no property \"{k}\"")));
            let Some(o) = meant_among(k, &mut all.iter().copied()) else {
                if unused { let (at, to) = word(*at, k); out.push(Tip { level: 1, at, to, line: map.at(at)[0] + 1, what: format!("{f} has no option {k}"), title: String::new(), fix: None }); }
                continue;
            };
            let (at, to) = word(*at, k);
            out.push(Tip { level: 1, at, to, line: map.at(at)[0] + 1, what: format!("{f} has no option {k}. Did you mean {o}?"), title: o.into(), fix: Some(Fix { at, to, put: o.into() }) });
        }
        // Fields of the payload.
        let payload = self.sent();
        for p in n.paths.iter().filter(|p| p[0].0 == "payload" && n.globals.iter().any(|g| g.at == p[0].1)) {
            let mut v = &payload;
            for (k, at) in &p[1..] {
                let Json::Obj(o) = v else { break };
                if let Some(x) = v.get(k) { v = x; continue; }
                if let Some(m) = meant_among(k, &mut o.iter().map(|(k, _)| &**k)) {
                    let (at, to) = word(*at, k);
                    out.push(Tip { level: 1, at, to, line: map.at(at)[0] + 1, what: format!("the payload has no {k} here. Did you mean {m}?"), title: m.into(), fix: Some(Fix { at, to, put: m.into() }) });
                }
                break;
            }
        }
        if wrong.is_none() {
            for b in n.all.iter().filter(|b| b.uses.is_empty() && matches!(b.kind, "local" | "function") && b.at != u32::MAX && !b.name.starts_with('_')) {
                let (at, to) = word(b.at, &b.name);
                out.push(Tip { level: 0, at, to, line: map.at(at)[0] + 1, what: format!("{} isn't used", b.name), title: String::new(), fix: None });
            }
        }
        out.sort_by_key(|t| (std::cmp::Reverse(t.level), t.at));
        out
    }
    /// The names of the script, what belongs together, and the tips, for an editor.
    pub fn names(&self) -> Json {
        let src = self.text();
        if !self.scripted() { return Json::obj(); }
        let map = Map::new(&src);
        let seen = look(&src, Some(fill));
        let tips: Vec<Json> = self.tips_of(&src, &seen).into_iter().map(|t| {
            let fix = t.fix.map_or(Json::Null, |f| Json::obj().with("title", t.title).with("at", map.json(f.at)).with("to", map.json(f.to)).with("put", f.put));
            Json::obj().with("level", t.level as u32).with("at", map.json(t.at)).with("to", map.json(t.to)).with("what", t.what).with("fix", fix)
        }).collect();
        let n = seen.0;
        let mut names: Vec<Json> = n.all.iter().filter(|b| b.at != u32::MAX).map(|b| Json::obj().with("name", &*b.name).with("kind", b.kind).with("at", map.json(b.at)).with("from", map.json(b.after)).with("to", map.json(b.to)).with("uses", map.list(&b.uses)).with("writes", map.list(&b.writes))).collect();
        // What the script gives to everybody, such as a component or a function without local.
        let mut own: Vec<&str> = n.globals.iter().filter(|g| matches!(g.how, Use::Write | Use::Function) && g.at != u32::MAX).map(|g| &*g.name).collect();
        own.sort_unstable();
        own.dedup();
        for name in own {
            let of = |w: bool| n.globals.iter().filter(|g| g.name == name && matches!(g.how, Use::Write | Use::Function) == w).map(|g| g.at).collect::<Vec<_>>();
            let writes = of(true);
            names.push(Json::obj().with("name", name).with("kind", "everywhere").with("at", map.json(writes[0])).with("from", map.json(0)).with("to", map.json(src.len() as u32)).with("uses", map.list(&of(false))).with("writes", map.list(&writes[1..])));
        }
        let pairs: Vec<Json> = n.pairs.iter().map(|[a, z]| Json::from(vec![map.json(a.0), Json::from(a.1 - a.0), map.json(z.0), Json::from(z.1 - z.0)])).collect();
        Json::obj().with("names", names).with("pairs", pairs).with("tips", tips)
    }
    /// What a name holds at a place, and its fields: { name, line, col, path, script if it isn't the open one }.
    /// The script runs once more aside, with a look put in after the name got its value.
    pub fn value(&self, j: &Json) -> Json {
        let src = j.get("script").and_then(Json::str).map_or_else(|| self.text(), String::from);
        let (Some(name), Some(line), Some(col)) = (j.get("name").and_then(Json::str), j.get("line").and_then(Json::num), j.get("col").and_then(Json::num)) else { return Json::Null };
        let path: Vec<String> = j.get("path").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::str).map(String::from).collect();
        let at = Map::new(&src).byte(line as usize, col as usize);
        let (n, _) = look(&src, Some(fill));
        let b = n.all.iter().filter(|b| b.name == name && (b.at == at || b.uses.contains(&at) || b.writes.contains(&at) || b.after <= at && at <= b.to)).max_by_key(|b| (b.at == at || b.uses.contains(&at) || b.writes.contains(&at), b.at));
        let put = |at: usize| format!("{} ;_seen({name}); {}", &src[..at], &src[at..]);
        let with = match b {
            // Where it is used it may hold something else than where it began.
            Some(b) if b.at != at && (b.uses.contains(&at) || b.writes.contains(&at)) => {
                let Some((from, to)) = n.statements.iter().filter(|s| s.0 <= at && at < s.1).min_by_key(|s| s.1 - s.0) else { return Json::Null };
                put(if b.writes.contains(&at) { *to } else { *from } as usize)
            }
            Some(b) if b.after != u32::MAX => put(b.after as usize),
            Some(_) => return Json::Null,
            // It is known to all, so it is looked at when everything has run.
            None => format!("{src}\n;_seen({name})"),
        };
        let mut data = self.ed.doc.data.clone();
        data.payload = self.payload.clone();
        data.tables = self.tables.clone().into();
        look_inside(&with, &data, path)
    }
}
