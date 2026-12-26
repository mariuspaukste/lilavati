//! Word and Excel files. A Word file becomes a template: fields to fill in,
//! written {name}, {{ name }} or as Word's own merge fields and content
//! controls, are taken from the payload, and {#list} … {/list} repeats what
//! stands between, also rows of a table.
use super::{esc, image, lua, plain, Beside};
use lilavati_core::json::Json;
use lilavati_core::xml::{self, Node, Tag};
use lilavati_core::zip::Zip;
use std::collections::HashMap;

/// Twentieths of a point to pixels.
fn px(v: &str) -> Option<f32> {
    v.parse::<f32>().ok().map(|v| v / 15.0)
}
fn r(v: f32) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").map(String::from).unwrap_or(s)
}

/// The same, finer: a tenth of a pixel more in each line moves words to the next.
fn r2(v: f32) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}
/// The font here that has the same widths, or its own name, and how tall a line of it is.
fn letters(f: &str) -> (String, f32) {
    let known = [("Arial", "sans", 1.15), ("Helvetica", "sans", 1.15), ("Liberation Sans", "sans", 1.15), ("Times New Roman", "serif", 1.15), ("Times", "serif", 1.15), ("Liberation Serif", "serif", 1.15), ("Courier New", "mono", 1.133), ("Liberation Mono", "mono", 1.133),
        ("Calibri", "Carlito", 1.2207), ("Carlito", "Carlito", 1.2207), ("Cambria", "Caladea", 1.172), ("Caladea", "Caladea", 1.172), ("Georgia", "Georgia", 1.136), ("Verdana", "Verdana", 1.215), ("Aptos", "Aptos", 1.2797), ("Segoe UI", "Segoe UI", 1.33), ("Tahoma", "Tahoma", 1.207)];
    known.iter().find(|k| k.0.eq_ignore_ascii_case(f)).map_or((f.to_string(), 1.2), |k| (k.1.into(), k.2))
}

/// How words and paragraphs look, as far as somebody said it.
#[derive(Clone, Default, Debug)]
struct Look {
    bold: Option<bool>, italic: Option<bool>, caps: Option<bool>, hidden: Option<bool>, under: Option<bool>,
    size: Option<f32>, color: Option<String>, font: Option<String>, back: Option<String>, rise: Option<String>,
    align: Option<String>, before: Option<f32>, after: Option<f32>, lines: Option<f32>, level: Option<u32>, indent: Option<f32>,
    list: Option<(String, usize)>, fresh: Option<bool>, keep: Option<bool>, close: Option<bool>, fill: Option<String>, line: Option<String>,
}
impl Look {
    fn over(self, o: &Look) -> Look {
        macro_rules! pick { ($($f:ident)*) => { Look { $($f: o.$f.clone().or(self.$f)),* } } }
        pick!(bold italic caps hidden under size color font back rise align before after lines level indent list fresh keep close fill line)
    }
    fn words(&mut self, p: Option<&Tag>) {
        let Some(p) = p else { return };
        for t in p.tags() {
            let v = t.get("w:val");
            let on = Some(!matches!(v, Some("0" | "false" | "none" | "off")));
            match &*t.name {
                "w:b" => self.bold = on,
                "w:i" => self.italic = on,
                "w:caps" => self.caps = on,
                "w:vanish" => self.hidden = on,
                "w:u" => self.under = on,
                "w:sz" => self.size = v.and_then(|v| v.parse::<f32>().ok()).map(|v| v / 2.0 * 96.0 / 72.0),
                "w:color" => self.color = v.filter(|v| v.len() == 6).map(|v| format!("#{}", v.to_lowercase())),
                "w:rFonts" => if let Some(f) = t.get("w:ascii").or(t.get("w:hAnsi")) { self.font = Some(f.into()) },
                "w:highlight" => self.back = v.filter(|v| *v != "none").map(String::from),
                "w:shd" => self.back = t.get("w:fill").filter(|f| f.len() == 6 && *f != "FFFFFF").map(|f| format!("#{f}")).or(self.back.take()),
                "w:vertAlign" => self.rise = v.map(String::from),
                _ => {}
            }
        }
    }
    fn paragraph(&mut self, p: Option<&Tag>) {
        let Some(p) = p else { return };
        for t in p.tags() {
            let v = t.get("w:val");
            let on = Some(!matches!(v, Some("0" | "false" | "off")));
            match &*t.name {
                "w:jc" => self.align = v.map(|v| match v { "both" | "distribute" => "justify", "end" => "right", "start" => "left", v => v }.into()),
                "w:spacing" => {
                    self.before = t.get("w:before").and_then(px).or(self.before);
                    self.after = t.get("w:after").and_then(px).or(self.after);
                    if t.get("w:lineRule").is_none_or(|r| r == "auto") { self.lines = t.get("w:line").and_then(|v| v.parse::<f32>().ok()).map(|v| v / 240.0).or(self.lines); }
                }
                "w:outlineLvl" => self.level = v.and_then(|v| v.parse().ok()).filter(|l| *l < 6),
                "w:ind" => self.indent = t.get("w:left").or(t.get("w:start")).and_then(px).or(self.indent),
                "w:numPr" => {
                    let of = |n: &str| t.child(n).and_then(|t| t.get("w:val"));
                    self.list = Some((of("w:numId").unwrap_or("0").into(), of("w:ilvl").and_then(|v| v.parse().ok()).unwrap_or(0)));
                }
                "w:pageBreakBefore" => self.fresh = on,
                "w:keepNext" => self.keep = on,
                "w:contextualSpacing" => self.close = on,
                "w:shd" => self.fill = t.get("w:fill").filter(|f| f.len() == 6 && *f != "FFFFFF").map(|f| format!("#{}", f.to_lowercase())),
                "w:pBdr" => self.line = t.child("w:bottom").filter(|b| b.get("w:val") != Some("nil")).map(|b| b.get("w:color").filter(|c| c.len() == 6).map_or("#888888".into(), |c| format!("#{}", c.to_lowercase()))),
                _ => {}
            }
        }
    }
}

/// Something that repeats, or shows only then.
struct Loop { list: String, item: String }

struct Word<'a> {
    zip: Zip<'a>,
    styles: HashMap<String, (Look, String)>,
    base: Look,
    /// For each list and level: numbered, or with dots.
    lists: HashMap<(String, usize), bool>,
    /// How far the words of each level stand from the left.
    hangs_by: HashMap<(String, usize), f32>,
    count: HashMap<(String, usize), usize>,
    rels: HashMap<String, String>,
    folder: String,
    notes: HashMap<String, String>,
    loops: Vec<Loop>,
    /// Fields that were found, as an example payload.
    sample: Json,
    width: f32,
    size: f32,
    says: bool,
    each: bool,
    sheet: Option<std::rc::Rc<Tag>>,
    /// How the style of a table wants the words in a cell.
    inside: Look,
    /// The list that a row of a table repeats for.
    row: Option<String>,
    /// Texts that are asked for: the library, the lists around, and the field for each column.
    asked: Vec<(String, Vec<String>, Vec<(String, String)>)>,
    /// What was written last: the space it wants below, its style, and whether it stands close to its like.
    last: (f32, String, bool),
    /// How tall a line of the usual font is, in letter sizes.
    natural: f32,
    /// Size of the letters at the edge of a page.
    edge: Option<f32>,
    /// Tables reach out to the left, so that their words stand below those of the text. Newer files don't do it.
    hangs: bool,
    within: bool,
    beside: Beside<'a>,
}

/// Words with their looks, before they become markup.
#[derive(Clone, Debug)]
struct Run { text: String, look: Look, link: String }

