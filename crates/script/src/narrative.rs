//! Reads libraries of texts that other systems keep: JSON of any shape, XML,
//! CSV and Excel, in one file or one for each language. Rules say where the
//! texts are and what the way to them means; without rules they are guessed
//! and given back, so that a person or Claude can put them right.
//! docs/MIGRATE.md tells of them.
use crate::port::word;
use lilavati_core::csv;
use lilavati_core::json::Json;
use lilavati_core::xml::{self, Tag};
use std::collections::{BTreeMap, HashMap};

/// One text and the keys that lead to it.
struct Leaf<'a> { way: Vec<&'a str>, text: &'a str, up: Vec<&'a Json> }

/// What a part of a pattern asks of one key.
#[derive(Debug, Clone)]
enum Step {
    /// `**`: any number of keys.
    Many,
    /// Signs that have to be there, and names for what is between.
    Key(Vec<Bit>),
    /// `{driver=title,score=from..to}`: fields of what stands at this key.
    Fields(Vec<(String, String)>),
}
#[derive(Debug, Clone)]
enum Bit { Signs(String), Name(String) }

struct Take { steps: Vec<Step>, more: Vec<(String, String)> }

pub struct Found {
    pub csv: String,
    pub rows: usize,
    pub languages: Vec<String>,
    /// The ways to texts, how many go each way, and one of them.
    pub shapes: Vec<(String, usize, String)>,
    /// The rules that were used.
    pub rules: Json,
    pub notes: Vec<String>,
}

fn language(s: &str) -> bool { lilavati_core::lang::known(s) || matches!(s, "is" | "he" | "id") }

// ---- files as one tree

fn tree(t: &Tag) -> Json {
    let kids: Vec<&Tag> = t.tags().collect();
    let words = t.text().trim().to_string();
    if kids.is_empty() && t.attrs().next().is_none() { return Json::Str(words) }
    let mut o: Vec<(String, Json)> = t.attrs().map(|(k, v)| (format!("@{k}"), Json::Str(v.to_string()))).collect();
    // Words with tags for bold and the like in them are one text.
    if kids.iter().all(|k| matches!(&*k.name.to_lowercase(), "b" | "i" | "em" | "strong" | "br" | "p" | "u" | "span" | "ul" | "ol" | "li" | "a")) {
        o.push(("#text".into(), Json::Str(if kids.is_empty() { words } else { t.inner() })));
        return Json::Obj(o);
    }
    for k in kids {
        let v = tree(k);
        match o.iter_mut().find(|x| x.0 == k.name) {
            Some((_, Json::Arr(a))) if t.tags().filter(|x| x.name == k.name).count() > 1 => a.push(v),
            _ => o.push((k.name.clone(), if t.tags().filter(|x| x.name == k.name).count() > 1 { Json::Arr(vec![v]) } else { v })),
        }
    }
    Json::Obj(o)
}
fn table(src: &str) -> Json {
    let (_, rows) = csv::raw(src);
    let mut rows = rows.into_iter().filter(|r| r.iter().any(|c| !c.trim().is_empty()));
    let head = rows.next().unwrap_or_default();
    Json::Arr(rows.map(|r| Json::Obj(head.iter().zip(r).filter(|(h, _)| !h.trim().is_empty()).map(|(h, c)| (h.trim().to_string(), Json::Str(c))).collect())).collect())
}
fn file(name: &str, bytes: &[u8]) -> Result<Json, String> {
    let kind = name.rsplit('.').next().unwrap_or("").to_lowercase();
    if bytes.starts_with(b"PK") {
        let mut all = word::sheets(bytes)?;
        return Ok(if all.len() == 1 { table(&all.remove(0).1) } else { Json::Obj(all.into_iter().map(|(n, c)| (n, table(&c))).collect()) });
    }
    let s = String::from_utf8_lossy(bytes);
    let s = s.trim_start_matches('\u{feff}').trim();
    match (&*kind, s.chars().next()) {
        ("csv" | "tsv", _) => Ok(table(s)),
        (_, Some('{' | '[')) => Json::parse(s).map_err(|e| format!("{name}: {e}")),
        (_, Some('<')) => xml::parse(s).map(|t| tree(&t)).map_err(|e| format!("{name}: {e}")),
        _ => Err(format!("{name}: texts come as JSON, XML, CSV or Excel")),
    }
}

fn leaves<'a>(j: &'a Json, way: &mut Vec<&'a str>, up: &mut Vec<&'a Json>, numbers: &'a [String], out: &mut Vec<Leaf<'a>>) {
    up.push(j);
    let mut go = |k: &'a str, v: &'a Json, up: &mut Vec<&'a Json>| { way.push(k); leaves(v, way, up, numbers, out); way.pop(); };
    match j {
        Json::Obj(o) => for (k, v) in o { go(k, v, up) },
        Json::Arr(a) => for (i, v) in a.iter().enumerate() { go(numbers.get(i).map_or("more", |s| s), v, up) },
        Json::Str(s) if !s.trim().is_empty() => out.push(Leaf { way: way.clone(), text: s, up: up.clone() }),
        _ => {}
    }
    up.pop();
}

// ---- patterns

