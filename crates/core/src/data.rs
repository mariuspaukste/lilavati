//! Tables, filters and input values that widgets read.
use crate::column::{Builder, Column};
use crate::json::Json;
use crate::lang::{self, Lang, Langs};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Num(f64),
    /// Empty means missing.
    Str(Rc<str>),
    Bool(bool),
}

impl Cell {
    /// Reads "1 234.5"-free plain numbers as numbers, anything else as text.
    pub fn parse(s: &str) -> Cell {
        let t = s.trim();
        let numeric = t.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.'));
        // Keep codes such as 007 as text.
        let code = t.len() > 1 && t.starts_with('0') && t.as_bytes()[1].is_ascii_digit();
        match t.parse::<f64>() {
            Ok(n) if numeric && !code && n.is_finite() => Cell::Num(n),
            _ => Cell::Str(t.into()),
        }
    }
    pub fn from_json(j: &Json) -> Cell {
        match j {
            Json::Num(n) => Cell::Num(*n),
            Json::Bool(b) => Cell::Bool(*b),
            Json::Str(s) => Cell::Str(s.as_str().into()),
            Json::Null => Cell::Str("".into()),
            other => Cell::Str(other.to_string().into()),
        }
    }
    pub fn to_json(&self) -> Json {
        match self {
            Cell::Num(n) => Json::Num(*n),
            Cell::Str(s) => Json::Str(s.to_string()),
            Cell::Bool(b) => Json::Bool(*b),
        }
    }
    pub fn num(&self) -> Option<f64> {
        if let Cell::Num(n) = self { Some(*n) } else { None }
    }
    /// As people read it. `to_string` is the same in every language, for
    /// comparing.
    pub fn show(&self, l: &Lang) -> String {
        if let Cell::Num(n) = self { l.number(*n) } else { self.to_string() }
    }
}

impl std::fmt::Display for Cell {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Cell::Num(n) => f.write_str(&lang::built_in()[0].number(*n)),
            Cell::Str(s) => f.write_str(s),
            Cell::Bool(b) => write!(f, "{b}"),
        }
    }
}

/// Rounded the way people do it: halves go up, so 4.5 is 5 and 2.675 is 2.68,
/// although computers store that one a hair too low.
pub fn rounded(n: f64, places: usize) -> f64 {
    let p = 10f64.powi(places.min(12) as i32);
    let x = n.abs() * p;
    if !(x < 1e14) {
        return n;
    }
    ((x + 0.5 + x.max(1.0) * 1e-12).floor() / p).copysign(n)
}
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub name: Rc<str>,
    pub cols: Vec<String>,
    /// One for each of `cols`, all `len` long.
    pub columns: Vec<Column>,
    pub len: usize,
    /// Lua that computes the rows from other tables. Empty for stored data.
    pub code: Rc<str>,
    /// Address the page reloads the data from, and how often in seconds.
    pub url: Rc<str>,
    pub every: u32,
    /// Why the last computation failed.
    pub error: Rc<str>,
}

impl Table {
    pub fn from_columns(name: &str, cols: Vec<String>, columns: Vec<Column>) -> Table {
        let len = columns.first().map_or(0, Column::len);
        Table { name: name.into(), cols, columns, len, code: "".into(), url: "".into(), every: 0, error: "".into() }
    }
    pub fn computed(name: &str, code: &str) -> Table {
        Table { code: code.into(), ..Table::from_columns(name, vec![], vec![]) }
    }
    pub fn cell(&self, row: usize, col: usize) -> Cell {
        self.columns[col].get(row)
    }
    pub fn col(&self, name: &str) -> Option<usize> {
        self.cols.iter().position(|c| c == name)
    }

    pub fn from_csv(name: &str, src: &str) -> Result<Table, String> {
        crate::csv::read(name, src).map(|r| r.0)
    }