pub fn word(stem: &str, bytes: &[u8], beside: Beside) -> Result<String, String> {
    let zip = Zip::open(bytes)?;
    let main = zip.names().find(|n| n.ends_with("word/document.xml")).or(zip.names().find(|n| n.starts_with("word/document") && n.ends_with(".xml"))).ok_or("there is no Word document in this file")?.to_string();
    let doc = xml::parse(&zip.text(&main).ok_or("the Word document can't be unpacked")?)?;
    let folder = main.rsplit_once('/').map_or("", |f| f.0).to_string();
    let mut w = Word { zip, styles: HashMap::new(), base: Look::default(), lists: HashMap::new(), hangs_by: HashMap::new(), count: HashMap::new(), rels: HashMap::new(), folder, notes: HashMap::new(), loops: vec![], sample: Json::obj(), width: 600.0, size: 14.0, says: false, each: false, sheet: None, inside: Look::default(), row: None, asked: vec![], last: (0.0, "nothing".into(), false), natural: 1.17, edge: None, hangs: true, within: false, beside };
    w.learn();
    let file = main.rsplit('/').next().unwrap_or("document.xml").to_string();
    w.rels = w.relations(&file);
    let body = doc.child("w:body").ok_or("the Word document has no body")?;
    let mut sections = vec![];
    body.all("w:sectPr", &mut sections);
    let section = sections.last().copied();
    let of = |t: &str, a: &str| section.and_then(|s| s.child(t)).and_then(|t| t.get(a)).and_then(px);
    let (pw, ph) = (of("w:pgSz", "w:w").unwrap_or(794.0), of("w:pgSz", "w:h").unwrap_or(1123.0));
    let (left, right, top) = (of("w:pgMar", "w:left").unwrap_or(96.0), of("w:pgMar", "w:right").unwrap_or(96.0), of("w:pgMar", "w:top").unwrap_or(96.0));
    let bottom = of("w:pgMar", "w:bottom").unwrap_or(96.0);
    let edges = [top, right, bottom, left];
    let margin = if edges.iter().all(|e| (e - left).abs() < 0.6) { r(left) } else { format!("{{ {} }}", edges.map(r2).join(", ")) };
    w.width = pw - left - right;
    let font = letters(w.base.font.as_deref().unwrap_or("Times New Roman"));
    w.natural = font.1;
    w.hangs = w.zip.text(&w.path("settings.xml")).and_then(|t| xml::parse(&t).ok()).and_then(|t| { let mut all = vec![]; t.all("w:compatSetting", &mut all); all.iter().find(|s| s.get("w:name") == Some("compatibilityMode")).and_then(|s| s.get("w:val")?.parse::<u32>().ok()) }).is_none_or(|v| v < 15);
    let cols = section.and_then(|s| s.child("w:cols")).and_then(|c| c.get("w:num")).and_then(|n| n.parse::<u32>().ok()).filter(|n| *n > 1);
    let named = [(794.0, 1123.0, "A4"), (816.0, 1056.0, "Letter"), (1123.0, 794.0, "A4 landscape")].into_iter().find(|n| (n.0 - pw).abs() < 3.0 && (n.1 - ph).abs() < 3.0);
    w.size = w.base.size.unwrap_or(13.333);
    let title = w.zip.text("docProps/core.xml").and_then(|s| xml::parse(&s).ok()).and_then(|t| t.child("dc:title").map(Tag::text)).filter(|t| !t.trim().is_empty()).unwrap_or(stem.into());

    let mut out = format!("page{{ {}, margin = {}, gap = {}, title = {}{}{}, like = \"office\" }}\n", named.map_or(format!("w = {}, h = {}", r(pw), r(ph)), |n| format!("size = \"{}\"", n.2)), margin, r2(w.base.after.unwrap_or(0.0).clamp(0.0, 40.0)), lua(title.trim()), if font.0 == "sans" { String::new() } else { format!(", font = {}", lua(&font.0)) }, cols.map_or(String::new(), |c| format!(", columns = {c}")));
    out += &format!("theme{{ size = {}, leading = {}, color = \"{}\" }}\n", r2(w.size), r2(w.base.lines.unwrap_or(1.0).clamp(0.8, 3.0) * w.natural), w.base.color.clone().unwrap_or("#000000".into()));
    let mut edge = String::new();
    if let Some(s) = section {
        let (up, down) = (s.child("w:pgMar").and_then(|m| m.get("w:header")).and_then(px).unwrap_or(48.0), s.child("w:pgMar").and_then(|m| m.get("w:footer")).and_then(px).unwrap_or(48.0));
        // The first page may have none.
        let first = if s.child("w:titlePg").is_some_and(|t| t.get("w:val") != Some("0")) { ", from = 2" } else { "" };
        for (what, word) in [("w:headerReference", "header"), ("w:footerReference", "footer")] {
            let Some(id) = s.tags().filter(|t| t.name == what).find(|t| t.get("w:type").is_none_or(|t| t == "default")).and_then(|t| t.get("r:id")).map(String::from) else { continue };
            let Some(file) = w.rels.get(&id).cloned() else { continue };
            let Some(t) = w.zip.text(&w.path(&file)).and_then(|t| xml::parse(&t).ok()) else { continue };
            let was = std::mem::replace(&mut w.rels, HashMap::new());
            w.rels = w.relations(&file);
            let h = w.cell(&t);
            w.rels = was;
            if h.trim().is_empty() || h.replace("<p style=\"margin:0\">&nbsp;</p>", "").trim().is_empty() { continue; }
            let lines = h.matches("<p").count().max(1) as f32;
            let y = if word == "header" { up } else { ph - down - lines * w.edge.take().unwrap_or(w.size) * w.natural };
            edge += &format!("{word}{{ html = {}, y = {}{first} }}\n", lua(&format!("<div style=\"font-size:{}px;line-height:{};color:{}\">{h}</div>", r2(w.size), r2(w.natural), w.base.color.as_deref().unwrap_or("#000000"))), r2(y));
        }
    }
    let mut blocks = w.blocks(&body.kids);
    while w.loops.pop().is_some() { blocks += "end\n"; }
    let mut kept = w.libraries();
    w.examples(&kept);
    // Fields were seen on the way, so the example data is known only now.
    if let Json::Obj(o) = &w.sample {
        if !o.is_empty() {
            out += &format!("-- What a program sends. These are examples, made of the names of the fields.\nsample{}\n", literal(&w.sample, 0));
        }
    }
    // One library that nobody asks for, and one name without a library, belong together.
    let free: Vec<String> = w.asked.iter().map(|a| a.0.clone()).filter(|n| !n.is_empty() && !kept.iter().any(|k| name(&k.0.to_lowercase()) == *n)).collect();
    if let (Some(n), 1) = (free.first(), kept.iter().filter(|k| library(&k.1).is_some()).count()) {
        for k in kept.iter_mut().filter(|k| library(&k.1).is_some()) { k.0 = n.clone(); }
    }
    let texts: String = kept.iter().map(|(n, csv)| sheet(n, csv)).collect();
    if w.each {
        out += "-- A list, or one thing, or nothing.\nlocal function each(v) if not v or v == \"\" then return {} end return type(v) == \"table\" and (#v > 0 or next(v) == nil) and v or { v } end\n";
    }
    if w.says {
        out += "-- The facts of an item, and more.\nlocal function with(a, b) local o = {} for _, t in ipairs{ type(a) == \"table\" and a or {}, b } do for k, v in pairs(t) do o[k] = v end end return o end\n";
    }
    Ok(out + &texts + &edge + "\n" + &blocks)
}
pub(super) fn literal(j: &Json, deep: usize) -> String {
    let pad = "  ".repeat(deep + 1);
    match j {
        Json::Str(s) => lua(s),
        Json::Arr(a) => format!("{{ {} }}", a.iter().map(|j| literal(j, deep + 1)).collect::<Vec<_>>().join(", ")),
        Json::Obj(o) if deep == 0 => format!("{{\n{}}}", o.iter().map(|(k, v)| format!("{pad}{k} = {},\n", literal(v, 1))).collect::<String>()),
        Json::Obj(o) => format!("{{ {} }}", o.iter().map(|(k, v)| format!("{k} = {}", literal(v, deep + 1))).collect::<Vec<_>>().join(", ")),
        j => j.to_string(),
    }
}
/// A name that a script can use: "First name" becomes first_name.
pub(super) fn name(s: &str) -> String {
    let s: String = s.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '.' { c } else { '_' }).collect();
    let s = s.trim_matches(['_', '.']).to_string();
    let s = if s.starts_with(|c: char| c.is_ascii_digit()) { format!("n{s}") } else { s };
    if s.is_empty() { "field".into() } else if ["end", "for", "if", "then", "else", "and", "or", "not", "in", "do", "local", "function", "return", "nil", "true", "false", "while", "repeat", "until", "break", "goto", "elseif"].contains(&&*s) { s + "_" } else { s }
}