fn steps(s: &str) -> Result<Vec<Step>, String> {
    let (mut parts, mut deep, mut now) = (vec![], 0, String::new());
    for c in s.trim().trim_matches('/').chars() {
        match c {
            '{' => deep += 1,
            '}' => deep -= 1,
            '/' if deep == 0 => { parts.push(std::mem::take(&mut now)); continue }
            _ => {}
        }
        now.push(c);
    }
    parts.push(now);
    if deep != 0 { return Err(format!("{s}: a {{ isn't closed")) }
    parts.iter().map(|p| Ok(match &**p {
        "**" => Step::Many,
        p if p.starts_with('{') && p.ends_with('}') && p.contains('=') && p.matches('{').count() == 1 => Step::Fields(p[1..p.len() - 1].split(',').map(|x| x.split_once('=').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).ok_or(format!("{p}: write name=field"))).collect::<Result<_, String>>()?),
        p => {
            let (mut o, mut rest) = (vec![], p);
            while let Some(i) = rest.find(['{', '*']) {
                if i > 0 { o.push(Bit::Signs(rest[..i].to_lowercase())) }
                if rest[i..].starts_with('*') { o.push(Bit::Name(String::new())); rest = &rest[i + 1..]; continue }
                let end = rest[i..].find('}').ok_or(format!("{p}: a {{ isn't closed"))? + i;
                o.push(Bit::Name(rest[i + 1..end].trim().to_string()));
                rest = &rest[end + 1..];
            }
            if !rest.is_empty() { o.push(Bit::Signs(rest.to_lowercase())) }
            Step::Key(o)
        }
    })).collect()
}
fn key(bits: &[Bit], k: &str, got: &mut Vec<(String, String)>) -> bool {
    match bits {
        [] => k.is_empty(),
        [Bit::Signs(s), rest @ ..] => k.get(..s.len()).is_some_and(|h| h.to_lowercase() == *s) && key(rest, &k[s.len()..], got),
        [Bit::Name(n), rest @ ..] => {
            // The shortest that lets the rest fit; a language has to be one.
            let ends: Vec<usize> = k.char_indices().map(|c| c.0).skip(1).chain([k.len()]).collect();
            for e in ends {
                if n == "lang" && !language(&k[..e]) { continue }
                let was = got.len();
                got.push((n.clone(), k[..e].to_string()));
                if key(rest, &k[e..], got) { return true }
                got.truncate(was);
            }
            false
        }
    }
}
fn plain(j: Option<&Json>) -> String {
    match j { Some(Json::Str(s)) => s.trim().to_string(), Some(Json::Num(n)) => n.to_string(), Some(Json::Bool(b)) => b.to_string(), _ => String::new() }
}
/// Whether the way fits, and the names along it. `at` remembers where the language was.
fn fits(steps: &[Step], l: &Leaf, i: usize, got: &mut Vec<(String, String)>, at: &mut Vec<usize>) -> bool {
    match steps.first() {
        None => i == l.way.len(),
        Some(Step::Many) => (i..=l.way.len()).any(|j| { let (a, b) = (got.len(), at.len()); fits(&steps[1..], l, j, got, at) || { got.truncate(a); at.truncate(b); false } }),
        Some(Step::Key(bits)) => l.way.get(i).is_some_and(|k| {
            let was = got.len();
            if !key(bits, k, got) { got.truncate(was); return false }
            if got[was..].iter().any(|g| g.0 == "lang") { at.push(i) }
            fits(&steps[1..], l, i + 1, got, at) || { got.truncate(was); false }
        }),
        Some(Step::Fields(f)) => i < l.way.len() && {
            let own = l.up[i + 1];
            for (n, field) in f {
                let v = match field.split_once("..") {
                    Some((a, b)) => { let (a, b) = (plain(own.get(a)), plain(own.get(b))); if a.is_empty() && b.is_empty() { a } else if a.is_empty() { format!("<={b}") } else if b.is_empty() { format!(">={a}") } else { format!("{a}-{b}") } }
                    None => plain(own.get(field)),
                };
                got.push((n.clone(), v));
            }
            fits(&steps[1..], l, i + 1, got, at)
        },
    }
}

// ---- the texts themselves

