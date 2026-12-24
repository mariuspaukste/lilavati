//! Tables, filters and input values that widgets read.
use crate::column::{Builder, Column};
use crate::json::Json;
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
}

impl std::fmt::Display for Cell {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Cell::Num(n) => f.write_str(&number(*n)),
            Cell::Str(s) => f.write_str(s),
            Cell::Bool(b) => write!(f, "{b}"),
        }
    }
}

/// Up to two decimals, thousands grouped with thin gaps ("12 345.5").
pub fn number(n: f64) -> String {
    // Leave four digits alone, so years read as years.
    grouped(n, n.abs() >= 9999.995)
}
/// Like `number`, but the caller decides on grouping, to match a whole column.
pub fn grouped(n: f64, group: bool) -> String {
    let s = format!("{:.2}", n.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let mut out = String::new();
    if n < 0.0 && s != "0.00" {
        out.push('-');
    }
    for (i, c) in int.chars().enumerate() {
        if i > 0 && group && (int.len() - i) % 3 == 0 {
            out.push('\u{a0}');
        }
        out.push(c);
    }
    let frac = frac.trim_end_matches('0');
    if !frac.is_empty() {
        out.push('.');
        out.push_str(frac);
    }
    out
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
        let first = src.lines().next().unwrap_or("");
        let sep = [',', ';', '\t'].into_iter().max_by_key(|s| (first.matches(*s).count(), *s == ',')).unwrap();
        let mut cols: Vec<String> = vec![];
        let mut build: Vec<Builder> = vec![];
        let mut end = |row: &mut Vec<String>| {
            if row.iter().all(|c| c.trim().is_empty()) {
            } else if cols.is_empty() {
                cols = row.iter().map(|c| c.trim().to_string()).collect();
                build = cols.iter().map(|_| Builder::default()).collect();
            } else {
                for (i, b) in build.iter_mut().enumerate() {
                    b.push(row.get(i).map_or(Cell::Str("".into()), |c| Cell::parse(c)));
                }
            }
            row.clear();
        };
        let (mut row, mut cur, mut quoted) = (vec![], String::new(), false);
        let mut it = src.trim_start_matches('\u{feff}').chars().peekable();
        while let Some(c) = it.next() {
            match c {
                '"' if quoted && it.peek() == Some(&'"') => {
                    it.next();
                    cur.push('"');
                }
                '"' if quoted || cur.is_empty() => quoted = !quoted,
                c if quoted => cur.push(c),
                c if c == sep => row.push(std::mem::take(&mut cur)),
                '\r' => {}
                '\n' => {
                    row.push(std::mem::take(&mut cur));
                    end(&mut row);
                }
                c => cur.push(c),
            }
        }
        if !cur.is_empty() || !row.is_empty() {
            row.push(cur);
            end(&mut row);
        }
        if cols.is_empty() {
            return Err("the CSV is empty".into());
        }
        Ok(Table::from_columns(name, cols, build.into_iter().map(Builder::finish).collect()))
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
            if list.is_empty() && cols.is_none() {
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

    pub fn to_json(&self) -> Json {
        if !self.code.is_empty() {
            return Json::obj().with("name", &*self.name).with("lua", &*self.code);
        }
        let mut j = Json::obj().with("name", &*self.name);
        if !self.url.is_empty() {
            j = j.with("url", &*self.url).with("every", self.every);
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
}
pub const SETTINGS: [&str; 7] = ["text", "color", "number", "toggle", "choice", "image", "long"];

impl Setting {
    pub fn to_json(&self) -> Json {
        let mut j = Json::obj().with("name", &*self.name).with("label", &*self.label).with("type", SETTINGS[self.ty as usize]).with("value", self.value.to_json());
        if !self.options.is_empty() {
            j = j.with("options", self.options.iter().map(|o| Json::from(&**o)).collect::<Vec<_>>());
        }
        if !self.group.is_empty() {
            j = j.with("group", &*self.group);
        }
        j
    }
    /// A setting from its description, on top of `old` if it exists already.
    pub fn from_json(j: &Json, old: Option<&Setting>) -> Result<Setting, String> {
        let name = j.get("name").and_then(Json::str).ok_or("a setting needs a name")?;
        if name.is_empty() || name.as_bytes()[0].is_ascii_digit() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            return Err("a setting name can use letters, digits and _".into());
        }
        let mut s = old.cloned().unwrap_or(Setting { name: name.into(), label: name.replace('_', " "), ty: 0, value: Cell::Str("".into()), options: vec![], group: String::new() });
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
    /// Days since 1970, told by the host. 0 when it hasn't said.
    pub today: i64,
    /// Drawing for a PDF rather than a screen.
    pub paper: bool,
    /// Pictures of live elements, taken by the page just before printing.
    pub shots: Rc<Vec<(u32, Rc<str>)>>,
    /// Changes whenever anything above, except `props`, does.
    pub rev: u64,
}

impl Data {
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