impl Word<'_> {
    fn path(&self, file: &str) -> String {
        file.strip_prefix('/').map_or_else(|| {
            let mut parts: Vec<&str> = self.folder.split('/').filter(|p| !p.is_empty()).collect();
            for p in file.split('/') { match p { ".." => { parts.pop(); } "." => {} p => parts.push(p) } }
            parts.join("/")
        }, String::from)
    }
    fn relations(&self, file: &str) -> HashMap<String, String> {
        let base = file.rsplit('/').next().unwrap_or(file);
        let Some(t) = self.zip.text(&format!("{}/_rels/{base}.rels", self.folder)).and_then(|t| xml::parse(&t).ok()) else { return HashMap::new() };
        t.tags().filter_map(|t| Some((t.get("Id")?.into(), t.get("Target")?.into()))).collect()
    }
    /// Styles, lists and foot notes.
    fn learn(&mut self) {
        let read = |z: &Zip, f: &str| z.text(&format!("{}/{f}", self.folder)).and_then(|t| xml::parse(&t).ok());
        if let Some(t) = read(&self.zip, "styles.xml") {
            let mut base = Look::default();
            base.words(t.at(&["w:docDefaults", "w:rPrDefault", "w:rPr"]));
            base.paragraph(t.at(&["w:docDefaults", "w:pPrDefault", "w:pPr"]));
            let all: HashMap<&str, &Tag> = t.tags().filter(|t| t.name == "w:style").filter_map(|t| Some((t.get("w:styleId")?, t))).collect();
            for (id, _) in &all {
                // From the first ancestor on.
                let (mut chain, mut at) = (vec![], Some(*id));
                while let Some(s) = at.and_then(|a| all.get(a)).filter(|_| chain.len() < 20) { chain.push(*s); at = s.child("w:basedOn").and_then(|b| b.get("w:val")); }
                let mut l = Look::default();
                for s in chain.iter().rev() {
                    l.words(s.child("w:rPr"));
                    l.paragraph(s.child("w:pPr"));
                }
                let name = all[id].child("w:name").and_then(|n| n.get("w:val")).unwrap_or("").to_lowercase();
                self.styles.insert(id.to_string(), (l, name));
            }
            if let Some(n) = all.values().find(|s| s.get("w:type") == Some("paragraph") && s.get("w:default") == Some("1")).and_then(|s| s.get("w:styleId")) {
                base = base.over(&self.styles[n].0);
            }
            self.base = base;
            self.sheet = Some(std::rc::Rc::new(t));
        }
        if let Some(t) = read(&self.zip, "numbering.xml") {
            let mut kinds: HashMap<String, Vec<(usize, bool, Option<f32>)>> = HashMap::new();
            for a in t.tags().filter(|t| t.name == "w:abstractNum") {
                let l = a.tags().filter(|t| t.name == "w:lvl").map(|l| (l.get("w:ilvl").and_then(|v| v.parse().ok()).unwrap_or(0), l.child("w:numFmt").and_then(|f| f.get("w:val")).is_some_and(|f| f != "bullet" && f != "none"), l.at(&["w:pPr", "w:ind"]).and_then(|i| i.get("w:left").or(i.get("w:start"))).and_then(px))).collect();
                kinds.insert(a.get("w:abstractNumId").unwrap_or("").into(), l);
            }
            for n in t.tags().filter(|t| t.name == "w:num") {
                let (Some(id), Some(of)) = (n.get("w:numId"), n.child("w:abstractNumId").and_then(|a| a.get("w:val"))) else { continue };
                for (l, numbered, left) in kinds.get(of).into_iter().flatten() { self.lists.insert((id.into(), *l), *numbered); if let Some(v) = left { self.hangs_by.insert((id.into(), *l), *v); } }
            }
        }
        if let Some(t) = read(&self.zip, "footnotes.xml") {
            for n in t.tags().filter(|t| t.name == "w:footnote" && t.get("w:type").is_none()) {
                self.notes.insert(n.get("w:id").unwrap_or("").into(), n.text().split_whitespace().collect::<Vec<_>>().join(" "));
            }
        }
    }

    // ---- fields

    /// Where a field is read from: the payload, or the item of the list around it.
    fn place(&mut self, field: &str) -> String {
        let f = name(field);
        if f == "item" || field == "." { return self.loops.last().map_or("payload".into(), |l| l.item.clone()); }
        let shown = field.trim().replace('_', " ");
        let deep: Vec<String> = self.loops.iter().map(|l| l.list.clone()).collect();
        put(&mut self.sample, &deep, &f, Json::from(shown));
        // Inside a list a name may still be one from outside, as in other templates.
        match self.loops.last() { Some(l) => format!("({}.{f} or payload.{f})", l.item), None => format!("payload.{f}") }
    }
    /// Fields in words become {{ }}, whose insides are script.
    fn fill(&mut self, s: &str) -> String {
        let (mut out, mut rest) = (String::new(), s);
        while let Some(i) = rest.find('{') {
            let two = rest[i..].starts_with("{{");
            let (open, close) = if two { (2, "}}") } else { (1, "}") };
            let Some(n) = (if two { rest[i + 2..].find(close) } else { shut(&rest[i..]).map(|n| n - 1) }) else { break };
            let inner = rest[i + open..i + open + n].replace(['“', '”', '„'], "\"").replace(['‘', '’'], "'");
            let inner = inner.trim();
            out += &plain(&rest[..i]);
            rest = &rest[i + open + n + close.len()..];
            let field = !inner.is_empty() && inner.chars().all(|c| c.is_alphanumeric() || " _.-".contains(c)) && inner.starts_with(|c: char| c.is_alphabetic() || c == '.');
            let mut words = inner.split_whitespace();
            match words.next() {
                Some(w @ ("say" | "says")) if inner.len() > w.len() => { let (e, _) = self.told(inner); out += &format!("{{{{ {e} }}}}"); }
                Some(w) if w.starts_with(['#', '^']) && inner.len() > 1 => { let b = self.begin(inner.chars().next().unwrap_or('#'), &inner[1..]); out += &format!("{{% {b} %}}"); }
                Some(w) if w.starts_with('/') => if self.loops.pop().is_some() { out += "{% end %}"; },
                _ if matches!(inner, "page" | "pages") => out += &format!("{{{inner}}}"),
                _ if field => out += &format!("{{{{ {} }}}}", self.place(inner)),
                // Script that somebody wrote right into the document.
                _ if two && !inner.is_empty() => out += &format!("{{{{ {inner} }}}}"),
                _ => out += &plain(&format!("{}{inner}{close}", &"{{"[..open])),
            }
        }
        out + &plain(rest)
    }
    /// {say drivers part=line score=8} as a call, and whether it gives a list.
    fn told(&mut self, s: &str) -> (String, bool) {
        self.says = true;
        // Spaces inside braces and quotes don't divide.
        let (mut parts, mut deep, mut quoted) = (vec![String::new()], 0, false);
        for c in s.chars() {
            match c { '{' => deep += 1, '}' => deep -= 1, '"' => quoted = !quoted, _ => {} }
            if c.is_whitespace() && deep == 0 && !quoted { parts.push(String::new()); } else if let Some(p) = parts.last_mut() { p.push(c); }
        }
        let mut w = parts.iter().map(|p| &**p).filter(|p| !p.is_empty());
        let how = w.next().unwrap_or("say").to_string();
        let mut from = vec![];
        let mut lib = String::new();
        let mut own = vec![];
        for p in w {
            match p.split_once('=') {
                Some((k, v)) => { let v = v.trim_matches(['"', '\'']); own.push(format!("{} = {}", name(k), if v.parse::<f64>().is_ok() { v.to_string() } else if let Some(f) = v.strip_prefix('@').or_else(|| v.strip_prefix('{').and_then(|v| v.strip_suffix('}'))) { from.push((k.trim().to_string(), name(f))); self.place(f) } else { lua(v) })); }
                None => lib = name(&p.to_lowercase()),
            }
        }
        let item = self.loops.last().map_or("payload".into(), |l| l.item.clone());
        self.asked.push((lib.clone(), self.loops.iter().map(|l| l.list.clone()).collect(), from));
        (format!("{how}({}with({item}, {{ {} }}))", if lib.is_empty() { String::new() } else { format!("{}, ", lua(&lib)) }, own.join(", ")), how == "says")
    }
    /// {#list}, {^list} or {/list} standing alone.
    fn turn(s: &str) -> Option<(char, String)> {
        let t = s.trim().trim_start_matches('{').trim_end_matches('}').trim();
        let c = t.chars().next().filter(|c| "#^/".contains(*c))?;
        (s.trim().starts_with('{') && s.trim().ends_with('}') && !t[1..].contains(['{', '}'])).then(|| (c, t[1..].trim().to_string()))
    }
    fn begin(&mut self, sign: char, list: &str) -> String {
        let l = name(list);
        self.each = true;
        let from = match self.loops.last() { Some(o) => format!("({}.{l} or payload.{l})", o.item), None => format!("payload.{l}") };
        let deep: Vec<String> = self.loops.iter().map(|l| l.list.clone()).collect();
        if sign == '^' {
            put(&mut self.sample, &deep, &l, Json::Arr(vec![]));
            self.loops.push(Loop { list: String::new(), item: self.loops.last().map_or("payload".into(), |l| l.item.clone()) });
            return format!("if #each({from}) == 0 then");
        }
        put(&mut self.sample, &deep, &l, Json::Arr(vec![Json::obj()]));
        let item = ["item", "part", "piece", "bit"].get(self.loops.len()).map_or(format!("item{}", self.loops.len()), |s| s.to_string());
        self.loops.push(Loop { list: l, item: item.clone() });
        format!("for _, {item} in ipairs(each({from})) do")
    }

    /// Beginnings and ends of lists in the middle of words. Those that have no
    /// other half here are taken out: they are about whole paragraphs.
    fn apart(runs: &mut [Run], row: Option<&str>) -> (Vec<(char, String)>, usize) {
        let all: String = runs.iter().map(|r| &*r.text).collect();
        let (mut open, mut lone, mut ends): (Vec<(usize, usize, char, String)>, Vec<(usize, usize)>, usize) = (vec![], vec![], 0);
        let mut at = 0;
        while let Some(i) = all[at..].find('{').map(|i| i + at) {
            let Some(n) = shut(&all[i..]).map(|n| i + n + 1) else { break };
            let t = all[i + 1..n - 1].trim();
            match t.chars().next() {
                // The row itself does these.
                Some('#' | '^' | '/') if row.is_some_and(|r| t[1..].trim() == r || t == "/") => lone.push((i, n)),
                Some(c @ ('#' | '^')) => open.push((i, n, c, t[1..].trim().into())),
                Some('/') => if open.pop().is_none() { lone.push((i, n)); ends += 1; },
                _ => {}
            }
            at = n;
        }
        lone.extend(open.iter().map(|o| (o.0, o.1)));
        let mut from = 0;
        for r in runs.iter_mut() {
            let len = r.text.len();
            let keep: String = r.text.char_indices().filter(|(i, _)| !lone.iter().any(|(a, b)| from + i >= *a && from + i < *b)).map(|c| c.1).collect();
            r.text = keep;
            from += len;
        }
        (open.into_iter().map(|o| (o.2, o.3)).collect(), ends)
    }

    // ---- words

    fn look(&self, p: Option<&Tag>, own: &str) -> Look {
        let id = p.and_then(|p| p.child(own)).and_then(|s| s.get("w:val"));
        self.styles.get(id.unwrap_or("")).map(|s| s.0.clone()).unwrap_or_default()
    }
    fn runs(&mut self, kids: &[Node], base: &Look, link: &str, out: &mut Vec<Run>, art: &mut Vec<String>) {
        // A field stands between begin, separate and end, over several runs.
        let mut field: Option<(String, bool)> = None;
        let mut depth = 0;
        for k in kids {
            let Node::Tag(t) = k else { continue };
            match &*t.name {
                "w:r" => {
                    let mut l = base.clone().over(&self.look(t.child("w:rPr"), "w:rStyle"));
                    l.words(t.child("w:rPr"));
                    if l.hidden == Some(true) { continue; }
                    for c in t.tags() {
                        let mut say = |s: String| if field.as_ref().is_none_or(|f| f.1) { out.push(Run { text: s, look: l.clone(), link: link.into() }) };
                        match &*c.name {
                            "w:t" => say(c.text()),
                            "w:tab" | "w:ptab" => say("\t".into()),
                            "w:noBreakHyphen" => say("\u{2011}".into()),
                            "w:sym" => say(symbol(c)),
                            "w:br" | "w:cr" => say(if c.get("w:type") == Some("page") { "\u{c}".into() } else { "\n".into() }),
                            "w:footnoteReference" => { if let Some(n) = self.notes.get(c.get("w:id").unwrap_or("")) { let n = n.replace(['[', ']'], ""); say(format!("\u{e010}{n}\u{e011}")); } }
                            "w:fldChar" => match c.get("w:fldCharType") {
                                Some("begin") => { depth += 1; if depth == 1 { field = Some((String::new(), false)); } }
                                Some("separate") if depth == 1 => {
                                    let code = field.as_ref().map(|f| f.0.clone()).unwrap_or_default();
                                    if let Some(s) = self.known(&code) { out.push(Run { text: s, look: l.clone(), link: link.into() }); field = Some((code, false)); } else { field = Some((code, true)); }
                                }
                                Some("end") => {
                                    depth -= 1;
                                    if depth <= 0 {
                                        if let Some((code, false)) = field.take() { if !code.contains('\u{0}') { if let Some(s) = self.known(&code).filter(|_| out.last().is_none_or(|r| !r.text.contains('\u{e012}'))) { out.push(Run { text: s, look: l.clone(), link: link.into() }); } } }
                                        depth = 0;
                                    }
                                }
                                _ => {}
                            },
                            "w:instrText" => if let Some(f) = &mut field { f.0 += &c.text(); },
                            "w:drawing" | "w:pict" | "mc:AlternateContent" | "w:object" => self.art(c, art),
                            _ => {}
                        }
                    }
                }
                "w:hyperlink" => { let to = t.get("r:id").and_then(|i| self.rels.get(i)).cloned().filter(|l| l.starts_with("http") || l.starts_with("mailto:")).unwrap_or_default(); self.runs(&t.kids, base, &to, out, art); }
                "w:fldSimple" => match self.known(t.get("w:instr").unwrap_or("")) { Some(s) => out.push(Run { text: s, look: base.clone(), link: link.into() }), None => self.runs(&t.kids, base, link, out, art) },
                "w:sdt" => {
                    // A control to type into has a name, which makes it a field.
                    let tag = t.child("w:sdtPr").and_then(|p| p.child("w:tag").or(p.child("w:alias"))).and_then(|t| t.get("w:val")).filter(|n| !n.trim().is_empty()).map(String::from);
                    let mut inner = vec![];
                    if let Some(c) = t.child("w:sdtContent") { self.runs(&c.kids, base, link, &mut inner, art); }
                    let words: String = inner.iter().map(|r| &*r.text).collect();
                    match tag.filter(|_| !words.contains('{') && !words.trim().is_empty() && !t.child("w:sdtPr").is_some_and(|p| p.child("w:docPartObj").is_some())) {
                        Some(n) => { let look = inner[0].look.clone(); let p = self.place(&n); let deep: Vec<String> = self.loops.iter().map(|l| l.list.clone()).collect(); put(&mut self.sample, &deep, &name(&n), Json::from(words)); out.push(Run { text: format!("\u{e012}{p}\u{e013}"), look, link: link.into() }); }
                        None => out.extend(inner),
                    }
                }
                "w:ins" | "w:smartTag" | "w:moveTo" | "w:customXml" => self.runs(&t.kids, base, link, out, art),
                "m:oMath" | "m:oMathPara" => out.push(Run { text: t.text(), look: Look { italic: Some(true), ..base.clone() }, link: link.into() }),
                _ => {}
            }
        }
    }
    /// What Word would put in the place of a field.
    fn known(&mut self, code: &str) -> Option<String> {
        let mut w = code.split_whitespace();
        match w.next()? {
            "PAGE" => Some("{page}".into()),
            "NUMPAGES" | "SECTIONPAGES" => Some("{pages}".into()),
            "MERGEFIELD" => { let n = code.trim().strip_prefix("MERGEFIELD")?.split('\\').next()?.trim().trim_matches('"').to_string(); let p = self.place(&n); Some(format!("\u{e012}{p}\u{e013}")) }
            _ => None,
        }
    }
    /// Pictures, and the words in text boxes.
    fn art(&mut self, t: &Tag, art: &mut Vec<String>) {
        if t.name == "mc:AlternateContent" {
            if let Some(c) = t.child("mc:Choice").or(t.child("mc:Fallback")) { c.tags().for_each(|c| self.art(c, art)); }
            return;
        }
        let mut found = vec![];
        t.all("wp:anchor", &mut found);
        t.all("wp:inline", &mut found);
        let holders = if found.is_empty() { vec![t] } else { found };
        for h in holders {
            let size = h.child("wp:extent").map(|e| [e.get("cx"), e.get("cy")].map(|v| v.and_then(|v| v.parse::<f32>().ok()).map_or(0.0, |v| v / 9525.0)));
            let mut boxes = vec![];
            h.all("w:txbxContent", &mut boxes);
            if let Some(b) = boxes.first() {
                let mut back = vec![];
                h.all("a:srgbClr", &mut back);
                let fill = back.first().and_then(|c| c.get("val")).map(|c| format!("background:#{c};")).unwrap_or_default();
                let inner = self.cell(b);
                art.push(format!("html({}{})", lua(&format!("<div style=\"{fill}padding:8px 10px\">{inner}</div>")), size.filter(|s| s[0] > 20.0 && s[0] < self.width - 4.0).map_or(String::new(), |s| format!(", {{ w = {} }}", r(s[0])))));
                continue;
            }
            let mut blips = vec![];
            h.all("a:blip", &mut blips);
            let mut old = vec![];
            h.all("v:imagedata", &mut old);
            let id = blips.first().and_then(|b| b.get("r:embed")).or(old.first().and_then(|b| b.get("r:id")));
            let Some(file) = id.and_then(|i| self.rels.get(i)).cloned() else { continue };
            let Some(bytes) = self.zip.read(&self.path(&file)) else { continue };
            let mut about = vec![];
            h.all("wp:docPr", &mut about);
            let alt = about.first().and_then(|d| d.get("descr").or(d.get("title"))).unwrap_or("").to_string();
            // A picture whose description is a field can be exchanged.
            let own = alt.trim().strip_prefix('{').and_then(|a| a.strip_suffix('}')).map(|a| a.trim_matches(['{', '}', '%', ' ']).to_string()).filter(|a| !a.is_empty());
            let src = image(&file, "", &|_| Some(bytes.clone()));
            let Some(src) = src.strip_prefix("image(").and_then(|s| s.strip_suffix(')')) else { continue };
            let src = own.map_or(src.to_string(), |f| { let p = self.place(&f); let deep: Vec<String> = self.loops.iter().map(|l| l.list.clone()).collect(); put(&mut self.sample, &deep, &name(&f), Json::from("")); format!("{p} ~= \"\" and {p} or {src}") });
            let mut o = vec![];
            if let Some([w, h]) = size.filter(|s| s[0] > 1.0) { let k = (self.width / w).min(1.0); o.push(format!("w = {}, h = {}", r(w * k), r(h * k))); }
            if !alt.is_empty() && !alt.starts_with('{') { o.push(format!("name = {}", lua(&alt.replace('\n', " ")))); }
            art.push(format!("image({src}{})", if o.is_empty() { String::new() } else { format!(", {{ {} }}", o.join(", ")) }));
        }
    }
    /// Runs as light markup. `base` is how the paragraph looks by itself.
    fn markup(&mut self, runs: &[Run], base: &Look) -> String {
        let mut out = String::new();
        let mut i = 0;
        // Word cuts words into runs as it likes, and fields too.
        let same = |a: &Run, b: &Run| a.link == b.link && a.look.bold == b.look.bold && a.look.italic == b.look.italic && a.look.color == b.look.color && a.look.size == b.look.size && a.look.rise == b.look.rise && a.look.caps == b.look.caps;
        while i < runs.len() {
            let mut s = runs[i].text.clone();
            let first = &runs[i];
            i += 1;
            // Until all brackets are closed, also over changes in looks.
            while i < runs.len() && (same(first, &runs[i]) || s.matches('{').count() > s.matches('}').count()) { s += &runs[i].text; i += 1; }
            let l = &first.look;
            if l.caps == Some(true) && !s.contains('{') { s = s.to_uppercase(); }
            let s = self.fill(&signs(&s));
            // Signs that would be markup.
            let s = s.replace('\u{e010}', "^[").replace('\u{e011}', "]").replace('\u{e012}', "{{ ").replace('\u{e013}', " }}").replace('\t', "  ").replace('\u{c}', "");
            let (lead, tail) = (s.len() - s.trim_start().len(), s.trim_end().len());
            if s.trim().is_empty() { out += &s; continue; }
            let (a, mid, z) = (&s[..lead], &s[lead..tail], &s[tail..]);
            let mut mid = mid.to_string();
            let mut how = vec![];
            if l.color != base.color { if let Some(c) = &l.color { how.push(c.clone()); } }
            if let (Some(a), Some(b)) = (l.size, base.size) { if (a - b).abs() > 0.4 { how.push(r(a)); } }
            match l.rise.as_deref() { Some("superscript") => how.push("^".into()), Some("subscript") => how.push("_".into()), _ => {} }
            let breaks = mid.contains('\n');
            if l.italic == Some(true) && !breaks { mid = format!("*{mid}*"); }
            if l.bold == Some(true) && base.bold != Some(true) && !breaks { mid = format!("**{mid}**"); }
            if !first.link.is_empty() && !mid.contains(['[', ']']) { mid = format!("[{mid}]({})", first.link); } else if !how.is_empty() && !mid.contains(['[', ']']) && !breaks { mid = format!("[{mid}]{{{}}}", how.join(" ")); }
            out += &format!("{a}{mid}{z}");
        }
        out
    }
    /// The words of a paragraph as HTML, for cells and page edges.
    fn html(&mut self, runs: &[Run], base: &Look) -> String {
        let mut out = String::new();
        let mut i = 0;
        while i < runs.len() {
            let mut s = runs[i].text.clone();
            let l = runs[i].look.clone();
            let link = runs[i].link.clone();
            i += 1;
            while i < runs.len() && s.matches('{').count() > s.matches('}').count() { s += &runs[i].text; i += 1; }
            if l.caps == Some(true) && !s.contains('{') { s = s.to_uppercase(); }
            // Fields first, so that what is script in them stays script.
            let s = self.fill(&s).replace('\u{e012}', "{{ ").replace('\u{e013}', " }}");
            let mut t = String::new();
            let mut rest = &*s;
            while let Some(k) = rest.find("{{ ") { let e = rest[k..].find(" }}").map_or(rest.len(), |e| k + e + 3); t += &super::esc(&rest[..k]).replace("&#123;", "{"); t += &rest[k..e]; rest = &rest[e..]; }
            t += &super::esc(rest).replace("&#123;", "{");
            let mut t = t.replace('\u{e010}', " (").replace('\u{e011}', ")").replace('\n', "<br>").replace('\u{c}', "");
            let mut css = String::new();
            if l.bold != base.bold { css += if l.bold == Some(true) { "font-weight:bold;" } else { "font-weight:normal;" }; }
            if l.italic == Some(true) { css += "font-style:italic;"; }
            if l.under == Some(true) { css += "text-decoration:underline;"; }
            if let Some(c) = l.color.as_ref().filter(|_| l.color != base.color) { css += &format!("color:{c};"); }
            if let Some(z) = l.size.filter(|z| base.size.is_none_or(|b| (b - z).abs() > 0.4)) { css += &format!("font-size:{}px;", r2(z)); }
            if let Some(b) = l.back.as_ref().filter(|b| b.starts_with('#') || b.chars().all(|c| c.is_ascii_alphabetic())) { css += &format!("background:{b};"); }
            if !css.is_empty() && !t.trim().is_empty() { t = format!("<span style=\"{css}\">{t}</span>"); }
            if !link.is_empty() { t = format!("<a href=\"{}\">{t}</a>", esc(&link)); }
            match l.rise.as_deref() { Some("superscript") => t = format!("<sup>{t}</sup>"), Some("subscript") => t = format!("<sub>{t}</sub>"), _ => {} }
            out += &t;
        }
        // Words before, between and after tabs are pushed apart, as at the edge of a page.
        if out.contains('\t') { let parts: Vec<&str> = out.split('\t').collect(); if parts.len() <= 3 { return format!("<span style=\"display:flex;justify-content:space-between\">{}</span>", parts.iter().map(|p| format!("<span>{p}</span>")).collect::<String>()); } }
        out.replace('\t', "&nbsp;&nbsp; ")
    }
    fn paragraph(&self, p: &Tag) -> (Look, String) {
        let pr = p.child("w:pPr");
        let id = pr.and_then(|p| p.child("w:pStyle")).and_then(|s| s.get("w:val")).unwrap_or("");
        let (own, name) = self.styles.get(id).cloned().unwrap_or_default();
        let mut l = self.base.clone().over(&self.inside).over(&own);
        l.paragraph(pr);
        (l, name)
    }
    /// What stands in a cell, a text box or at the edge of a page.
    fn cell(&mut self, t: &Tag) -> String {
        let mut out = String::new();
        let mut open: Option<bool> = None;
        let deep = self.loops.len();
        for k in t.tags() {
            match &*k.name {
                "w:p" => {
                    let (l, _) = self.paragraph(k);
                    let (mut runs, mut art) = (vec![], vec![]);
                    self.runs(&k.kids, &l, "", &mut runs, &mut art);
                    let words: String = runs.iter().map(|r| &*r.text).collect();
                    if let Some((c, n)) = Word::turn(&words) {
                        if c != '/' { let b = self.begin(c, &n); out += &format!("{{% {b} %}}"); } else if self.loops.len() > deep { self.loops.pop(); out += "{% end %}"; }
                        continue;
                    }
                    let (begins, ends) = Word::apart(&mut runs, self.row.as_deref());
                    for (c, n) in begins { let b = self.begin(c, &n); out += &format!("{{% {b} %}}"); }
                    for a in art { if let Some(src) = a.strip_prefix("image(\"data:").and_then(|s| s.split_once('"')) { let of = |k: &str| a.split_once(&format!(" {k} = ")).and_then(|s| s.1.split([',', ' ']).next().map(String::from)); out += &format!("<img src=\"data:{}\" alt=\"\"{}>", src.0, of("w").map_or(String::new(), |w| format!(" width=\"{w}\""))); } }
                    // {says …} by itself is a list.
                    if let Some(inner) = words.trim().strip_prefix("{").and_then(|w| w.strip_suffix('}')).map(|w| w.trim_matches(['{', '}', ' '])).filter(|w| w.starts_with("says ")) {
                        let (e, _) = self.told(inner);
                        out += &format!("<ul style=\"margin:0;padding-left:20px\">{{% for _, s in ipairs({e}) do %}}<li>{{{{ s }}}}</li>{{% end %}}</ul>");
                        continue;
                    }
                    let list = l.list.clone().filter(|n| n.0 != "0");
                    if open.is_some() && list.is_none() { out += if open == Some(true) { "</ol>" } else { "</ul>" }; open = None; }
                    // If all of its words have another size, the paragraph has it.
                    let mut l = l;
                    if let Some(z) = runs.first().and_then(|f| f.look.size).filter(|z| runs.iter().all(|r| r.look.size == Some(*z))) { l.size = Some(z); }
                    self.edge = l.size;
                    let h = self.html(&runs, &l);
                    if let Some(n) = list {
                        let numbered = self.lists.get(&n).copied().unwrap_or(false);
                        if open.is_none() { out += if numbered { "<ol style=\"margin:0;padding-left:20px\">" } else { "<ul style=\"margin:0;padding-left:20px\">" }; open = Some(numbered); }
                        out += &format!("<li>{h}</li>");
                        continue;
                    }
                    let mut css = format!("margin:{}px 0 {}px", r(l.before.unwrap_or(0.0)), r(l.after.unwrap_or(0.0)));
                    if css == "margin:0px 0 0px" { css = "margin:0".into(); }
                    if let Some(a) = l.align.as_ref().filter(|a| *a != "left") { css += &format!(";text-align:{a}"); }
                    if let Some(z) = l.size.filter(|z| (z - self.size).abs() > 0.4) { css += &format!(";font-size:{}px", r2(z)); }
                    if let Some(n) = l.lines.filter(|n| (n - 1.0).abs() > 0.01) { css += &format!(";line-height:{}", r2(n * self.natural)); }
                    if l.bold == Some(true) { css += ";font-weight:bold"; }
                    if let Some(c) = l.color.as_ref().filter(|c| self.base.color.as_ref() != Some(c)) { css += &format!(";color:{c}"); }
                    if let Some(c) = &l.fill { css += &format!(";background:{c}"); }
                    out += &format!("<p style=\"{css}\">{}</p>", if h.trim().is_empty() { "&nbsp;" } else { &h });
                    for _ in 0..ends { if self.loops.len() > deep { self.loops.pop(); out += "{% end %}"; } }
                }
                "w:tbl" => out += &self.table(k),
                "w:sdt" => if let Some(c) = k.child("w:sdtContent") { out += &self.cell(c) },
                _ => {}
            }
        }
        if let Some(n) = open { out += if n { "</ol>" } else { "</ul>" }; }
        while self.loops.len() > deep { self.loops.pop(); out += "{% end %}"; }
        out
    }
    fn table(&mut self, t: &Tag) -> String {
        let pr = t.child("w:tblPr");
        let grid: Vec<f32> = t.child("w:tblGrid").map(|g| g.tags().map(|c| c.get("w:w").and_then(px).unwrap_or(0.0)).collect()).unwrap_or_default();
        let whole: f32 = grid.iter().sum();
        let line = |b: Option<&Tag>, side: &str| -> Option<String> {
            let e = b?.child(&format!("w:{side}"))?;
            if matches!(e.get("w:val"), Some("nil" | "none")) { return Some("0".into()); }
            Some(format!("{}px solid #{}", r((e.get("w:sz").and_then(|s| s.parse::<f32>().ok()).unwrap_or(4.0) / 6.0).clamp(0.7, 6.0)), e.get("w:color").filter(|c| c.len() == 6).unwrap_or("000000")))
        };
        let own = pr.and_then(|p| p.child("w:tblBorders"));
        // A table's style has lines, colors and bold headings, and may build on another.
        let sheet = self.sheet.clone();
        let mut chain: Vec<&Tag> = vec![];
        let mut at = pr.and_then(|p| p.child("w:tblStyle")).and_then(|s| s.get("w:val"));
        while let Some(s) = at.and_then(|a| sheet.as_ref()?.tags().find(|t| t.name == "w:style" && t.get("w:styleId") == Some(a))).filter(|_| chain.len() < 20) { chain.push(s); at = s.child("w:basedOn").and_then(|b| b.get("w:val")); }
        let lines: Vec<&Tag> = own.into_iter().chain(chain.iter().filter_map(|s| s.at(&["w:tblPr", "w:tblBorders"]))).collect();
        let edge = |s: &str| lines.iter().find_map(|b| line(Some(b), s));
        let looks = pr.and_then(|p| p.child("w:tblLook"));
        let bits = looks.and_then(|l| l.get("w:val")).and_then(|v| u32::from_str_radix(v, 16).ok()).unwrap_or(0x4a0);
        let on = |k: &str, bit: u32| looks.and_then(|l| l.get(k)).map_or(bits & bit != 0, |v| v == "1" || v == "true");
        let (first_row, last_row, first_col, last_col, bands, stripes) = (on("w:firstRow", 0x20), on("w:lastRow", 0x40), on("w:firstColumn", 0x80), on("w:lastColumn", 0x100), !on("w:noHBand", 0x200), !on("w:noVBand", 0x400));
        let pad = pr.and_then(|p| p.child("w:tblCellMar")).or(chain.iter().find_map(|s| s.at(&["w:tblPr", "w:tblCellMar"])));
        let pad = |s: &str, or: f32| pad.and_then(|p| p.child(s)).and_then(|t| t.get("w:w")).and_then(px).unwrap_or(or);
        let pads = format!("{}px {}px {}px {}px", r(pad("w:top", 0.0)), r(pad("w:right", 7.2)), r(pad("w:bottom", 0.0)), r(pad("w:left", 7.2)));
        let rows: Vec<&Tag> = t.tags().flat_map(|k| if k.name == "w:sdt" { k.child("w:sdtContent").map(|c| c.tags().filter(|t| t.name == "w:tr").collect::<Vec<_>>()).unwrap_or_default() } else if k.name == "w:tr" { vec![k] } else { vec![] }).collect();
        // Which cells go on below: the place of each on the grid.
        let place = |row: &Tag| { let mut c = row.child("w:trPr").and_then(|p| p.child("w:gridBefore")).and_then(|b| b.get("w:val")).and_then(|v| v.parse().ok()).unwrap_or(0usize); cells(row).map(|t| { let p = t.child("w:tcPr"); let span = p.and_then(|p| p.child("w:gridSpan")).and_then(|s| s.get("w:val")).and_then(|v| v.parse().ok()).unwrap_or(1usize); let down = p.and_then(|p| p.child("w:vMerge")).map(|m| m.get("w:val") == Some("restart")); let at = c; c += span; (at, span, down) }).collect::<Vec<_>>() };
        let all: Vec<_> = rows.iter().map(|r| place(r)).collect();
        let deep = self.loops.len();
        // Not inside of another table, and not where it has a place of its own.
        let outside = self.hangs && self.row.is_none() && !self.within && pr.is_none_or(|p| p.child("w:tblInd").is_none_or(|i| i.get("w:w") == Some("0")) && p.child("w:jc").is_none_or(|j| matches!(j.get("w:val"), Some("left" | "start"))));
        let mut out = format!("<table style=\"border-collapse:collapse;width:{};font-size:{}px;line-height:{};color:{}{}\">", if whole > 0.0 { format!("{}px", r2(whole)) } else { "100%".into() }, r2(self.size), r2(self.natural), self.base.color.as_deref().unwrap_or("#000000"), if outside { format!(";margin-left:-{}px", r(pad("w:left", 7.2))) } else { String::new() });
        for (y, row) in rows.iter().enumerate() {
            let words = row.text();
            // A row that repeats has the beginning in its first cell and the end in its last.
            let open = words.find("{#").or(words.find("{^")).filter(|_| words.contains("{/")).map(|i| (words[i + 1..].chars().next().unwrap_or('#'), words[i + 2..].split('}').next().unwrap_or("").trim().to_string())).filter(|o| words.contains(&format!("{{/{}", o.1)) || words.contains("{/}"));
            let alone = Word::turn(&words);
            if let Some((c, n)) = &alone { if *c == '/' { if self.loops.len() > deep { self.loops.pop(); out += "{% end %}"; } } else { let b = self.begin(*c, n); out += &format!("{{% {b} %}}"); } continue; }
            if let Some((c, n)) = &open { let b = self.begin(*c, n); out += &format!("{{% {b} %}}"); }
            let tall = row.child("w:trPr").and_then(|p| p.child("w:trHeight")).and_then(|h| h.get("w:val")).and_then(px).filter(|h| *h > 12.0);
            out += "<tr>";
            for (cell, (at, span, down)) in cells(row).zip(&all[y]) {
                if *down == Some(false) { continue; }
                let deep = if *down == Some(true) { 1 + all[y + 1..].iter().take_while(|r| r.iter().any(|c| c.0 == *at && c.2 == Some(false))).count() } else { 1 };
                let p = cell.child("w:tcPr");
                let mine = p.and_then(|p| p.child("w:tcBorders"));
                // Which parts of the style are about this cell, the strongest first.
                let (x, last_x) = (*at, at + span >= grid.len());
                let band = |n: usize| if n % 2 == 0 { 1 } else { 2 };
                let mut kinds: Vec<String> = vec![];
                if first_row && y == 0 { kinds.push("firstRow".into()); }
                if last_row && y + 1 == rows.len() { kinds.push("lastRow".into()); }
                if first_col && x == 0 { kinds.push("firstCol".into()); }
                if last_col && last_x { kinds.push("lastCol".into()); }
                if bands && !(first_row && y == 0) { kinds.push(format!("band{}Horz", band(y - first_row as usize))); }
                if stripes && !(first_col && x == 0) { kinds.push(format!("band{}Vert", band(x - first_col as usize))); }
                let parts: Vec<&Tag> = kinds.iter().flat_map(|k| chain.iter().filter_map(|s| s.tags().find(|t| t.name == "w:tblStylePr" && t.get("w:type") == Some(k)))).chain(chain.iter().copied()).collect();
                let mut inside = Look::default();
                for s in parts.iter().rev() { inside.words(s.child("w:rPr")); inside.paragraph(s.child("w:pPr")); }
                let (last, low) = (at + span >= grid.len(), y + deep >= rows.len());
                let side = |s: &str, outer: bool, inner: &str| line(mine, s).or_else(|| parts.iter().filter(|p| p.name == "w:tblStylePr").find_map(|p| line(p.at(&["w:tcPr", "w:tcBorders"]), s))).or_else(|| edge(if outer { s } else { inner })).unwrap_or("0".into());
                let b = [side("top", y == 0, "insideH"), side("right", last, "insideV"), side("bottom", low, "insideH"), side("left", *at == 0, "insideV")];
                let mut css = if b.iter().all(|x| *x == b[0]) { format!("border:{}", b[0]) } else { format!("border-top:{};border-right:{};border-bottom:{};border-left:{}", b[0], b[1], b[2], b[3]) };
                css += &format!(";padding:{pads}");
                if let Some(f) = p.and_then(|p| p.child("w:shd")).or(parts.iter().find_map(|s| s.at(&["w:tcPr", "w:shd"]))).and_then(|s| s.get("w:fill")).filter(|f| f.len() == 6 && *f != "FFFFFF") { css += &format!(";background:#{f}"); }
                css += match p.and_then(|p| p.child("w:vAlign")).and_then(|v| v.get("w:val")) { Some("center") => ";vertical-align:middle", Some("bottom") => ";vertical-align:bottom", _ => ";vertical-align:top" };
                let wide: f32 = grid.iter().skip(*at).take(*span).sum();
                if whole > 0.0 && wide > 0.0 { css += &format!(";width:{}%", r2(wide / whole * 100.0)); }
                if let Some(h) = tall { css += &format!(";height:{}px", r(h)); }
                let was = (std::mem::replace(&mut self.inside, inside), std::mem::replace(&mut self.row, open.as_ref().map(|o| o.1.clone())));
                let within = std::mem::replace(&mut self.within, true);
                let inner = self.cell(cell);
                self.within = within;
                (self.inside, self.row) = was;
                out += &format!("<td style=\"{css}\"{}{}>{inner}</td>", if *span > 1 { format!(" colspan=\"{span}\"") } else { String::new() }, if deep > 1 { format!(" rowspan=\"{deep}\"") } else { String::new() });
            }
            out += "</tr>";
            if open.is_some() { self.loops.pop(); out += "{% end %}"; }
        }
        while self.loops.len() > deep { self.loops.pop(); out += "{% end %}"; }
        out + "</table>"
    }
    /// A table whose heading has languages is a library of texts, not something to show.
    fn library(&self, t: &Tag) -> Option<String> {
        let rows: Vec<Vec<String>> = t.tags().filter(|t| t.name == "w:tr").map(|r| r.tags().filter(|t| t.name == "w:tc").map(|c| c.tags().filter(|p| p.name == "w:p").map(Tag::text).collect::<Vec<_>>().join("\n").trim().to_string()).collect()).collect();
        let s = rows.iter().map(|r| r.iter().map(|c| format!("\"{}\"", c.replace('"', "\"\""))).collect::<Vec<_>>().join(",") + "\n").collect::<String>();
        library(&s)
    }
    /// Libraries of texts and tables that came along.
    fn libraries(&mut self) -> Vec<(String, String)> {
        beside_sheets(self.beside)
    }
    /// Example lists that ask for each part of a library once, with different scores.
    fn examples(&mut self, kept: &[(String, String)]) {
        for (lib, deep, from) in self.asked.clone() {
            let Some(t) = kept.iter().filter(|k| library(&k.1).is_some()).find(|k| name(&k.0.to_lowercase()) == lib).or(kept.iter().find(|k| library(&k.1).is_some())).and_then(|k| crate::texts::Texts::read(&k.1).ok()) else { continue };
            let column = |c: &str| -> Vec<String> { let mut v: Vec<String> = vec![]; if let Some(i) = t.cols.iter().position(|x| x == c) { for r in &t.rows { let s = r[i].trim(); if !s.is_empty() && !v.iter().any(|v| v == s) { v.push(s.into()); } } } v };
            // A band such as 5-7 is met by what is in its middle.
            let number = |s: &str| -> Option<f64> { if !s.chars().all(|c| c.is_ascii_digit() || " .-–<>=+".contains(c)) { return None; } let n: Vec<f64> = s.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|n| n.parse().ok()).collect(); Some((n.iter().sum::<f64>() / n.len().max(1) as f64).round()) };
            let cols: Vec<(String, Vec<Json>)> = from.iter().map(|(c, f)| (f.clone(), column(c).iter().map(|v| number(v).map_or(Json::from(v.as_str()), Json::from)).collect())).filter(|c: &(String, Vec<Json>)| !c.1.is_empty()).collect();
            let items = spot(&mut self.sample, &deep);
            let Some(items) = items else { continue };
            let many = if deep.iter().any(|d| !d.is_empty()) { cols.iter().filter(|c| c.1.iter().all(|v| v.str().is_some())).map(|c| c.1.len()).max().unwrap_or(1).min(8) } else { 1 };
            match items {
                Json::Arr(a) => {
                    while a.len() < many { let one = a[0].clone(); a.push(one); }
                    for (i, o) in a.iter_mut().enumerate() { for (f, v) in &cols { over(o, f, v[(if v[0].num().is_some() { v.len() - 1 + i * (v.len() - 1).max(1) } else { i }) % v.len()].clone()); } }
                }
                o => for (f, v) in &cols { over(o, f, v[v.len() / 2].clone()); },
            }
        }
        plainer(&mut self.sample);
    }

    // ---- the page

    fn blocks(&mut self, kids: &[Node]) -> String {
        let mut out = String::new();
        // Items of one list are one text.
        let mut list: Vec<String> = vec![];
        let mut above = String::new();
        let pad = |s: &Self| "  ".repeat(s.loops.len());
        for (i, k) in kids.iter().enumerate() {
            let Node::Tag(t) = k else { continue };
            if t.name != "w:p" && !list.is_empty() { out += &format!("{}text({}{})\n", pad(self), lua(&list.join("\n")), std::mem::take(&mut above)); list.clear(); }
            match &*t.name {
                "w:tbl" => match self.library(t) {
                    Some(csv) => out += &format!("texts([==[\n{csv}]==])\n"),
                    None => { let gap = self.gap(&Look { after: Some(0.0), before: Some(0.0), ..Look::default() }, "a table"); let h = self.table(t); out += &format!("{}html({}{})\n", pad(self), lua(&h), gap.map_or(String::new(), |g| format!(", {{ {g} }}"))); }
                },
                "w:sdt" => if let Some(c) = t.child("w:sdtContent") { out += &self.blocks(&c.kids) },
                "w:p" => {
                    let (l, style) = self.paragraph(t);
                    let (mut runs, mut art) = (vec![], vec![]);
                    self.runs(&t.kids, &l, "", &mut runs, &mut art);
                    let words: String = runs.iter().map(|r| &*r.text).collect();
                    let item = l.list.clone().filter(|n| n.0 != "0" && !words.trim().is_empty() && l.level.is_none());
                    if (item.is_none() || Word::turn(&words).is_some()) && !list.is_empty() { out += &format!("{}text({}{})\n", pad(self), lua(&list.join("\n")), std::mem::take(&mut above)); list.clear(); }
                    if l.fresh == Some(true) || words.starts_with('\u{c}') { out += &format!("{}newpage()\n", pad(self)); }
                    for a in art { out += &format!("{}{a}\n", pad(self)); }
                    if let Some((c, n)) = Word::turn(&words) {
                        if c == '/' { if self.loops.pop().is_some() { out += &format!("{}end\n", pad(self)); } } else { let p = pad(self); out += &format!("{p}{}\n", self.begin(c, &n)); }
                        continue;
                    }
                    let (begins, ends) = Word::apart(&mut runs, None);
                    if !begins.is_empty() && !list.is_empty() { out += &format!("{}text({}{})\n", pad(self), lua(&list.join("\n")), std::mem::take(&mut above)); list.clear(); }
                    for (c, n) in begins { let p = pad(self); out += &format!("{p}{}\n", self.begin(c, &n)); }
                    if words.trim().is_empty() {
                        // Empty lines make room, except at the end.
                        if words.contains('\u{c}') && !words.starts_with('\u{c}') { out += &format!("{}newpage()\n", pad(self)); } else if t.child("w:pPr").is_none_or(|p| p.child("w:sectPr").is_none()) && i + 2 < kids.len() && !words.contains('\u{c}') && t.tags().any(|t| t.name == "w:r" || t.name == "w:pPr") | true && self.loops.is_empty() { out += &format!("space({})\n", r(l.size.unwrap_or(self.size) * 0.9)); }
                        if t.child("w:pPr").and_then(|p| p.child("w:sectPr")).is_some_and(|s| s.child("w:type").is_none_or(|t| t.get("w:val") != Some("continuous"))) { out += "newpage()\n"; }
                        continue;
                    }
                    if let Some(inner) = words.trim().strip_prefix('{').and_then(|w| w.strip_suffix('}')).map(|w| w.trim_matches(['{', '}', ' '])).filter(|w| w.starts_with("says ")) {
                        let (e, _) = self.told(inner);
                        out += &format!("{p}for _, s in ipairs({e}) do text(\"- \" .. s) end\n", p = pad(self));
                        continue;
                    }
                    if let Some(n) = item {
                        let deep = "  ".repeat(n.1.min(5));
                        let numbered = self.lists.get(&n).copied().unwrap_or(false);
                        let k = self.count.entry(n.clone()).or_default();
                        *k += 1;
                        let sign = if numbered { format!("{k}.") } else { "-".into() };
                        let m = self.markup(&runs, &l).replace('\n', " ");
                        // Items with space between them stand by themselves.
                        let gap = self.gap(&l, &style);
                        let near = l.close == Some(true) || l.after.unwrap_or(0.0).max(l.before.unwrap_or(0.0)) < 0.5;
                        if !near && !list.is_empty() { out += &format!("{}text({}{})\n", pad(self), lua(&list.join("\n")), std::mem::take(&mut above)); list.clear(); }
                        if list.is_empty() { above = [gap, l.indent.or(self.hangs_by.get(&n).copied()).filter(|i| n.1 == 0 && *i > 0.0).map(|i| format!("indent = {}", r2(i)))].into_iter().flatten().collect::<Vec<_>>().join(", "); if !above.is_empty() { above = format!(", {{ {above} }}"); } }
                        list.push(format!("{deep}{sign} {}", m.trim()));
                        if ends > 0 { out += &format!("{}text({}{})\n", pad(self), lua(&list.join("\n")), std::mem::take(&mut above)); list.clear(); }
                        for _ in 0..ends { if self.loops.pop().is_some() { out += &format!("{}end\n", pad(self)); } }
                        continue;
                    }
                    let level = l.level.map(|n| n + 1).or_else(|| style.strip_prefix("heading ").and_then(|n| n.parse().ok()));
                    let mut o = vec![];
                    let base = level.map_or(Look { bold: Some(false), italic: Some(false), ..l.clone() }, |_| l.clone());
                    let m = self.markup(&runs, &Look { bold: if level.is_some() { l.bold } else { Some(false) }, ..base });
                    let m = m.trim_end();
                    if let Some(z) = l.size.filter(|z| (z - self.size).abs() > 0.4) { o.push(format!("size = {}", r2(z))); }
                    if let Some(c) = l.color.as_ref().filter(|c| self.base.color.as_ref() != Some(c) && !(self.base.color.is_none() && *c == "#000000")) { o.push(format!("color = \"{c}\"")); }
                    if let Some(a) = l.align.as_ref().filter(|a| *a != "left") { o.push(format!("align = \"{a}\"")); }
                    if let Some(n) = l.lines.filter(|n| level.is_some() || (n - self.base.lines.unwrap_or(1.0)).abs() > 0.01) { o.push(format!("leading = {}", r2(n * self.natural))); }
                    if let Some(g) = self.gap(&l, &style) { o.push(g); }
                    if l.keep == Some(true) && level.is_none() { o.push("stick = true".into()); }
                    if let Some(n) = l.indent.filter(|n| *n > 8.0 && level.is_none()) { o.push(format!("w = {}, place = \"right\"", r(self.width - n))); }
                    let o = |more: &str| { let mut o = o.clone(); if !more.is_empty() { o.insert(0, more.into()); } if o.is_empty() { String::new() } else { format!(", {{ {} }}", o.join(", ")) } };
                    let p = pad(self);
                    out += &match level {
                        Some(n) => format!("{p}heading({}{})\n", lua(&m.replace('\n', " ")), o(&if n == 1 { String::new() } else { format!("level = {n}") })),
                        None if l.fill.is_some() => format!("{p}card{{ text({}{}), color = \"{}\", pad = 10 }}\n", lua(m), o(""), l.fill.clone().unwrap_or_default()),
                        None => format!("{p}text({}{})\n", lua(m), o("")),
                    };
                    if let Some(c) = &l.line { out += &format!("{p}line{{ color = \"{c}\" }}\n"); }
                    if words.trim_end_matches('\u{c}').len() < words.len() && !words.starts_with('\u{c}') { out += &format!("{p}newpage()\n"); }
                    if t.child("w:pPr").and_then(|p| p.child("w:sectPr")).is_some_and(|s| s.child("w:type").is_none_or(|t| t.get("w:val") != Some("continuous"))) { out += "newpage()\n"; }
                    for _ in 0..ends { if self.loops.pop().is_some() { out += &format!("{}end\n", pad(self)); } }
                }
                _ => {}
            }
        }
        if !list.is_empty() { out += &format!("{}text({}{above})\n", pad(self), lua(&list.join("\n"))); }
        out
    }
    /// The space above a paragraph, as far as it isn't the usual one. Of two that meet, the larger counts.
    fn gap(&mut self, l: &Look, style: &str) -> Option<String> {
        let close = l.close == Some(true);
        let (after, was, like) = std::mem::replace(&mut self.last, (l.after.unwrap_or(0.0), style.to_string(), close));
        let first = was == "nothing";
        let gap = if close && like && was == style { 0.0 } else { after.max(l.before.unwrap_or(0.0)) };
        let more = if first { l.before.unwrap_or(0.0) } else { gap - self.base.after.unwrap_or(0.0) };
        (more.abs() > 0.2).then(|| format!("before = {}", r2(more)))
    }
}