/// Words between signs that other systems use for what a program fills in.
const HOLES: [(&str, &str); 8] = [("{{", "}}"), ("${", "}"), ("<%=", "%>"), ("<<", ">>"), ("«", "»"), ("[[", "]]"), ("%", "%"), ("#", "#")];
pub fn hole(s: &str) -> String {
    let mut o = String::new();
    for c in s.trim().trim_start_matches('$').trim_start_matches("payload.").chars() {
        if c.is_alphanumeric() || c == '.' { o.extend(c.to_lowercase()) } else if !o.ends_with('_') && !o.is_empty() { o.push('_') }
    }
    o.trim_end_matches('_').to_string()
}
fn filled(s: &str, names: &[(String, String)], seen: &mut BTreeMap<String, usize>) -> String {
    let mut o = String::new();
    let mut i = 0;
    'next: while i < s.len() {
        for (from, to) in names {
            if s[i..].starts_with(&**from) { o += &format!("{{{to}}}"); i += from.len(); *seen.entry(format!("{{{to}}}")).or_default() += 1; continue 'next }
        }
        for (a, b) in HOLES {
            if let Some(e) = s[i..].strip_prefix(a).and_then(|r| r.find(b)) {
                let name = s[i + a.len()..i + a.len() + e].trim();
                let word = !name.is_empty() && name.len() <= 40 && name.chars().next().is_some_and(char::is_alphabetic) && name.chars().all(|c| c.is_alphanumeric() || "_. -".contains(c));
                // 50 % of these and 20 % of those is no name.
                if word && (a.len() > 1 || !name.contains(' ') && name.len() > 1) {
                    o += &format!("{{{}}}", hole(name));
                    i += a.len() + e + b.len();
                    *seen.entry(format!("{{{}}}", hole(name))).or_default() += 1;
                    continue 'next;
                }
            }
        }
        let c = s[i..].chars().next().unwrap_or(' ');
        o.push(c);
        i += c.len_utf8();
    }
    o
}
/// HTML as the marks that texts have here.
fn marks(s: &str) -> String {
    let mut o = String::new();
    let mut rest = s;
    let mut link = String::new();
    // Marks stand close to the words they are for.
    let close = |o: &mut String, m: &str| { let n = o.trim_end().len(); let gap = o[n..].to_string(); o.truncate(n); o.push_str(m); o.push_str(&gap); };
    while let Some(i) = rest.find('<') {
        o += &rest[..i].split_whitespace().collect::<Vec<_>>().join(" ").pipe(|w| {
            let t = &rest[..i];
            format!("{}{w}{}", if t.starts_with(char::is_whitespace) && !o.ends_with(['\n', ' ']) && !o.is_empty() { " " } else { "" }, if t.ends_with(char::is_whitespace) && !w.is_empty() { " " } else { "" })
        });
        let Some(e) = rest[i..].find('>') else { rest = &rest[i + 1..]; o.push('<'); continue };
        let tag = &rest[i + 1..i + e];
        let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
        let shut = tag.starts_with('/');
        match (&*name, shut) {
            ("br", _) => { let n = o.trim_end_matches(' ').len(); o.truncate(n); o.push('\n') }
            ("p" | "div" | "ul" | "ol" | "h1" | "h2" | "h3" | "h4", _) => { let n = o.trim_end().len(); o.truncate(n); if n > 0 { o += "\n\n" } }
            ("li", false) => { let n = o.trim_end().len(); o.truncate(n); o += if n == 0 { "- " } else if o.rsplit('\n').next().is_some_and(|l| l.starts_with("- ")) { "\n- " } else { "\n\n- " } }
            ("b" | "strong", false) => o += "**",
            ("b" | "strong", true) => close(&mut o, "**"),
            ("i" | "em", false) => o += "*",
            ("i" | "em", true) => close(&mut o, "*"),
            ("a", false) => { link = tag.split_once("href=").map_or("", |h| h.1.trim_start_matches(['"', '\''])).split(['"', '\'', ' ']).next().unwrap_or("").to_string(); o.push('[') }
            ("a", true) => close(&mut o, &format!("]({link})")),
            _ => {}
        }
        rest = &rest[i + e + 1..];
    }
    let w = rest.split_whitespace().collect::<Vec<_>>().join(" ");
    if rest.starts_with(char::is_whitespace) && !o.ends_with(['\n', ' ']) && !o.is_empty() && !w.is_empty() { o.push(' ') }
    o += &w;
    let mut t = xml::unescape(&o).replace('\u{a0}', " ");
    while t.contains("\n\n\n") { t = t.replace("\n\n\n", "\n\n") }
    t.lines().map(str::trim).collect::<Vec<_>>().join("\n").trim().to_string()
}
/// The script with this library in it: in place of one of the same name, or before the first element.
pub fn put(script: &str, name: &str, csv: &str) -> String {
    let own = { let level = (2..9).map(|n| "=".repeat(n)).find(|e| !csv.contains(&format!("]{e}]"))).unwrap_or("=".repeat(9)); format!("texts(\"{name}\", [{level}[\n{}\n]{level}])\n", csv.trim_end()) };
    let begin = [format!("texts(\"{name}\", ["), format!("texts('{name}', [")].iter().filter_map(|b| script.find(&**b)).min();
    if let Some(i) = begin {
        let level: String = script[i..].split_once('[').map_or(String::new(), |r| r.1.chars().take_while(|c| *c == '=').collect());
        if let Some(e) = script[i..].find(&format!("]{level}]")) {
            let mut to = i + e + level.len() + 2;
            to += script[to..].find(')').map_or(0, |n| n + 1);
            if script[to..].starts_with('\n') { to += 1 }
            return format!("{}{own}{}", &script[..i], &script[to..]);
        }
    }
    // After what is said at the top about the page, the colors and the example.
    let mut at = 0;
    let (mut open, mut n) = (0i32, 0);
    for l in script.split_inclusive('\n') {
        n += l.len();
        let top = open > 0 || l.trim().is_empty() || !l.starts_with("local function") && ["--", "page", "theme", "sample", "local", "words", "}", "setting", "pdf"].iter().any(|w| l.starts_with(w));
        open += l.matches(['{', '(', '[']).count() as i32 - l.matches(['}', ')', ']']).count() as i32;
        if !top { break }
        at = n;
    }
    format!("{}{own}{}", &script[..at], &script[at..])
}
trait Pipe: Sized { fn pipe<T>(self, f: impl FnOnce(Self) -> T) -> T { f(self) } }
impl Pipe for String {}

