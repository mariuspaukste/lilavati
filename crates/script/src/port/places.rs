//! Texts as places. `lift` takes the words out of a script that was made of a Word file and
//! puts them into one table, as the reader of PDFs does. `fit` finds out which
//! narrative of a library stood at which place, and lets the library speak there.
use super::pdf::{cell, long};
use lilavati_core::pdf::read::sketch::plain_words;

/// What a place is for, from its words alone.
fn kind(w: &str, heading: bool) -> &'static str {
    let bare = plain_words(w); let many = bare.split_whitespace().count(); let l = bare.chars().filter(|c| c.is_alphabetic()).count();
    if heading { "heading" } else if l * 3 < bare.chars().filter(|c| !c.is_whitespace()).count() { "value" } else if many < 6 && !bare.ends_with(['.', '!', '?']) { "label" } else { "narrative" }
}
/// The end of a Lua string that begins at `i`, with its content.
pub(super) fn string(s: &str, i: usize) -> Option<(String, usize)> {
    let b = s.as_bytes();
    match *b.get(i)? {
        q @ (b'"' | b'\'') => { let (mut o, mut k) = (vec![], i + 1); while *b.get(k)? != q { if b[k] == b'\\' { k += 1; match *b.get(k)? { b'n' => o.push(b'\n'), c => o.push(c) } } else { o.push(b[k]); } k += 1; } Some((String::from_utf8(o).ok()?, k + 1)) }
        b'[' => { let mut k = i + 1; while b.get(k) == Some(&b'=') { k += 1; } if b.get(k) != Some(&b'[') { return None; } let end = format!("]{}]", "=".repeat(k - i - 1)); let e = s[k + 1..].find(&end)? + k + 1; Some((s[k + 1..e].strip_prefix('\n').unwrap_or(&s[k + 1..e]).into(), e + end.len())) }
        _ => None,
    }
}
struct Lift { rows: Vec<(String, String, &'static str, String)>, section: String }
impl Lift {
    fn put(&mut self, w: &str, heading: bool) -> String {
        let id = format!("w{}", self.rows.len() + 1);
        let k = kind(w, heading);
        if k == "heading" { self.section = plain_words(w); }
        self.rows.push((id.clone(), self.section.clone(), k, w.into()));
        id
    }
    /// Fields of the payload are written shorter in a library. What decides or repeats stays in the script.
    fn words(&self, s: &str) -> Option<String> {
        if s.contains("{%") || !s.chars().any(char::is_alphanumeric) { return None; }
        let (mut o, mut rest) = (String::new(), s);
        while let Some(i) = rest.find("{{") {
            let e = rest[i..].find("}}")? + i; let f = rest[i + 2..e].trim();
            let f = f.strip_prefix("payload.").filter(|f| f.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.'))?;
            o += &rest[..i]; o += &format!("{{{f}}}"); rest = &rest[e + 2..];
        }
        o += rest;
        // Nothing but a field is no text.
        let bare = { let mut b = String::new(); let mut deep = 0; for c in o.chars() { match c { '{' => deep += 1, '}' => deep -= 1, c if deep == 0 => b.push(c), _ => {} } } b };
        bare.chars().any(char::is_alphabetic).then_some(o)
    }
    fn block(&mut self, s: &str, heading: bool) -> Option<String> {
        if s.contains("{%") { return None; }
        let list = |l: &str| -> usize { let t = l.trim_start(); let n = l.len() - t.len(); if t.starts_with("- ") { n + 2 } else { let d = t.bytes().take_while(u8::is_ascii_digit).count(); if d > 0 && t[d..].starts_with(". ") { n + d + 2 } else { 0 } } };
        let lines: Vec<&str> = s.split('\n').collect();
        if lines.iter().any(|l| list(l) > 0) {
            let mut o: Vec<String> = vec![]; let mut any = false;
            for l in lines { let k = list(l); match self.words(&l[k..]) { Some(w) => { any = true; let id = self.put(&w, false); o.push(format!("{:?} .. words(\"{id}\")", &l[..k])); } None => o.push(if l.contains("{{") { return None } else { format!("{l:?}") }) } }
            return any.then(|| o.join(" .. \"\\n\" .. "));
        }
        let w = self.words(s)?;
        Some(format!("words(\"{}\")", self.put(&w, heading)))
    }
    /// Words between the tags.
    fn html(&mut self, s: &str) -> String {
        let (mut o, mut rest) = (String::new(), s);
        while let Some(i) = rest.find('>') {
            o += &rest[..=i]; rest = &rest[i + 1..];
            if o.ends_with("</style>") || o.rfind("<style").is_some_and(|a| !o[a..].contains("</style>")) { continue; }
            let e = rest.find('<').unwrap_or(rest.len());
            let t = &rest[..e];
            match self.words(t).filter(|_| !t.trim().is_empty()) { Some(w) => { let plain = w.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").replace("&#160;", " ").replace('*', "\\*"); let id = self.put(&plain, false); o += &format!("{{{{ rich(\"{id}\") }}}}"); } None => o += t }
            rest = &rest[e..];
        }
        o + rest
    }
}
pub struct Lifted { pub script: String, pub words: String, pub texts: usize }
pub fn lift(script: &str) -> Lifted {
    let mut l = Lift { rows: vec![], section: String::new() };
    let mut o = String::new(); let mut i = 0; let mut quiet = 0;
    let calls: [(&str, u8); 6] = [("text(", 1), ("heading(", 2), ("note(", 1), ("html(", 3), ("html{ html = ", 4), ("{ html = ", 4)];
    'all: while i < script.len() {
        let fresh = i == 0 || !script.as_bytes()[i - 1].is_ascii_alphanumeric() && !matches!(script.as_bytes()[i - 1], b'_' | b'.');
        if fresh && i >= quiet { for (c, how) in calls { if script[i..].starts_with(c) { let at = i + c.len(); if let Some((s, e)) = string(script, at) {
            let new = match how { 1 | 2 => l.block(&s, how == 2), _ => { let n = l.html(&s); (n != s).then(|| long(&n)) } };
            if let Some(n) = new { o += c; o += &n; i = e; continue 'all; }
            o += &script[i..e]; i = e; continue 'all;
        } } } 
            // Tables of data and texts are no words of the page.
            if script[i..].starts_with("texts(") || script[i..].starts_with("data(") || script[i..].starts_with("image(") { if let Some(e) = script[i..].find('\n') { let line = &script[i..i + e]; quiet = i + if let Some(b) = line.find("[=").or_else(|| line.find("[[")) { string(script, i + b).map_or(e, |s| s.1 - i) } else { e }; } }
        }
        let c = script[i..].chars().next().unwrap_or(' '); o.push(c); i += c.len_utf8();
    }
    let (mut table, mut words) = (String::from("at,note,en\n"), String::from("at,page,section,kind,field,longest,words\n"));
    for (id, sec, k, w) in &l.rows { table += &format!("{id},{},{}\n", cell(&if sec.is_empty() || *k == "heading" { k.to_string() } else { format!("{k} in {}", plain_words(sec)) }), cell(w)); words += &format!("{id},,{},{k},,{},{}\n", cell(&plain_words(sec)), plain_words(w).chars().count(), cell(w)); }
    if l.rows.is_empty() { return Lifted { script: script.into(), words, texts: 0 }; }
    // The table stands where the script has said how the page is.
    let at = o.find("\nheader{").or_else(|| o.find("\nfooter{")).or_else(|| o.find("\n\n")).map_or(0, |i| i + 1);
    let help = super::pdf::HELPERS.replace("return (say(\"words\", { at = at }):gsub(\"\\\\%*\", \"*\")) end", "return say(\"words\", { at = at }) end");
    o.insert_str(at, &format!("texts(\"words\", {})\n{help}", long(&format!("\n{}", table.trim_end()))));
    Lifted { script: o, words, texts: l.rows.len() }
}

// ---------------------------------------------------------------- narratives find their places

pub struct Fitted { pub script: String, pub report: String, pub exact: usize, pub near: usize, pub open: usize, pub unused: usize, pub map: Map }
/// Rows of a table with commas and quotes.
pub(super) fn rows(s: &str) -> Vec<Vec<String>> {
    let (mut o, mut row, mut c, mut quoted) = (vec![], vec![], String::new(), false);
    let mut it = s.trim_start_matches(['\n', '\u{feff}']).chars().peekable();
    while let Some(ch) = it.next() { match ch { '"' if quoted => if it.peek() == Some(&'"') { c.push('"'); it.next(); } else { quoted = false }, '"' if c.is_empty() => quoted = true, ',' if !quoted => row.push(std::mem::take(&mut c)), '\n' if !quoted => { row.push(std::mem::take(&mut c)); o.push(std::mem::take(&mut row)); } '\r' if !quoted => {} ch => c.push(ch) } }
    if !c.is_empty() || !row.is_empty() { row.push(c); o.push(row); }
    o.retain(|r| r.len() > 1 || r.first().is_some_and(|c| !c.is_empty())); o
}
fn parts(s: &str) -> Vec<&str> { s.split("\n\n").flat_map(|p| p.split("\r\n\r\n")).map(str::trim).filter(|p| !p.is_empty()).collect() }
pub fn even(s: &str) -> String { plain_words(s).replace(['’', '‘'], "'").replace(['“', '”'], "\"").replace(['–', '—'], "-").split_whitespace().collect::<Vec<_>>().join(" ") }
/// What fills the braces of `pattern` so that it becomes `s`.
fn filled(pattern: &str, s: &str) -> Option<Vec<(String, String)>> {
    let (mut parts, mut names, mut rest) = (vec![], vec![], pattern);
    while let Some(i) = rest.find('{') { let Some(e) = rest[i..].find('}') else { break }; parts.push(&rest[..i]); names.push(rest[i + 1..i + e].to_string()); rest = &rest[i + e + 1..]; }
    parts.push(rest);
    let mut at = s.strip_prefix(parts[0])?; let mut o: Vec<(String, String)> = vec![];
    for (k, n) in names.iter().enumerate() {
        let next = parts[k + 1];
        let e = if k + 1 == names.len() { at.len().checked_sub(next.len()).filter(|e| at.is_char_boundary(*e) && at[*e..] == *next)? } else { at.find(next)? };
        let v = &at[..e];
        if v.is_empty() || v.len() > 80 { return None; }
        if let Some((_, w)) = o.iter().find(|x| x.0 == *n) { if w != v { return None; } } else { o.push((n.clone(), v.into())); }
        at = &at[e + next.len()..];
    }
    at.is_empty().then_some(o)
}
fn tokens(s: &str) -> Vec<String> { let mut o = vec![]; let mut deep = 0; let mut w = String::new(); for c in s.chars() { match c { '{' => deep += 1, '}' => deep -= 1, _ if deep > 0 => {} c if c.is_alphanumeric() => w.extend(c.to_lowercase()), _ => if !w.is_empty() { o.push(std::mem::take(&mut w)); } } } if !w.is_empty() { o.push(w); } o }
/// How much two texts have in common: pairs of words that follow each other.
fn alike(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() || b.is_empty() { return 0.0; }
    let two = |v: &[String]| -> Vec<(String, String)> { if v.len() == 1 { return vec![(v[0].clone(), String::new())]; } v.windows(2).map(|w| (w[0].clone(), w[1].clone())).collect() };
    let (x, mut y) = (two(a), two(b)); let all = x.len() + y.len(); let mut same = 0;
    for p in x { if let Some(i) = y.iter().position(|q| *q == p) { y.swap_remove(i); same += 1; } }
    2.0 * same as f64 / all as f64
}
pub fn quoted(s: &str) -> String { let mut o = String::from("\""); for c in s.chars() { match c { '"' => o += "\\\"", '\\' => o += "\\\\", '\n' => o += "\\n", c => o.push(c) } } o.push('"'); o }
pub fn key(k: &str) -> String { if k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.starts_with(|c: char| c.is_ascii_digit()) && !matches!(k, "end" | "and" | "or" | "not" | "in" | "if" | "for" | "do" | "then" | "else" | "local" | "function" | "return" | "while" | "repeat" | "until" | "nil" | "true" | "false" | "goto" | "break" | "elseif") { k.into() } else { format!("[{}]", quoted(k)) } }

struct Said { words: String, tokens: Vec<String>, row: usize, part: usize }
/// A library that can be asked which of its texts something is.
pub struct Library { pub src: String, pub name: String, head: Vec<String>, rows: Vec<Vec<String>>, conds: Vec<usize>, langs: Vec<(String, Vec<Said>)>, by: Vec<std::collections::HashMap<String, Vec<usize>>> }
pub struct Hit { pub row: usize, pub part: usize, pub fills: Vec<(String, String)> }
impl Library {
    pub fn read(src: &str, name: &str) -> Result<Library, String> {
        let mut all = rows(src);
        if all.len() < 2 { return Err("there is nothing in the library".into()); }
        let head = all.remove(0);
        let is_lang = |h: &str| h.len() == 2 && h.chars().all(|c| c.is_ascii_alphabetic()) && !matches!(h, "id" | "is" | "of" | "at") || h.len() == 5 && h.as_bytes()[2] == b'-';
        let cols: Vec<usize> = (0..head.len()).filter(|i| is_lang(&head[*i])).collect();
        if cols.is_empty() { return Err("the library needs a column for each language, such as en. Bring it into this form with the tool narrative".into()); }
        let conds = (0..head.len()).filter(|i| !cols.contains(i) && !matches!(&*head[*i], "note" | "id")).collect();
        // A narrative of several paragraphs may stand at several places: its whole first, then its parts.
        let langs: Vec<(String, Vec<Said>)> = cols.iter().map(|l| { let one = |s: &str, row: usize, part: usize| { let words = even(s); Said { tokens: tokens(&words), words, row, part } }; let of = |r: &Vec<String>| r.get(*l).cloned().unwrap_or_default();
            let mut o: Vec<Said> = all.iter().enumerate().map(|(i, r)| one(&of(r), i, 0)).collect();
            for (i, r) in all.iter().enumerate() { let t = of(r); let p = parts(&t); if p.len() > 1 { o.extend(p.iter().enumerate().map(|(k, s)| one(s, i, k + 1))); } }
            o.retain(|s| !s.words.is_empty()); (head[*l].clone(), o) }).collect();
        let by = langs.iter().map(|l| { let mut m: std::collections::HashMap<String, Vec<usize>> = Default::default(); for (i, s) in l.1.iter().enumerate() { m.entry(s.words.clone()).or_default().push(i); } m }).collect();
        Ok(Library { src: src.trim().into(), name: name.into(), head, rows: all, conds, langs, by })
    }
    /// All texts that are word for word this one, with what fills their braces.
    pub fn all(&self, w: &str, lang: usize) -> Vec<Hit> {
        let l = &self.langs[lang].1;
        if let Some(v) = self.by[lang].get(w) { return v.iter().map(|i| Hit { row: l[*i].row, part: l[*i].part, fills: vec![] }).collect(); }
        l.iter().filter(|s| s.words.contains('{') && s.tokens.len() > 1).filter_map(|s| Some(Hit { row: s.row, part: s.part, fills: filled(&s.words, w)? })).collect()
    }
    /// The language in which most of these words are found.
    pub fn tongue(&self, words: &[String]) -> usize { (0..self.langs.len()).map(|l| (words.iter().filter(|w| !self.all(w, l).is_empty()).count(), l)).max_by_key(|x| (x.0, std::cmp::Reverse(x.1))).map_or(0, |x| x.1) }
    pub fn lang(&self, l: usize) -> &str { &self.langs[l].0 }
    pub fn count(&self, l: usize) -> usize { self.langs[l].1.iter().filter(|s| s.part == 0).count() }
    /// What has to be so that this row speaks.
    pub fn facts(&self, row: usize) -> Vec<(String, String)> { self.conds.iter().filter_map(|c| Some((self.head[*c].clone(), self.rows[row].get(*c).filter(|v| !v.is_empty())?.clone()))).collect() }
    pub fn near(&self, w: &str, l: usize) -> Option<(f64, usize, usize, &str)> { let t = tokens(w); self.langs[l].1.iter().map(|s| (alike(&t, &s.tokens), s)).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|n| n.0 >= 0.35).map(|n| (n.0, n.1.row, n.1.part, &*n.1.words)) }
}
/// One place that speaks from the library: what is asked for, as Lua.
#[derive(Clone, Default)]
pub struct Entry { pub at: String, pub facts: Vec<(String, String)>, pub part: usize }
#[derive(Clone, Default)]
pub struct Map { pub entries: Vec<Entry>, pub fills: Vec<(String, String)>, pub values: Vec<(String, String, char)>, /// Places that not everybody has, and when they are there.
    pub whens: Vec<(String, String)>, pub lang: String }
/// A band is met by the number that it begins with.
pub fn literal(v: &str) -> String { match band(v) { Some((a, _)) => format!("{a}"), None if v.parse::<f64>().is_ok() => v.into(), None => quoted(v) } }
pub fn band(v: &str) -> Option<(f64, f64)> { let (a, b) = v.split_once('-')?; Some((a.trim().parse().ok()?, b.trim().parse().ok()?)) }

/// The script with a library and the map of who speaks where.
pub fn compose(script: &str, lib: Option<&Library>, m: &Map) -> Result<String, String> {
    let mut s = script.to_string();
    let tongue = m.lang.to_lowercase();
    if !tongue.is_empty() && tongue != "en" {
        if let Some(i) = s.find("page{ ") { s.insert_str(i + 6, &format!("lang = {}, ", quoted(&tongue))); }
        s = s.replacen("\nat,note,en\n", &format!("\nat,note,{tongue}\n"), 1);
    }
    let start = s.find("-- The words of a place.").ok_or("the helpers of the places are missing")?;
    let name = lib.map_or("library", |l| &l.name);
    let mut add = lib.map_or(String::new(), |l| format!("texts({}, {})\n", quoted(name), long(&format!("\n{}", l.src))));
    let map: String = m.entries.iter().map(|e| { let mut f: Vec<String> = e.facts.iter().map(|(k, v)| format!("{} = {v}", key(k))).collect(); if e.part > 0 { f.push(format!("_part = {}", e.part)); } format!("  {} = {{ {} }},\n", e.at, f.join(", ")) }).chain(m.values.iter().map(|(at, v, f)| format!("  {at} = {{ _value = {v}, _as = \"{f}\" }},\n"))).collect();
    if !m.fills.is_empty() { add += "-- What fills the braces of the narratives.\nlocal filled = {"; for (k, v) in &m.fills { add += &format!(" [{}] = {v},", quoted(k)); } add.pop(); add += " }\n"; } else { add += "local filled = {}\n"; }
    add += &format!("-- Which narrative or value stands where. A plain number is that of the original: a field of the payload belongs in its place.\nlocal from = {{\n{map}}}\n");
    add += r#"local function shown(v, as)
  if type(v) ~= "number" or as == "s" then return tostring(v == nil and "" or v) end
  if as ~= "," then return string.format("%." .. as .. "f", as == "0" and math.floor(v + 0.5) or v) end
  local s, n = string.format("%.0f", math.abs(math.floor(v + 0.5))), 1
  while n > 0 do s, n = s:gsub("^(%d+)(%d%d%d)", "%1,%2") end
  return (v < 0 and "-" or "") .. s
end
local function told(at)
@WHEN  local f = from[at]
  if not f then
    local s = say("words", { at = at })
    for k, v in pairs(filled) do s = s:gsub("{" .. k:gsub("%.", "%%.") .. "}", (tostring(v):gsub("%%", "%%%%"))) end
    return s
  end
  if f._as then return shown(f._value, f._as) end
  local facts = {}
  for k, v in pairs(f) do if k ~= "_part" and k ~= "_fill" then facts[k] = v end end
  local s = say(@NAME, facts)
  -- One paragraph of a narrative that has several.
  if f._part then local n = 0 for p in (s .. "\n\n"):gmatch("(.-)\n%s*\n") do if p:find("%S") then n = n + 1 if n == f._part then s = p break end end end end
  for k, v in pairs(f._fill or {}) do s = s:gsub("{" .. k .. "}", (tostring(v):gsub("%%", "%%%%"))) end
  for k, v in pairs(filled) do s = s:gsub("{" .. k:gsub("%.", "%%.") .. "}", (tostring(v):gsub("%%", "%%%%"))) end
  return s
end
"#.replace("@NAME", &quoted(name)).replace("@WHEN", if m.whens.is_empty() { "" } else { "  if there[at] == false then return \"\" end\n" }).as_str();
    if !m.whens.is_empty() { add = add.replacen("local function told(at)\n", &format!("-- What only some have.\nlocal there = {{\n{}}}\nlocal function told(at)\n", m.whens.iter().map(|(a, w)| format!("  {a} = {w},\n")).collect::<String>()), 1); }
    s.insert_str(start, &add);
    let cut = start + add.len();
    let tail = s[cut..].replacen("say(\"words\", { at = at })", "told(at)", 2);
    s.truncate(cut); s += &tail;
    Ok(s)
}

/// `library` is a table with a column for each condition and each language, such as `lilavati narrative` makes.
pub fn fit(script: &str, library: &str, name: &str) -> Result<Fitted, String> {
    let lib = Library::read(library, name)?;
    let from = script.find("texts(\"words\", ").ok_or("this script has no places for words. Make it with lilavati import from a PDF, or from a Word file with --places")?;
    let (table, _) = string(script, from + 15).ok_or("the table of places can't be read")?;
    let places: Vec<(String, String, String)> = rows(&table).into_iter().skip(1).map(|p| (p[0].clone(), p.get(1).cloned().unwrap_or_default(), even(p.last().map_or("", |s| s)))).collect();
    let l = lib.tongue(&places.iter().map(|p| p.2.clone()).collect::<Vec<_>>());
    let (mut map, mut report, mut near, mut open) = (Map { lang: lib.lang(l).into(), ..Map::default() }, String::from("at,how,score,row,place,narrative\n"), 0, 0);
    let mut used = std::collections::HashSet::new();
    let about = |row: usize, part: usize| { let mut s = lib.facts(row).iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", "); if part > 0 { s += &format!(", paragraph {part}"); } s };
    for (at, note, w) in &places {
        if w.is_empty() { continue; }
        // Of rows that say the same, one that is not used yet.
        let hits = lib.all(w, l);
        if let Some(h) = hits.iter().find(|h| !used.contains(&(h.row, h.part))).or(hits.first()) {
            used.insert((h.row, h.part));
            for x in &h.fills { if !map.fills.iter().any(|y| y.0 == x.0) { map.fills.push((x.0.clone(), quoted(&x.1))); } }
            map.entries.push(Entry { at: at.clone(), facts: lib.facts(h.row).into_iter().map(|(k, v)| (k, literal(&v))).collect(), part: h.part });
            report += &format!("{at},exact,100,{},{},\n", cell(&about(h.row, h.part)), cell(w));
            continue;
        }
        if tokens(w).len() < 4 || note.starts_with("repeated") { continue; }
        match lib.near(w, l) { Some((s, row, part, t)) => { near += 1; report += &format!("{at},near,{:.0},{},{},{}\n", s * 100.0, cell(&about(row, part)), cell(w), cell(t)); } None if note.starts_with("narrative") => { open += 1; report += &format!("{at},none,0,,{},\n", cell(w)); } None => {} }
    }
    let rows_used: std::collections::HashSet<usize> = used.iter().map(|u| u.0).collect();
    Ok(Fitted { script: compose(script, Some(&lib), &map)?, report, exact: map.entries.len(), near, open, unused: lib.count(l) - rows_used.len().min(lib.count(l)), map })
}