fn symbol(c: &Tag) -> String {
    let n = c.get("w:char").and_then(|c| u32::from_str_radix(c, 16).ok()).unwrap_or(0) & 0xff;
    match n { 0xfc => "✓", 0xfb | 0x4f => "✗", 0xa8 | 0x6f => "☐", 0xfe => "☑", 0xe0 | 0xe8 => "→", _ => "•" }.into()
}
/// Puts an example value where a field is read, but never over one that is there.
pub(super) fn put(to: &mut Json, deep: &[String], path: &str, v: Json) {
    fn set(o: &mut Json, path: &str, v: Json) {
        if !matches!(o, Json::Obj(_)) { *o = Json::obj(); }
        let Json::Obj(o) = o else { return };
        let (k, rest) = path.split_once('.').map_or((path, None), |(k, r)| (k, Some(r)));
        let at = o.iter().position(|x| x.0 == k).unwrap_or_else(|| { o.push((k.into(), Json::Null)); o.len() - 1 });
        match rest { Some(r) => if !matches!(o[at].1, Json::Arr(_)) { set(&mut o[at].1, r, v) }, None => if o[at].1 == Json::Null || matches!(&o[at].1, Json::Str(_)) && !matches!(v, Json::Str(ref s) if s.is_empty()) { o[at].1 = v } }
    }
    let mut at = to;
    for d in deep.iter().filter(|d| !d.is_empty()) {
        let mut p = at;
        for k in d.split('.') {
            let Json::Obj(o) = p else { return };
            let Some(i) = o.iter().position(|x| x.0 == k) else { return };
            p = &mut o[i].1;
        }
        let Json::Arr(a) = p else { return };
        if a.is_empty() { a.push(Json::obj()); }
        at = &mut a[0];
    }
    set(at, path, v);
}