fn is_html(s: &str) -> bool {
    ["<br", "<p>", "<p ", "</p>", "<b>", "<strong", "<i>", "<em>", "<li", "<ul", "<a ", "&nbsp;", "&amp;", "&quot;", "&#", "</"].iter().any(|t| s.contains(t))
}
/// Lines that were ended by an editor and not by the writer.
fn wrapped(s: &str) -> bool {
    let l: Vec<usize> = s.trim().lines().map(|l| l.trim().chars().count()).collect();
    l.len() > 2 && l[..l.len() - 1].iter().filter(|n| **n == 0 || (45..=100).contains(*n)).count() * 10 >= (l.len() - 1) * 8
}
fn joined(s: &str) -> String {
    s.replace("\r\n", "\n").split("\n\n").map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n")
}
fn quoted(s: &str) -> String {
    if s.contains([',', '"', '\n', ';', '\t']) || s.starts_with(' ') || s.ends_with(' ') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.into() }
}
/// `1_3` and `1 - 3` are ranges too.
fn band(s: &str) -> String {
    let t = s.trim().trim_start_matches("score").trim_start_matches(['_', ' ', '-']);
    let p: Vec<&str> = t.split(['_', '-', '–', ' ']).filter(|p| !p.is_empty()).collect();
    match &p[..] { [a, b] if a.parse::<f64>().is_ok() && b.parse::<f64>().is_ok() => format!("{a}-{b}"), [a] if a.parse::<f64>().is_ok() && t.len() < s.trim().len() => a.to_string(), _ => s.trim().into() }
}

// ---- guessing

fn scored(k: &str) -> bool { let k = k.to_lowercase(); matches!(&*k, "low" | "medium" | "mid" | "average" | "neutral" | "high" | "below" | "above" | "very_low" | "very_high") || band(&k).split('-').all(|p| p.parse::<f64>().is_ok()) && !k.is_empty() }
/// Something that tells when a text is used, by the name of its field.
fn says_when(k: &str) -> Option<&'static str> {
    let k = k.trim_start_matches('@').to_lowercase();
    ["score", "band", "level", "sten", "range", "rating"].iter().find(|w| k.contains(**w)).map(|_| "score")
}
fn words(s: &str) -> usize { s.split_whitespace().count() }