    /// Rows as arrays (with `cols`) or as objects.
    pub fn from_json(name: &str, cols: Option<&Json>, rows: &Json) -> Result<Table, String> {
        let list = rows.arr().or(if *rows == Json::obj() { Some(&[]) } else { None }).ok_or("rows must be a list")?;
        let mut names: Vec<String> =
            cols.and_then(Json::arr).unwrap_or(&[]).iter().filter_map(|c| c.str().map(String::from)).collect();
        if names.is_empty() {
            for r in list {
                if let Json::Obj(o) = r {
                    for (k, _) in o {
                        if !names.contains(k) {
                            names.push(k.clone());
                        }
                    }
                }
            }
        }
        if names.is_empty() {
            // Such as rows that a filter left none of.
            if list.is_empty() {
                return Ok(Table::from_columns(name, vec![], vec![]));
            }
            return Err("no columns: give cols, or rows as objects".into());
        }
        let blank = Json::Null;
        let mut build: Vec<Builder> = names.iter().map(|_| Builder::default()).collect();
        for r in list {
            for (i, b) in build.iter_mut().enumerate() {
                let v = match r {
                    Json::Arr(a) => a.get(i),
                    r => r.get(&names[i]),
                };
                b.push(Cell::from_json(v.unwrap_or(&blank)));
            }
        }
        Ok(Table::from_columns(name, names, build.into_iter().map(Builder::finish).collect()))
    }

    /// Whether the rows come from a file next to the document.
    pub fn beside(&self) -> bool {
        !self.url.is_empty() && !self.url.contains(':') && !self.url.starts_with('/')
    }
    pub fn to_json(&self) -> Json {
        if !self.code.is_empty() {
            return Json::obj().with("name", &*self.name).with("lua", &*self.code);
        }
        let mut j = Json::obj().with("name", &*self.name);
        if !self.url.is_empty() {
            j = j.with("url", &*self.url).with("every", self.every);
            // A file beside the document has the rows. A copy would only grow old.
            if self.beside() {
                return j;
            }
        }
        j.with("cols", self.cols.iter().map(|c| Json::from(&**c)).collect::<Vec<_>>())
            .with("rows", (0..self.len).map(|r| Json::Arr(self.columns.iter().map(|c| c.get(r).to_json()).collect())).collect::<Vec<_>>())
    }
}

/// A value the author exposes for others to change.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub name: Rc<str>,
    pub label: String,
    /// Index into `SETTINGS`.
    pub ty: u8,
    pub value: Cell,
    pub options: Vec<String>,
    /// Heading it is listed under.
    pub group: String,
    /// How it is shown and what else the page needs to know of it, as given.
    pub more: Vec<(String, Json)>,
}
/// The last two have no value of their own: HTML between the others, and
/// elements that people put in themselves.
pub const SETTINGS: [&str; 9] = ["text", "color", "number", "toggle", "choice", "image", "long", "panel", "slot"];
const MORE: [&str; 10] = ["html", "as", "help", "min", "max", "step", "items", "accept", "most", "names"];

impl Setting {
    pub fn to_json(&self) -> Json {
        let mut j = Json::obj().with("name", &*self.name).with("label", &*self.label).with("type", SETTINGS[self.ty as usize]).with("value", self.value.to_json());
        if !self.options.is_empty() {
            j = j.with("options", self.options.iter().map(|o| Json::from(&**o)).collect::<Vec<_>>());
        }
        if !self.group.is_empty() {
            j = j.with("group", &*self.group);
        }
        for (k, v) in &self.more {
            j = j.with(k, v.clone());
        }
        j
    }
    /// A setting from its description, on top of `old` if it exists already.
    pub fn from_json(j: &Json, old: Option<&Setting>) -> Result<Setting, String> {
        let name = j.get("name").and_then(Json::str).ok_or("a setting needs a name")?;
        if name.is_empty() || name.as_bytes()[0].is_ascii_digit() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            return Err("a setting name can use letters, digits and _".into());
        }
        let mut s = old.cloned().unwrap_or(Setting { name: name.into(), label: name.replace('_', " "), ty: 0, value: Cell::Str("".into()), options: vec![], group: String::new(), more: vec![] });
        if let Some(t) = j.get("type").and_then(Json::str) {
            s.ty = SETTINGS.iter().position(|x| *x == t).ok_or_else(|| format!("type must be one of {}", SETTINGS.join(", ")))? as u8;
        }
        if let Some(l) = j.get("label").and_then(Json::str) {
            s.label = l.into();
        }
        if let Some(g) = j.get("group").and_then(Json::str) {
            s.group = g.into();
        }
        if let Some(o) = j.get("options").and_then(Json::arr) {
            s.options = o.iter().map(|o| Cell::from_json(o).to_string()).collect();
        }
        for (k, v) in MORE.iter().filter_map(|k| Some((*k, j.get(k)?))) {
            s.more.retain(|m| m.0 != k);
            s.more.push((k.into(), v.clone()));
        }
        if let Some(v) = j.get("value") {
            s.value = Cell::from_json(v);
        }
        let ok = match SETTINGS[s.ty as usize] {
            "color" => crate::model::Color::parse(&s.value.to_string()).is_ok(),
            "number" => s.value.num().is_some(),
            "toggle" => matches!(s.value, Cell::Bool(_)),
            _ => true,
        };
        if !ok {
            return Err(format!("{} is not a valid {} for {name}", s.value, SETTINGS[s.ty as usize]));
        }
        Ok(s)
    }
}