/// Stars and brackets that somebody typed stay what they are.
fn signs(s: &str) -> String {
    let mut deep = 0;
    s.chars().fold(String::new(), |mut o, c| { match c { '{' => deep += 1, '}' => deep -= 1, '*' | '[' | '`' | '$' if deep <= 0 => o.push('\\'), _ => {} } o.push(c); o })
}
/// The cells of a row, also those inside of a control.
fn cells(row: &Tag) -> impl Iterator<Item = &Tag> {
    row.tags().flat_map(|t| if t.name == "w:sdt" { t.child("w:sdtContent").map(|c| c.tags().filter(|t| t.name == "w:tc").collect::<Vec<_>>()).unwrap_or_default() } else if t.name == "w:tc" { vec![t] } else { vec![] })
}
/// Where a tag that begins here ends, with others inside.
fn shut(s: &str) -> Option<usize> {
    if !s.starts_with("{say") { return s.find('}'); }
    let mut deep = 0;
    s.char_indices().find(|(_, c)| { match c { '{' => deep += 1, '}' => deep -= 1, _ => {} } deep == 0 }).map(|c| c.0)
}
/// The example list, or the whole example where there is none.
fn spot<'a>(to: &'a mut Json, deep: &[String]) -> Option<&'a mut Json> {
    let mut at = to;
    for d in deep.iter().filter(|d| !d.is_empty()) {
        if let Json::Arr(a) = at { at = a.first_mut()?; }
        for k in d.split('.') { let Json::Obj(o) = at else { return None }; at = &mut o.iter_mut().find(|x| x.0 == k)?.1; }
    }
    Some(at)
}
fn over(o: &mut Json, path: &str, v: Json) {
    let (k, rest) = path.split_once('.').map_or((path, None), |(k, r)| (k, Some(r)));
    let Json::Obj(all) = o else { return };
    if let Some(x) = all.iter_mut().find(|x| x.0 == k) { match rest { Some(r) => over(&mut x.1, r, v), None => x.1 = v } }
}
/// A list whose items have nothing was only a question: yes or no.
fn plainer(j: &mut Json) {
    match j {
        Json::Arr(a) if a.is_empty() => *j = Json::from(false),
        Json::Arr(a) if a.iter().all(|a| matches!(a, Json::Obj(o) if o.is_empty())) => *j = Json::from(true),
        Json::Arr(a) => a.iter_mut().for_each(plainer),
        Json::Obj(o) => o.iter_mut().for_each(|x| plainer(&mut x.1)),
        _ => {}
    }
}