/// Rules that take every text, with names for what differs along the ways.
fn guess(all: &[Leaf], several: bool) -> Vec<(String, Vec<(String, String)>)> {
    // Which keys come at the same place, by the way there without its keys.
    let mut out: Vec<(String, Vec<(String, String)>, usize)> = vec![];
    for l in all {
        let mut used: Vec<String> = vec![];
        let name = |n: &str, used: &mut Vec<String>| { let mut n = hole(n).replace('.', "_"); if n.is_empty() { n = "key".into() } while used.contains(&n) || n == "id" { n += "2" } used.push(n.clone()); n };
        let mut s: Vec<String> = vec![];
        let (mut text, mut tongue) = (true, false);
        for (i, k) in l.way.iter().enumerate() {
            let last = i + 1 == l.way.len();
            let alike = match l.up[i] { Json::Obj(o) => o.len() > 1 && o.iter().all(|(_, v)| matches!(v, Json::Obj(_) | Json::Arr(_))) || !last && (o.len() > 1 && same(o.iter().map(|x| &x.1)) || matches!(l.up[i + 1], Json::Obj(n) if n.iter().all(|x| scored(&x.0)))), _ => false };
            s.push(if language(k) && !tongue && (several && i == 0 || matches!(l.up[i], Json::Obj(o) if o.iter().filter(|x| language(&x.0)).count() * 2 >= o.len() || last && o.iter().filter(|x| language(&x.0)).count() > 1)) {
                tongue = true;
                "{lang}".into()
            } else if let (Json::Arr(_), Json::Obj(o)) = (l.up[i], l.up[i + 1]) {
                // Fields with a word or a number say what the text beside them is for.
                let short = |v: &Json| match v { Json::Num(_) => true, Json::Str(s) => !s.is_empty() && words(s) <= 4 && s.len() <= 40 && !s.ends_with('.'), _ => false };
                let mut f: Vec<String> = vec![];
                let ends = [("min", "max"), ("from", "to"), ("low", "high"), ("lower", "upper"), ("scoreMin", "scoreMax"), ("score_from", "score_to"), ("minScore", "maxScore")];
                let pair = ends.iter().find(|(a, b)| o.iter().any(|x| x.0 == *a) && o.iter().any(|x| x.0 == *b));
                if let Some((a, b)) = pair { f.push(format!("{}={a}..{b}", name("score", &mut used))) }
                // A name is for people to read, so it is a text of its own if something else says which one this is.
                let shown = |n: &str| matches!(&*n.to_lowercase(), "title" | "name" | "label" | "heading");
                let named = o.iter().any(|(n, v)| short(v) && !shown(n) && says_when(n).is_none() && !language(n));
                for (n, v) in o.iter().filter(|(n, v)| short(v) && !(named && shown(n)) && !language(n) && pair.is_none_or(|p| p.0 != n && p.1 != n) && l.way.get(i + 1) != Some(&&**n)) {
                    if f.len() < 4 { f.push(format!("{}={n}", name(says_when(n).unwrap_or(n), &mut used))) }
                    let _ = v;
                }
                // A name beside the texts isn't one of them.
                if last_field(l, i) && !(named && shown(l.way[i + 1])) && short_text(l.text) && o.iter().any(|(_, v)| matches!(v, Json::Str(s) if words(s) > 4) || matches!(v, Json::Arr(_) | Json::Obj(_))) { text = false }
                if f.is_empty() { "*".into() } else { format!("{{{}}}", f.join(",")) }
            } else if matches!(l.up[i], Json::Arr(_)) { "*".into() }
            else if scored(k) && matches!(l.up[i], Json::Obj(o) if o.iter().all(|x| scored(&x.0))) { format!("{{{}}}", name("score", &mut used)) }
            else if alike { format!("{{{}}}", name(if i > 0 && matches!(l.up[i - 1], Json::Obj(_)) && !s.last().is_some_and(|x| x.starts_with('{')) { l.way[i - 1].trim_end_matches('s') } else { "key" }, &mut used)) }
            else { k.to_string() });
        }
        if !text { continue }
        let more = l.way.last().filter(|k| !k.starts_with(|c: char| c.is_ascii_digit()) && s.last().is_some_and(|x| x == *k) && !used.iter().any(|u| u == "part")).map(|k| ("part".to_string(), hole(k))).into_iter().collect::<Vec<_>>();
        let s = s.join("/");
        match out.iter_mut().find(|o| o.0 == s) { Some(o) => o.2 += 1, None => out.push((s, more, 1)) }
    }
    // One kind of text needs no name for its kind.
    if out.len() == 1 { out[0].1.clear() }
    out.into_iter().map(|o| (o.0, o.1)).collect()
}
fn short_text(s: &str) -> bool { words(s) <= 4 && s.len() <= 40 && !s.ends_with('.') }
fn last_field(l: &Leaf, i: usize) -> bool { i + 2 == l.way.len() && l.up.len() > i + 2 }
fn same<'a>(mut all: impl Iterator<Item = &'a Json>) -> bool {
    let keys = |j: &Json| match j { Json::Obj(o) => Some(o.iter().map(|x| x.0.clone()).collect::<Vec<_>>()), _ => None };
    let Some(first) = all.next().and_then(keys) else { return false };
    !first.is_empty() && all.all(|j| keys(j).is_some_and(|k| k.iter().filter(|x| first.contains(x)).count() * 2 > first.len()))
}

/// The way with what counts through left open, to show what there is.
fn shape(l: &Leaf) -> String {
    l.way.iter().enumerate().map(|(i, k)| if matches!(l.up[i], Json::Arr(_)) { "*" } else { k }).collect::<Vec<_>>().join("/")
}