#[derive(Clone, Default)]
pub struct Data {
    pub tables: Rc<[Rc<Table>]>,
    /// Column name and wanted value. Applies to every table with that column.
    pub filters: Vec<(String, Cell)>,
    pub inputs: Vec<(Rc<str>, Cell)>,
    /// Read as `setting.<name>`.
    pub settings: Rc<[Setting]>,
    /// Read as `prop.<name>` inside a component.
    pub props: Vec<(Rc<str>, Cell)>,
    /// What a program sent along, in its own shape. Read as `payload.<field>`.
    pub payload: Rc<Json>,
    /// Days since 1970, told by the host. 0 when it hasn't said.
    pub today: i64,
    /// The document's language: codes and places to look, such as
    /// "payload.language or lt". Empty for English.
    pub lang: Rc<str>,
    /// Languages that the document changes or adds.
    pub languages: Langs,
    /// Drawing for a PDF rather than a screen.
    pub paper: bool,
    /// The language of whoever looks, told by the host.
    pub reader: Rc<str>,
    /// Documents that share their parts: name, and text or why there is none.
    pub library: Rc<Vec<(Rc<str>, Result<Rc<str>, String>)>>,
    /// How tall web content turned out in a browser.
    pub tall: Rc<Heights>,
    /// Live elements as the page saw them just before printing: a picture, and
    /// SVG if all of it is one.
    pub shots: Rc<Vec<(u32, Rc<str>, Rc<str>)>>,
    /// Drawings that a library outside makes. All copies share them.
    pub charts: Rc<std::cell::RefCell<Charts>>,
    /// Changes whenever anything above, except `props`, does.
    pub rev: u64,
}

/// Charts that ECharts draws, which only the host can run: what it was asked
/// for, and the SVG that came back or why there is none.
#[derive(Default)]
pub struct Charts {
    drawn: std::collections::HashMap<(u64, u32, u32), Result<Rc<str>, String>>,
    wants: Vec<(Rc<str>, u32, u32)>,
}
impl Charts {
    /// The element that stands for one, in HTML that does nothing elsewhere.
    pub const TAG: &str = "<script type=\"application/json\" data-chart=\"echarts\" data-h=\"";
    /// Its height, and what it shows as JSON.
    pub fn spec(html: &str) -> Option<(f32, &str)> {
        let (h, rest) = html.strip_prefix(Self::TAG)?.split_once("\">")?;
        Some((h.parse().ok()?, rest.strip_suffix("</script>")?))
    }
    fn key(spec: &str, w: u32, h: u32) -> (u64, u32, u32) {
        use std::hash::{Hash, Hasher};
        let mut s = std::hash::DefaultHasher::new();
        spec.hash(&mut s);
        (s.finish(), w, h)
    }
    /// The drawing, if it is there. Otherwise the host is asked for it.
    pub fn get(&mut self, spec: &str, w: f32, h: f32) -> Option<Result<Rc<str>, String>> {
        let (w, h) = (w.round().max(1.0) as u32, h.round().max(1.0) as u32);
        let d = self.drawn.get(&Self::key(spec, w, h)).cloned();
        if d.is_none() && self.wants.len() < 200 && !self.wants.iter().any(|x| *x.0 == *spec && x.1 == w && x.2 == h) {
            self.wants.push((spec.into(), w, h));
        }
        d
    }
    pub fn waiting(&self) -> usize {
        self.wants.len()
    }
    /// What to draw. Asking takes them off the list.
    pub fn wants(&mut self) -> Vec<(Rc<str>, u32, u32)> {
        std::mem::take(&mut self.wants)
    }
    pub fn learn(&mut self, spec: &str, w: u32, h: u32, svg: Result<Rc<str>, String>) {
        if self.drawn.len() > 400 {
            self.drawn.clear();
        }
        self.drawn.insert(Self::key(spec, w, h), svg);
    }
}