/// The CSV again if it is a library of texts: when each is used, and languages.
pub fn library(csv: &str) -> Option<String> {
    let t = crate::texts::Texts::read(csv).ok()?;
    (t.rows.len() > 1 && t.cols.len() > t.languages().len()).then(|| t.csv())
}
pub fn called(s: &str) -> String {
    let n = name(&s.to_lowercase());
    if super::page::reserved(&n) { n + "_" } else { n }
}
/// A table as script: texts to choose from, or data.
pub fn sheet(name_: &str, csv: &str) -> String {
    // Texts aren't words of the script, so any name will do.
    let n = if library(csv).is_some() { name(&name_.to_lowercase()) } else { called(name_) };
    let level = (0..9).map(|n| "=".repeat(n)).find(|e| e.len() > 1 && !csv.contains(&format!("]{e}]"))).unwrap_or("====".into());
    let word = if library(csv).is_some() { "texts" } else { "data" };
    format!("{word}(\"{n}\", [{level}[\n{}\n]{level}])\n", csv.trim_end())
}
/// Spreadsheets that came with a document, as name and CSV.
fn beside_sheets(beside: Beside) -> Vec<(String, String)> {
    // The names of the files stand under a name of its own.
    let names = beside("\u{0}").map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let mut out = vec![];
    for f in names.split('\n').filter(|f| !f.is_empty()) {
        let Some(b) = beside(f) else { continue };
        let stem = f.rsplit('/').next().unwrap_or(f).rsplit_once('.').map_or(f, |s| s.0).to_string();
        match f.rsplit('.').next().map(str::to_ascii_lowercase).as_deref() {
            Some("csv" | "tsv") => out.push((stem, String::from_utf8_lossy(&b).into_owned())),
            Some("xlsx") => if let Ok(all) = sheets(&b) { let many = all.len() > 1; out.extend(all.into_iter().map(|(n, c)| (if many { n } else { stem.clone() }, c))); },
            _ => {}
        }
    }
    out
}