/// Texts of files as one library. `rules` is described in docs/MIGRATE.md.
pub fn read(files: &[(String, Vec<u8>)], rules: Option<&Json>) -> Result<Found, String> {
    let several = files.len() > 1;
    let stem = |n: &str| { let n = n.rsplit(['/', '\\']).next().unwrap_or(n); n.rsplit_once('.').map_or(n, |x| x.0).to_string() };
    let all: Vec<(String, Json)> = files.iter().map(|(n, b)| file(n, b).map(|j| (stem(n), j))).collect::<Result<_, _>>()?;
    let root = if several { Json::Obj(all) } else { all.into_iter().next().ok_or("there is no file")?.1 };
    let numbers: Vec<String> = (0..100_000).map(|i| i.to_string()).collect();
    let (mut found, mut notes) = (vec![], vec![]);
    leaves(&root, &mut vec![], &mut vec![], &numbers, &mut found);
    if found.is_empty() { return Err("there are no texts in it".into()) }
    if found.len() > 200_000 { return Err("more than 200 000 texts. Bring them over in parts".into()) }
    let of = |k: &str| rules.and_then(|r| r.get(k));
    if let Some(Json::Obj(o)) = rules {
        const KNOWN: [&str; 8] = ["take", "skip", "values", "names", "html", "join", "main", "lang"];
        if let Some((k, _)) = o.iter().find(|(k, _)| !KNOWN.contains(&&**k)) { return Err(format!("rules have {}, but no {k}", KNOWN.join(", "))) }
    }
    let takes: Vec<(String, Vec<(String, String)>)> = match of("take") {
        Some(t) => t.arr().map(<[Json]>::to_vec).unwrap_or_else(|| vec![t.clone()]).iter().map(|t| match t {
            Json::Str(s) => Ok((s.clone(), vec![])),
            Json::Obj(o) => Ok((t.get("from").and_then(Json::str).ok_or("each of take has from, the way to its texts")?.to_string(), o.iter().filter(|x| x.0 != "from").map(|(k, v)| (k.clone(), plain(Some(v)))).collect())),
            _ => Err("take is a list of ways to texts".to_string()),
        }).collect::<Result<_, _>>()?,
        None => guess(&found, several),
    };
    let list: Vec<Take> = takes.iter().map(|(s, m)| Ok(Take { steps: steps(s)?, more: m.clone() })).collect::<Result<_, String>>()?;
    let skip: Vec<Vec<Step>> = of("skip").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::str).map(steps).collect::<Result<_, _>>()?;
    let pairs = |j: Option<&Json>| -> Vec<(String, String)> { if let Some(Json::Obj(o)) = j { o.iter().map(|(k, v)| (k.clone(), plain(Some(v)))).collect() } else { vec![] } };
    let mut names = pairs(of("names"));
    names.sort_by_key(|n| std::cmp::Reverse(n.0.len()));
    let values: HashMap<String, Vec<(String, String)>> = if let Some(Json::Obj(o)) = of("values") { o.iter().map(|(k, v)| (k.clone(), pairs(Some(v)))).collect() } else { HashMap::new() };

    // A row for each text, a column for each name and language.
    struct Row { when: Vec<(String, String)>, in_: Vec<(String, String)> }
    let (mut rows, mut by): (Vec<Row>, HashMap<String, usize>) = (vec![], HashMap::new());
    let (mut cols, mut tongues): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let only = of("lang").and_then(Json::str).unwrap_or("en");
    let (mut taken, mut left): (Vec<usize>, BTreeMap<String, (usize, String)>) = (vec![0; list.len()], BTreeMap::new());
    let html = of("html").and_then(Json::bool).unwrap_or_else(|| found.iter().any(|l| is_html(l.text)));
    let join = of("join").and_then(Json::bool).unwrap_or_else(|| { let w = found.iter().filter(|l| l.text.trim().contains('\n')).count(); w > 0 && found.iter().filter(|l| wrapped(l.text)).count() * 2 > w });
    // What says when a text is used isn't left out.
    let fields: Vec<&str> = list.iter().flat_map(|t| &t.steps).filter_map(|s| if let Step::Fields(f) = s { Some(f) } else { None }).flatten().flat_map(|f| f.1.split("..")).collect();
    let mut holes = BTreeMap::new();
    let mut shapes: Vec<(String, usize, String)> = vec![];
    for l in &found {
        let s = shape(l);
        let room = shapes.len() < 200;
        match shapes.iter_mut().find(|x| x.0 == s) { Some(x) => x.1 += 1, None if room => shapes.push((s, 1, l.text.trim().chars().take(90).collect())), None => {} }
        if skip.iter().any(|s| fits(s, l, 0, &mut vec![], &mut vec![])) { continue }
        let (mut got, mut at) = (vec![], vec![]);
        let Some(n) = list.iter().position(|t| { got.clear(); at.clear(); fits(&t.steps, l, 0, &mut got, &mut at) }) else {
            if l.way.last().is_some_and(|k| fields.contains(k)) { continue }
            let e = left.entry(shape(l)).or_insert((0, l.text.trim().chars().take(60).collect()));
            e.0 += 1;
            continue;
        };
        taken[n] += 1;
        got.extend(list[n].more.iter().cloned());
        let lang = got.iter().find(|g| g.0 == "lang").map_or(only, |g| &g.1).to_string();
        if !tongues.contains(&lang) { tongues.push(lang.clone()) }
        let mut key: Vec<String> = l.way.iter().map(|k| k.to_string()).collect();
        // The same place in another language is the same text.
        for i in &at { key[*i] = key[*i].replacen(&lang, "\u{1}", 1) }
        let mut t = l.text.to_string();
        // In a library of HTML line ends mean nothing, not even in texts without a tag.
        t = if html { marks(&t.replace('*', "\\*").replace('`', "\\`")) } else {
            let t = if join { joined(&t) } else { t.trim().replace("\r\n", "\n") };
            // Signs that would become marks here.
            t.replace('*', "\\*").replace('`', "\\`")
        };
        let t = filled(&t, &names, &mut holes);
        let i = *by.entry(format!("{n}/{}", key.join("\u{2}"))).or_insert_with(|| {
            let when: Vec<(String, String)> = got.iter().filter(|g| g.0 != "lang" && !g.0.is_empty()).map(|(k, v)| {
                let v = values.get(k).and_then(|m| m.iter().find(|x| x.0.eq_ignore_ascii_case(v)).map(|x| x.1.clone())).unwrap_or_else(|| band(v));
                (k.clone(), v)
            }).collect();
            for (k, _) in &when { if !cols.contains(k) { cols.push(k.clone()) } }
            rows.push(Row { when, in_: vec![] });
            rows.len() - 1
        });
        rows[i].in_.push((lang, t));
    }
    for (t, n) in takes.iter().zip(&taken) { if *n == 0 { notes.push(format!("nothing goes this way: {}", t.0)) } }
    for (s, (n, t)) in left.iter().take(30) { notes.push(format!("not taken, {n} of {s}, such as \"{t}\"")) }
    if rows.is_empty() { return Err(format!("the rules take no text. The ways there are: {}", shapes.iter().take(12).map(|s| s.0.clone()).collect::<Vec<_>>().join(", "))) }
    if let Some(m) = of("main").and_then(Json::str) { tongues.sort_by_key(|t| t != m) }
    for (k, v) in cols.iter().flat_map(|c| values.get(c).into_iter().flatten().map(move |v| (c, v))) {
        if !rows.iter().any(|r| r.when.iter().any(|w| w.0 == *k && w.1 == v.1)) { notes.push(format!("no {k} is {}", v.0)) }
    }
    for t in &tongues { let n = rows.iter().filter(|r| !r.in_.iter().any(|x| x.0 == *t)).count(); if n > 0 { notes.push(format!("{n} texts have no {t}")) } }
    let odd: Vec<String> = { let mut o = vec![]; for r in &rows { for (_, t) in &r.in_ { for w in t.split('[').skip(1).filter_map(|p| p.split_once(']')).filter(|p| !p.1.starts_with('(')).map(|p| p.0) { if w.len() < 30 && !o.contains(&w.to_string()) && w.chars().next().is_some_and(char::is_uppercase) { o.push(w.to_string()) } } } } o };
    if !odd.is_empty() { notes.push(format!("these may stand for something: {}. Say so in names, such as \"[{}]\": \"{}\"", odd.iter().take(8).map(|o| format!("[{o}]")).collect::<Vec<_>>().join(", "), odd[0], hole(&odd[0]))) }
    if !holes.is_empty() { notes.push(format!("filled in by a program: {}", holes.iter().map(|(k, n)| format!("{k} {n} times")).collect::<Vec<_>>().join(", "))) }
    if rows.iter().any(|r| r.in_.iter().any(|t| t.1.contains(", plural,") || t.1.contains(", select,"))) { notes.push("some texts choose inside themselves (ICU plural or select). Make a row of each choice".into()) }

    // These are also words that tables use for other things.
    for t in tongues.iter_mut().chain(rows.iter_mut().flat_map(|r| r.in_.iter_mut().map(|x| &mut x.0))) { if let Some(l) = ["is-IS", "he-IL", "id-ID"].iter().find(|l| l[..2] == **t) { *t = l.to_string() } }
    let mut csv = cols.iter().chain(&tongues).map(|c| quoted(c)).collect::<Vec<_>>().join(",") + "\n";
    for r in &rows {
        let get = |l: &[(String, String)], c: &str| quoted(l.iter().find(|x| x.0 == c).map_or("", |x| &x.1));
        csv += &(cols.iter().map(|c| get(&r.when, c)).chain(tongues.iter().map(|t| get(&r.in_, t))).collect::<Vec<_>>().join(",") + "\n");
    }
    let mut used = Json::obj().with("take", takes.iter().map(|(s, m)| if m.is_empty() { Json::Str(s.clone()) } else { m.iter().fold(Json::obj().with("from", s.as_str()), |j, (k, v)| j.with(k, v.as_str())) }).collect::<Vec<Json>>());
    if html { used = used.with("html", true) }
    if join { used = used.with("join", true) }
    for k in ["skip", "values", "names", "main", "lang"] { if let Some(v) = of(k) { used = used.with(k, v.clone()) } }
    crate::texts::Texts::read(&csv)?;
    Ok(Found { rows: rows.len(), csv, languages: tongues, shapes, rules: used, notes })
}