/// Heights that a browser measured, by what was shown and how wide it was.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Heights {
    exact: std::collections::HashMap<(u64, u32), f32>,
    /// The last one of each element, as a guess for what it shows next.
    last: std::collections::HashMap<(u32, u32), f32>,
}
impl Heights {
    fn key(html: &str, w: f32) -> (u64, u32) {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        html.hash(&mut h);
        (h.finish(), w as u32)
    }
    pub fn of(&self, id: u32, html: &str, w: f32) -> Option<f32> {
        self.exact.get(&Self::key(html, w)).or(self.last.get(&(id, w as u32))).copied()
    }
    pub fn exact(&self, html: &str, w: f32) -> Option<f32> {
        self.exact.get(&Self::key(html, w)).copied()
    }
    pub fn learn(&mut self, id: u32, html: &str, w: f32, h: f32) {
        if self.exact.len() > 2000 {
            self.exact.clear();
            self.last.clear();
        }
        self.last.insert((id, w as u32), h);
        self.exact.insert(Self::key(html, w), h);
    }
}

/// A payload without its empty places: a field that is null and one that isn't
/// there mean the same.
pub fn tidy(j: &Json, depth: u32) -> Result<Json, String> {
    if depth > 24 {
        return Err("the payload is nested too deeply".into());
    }
    Ok(match j {
        Json::Arr(a) => Json::Arr(a.iter().filter(|v| **v != Json::Null).map(|v| tidy(v, depth + 1)).collect::<Result<_, _>>()?),
        Json::Obj(o) => Json::Obj(o.iter().filter(|(_, v)| *v != Json::Null).map(|(k, v)| Ok((k.clone(), tidy(v, depth + 1)?))).collect::<Result<_, String>>()?),
        v => v.clone(),
    })
}

impl Data {
    /// The language to write in now.
    pub fn lang(&self) -> Rc<Lang> {
        let look = |p: &str| -> Option<String> {
            if p == "reader" {
                return Some(self.reader.trim_start_matches('!').to_string());
            }
            let (what, name) = p.split_once('.')?;
            Some(match what {
                "payload" => name.split('.').try_fold(&*self.payload, |j, k| j.get(k))?.str()?.to_string(),
                "input" => self.input(name)?.to_string(),
                "setting" => self.settings.iter().find(|s| &*s.name == name)?.value.to_string(),
                _ => return None,
            })
        };
        // Somebody looks at it in this language, whatever it says itself.
        let shown = self.reader.strip_prefix('!').and_then(|c| lang::find(&self.languages, c));
        // "input.language or reader or en of en lt": only those after "of" will do.
        let (places, only) = self.lang.split_once(" of ").unwrap_or((&self.lang, ""));
        let fits = |l: &Rc<Lang>| only.is_empty() || only.split_whitespace().any(|c| c.eq_ignore_ascii_case(&l.code) || c.split('-').next() == l.code.split('-').next());
        if let Some(l) = shown.filter(fits) { return l; }
        places.split(" or ").map(str::trim).find_map(|p| lang::find(&self.languages, look(p).as_deref().unwrap_or(p)).filter(fits)).unwrap_or_else(|| lang::find(&self.languages, "en").expect("English comes along"))
    }
    pub fn table(&self, name: &str) -> Option<&Rc<Table>> {
        self.tables.iter().find(|t| &*t.name == name)
    }
    pub fn input(&self, name: &str) -> Option<&Cell> {
        self.inputs.iter().find(|(n, _)| &**n == name).map(|(_, v)| v)
    }
    pub fn filter(&self, col: &str) -> Option<&Cell> {
        self.filters.iter().find(|(c, _)| c == col).map(|(_, v)| v)
    }
    /// Numbers of the rows that pass the filters, ignoring the filter on `except`.
    pub fn rows(&self, t: &Table, except: &str) -> Vec<u32> {
        let mut rows: Vec<u32> = (0..t.len as u32).collect();
        for (col, want) in self.filters.iter().filter(|(c, _)| c != except) {
            if let Some(i) = t.col(col) {
                t.columns[i].keep(&mut rows, want);
            }
        }
        rows
    }
}