/// Each sheet of an Excel file with its name, as CSV.
pub fn sheets(bytes: &[u8]) -> Result<Vec<(String, String)>, String> {
    let zip = Zip::open(bytes)?;
    let read = |f: &str| zip.text(f).and_then(|t| xml::parse(&t).ok());
    let book = read("xl/workbook.xml").ok_or("there is no Excel workbook in this file")?;
    let rels: HashMap<String, String> = read("xl/_rels/workbook.xml.rels").map(|t| t.tags().filter_map(|t| Some((t.get("Id")?.into(), t.get("Target")?.trim_start_matches("/xl/").trim_start_matches('/').into()))).collect()).unwrap_or_default();
    let shared: Vec<String> = read("xl/sharedStrings.xml").map(|t| t.tags().map(|s| { let mut p = vec![]; s.all("t", &mut p); p.iter().map(|t| t.text()).collect() }).collect()).unwrap_or_default();
    // Which cells show a date: their number format says so.
    let styles = read("xl/styles.xml");
    let formats: HashMap<String, String> = styles.as_ref().and_then(|s| s.child("numFmts")).map(|f| f.tags().filter_map(|t| Some((t.get("numFmtId")?.into(), t.get("formatCode")?.into()))).collect()).unwrap_or_default();
    let dated: Vec<bool> = styles.as_ref().and_then(|s| s.child("cellXfs")).map(|x| x.tags().map(|t| { let id = t.get("numFmtId").unwrap_or("0"); id.parse::<u32>().is_ok_and(|n| (14..=17).contains(&n) || n == 22) || formats.get(id).is_some_and(|f| { let f = f.split('"').step_by(2).collect::<String>().to_lowercase(); f.contains("yy") || f.contains("dd") }) }).collect()).unwrap_or_default();
    let mut out = vec![];
    for s in book.child("sheets").map(|s| s.tags().collect::<Vec<_>>()).unwrap_or_default() {
        if s.get("state").is_some_and(|s| s != "visible") { continue; }
        let Some(t) = s.get("r:id").and_then(|i| rels.get(i)).and_then(|f| read(&format!("xl/{f}"))) else { continue };
        let mut csv = String::new();
        for row in t.child("sheetData").map(|d| d.tags().collect::<Vec<_>>()).unwrap_or_default() {
            let mut cells: Vec<String> = vec![];
            for c in row.tags() {
                let at = c.get("r").map_or(cells.len(), |r| r.bytes().take_while(u8::is_ascii_alphabetic).fold(0usize, |n, b| n * 26 + (b.to_ascii_uppercase() - b'A') as usize + 1).saturating_sub(1)).min(2000);
                while cells.len() < at { cells.push(String::new()); }
                let v = c.child("v").map(Tag::text).unwrap_or_default();
                cells.push(match c.get("t") {
                    Some("s") => v.parse::<usize>().ok().and_then(|i| shared.get(i)).cloned().unwrap_or_default(),
                    Some("inlineStr") => { let mut p = vec![]; c.all("t", &mut p); p.iter().map(|t| t.text()).collect() }
                    Some("b") => if v == "1" { "true".into() } else { "false".into() },
                    Some("e") => String::new(),
                    _ => match c.get("s").and_then(|s| s.parse::<usize>().ok()).and_then(|s| dated.get(s)) {
                        // Days since the end of 1899.
                        Some(true) => v.parse::<f64>().map_or(v, |d| lilavati_core::date::iso(d.floor() as i64 - 25_569)),
                        _ => v,
                    },
                });
            }
            while cells.last().is_some_and(|c| c.is_empty()) { cells.pop(); }
            if cells.is_empty() { continue; }
            csv += &(cells.iter().map(|c| if c.contains([',', '"', '\n', ';', '\t']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() }).collect::<Vec<_>>().join(",") + "\n");
        }
        if !csv.is_empty() { out.push((s.get("name").unwrap_or("sheet").to_string(), csv)); }
    }
    if out.is_empty() { Err("the workbook is empty".into()) } else { Ok(out) }
}