/// The same for programs: `files` by name, `rules`, and `do`. Gives what was found, and whether it is to be kept.
pub fn ask(a: &Json) -> Result<(Json, bool), String> {
    let Some(Json::Obj(o)) = a.get("files") else { return Err("files is missing: { \"en.json\": \"…\" }".into()) };
    let files: Vec<(String, Vec<u8>)> = o.iter().map(|(n, v)| {
        let s = v.str().map_or_else(|| v.to_string(), String::from);
        (n.clone(), if n.to_lowercase().ends_with(".xlsx") { lilavati_core::image::base64(&s) } else { s.into_bytes() })
    }).collect();
    let rules = match a.get("rules") { Some(Json::Str(s)) => Some(Json::parse(s)?), Some(r @ Json::Obj(_)) => Some(r.clone()), _ => None };
    let f = read(&files, rules.as_ref())?;
    let put = match a.get("do").and_then(Json::str) { Some("put") => true, Some(_) => false, None => rules.is_some() };
    let shapes: Vec<Json> = f.shapes.iter().map(|(w, n, t)| Json::obj().with("way", w.as_str()).with("texts", *n as f64).with("such_as", t.as_str())).collect();
    Ok((Json::obj().with("rows", f.rows as f64).with("languages", f.languages.iter().map(|l| Json::from(l.as_str())).collect::<Vec<Json>>()).with("rules", f.rules).with("ways", shapes).with("notes", f.notes.iter().map(|l| Json::from(l.as_str())).collect::<Vec<Json>>()).with("csv", f.csv), put))
}
/// For someone who reads it.
pub fn told(r: &Json) -> String {
    let list = |k: &str| r.get(k).and_then(Json::arr).unwrap_or(&[]).to_vec();
    let words = |k: &str| list(k).iter().filter_map(|j| j.str().map(String::from)).collect::<Vec<_>>();
    let csv = r.get("csv").and_then(Json::str).unwrap_or("");
    let mut o = format!("{} texts in {}.\nRules: {}\nWays to texts:\n", plain(r.get("rows")), words("languages").join(", "), r.get("rules").map_or(String::new(), Json::to_string));
    for w in list("ways").iter().take(60) { o += &format!("  {} × {}: {}\n", plain(w.get("texts")), plain(w.get("way")), plain(w.get("such_as"))) }
    for n in words("notes") { o += &format!("- {n}\n") }
    o + "The first rows:\n" + &csv.chars().take(1500).collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn of(name: &str, s: &str, rules: &str) -> Found {
        let r = (!rules.is_empty()).then(|| Json::parse(rules).unwrap());
        read(&[(name.into(), s.as_bytes().to_vec())], r.as_ref()).unwrap_or_else(|e| panic!("{e}"))
    }
    // spec: port.library
    #[test]
    fn by_rules() {
        let src = r#"{"en":{"drivers":{"Goals":{"1-3":"Few <b>goals</b> for %NAME%.","4_10":"Many&nbsp;goals."}}},"lt":{"drivers":{"Goals":{"1-3":"Maža tikslų.","4_10":"Daug tikslų."}}}}"#;
        let f = of("a.json", src, r#"{"take":"{lang}/drivers/{driver}/{score}"}"#);
        assert_eq!(f.csv, "driver,score,en,lt\nGoals,1-3,Few **goals** for {name}.,Maža tikslų.\nGoals,4-10,Many goals.,Daug tikslų.\n");
        assert_eq!(of("a.json", src, "").csv, f.csv, "the same without being told");
        let f = of("a.json", r#"[{"scale":"A","min":1,"max":4,"text":{"en":"Low."}},{"scale":"A","min":5,"max":10,"text":{"en":"High."}}]"#, r#"{"take":"{scale=scale,score=min..max}/text/{lang}"}"#);
        assert_eq!(f.csv, "scale,score,en\nA,1-4,Low.\nA,5-10,High.\n");
    }
    // spec: port.library
    #[test]
    fn wide_tables_and_xml() {
        let f = of("a.csv", "Competency,EN 1-3,EN 4-10,LT 1-3\nPlanning,Plans late.,Plans early.,Planuoja vėlai.\n", r#"{"take":"{driver=Competency}/{lang} {score}","values":{"driver":{"Planning":"plan"}}}"#);
        assert_eq!(f.csv, "driver,score,EN,LT\nplan,1-3,Plans late.,Planuoja vėlai.\nplan,4-10,Plans early.,\n");
        let f = of("a.xml", "<lib><text scale='A' band='low' lang='en'>One <b>two</b> three</text><text scale='A' band='high' lang='en'>Four</text></lib>", r##"{"take":"text/{scale=@scale,score=@band}/#text","values":{"score":{"low":"1-5","high":"6-10"}}}"##);
        assert_eq!(f.csv, "scale,score,en\nA,1-5,One **two** three\nA,6-10,Four\n");
    }
    /// A real library, 90 texts in five languages (tests/migrate/bigfive): each word comes over, and nothing has to be said about where it is.
    // spec: port.library
    #[test]
    fn a_real_library() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/migrate/bigfive/narratives");
        let files: Vec<(String, Vec<u8>)> = ["en", "de", "fr", "es", "no"].iter().map(|l| (format!("{l}.json"), std::fs::read(format!("{dir}/{l}.json")).unwrap())).collect();
        let f = read(&files, None).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((f.rows, f.languages.len()), (90, 5), "{:?}", f.notes);
        let (_, rows) = csv::raw(&f.csv);
        let letters = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        for (l, (name, b)) in files.iter().enumerate() {
            let j = Json::parse(&String::from_utf8_lossy(b)).unwrap();
            for d in j.arr().unwrap() {
                let id = plain(d.get("domain"));
                let find = |score: &str, facet: &str, part: &str| rows.iter().find(|r| r[0] == id && r[1] == part && r[2] == score && r[3] == facet).map(|r| letters(&r[4 + l])).unwrap_or_default();
// All that isn't inside a tag.
                let clean = |s: &str| letters(&s.split('<').enumerate().map(|(i, p)| if i == 0 { p } else { p.split_once('>').map_or(p, |x| x.1) }).collect::<String>());
                for t in d.get("results").and_then(Json::arr).unwrap() { assert_eq!(find(&plain(t.get("score")), "", "text"), clean(&plain(t.get("text"))), "{name} {id}") }
                for t in d.get("facets").and_then(Json::arr).unwrap() { assert_eq!(find("", &plain(t.get("facet")), "text"), clean(&plain(t.get("text"))), "{name} {id}") }
                assert_eq!(find("", "", "description"), clean(&plain(d.get("description"))));
            }
        }
    }
    #[test]
    fn html_as_marks() {
        assert_eq!(marks("<p>One <b>bold </b>word</p>\n<p>Two<br/>lines &amp; more</p><ul><li>a</li><li>b</li></ul>"), "One **bold** word\n\nTwo\nlines & more\n\n- a\n- b");
        assert_eq!(filled("50% of these and 20% of [Name] ${First.Name}", &[("[Name]".into(), "name".into())], &mut BTreeMap::new()), "50% of these and 20% of {name} {first.name}");
    }
}
