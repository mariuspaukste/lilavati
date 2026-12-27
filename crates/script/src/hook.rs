//! Evaluates `{{ expressions }}`, `show` conditions and custom widgets.
//!
//! Scripts see each data table as columns (`sales.amount` is a list), the
//! inputs as `input.<name>`, and a few helpers for summing up lists.
use lilavati_core::art::{CellStyle, Ink, Mark, Prim, Script, Tip};
use lilavati_core::column::Column;
use lilavati_core::date;
use lilavati_core::data::{Cell, Data, Table};
use lilavati_core::json::Json;
use lilavati_core::lang::{built_in, Lang};
use lilavati_core::font::Face;
use lilavati_core::model::{Color, Rect};
use lilavati_lua::{Lua, Result, TableRef, Value, Vals};
use std::collections::HashMap;
use std::rc::Rc;

pub(crate) struct Host {
    pub tables: Rc<[Rc<Table>]>,
    filters: Vec<(String, Cell)>,
    marks: Vec<Mark>,
    today: i64,
    pub lang: Rc<Lang>,
    pub reader: Rc<str>,
    pub library: Rc<Vec<(Rc<str>, std::result::Result<Rc<str>, String>)>>,
    /// Tables that came from outside, by name.
    pub given: Vec<String>,
    /// Texts chosen by data, by the name of their table.
    pub texts: Vec<(String, Rc<crate::texts::Texts>)>,
    pub inputs: Vec<(Rc<str>, Cell)>,
    pub payload: Rc<Json>,
    /// The script read an input or a filter, so it has to run again with them.
    pub asked: bool,
    /// Fields the payload was asked for and didn't have.
    missed: Vec<String>,
    /// Words without a translation to the current language.
    untranslated: Vec<String>,
    /// A look at a name while the script runs: the way to a field of it, how often it came by, and what it was.
    pub seen: Option<(Vec<String>, usize, Vec<Json>)>,
}

pub(crate) struct State {
    pub lua: Lua<Host>,
    pub base: TableRef,
    compiled: HashMap<String, std::result::Result<Value, String>>,
    /// What went wrong, for checking the document.
    failed: Vec<String>,
    pool: u64,
    rev: u64,
    /// Names that the last script gave to everybody.
    pub own: Vec<String>,
}

/// The Lua engine behind a document. Rebuilt when data, filters or inputs change.
#[derive(Default)]
pub struct Live(Option<State>);

const BUDGET: u64 = 5_000_000;
/// Steps that all code of a document has together, each time its data changes.
/// Beyond that, every piece gets just a few, so that a hundred endless loops
/// don't take a hundred times as long as one.
const POOL: u64 = 200_000_000;
const LITTLE: u64 = 5_000;

fn cell(c: &Cell) -> Value {
    match c {
        Cell::Num(n) => Value::from(*n),
        Cell::Str(s) => Value::from(&**s),
        Cell::Bool(b) => Value::Bool(*b),
    }
}

impl Live {
    pub(crate) fn state(&mut self, data: &Data) -> &mut State {
        if self.0.as_ref().is_none_or(|s| s.rev != data.rev) {
            // Compiled code doesn't depend on data, but holds natives by number,
            // which are registered in the same order each time.
            let missed = self.0.as_mut().map(|s| std::mem::take(&mut s.lua.host.missed)).unwrap_or_default();
            let untranslated = self.0.as_mut().map(|s| std::mem::take(&mut s.lua.host.untranslated)).unwrap_or_default();
            let failed = self.0.as_mut().map(|s| std::mem::take(&mut s.failed)).unwrap_or_default();
            // What ran out before is likely to do so again.
            let pool = if self.0.as_ref().is_some_and(|s| s.pool == 0) { POOL / 10 } else { POOL };
            let compiled = self.0.take().map(|s| s.compiled).filter(|c| c.len() < 2000).unwrap_or_default();
            let mut lua = Lua::new(Host { tables: data.tables.clone(), filters: data.filters.clone(), marks: vec![], texts: vec![], today: data.today, lang: data.lang(), reader: data.reader.clone(), library: data.library.clone(), given: data.tables.iter().map(|t| t.name.to_string()).collect(), inputs: data.inputs.clone(), payload: data.payload.clone(), asked: false, missed, untranslated, seen: None });
            lua.lenient = *data.payload != Json::Null;
            setup(&mut lua);
            let input = lua.table();
            for (n, v) in &data.inputs {
                input.borrow_mut().set_str(n, cell(v));
            }
            lua.globals.borrow_mut().set_str("input", Value::Table(input));
            let settings = lua.table();
            for s in data.settings.iter() {
                settings.borrow_mut().set_str(&s.name, cell(&s.value));
            }
            lua.globals.borrow_mut().set_str("setting", Value::Table(settings));
            let filter = lua.table();
            for (k, v) in &data.filters {
                filter.borrow_mut().set_str(k, cell(v));
            }
            lua.globals.borrow_mut().set_str("filter", Value::Table(filter));
            lua.globals.borrow_mut().set_str("paper", Value::Bool(data.paper));
            lua.globals.borrow_mut().set_str("lang", Value::from(&*data.lang().code));
            let base = lua.globals.clone();
            self.0 = Some(State { lua, base, compiled, rev: data.rev, pool, failed, own: vec![] });
        }
        let s = self.0.as_mut().unwrap();
        // Components are drawn with values of their own between ordinary elements.
        let p = s.lua.table();
        for (k, v) in &data.props {
            p.borrow_mut().set_str(k, cell(v));
        }
        s.base.borrow_mut().set_str("prop", Value::Table(p));
        s
    }
}

impl State {
    /// Run code with globals of its own, so widgets can't disturb each other.
    pub(crate) fn run(&mut self, src: &str, expr: bool, vars: &[(&str, Value)], budget: u64) -> std::result::Result<Value, String> {
        let l = &mut self.lua;
        let f = match self.compiled.get(src) {
            Some(f) => f.clone(),
            None => {
                let f = if expr { l.load(&format!("return {src}")).or_else(|e| l.load(src).map_err(|_| e)) } else { l.load(src) };
                let f = f.map_err(|e| e.to_string());
                self.compiled.insert(src.into(), f.clone());
                f
            }
        };
        let f = match f {
            Ok(f) => f,
            Err(e) => {
                self.fail(&e);
                return Err(e);
            }
        };
        let (g, meta) = (l.table(), l.table());
        meta.borrow_mut().set_str("__index", Value::Table(self.base.clone()));
        for (k, v) in vars {
            g.borrow_mut().set_str(k, v.clone());
        }
        g.borrow_mut().meta = Some(meta);
        l.globals = g;
        let budget = budget.min(self.pool.max(LITTLE));
        l.set_budget(budget);
        l.output.clear();
        let r = l.call(&f, &[]);
        self.pool = self.pool.saturating_sub(budget - l.steps_left().min(budget));
        self.own = l.globals.borrow().fields().filter_map(|(k, _)| k.text()).collect();
        l.globals = self.base.clone();
        r.map(|v| v.into_iter().next().unwrap_or(Value::Nil)).map_err(|e| {
            let e = e.to_string();
            self.fail(&e);
            e
        })
    }
    fn fail(&mut self, e: &str) {
        if self.failed.len() < 50 && !self.failed.iter().any(|f| f == e) {
            self.failed.push(e.into());
        }
    }
}

impl Script for Live {
    fn eval(&mut self, expr: &str, data: &Data) -> std::result::Result<Cell, String> {
        Ok(match self.state(data).run(expr, true, &[], BUDGET)? {
            // Reads as "no" in a condition and as nothing in text.
            Value::Nil => Cell::Str("".into()),
            Value::Bool(b) => Cell::Bool(b),
            Value::Num(n) if !n.is_finite() => Cell::Str("–".into()),
            v @ (Value::Int(_) | Value::Num(_)) => Cell::Num(v.num().unwrap()),
            v @ Value::Table(_) => Cell::Str(shown(&v).into()),
            v => Cell::Str(v.show().into()),
        })
    }
    fn draw(&mut self, code: &str, w: f32, h: f32, data: &Data) -> std::result::Result<(Vec<Mark>, Option<f32>), String> {
        let s = self.state(data);
        s.lua.host.marks.clear();
        // Whoever decides the height can't be told it, or each drawing would build on the last.
        let h = if lilavati_core::art::sizes_itself(code) { Value::Nil } else { Value::from(h as f64) };
        let tall = s.run(code, false, &[("w", Value::from(w as f64)), ("h", h)], BUDGET)?;
        Ok((std::mem::take(&mut s.lua.host.marks), tall.num().map(|h| h as f32).filter(|h| h.is_finite())))
    }
    fn table(&mut self, name: &str, code: &str, data: &Data) -> std::result::Result<Table, String> {
        let s = self.state(data);
        let v = s.run(code, false, &[], 50_000_000)?;
        // A list that the payload doesn't have is an empty one.
        if v.is_nil() && s.lua.lenient {
            return Ok(Table::from_columns(name, vec![], vec![]));
        }
        let j = crate::to_json(&v, 0)?;
        match j.get("rows") {
            Some(r) => Table::from_json(name, j.get("cols"), r),
            None => Table::from_json(name, None, &j),
        }
        .map_err(|e| format!("{e}. Return a list of rows, such as {{ {{ name = 'a', value = 1 }} }}"))
    }
    fn failed(&mut self) -> Vec<String> {
        self.0.as_mut().map(|s| std::mem::take(&mut s.failed)).unwrap_or_default()
    }
    fn untranslated(&mut self) -> Vec<String> {
        self.0.as_mut().map(|s| std::mem::take(&mut s.lua.host.untranslated)).unwrap_or_default()
    }
    fn missed(&mut self) -> Vec<String> {
        self.0.as_mut().map(|s| std::mem::take(&mut s.lua.host.missed)).unwrap_or_default()
    }
    fn cell(&mut self, code: &str, col: &str, table: &Table, row: usize, data: &Data) -> std::result::Result<CellStyle, String> {
        let s = self.state(data);
        let r = s.lua.table();
        let mut value = Value::Nil;
        for (c, v) in table.cols.iter().zip(&table.columns) {
            let v = cell(&v.get(row));
            if c == col {
                value = v.clone();
            }
            r.borrow_mut().set_str(c, v);
        }
        Ok(match s.run(code, false, &[("value", value), ("col", col.into()), ("row", Value::Table(r))], BUDGET)? {
            Value::Nil | Value::Bool(false) => CellStyle::default(),
            Value::Table(t) => {
                let t = t.borrow();
                let color = |k: &str| match t.get_str(k) {
                    Value::Nil => Ok(None),
                    v => Color::parse(&v.show()).map(Some),
                };
                CellStyle {
                    text: Some(t.get_str("text")).filter(|v| !v.is_nil()).map(|v| v.show()),
                    color: color("color")?,
                    fill: color("fill")?,
                    bold: t.get_str("bold").truthy(),
                    bar: t.get_str("bar").num().map(|n| n as f32),
                    trend: match t.get_str("trend") {
                        Value::Table(l) => l.borrow().arr.iter().filter_map(|v| v.num()).map(|n| n as f32).collect(),
                        Value::Nil => vec![],
                        v => v.show().split([' ', ';', ',', '|']).filter_map(|n| n.trim().parse().ok()).collect(),
                    },
                    align: match &*t.get_str("align").show() { "left" => Some(0), "center" => Some(1), "right" => Some(2), _ => None },
                    cols: t.get_str("cols").num().map_or(0, |n| n.clamp(0.0, 1000.0) as u32),
                    rows: t.get_str("rows").num().map_or(0, |n| n.clamp(0.0, 1000.0) as u32),
                }
            }
            v => CellStyle { text: Some(v.show()), ..CellStyle::default() },
        })
    }
}

fn setup(l: &mut Lua<Host>) {
    l.set_budget(BUDGET);
    // Tables are turned into columns when first used.
    let find = l.native(|l, a| {
        let Some(name) = a.get(1).and_then(Value::text) else { return Ok(Value::Nil.into()) };
        if name == "payload" && *l.host.payload != Json::Null {
            let ask = l.native(|l, a| {
                if let Some(k) = a.get(1).filter(|k| matches!(k, Value::Str(_))).and_then(Value::text) {
                    if l.host.missed.len() < 50 && !l.host.missed.contains(&k) {
                        l.host.missed.push(k);
                    }
                }
                Ok(Value::Nil.into())
            });
            let meta = l.table();
            meta.borrow_mut().set_str("__index", ask);
            let j = l.host.payload.clone();
            let v = sent(l, &j, &meta);
            if let Value::Table(own) = &a[0] {
                own.borrow_mut().set_str("payload", v.clone());
            }
            return Ok(v.into());
        }
        let Some(t) = l.host.tables.iter().find(|t| *t.name == *name).cloned() else { return Ok(Value::Nil.into()) };
        if !t.error.is_empty() {
            return Err(format!("the table {name} has an error").into());
        }
        let d = Data { filters: l.host.filters.clone(), ..Data::default() };
        let out = l.table();
        let rows = d.rows(&t, "");
        for (name, col) in t.cols.iter().zip(&t.columns) {
            let v = l.table();
            v.borrow_mut().arr = match col {
                Column::Num(_) => rows.iter().map(|r| col.num(*r as usize).map_or(Value::from(""), Value::from)).collect(),
                Column::Text { words, codes } => {
                    // Rows with the same word share it.
                    let words: Vec<Value> = words.iter().map(|w| Value::from(&**w)).collect();
                    rows.iter().map(|r| words[codes[*r as usize] as usize].clone()).collect()
                }
                Column::Mixed(v) => rows.iter().map(|r| cell(&v[*r as usize])).collect(),
            };
            out.borrow_mut().set_str(name, Value::Table(v));
        }
        // By number it gives whole rows, so ipairs and # work on it.
        let kept = l.hidden("rows");
        let meta = if let Value::Table(m) = kept { m } else {
            let m = l.table();
            let at = l.native(|l, a| {
                let (Some(Value::Table(t)), Some(i)) = (a.first(), a.get(1).and_then(|v| if matches!(v, Value::Str(_)) { None } else { v.int() })) else { return Ok(Value::Nil.into()) };
                let cells: Vec<(Value, Value)> = t.borrow().fields().filter_map(|(k, v)| if let Value::Table(c) = v { Some((k.clone(), c.borrow().get(&Value::Int(i)))) } else { None }).collect();
                if cells.iter().all(|c| c.1.is_nil()) {
                    return Ok(Value::Nil.into());
                }
                let row = l.table();
                for (k, v) in cells {
                    row.borrow_mut().set(&k, v);
                }
                Ok(Value::Table(row).into())
            });
            let len = l.native(|_, a| {
                let Some(Value::Table(t)) = a.first() else { return Ok(Value::Int(0).into()) };
                let n = t.borrow().fields().map(|(_, v)| if let Value::Table(c) = v { c.borrow().len() } else { 0 }).max().unwrap_or(0);
                Ok(Value::Int(n as i64).into())
            });
            m.borrow_mut().set_str("__index", at);
            m.borrow_mut().set_str("__len", len);
            l.keep("rows", Value::Table(m.clone()));
            m
        };
        out.borrow_mut().meta = Some(meta);
        // A computed table without rows can't say which columns it would have.
        if t.cols.is_empty() && t.error.is_empty() {
            // Only names are columns. Rows are asked for by number, and there are none.
            let any = l.native(|l, a| Ok(if matches!(a.get(1), Some(Value::Str(_))) { Value::Table(l.table()) } else { Value::Nil }.into()));
            let m = l.table();
            m.borrow_mut().set_str("__index", any);
            out.borrow_mut().meta = Some(m);
        }
        if let Value::Table(own) = &a[0] {
            own.borrow_mut().set_str(&name, Value::Table(out.clone()));
        }
        Ok(Value::Table(out).into())
    });
    let meta = l.table();
    meta.borrow_mut().set_str("__index", find);
    l.globals.borrow_mut().meta = Some(meta.clone());
    let data = l.table();
    data.borrow_mut().meta = Some(meta);
    l.globals.borrow_mut().set_str("data", Value::Table(data));

    l.set_native("sum", |_, a| Ok(Value::from(nums(a)?.iter().sum::<f64>()).into()));
    l.set_native("avg", |_, a| {
        let n = nums(a)?;
        Ok(Value::from(n.iter().sum::<f64>() / n.len() as f64).into())
    });
    l.set_native("min", |_, a| Ok(nums(a)?.into_iter().reduce(f64::min).map_or(Value::Nil, Value::from).into()));
    l.set_native("max", |_, a| Ok(nums(a)?.into_iter().reduce(f64::max).map_or(Value::Nil, Value::from).into()));
    l.set_native("count", |_, a| Ok(Value::Int(list(a)?.borrow().arr.iter().filter(|v| v.text().as_deref() != Some("")).count() as i64).into()));
    l.set_native("_show", |l, a| Ok(match a.first() {
        None | Some(Value::Nil) => Value::from(""),
        Some(Value::Num(n)) if !n.is_finite() => Value::from("–"),
        Some(v @ Value::Table(_)) => Value::from(shown(v)),
        Some(v) => v.num().filter(|_| !matches!(v, Value::Str(_))).map_or_else(|| Value::from(v.show()), |n| Value::from(l.host.lang.number(n))),
    }.into()));
    l.set_native("_esc", |l, a| Ok(match a.first() {
        None | Some(Value::Nil) => Value::from(""),
        Some(v) => {
            let s = v.num().filter(|_| !matches!(v, Value::Str(_))).map_or_else(|| if matches!(v, Value::Table(_)) { shown(v) } else { v.show() }, |n| l.host.lang.number(n));
            Value::from(lilavati_core::html::esc(&s))
        }
    }.into()));
    l.set_native("high", |l, a| { let h = a.first().and_then(Value::text).unwrap_or("".into()); let w = a.get(1).and_then(Value::num).unwrap_or(600.0); let lang = l.host.lang.clone(); Ok(Value::from(lilavati_core::art::high(&h, w as f32, Some(lang)) as f64).into()) });
    l.set_native("today", |l, _| Ok(if l.host.today == 0 { Value::Nil } else { Value::from(date::iso(l.host.today)) }.into()));
    l.set_native("days", |_, a| {
        // days(a, b) is how many days b is after a.
        let from = day(a, 0)?;
        Ok(Value::Int(if a.len() > 1 { day(a, 1)? - from } else { from }).into())
    });
    l.set_native("adddays", |_, a| Ok(Value::from(date::iso(day(a, 0)? + whole(a, 1)?)).into()));
    l.set_native("addmonths", |_, a| Ok(Value::from(date::iso(date::add_months(day(a, 0)?, whole(a, 1)?))).into()));
    l.set_native("datefmt", |l, a| {
        if blank(a) {
            return Ok(Value::from("–").into());
        }
        let f = a.get(1).and_then(Value::text).unwrap_or("long".into());
        Ok(Value::from(l.host.lang.date(day(a, 0)?, &f)).into())
    });
    l.set_native("money", |l, a| {
        if blank(a) {
            return Ok(Value::from("–").into());
        }
        let v = a.first().and_then(Value::num).ok_or("money needs a number")?;
        let currency = a.get(1).and_then(Value::text).unwrap_or("EUR".into());
        let places = a.get(2).and_then(Value::int).map(|d| d.clamp(0, 12) as usize);
        Ok(Value::from(l.host.lang.money(v, &currency, places)).into())
    });
    // A share as people write it: percent(0.38) is 38%, and 38 % where a space stands before the sign.
    l.set_native("percent", |l, a| {
        let Some(v) = (!blank(a)).then(|| a.first().and_then(Value::num).ok_or("percent needs a share, such as 0.38")).transpose()?.filter(|v| v.is_finite()) else { return Ok(Value::from("–").into()) };
        let places = a.get(1).and_then(Value::int).unwrap_or(0).clamp(0, 9) as usize;
        let far = ["de", "fr", "es", "lt", "sv", "nb", "da", "fi", "cs", "sk", "ru"].contains(&l.host.lang.code.split('-').next().unwrap_or(""));
        Ok(Value::from(format!("{}{}%", l.host.lang.fixed(v * 100.0, places, true), if far { "\u{a0}" } else { "" })).into())
    });
    l.set_native("_before", |l, a| {
        let t = |i: usize| a.get(i).map_or(String::new(), |v: &Value| v.show().to_string());
        Ok(Value::Bool(l.host.lang.order(&t(0), &t(1)).is_lt()).into())
    });
    // tr{ en = "Total", lt = "Iš viso" }, or tr("total") from a table `words`.
    l.set_native("tr", |l, a| {
        let lang = l.host.lang.clone();
        let code = &*lang.code;
        let base = code.split('-').next().unwrap_or(code);
        let (found, what) = match a.first() {
            Some(Value::Table(t)) => {
                let t = t.borrow();
                let get = |k: &str| Some(t.get_str(k)).filter(|v| !matches!(v, Value::Nil));
                let any = || built_in().iter().find_map(|l| Some((get(&l.code)?, l.code.clone())));
                match get(code).or_else(|| get(base)) {
                    Some(v) => (Some(v), None),
                    None => match any() {
                        Some((v, c)) => (Some(v.clone()), Some(format!("{} ({c})", v.show()))),
                        None => (None, Some("tr{ } without a language".into())),
                    },
                }
            }
            Some(key) => {
                let key = key.show().to_string();
                let words = l.host.tables.iter().find(|t| &*t.name == "words").ok_or("tr(\"key\") looks in a data table named words, with the keys first and a column for each language")?;
                let row = (0..words.len).find(|r| words.cell(*r, 0).to_string() == key);
                let get = |c: &str| Some(words.cell(row?, words.col(c)?).to_string()).filter(|s| !s.is_empty());
                match get(code).or_else(|| get(base)) {
                    Some(v) => (Some(Value::from(v)), None),
                    None => (Some(Value::from(get("en").or_else(|| (1..words.cols.len()).find_map(|c| get(&words.cols[c]))).unwrap_or(key.clone()))), Some(key)),
                }
            }
            None => return Err("tr needs words".into()),
        };
        if let Some(w) = what {
            let w = format!("{code}: {w}");
            if l.host.untranslated.len() < 50 && !l.host.untranslated.contains(&w) {
                l.host.untranslated.push(w);
            }
        }
        Ok(found.unwrap_or(Value::Nil).into())
    });
    l.set_native("fmt", |l, a| {
        if blank(a) {
            return Ok(Value::from("–").into());
        }
        let v = a.first().and_then(Value::num).ok_or("fmt needs a number")?;
        let Some(d) = a.get(1).and_then(Value::int) else { return Ok(Value::from(l.host.lang.number(v)).into()) };
        let d = d.clamp(0, 12) as usize;
        let o = l.host.lang.fixed(v, d, v.abs() >= 9999.995);
        Ok(Value::from(o).into())
    });
    // Which form goes with a number, by the rule of the language of the moment.
    l.set_native("_form", |l, a| {
        let rule = l.host.lang.plural.clone();
        let key = format!("rule {rule}");
        let f = match l.hidden(&key) {
            Value::Nil => {
                let f = l.load(&format!("local n = ... return {rule}")).map_err(|_| "the plural rule of this language is not valid Lua")?;
                l.keep(&key, f.clone());
                f
            }
            f => f,
        };
        l.call(&f, a.get(..1).unwrap_or(&[])).map(|v| v.into_iter().next().unwrap_or(Value::Nil).into())
    });
    l.set_native("_word", |l, a| {
        let key = a.first().map_or(String::new(), |v| v.show().to_string());
        Ok(Value::Bool(l.host.tables.iter().find(|t| &*t.name == "words").is_some_and(|w| (0..w.len).any(|r| w.cell(r, 0).to_string() == key))).into())
    });
    // plural(n, "diena", "dienos", "dienų") picks the form that n takes.
    // tr("shops", { n = 5 }) does the same with forms from words{ }, and fills in {n}.
    let _ = l.run(
        "function plural(n, ...) n = math.abs(tonumber(n) or error('plural needs a number and its words', 2)) local w = {...} return w[math.min(_form(n) or #w, #w)] end
         local find = tr
         function tr(k, v)
           local s
           if type(k) ~= 'table' and type(v) == 'table' and tonumber(v.n) and _word(k .. '#1') then
             for i = _form(math.abs(tonumber(v.n))) or 1, 1, -1 do if _word(k .. '#' .. i) then s = find(k .. '#' .. i) break end end
           end
           s = s or find(k)
           if type(v) == 'table' and type(s) == 'string' then s = s:gsub('{([%w_]+)}', function(x) local y = v[x] if y == nil then return nil end return type(y) == 'number' and fmt(y) or tostring(y) end) end
           return s
         end",
    );
    let _ = l.run(
        "local before = _before
         function unique(t) local seen, out = {}, {} for _, v in ipairs(t) do if not seen[v] then seen[v] = true out[#out+1] = v end end return out end
         function groupby(keys, vals) local out = {} for i, k in ipairs(keys) do out[k] = (out[k] or 0) + (vals and tonumber(vals[i]) or (vals and 0 or 1)) end return out end
         function min_date(t) local m for _, d in ipairs(t) do if d ~= '' and (not m or days(d) < days(m)) then m = d end end return m end
         function max_date(t) local m for _, d in ipairs(t) do if d ~= '' and (not m or days(d) > days(m)) then m = d end end return m end
         function sortby(t, key, desc) local out = {} for i, r in ipairs(t or {}) do local v if type(key) == 'function' then v = key(r) else v = r[key] end out[i] = {v, r, i} end
           table.sort(out, function(a, b) local x, y = a[1], b[1] if x == y then return a[3] < b[3] end if type(x) ~= type(y) then x, y = tostring(x), tostring(y) end if type(x) == 'string' then if desc then return before(y, x) end return before(x, y) end if desc then return x > y end return x < y end) for i = 1, #out do out[i] = out[i][2] end return out end
         local function ranked(t, n, key, up)
           if type(n) ~= 'number' then error('say how many, such as top(list, 3, \"score\")', 3) end
           local list, out = {}, {}
           for _, r in ipairs(t or {}) do
             local v if type(r) == 'table' then v = tonumber(r[key]) else v = tonumber(r) end
             if v and v == v then list[#list+1] = {v, r} end
           end
           table.sort(list, function(a, b) if up then return a[1] < b[1] end return a[1] > b[1] end)
           for i = 1, math.min(math.floor(n), #list) do out[i] = list[i][2] end
           return out
         end
         function top(t, n, key) if key then return ranked(t, n, key, false) end
           local out = {} for i = 1, math.min(n, #(t or {})) do out[i] = t[i] end return out end
         function bottom(t, n, key) return ranked(t, n, key or 'score', true) end
         local function alike(a, b)
           if a == b or type(a) ~= 'table' or type(b) ~= 'table' then return a == b end
           for k, v in pairs(a) do if not alike(v, b[k]) then return false end end
           for k in pairs(b) do if a[k] == nil then return false end end
           return true
         end
         function without(t, ...) local skip, out = {}, {}
           for _, o in ipairs({...}) do for _, r in ipairs(o) do skip[#skip+1] = r end end
           for _, r in ipairs(t or {}) do
             local gone = false
             for i, s in ipairs(skip) do if alike(r, s) then gone = true table.remove(skip, i) break end end
             if not gone then out[#out+1] = r end
           end return out end
         function fill(text, row) return (tostring(text or ''):gsub('{([%w_%.]+)}', function(path)
           local v = row for k in path:gmatch('[^%.]+') do if type(v) ~= 'table' then v = nil break end v = v[k] end
           if v == nil then return '' end return _show(v) end)) end
         function statement(list, row, key)
           local score = tonumber(row[key or 'score'])
           for _, s in ipairs(list or {}) do
             local ok = true
             for k, want in pairs(s) do
               if want ~= '' and k ~= 'text' then
                 if k == 'from' then ok = ok and score ~= nil and score >= tonumber(want)
                 elseif k == 'to' then ok = ok and score ~= nil and score <= tonumber(want)
                 else ok = ok and tostring(row[k]) == tostring(want) end
               end
             end
             if ok then return fill(s.text, row) end
           end
           return ''
         end
         function where(t, f) local out = {} for _, r in ipairs(t or {}) do if f(r) then out[#out+1] = r end end return out end
         local function get(r, k) if type(k) == 'function' then return k(r) end return r[k] end
         function map(t, f) local out = {} for _, r in ipairs(t or {}) do out[#out+1] = get(r, f) end return out end
         function grouped(t, f)
           local out, at = {}, {}
           for _, r in ipairs(t or {}) do
             local k = get(r, f) if k == nil then k = '' end
             if not at[k] then at[k] = { name = k, items = {} } out[#out+1] = at[k] end
             local i = at[k].items i[#i+1] = r
           end
           return out
         end
         function pivot(t, row, col, val)
           local out, at, heads = {}, {}, unique(t[col] or error('no column ' .. tostring(col)))
           for i, k in ipairs(t[row] or error('no column ' .. tostring(row))) do
             local r = at[k]
             if not r then r = {[row] = k} for _, h in ipairs(heads) do r[tostring(h)] = 0 end r.total = 0 at[k] = r out[#out+1] = r end
             local h, v = tostring(t[col][i]), tonumber(t[val][i]) or 0
             r[h] = r[h] + v r.total = r.total + v
           end return out end
         function rows(t) if t == nil or rawlen(t) > 0 then return t or {} end local out = {} for c, vals in pairs(t) do for i, v in ipairs(vals) do local r = out[i] if not r then r = {} out[i] = r end r[c] = v end end return out end",
    )
    .map_err(|e| debug_assert!(false, "{e}"));
    l.set_native("rect", |l, a| {
        let g = Get::new(a)?;
        let p = Prim::Rect { x: g.num("x", 0.0)?, y: g.num("y", 0.0)?, w: g.num("w", 0.0)?.max(0.0), h: g.num("h", 0.0)?.max(0.0), r: g.num("r", 0.0)?, ink: g.ink(true)? };
        push(l, &g, p)
    });
    // mix("#ffffff", setting.color, 0.3) is 30 % of the way from one to the other.
    l.set_native("mix", |_, a| {
        let c = |i: usize| lilavati_core::model::Color::parse(&a.get(i).and_then(Value::text).ok_or("mix needs two colors and a number")?);
        let (x, y, t) = (c(0)?.0, c(1)?.0, a.get(2).and_then(Value::num).unwrap_or(0.5).clamp(0.0, 1.0));
        let part = |s: u32| ((x >> s & 255) as f64 * (1.0 - t) + (y >> s & 255) as f64 * t).round() as u32;
        Ok(Value::from(lilavati_core::model::Color([24, 16, 8, 0].iter().fold(0, |v, s| v << 8 | part(*s))).css()).into())
    });
    l.set_native("qr", |l, a| {
        let g = Get::new(a)?;
        let s = g.0.borrow().get_str("text").text().ok_or("qr needs text")?;
        let ink = lilavati_core::model::Color::parse(&g.0.borrow().get_str("fill").text().unwrap_or("#000000".into()))?;
        let m = lilavati_core::art::qr(&s, g.num("x", 0.0)?, g.num("y", 0.0)?, g.num("w", 120.0)?.max(1.0), ink).ok_or("that is too long for a QR code")?;
        l.host.marks.extend(m);
        Ok(Vals::Zero)
    });
    l.set_native("ellipse", |l, a| {
        let g = Get::new(a)?;
        let p = Prim::Ellipse { x: g.num("x", 0.0)?, y: g.num("y", 0.0)?, w: g.num("w", 0.0)?.max(0.0), h: g.num("h", 0.0)?.max(0.0), ink: g.ink(true)? };
        push(l, &g, p)
    });
    l.set_native("path", |l, a| {
        let g = Get::new(a)?;
        let Value::Table(t) = g.0.borrow().get_str("points") else { return Err("path needs points = {{x, y}, ...}".into()) };
        let pts: Vec<[f32; 2]> = t
            .borrow()
            .arr
            .iter()
            .map(|p| match p {
                Value::Table(p) => match &p.borrow().arr[..] {
                    [x, y] => Ok([number_of(x)?, number_of(y)?]),
                    _ => Err("each point must be {x, y}".into()),
                },
                _ => Err("each point must be {x, y}".into()),
            })
            .collect::<Result<_>>()?;
        if pts.len() < 2 {
            return Ok(Vals::Zero);
        }
        let closed = g.0.borrow().get_str("closed").truthy();
        let p = Prim::Path { pts: pts.into(), closed, ink: g.ink(closed)? };
        push(l, &g, p)
    });
    l.set_native("text", |l, a| {
        let g = Get::new(a)?;
        let t = g.0.borrow();
        let s = t.get_str("text");
        let s = s.num().filter(|_| s.text().is_none()).map_or_else(|| s.show(), |n| l.host.lang.number(n));
        let pick = |k: &str, of: &[&str]| -> Result<u8> {
            match t.get_str(k) {
                Value::Nil => Ok(0),
                v => of.iter().position(|o| *o == v.show()).map(|i| i as u8).ok_or_else(|| format!("{k} must be one of {}", of.join(", ")).into()),
            }
        };
        let face = Face { font: match t.get_str("font") { Value::Nil => 0, v => lilavati_core::fonts::number(&v.show()).map_err(|e| e)? }, bold: t.get_str("bold").truthy(), italic: t.get_str("italic").truthy() };
        let align = pick("align", &["left", "center", "right"])?;
        let color = g.color("fill")?.unwrap_or(Color(0x1919_19ff));
        let (mut s, mut size) = (s.replace('\n', " "), g.num("size", 14.0)?.clamp(1.0, 2000.0));
        // With a width, long words get a little smaller and then end in "…".
        let room = g.num("w", 0.0)?;
        if room > 0.0 {
            size *= (room / face.width(&s, size).max(1.0)).clamp(0.8, 1.0);
            s = lilavati_core::font::fit(&s, face, size, room + 0.5);
        }
        let p = Prim::Text { x: g.num("x", 0.0)?, y: g.num("y", 0.0)?, s: s.into(), size, face, color, align };
        drop(t);
        push(l, &g, p)
    });
}

/// The payload as scripts see it. Empty text counts as nothing, like a field
/// that isn't there, so `if payload.note then` does what it says.
fn sent(l: &mut Lua<Host>, j: &Json, meta: &TableRef) -> Value {
    let t = match j {
        Json::Arr(a) => {
            let t = l.table();
            for (i, v) in a.iter().enumerate() {
                let v = if let Json::Str(s) = v { Value::from(&**s) } else { sent(l, v, meta) };
                t.borrow_mut().set(&Value::Int(i as i64 + 1), v);
            }
            t
        }
        Json::Obj(o) => {
            let t = l.table();
            for (k, v) in o {
                let v = sent(l, v, meta);
                t.borrow_mut().set(&Value::from(&**k), v);
            }
            t
        }
        Json::Null => return Value::Nil,
        Json::Bool(b) => return Value::Bool(*b),
        Json::Num(n) => return Value::from(*n),
        Json::Str(s) => return if s.is_empty() { Value::Nil } else { Value::from(&**s) },
    };
    t.borrow_mut().meta = Some(meta.clone());
    Value::Table(t)
}
/// A list of words reads as words. Anything else shows its shape.
fn shown(v: &Value) -> String {
    match crate::to_json(v, 0) {
        Ok(Json::Arr(a)) if a.iter().all(|v| !matches!(v, Json::Arr(_) | Json::Obj(_))) => a.iter().map(|v| Cell::from_json(v).to_string()).collect::<Vec<_>>().join(", "),
        Ok(Json::Obj(o)) if o.is_empty() => String::new(),
        Ok(j) => j.to_string(),
        Err(_) => v.show(),
    }
}

/// Nothing to write: an empty cell, a missing row, or an average of nothing.
fn blank(a: &[Value]) -> bool {
    match a.first() {
        Some(Value::Nil) | None => true,
        Some(Value::Str(_)) => a[0].text().is_some_and(|s| s.trim().is_empty()),
        Some(v) => v.num().is_some_and(|n| !n.is_finite()),
    }
}

/// A date argument: text such as 2026-12-24, or a day number.
fn day(a: &[Value], i: usize) -> Result<i64> {
    match a.get(i) {
        Some(Value::Str(_)) => {
            let s = a[i].text().unwrap();
            date::parse(&s).ok_or_else(|| format!("\"{s}\" is not a date. Write it as 2026-12-24").into())
        }
        Some(v) if v.int().is_some_and(|n| n.abs() < 4_000_000) => Ok(v.int().unwrap()),
        _ => Err("expected a date, such as 2026-12-24".into()),
    }
}
fn whole(a: &[Value], i: usize) -> Result<i64> {
    a.get(i).and_then(Value::int).filter(|n| n.abs() < 100_000).ok_or_else(|| "expected a whole number".into())
}
fn list(a: &[Value]) -> Result<TableRef> {
    match a.first() {
        Some(Value::Table(t)) => Ok(t.clone()),
        Some(Value::Nil) | None => Err("this column doesn't exist".into()),
        _ => Err("expected a column, such as sales.amount".into()),
    }
}
fn nums(a: &[Value]) -> Result<Vec<f64>> {
    // sum(sales, "amount") as well as sum(sales.amount).
    if let (Some(Value::Table(t)), Some(Value::Str(_))) = (a.first(), a.get(1)) {
        if let c @ Value::Table(_) = t.borrow().get(&a[1]) {
            return nums(&[c]);
        }
        let t = t.borrow();
        if t.arr.is_empty() && t.fields().next().is_some() {
            return Err(format!("there is no column {}", a[1].show()).into());
        }
        return Ok(t.arr.iter().filter_map(|r| if let Value::Table(r) = r { r.borrow().get(&a[1]).num() } else { None }).collect());
    }
    Ok(list(a)?.borrow().arr.iter().filter(|v| v.text().is_none()).filter_map(Value::num).collect())
}
fn number_of(v: &Value) -> Result<f32> {
    match v.num() {
        Some(n) if n.abs() < 1e7 => Ok(n as f32),
        _ => Err(format!("expected a number, not {}", v.show()).into()),
    }
}

struct Get(TableRef);
impl Get {
    fn new(a: &[Value]) -> Result<Get> {
        match a.first() {
            Some(Value::Table(t)) => Ok(Get(t.clone())),
            _ => Err("drawing functions take a table, such as rect{x=0, y=0, w=10, h=10}".into()),
        }
    }
    fn num(&self, k: &str, or: f32) -> Result<f32> {
        match self.0.borrow().get_str(k) {
            Value::Nil => Ok(or),
            v => number_of(&v).map_err(|e| format!("{k}: {e}").into()),
        }
    }
    fn color(&self, k: &str) -> Result<Option<Color>> {
        match self.0.borrow().get_str(k) {
            Value::Nil => Ok(None),
            v => Ok(Some(Color::parse(&v.show())?)),
        }
    }
    fn ink(&self, filled: bool) -> Result<Ink> {
        let stroke = self.color("stroke")?;
        // With no colors given, still draw something visible.
        let fill = self.color("fill")?.unwrap_or(if filled && stroke.is_none() { Color(0x257d_e0ff) } else { Color(0) });
        let stroke = stroke.unwrap_or(if filled { Color(0) } else { Color(0x1919_19ff) });
        Ok(Ink { fill, stroke, width: self.num("stroke_w", 1.0)?.max(0.0), dash: 0.0 })
    }
}

fn push(l: &mut Lua<Host>, g: &Get, prim: Prim) -> Result<Vals> {
    if l.host.marks.len() >= 20_000 {
        return Err("the widget draws too many shapes".into());
    }
    let tip = match g.0.borrow().get_str("tip") {
        Value::Nil => None,
        v => {
            let area = match &prim {
                Prim::Rect { x, y, w, h, .. } | Prim::Ellipse { x, y, w, h, .. } | Prim::Image { x, y, w, h, .. } => Rect::new([*x, *y], [x + w, y + h]),
                Prim::Path { pts, .. } | Prim::Shade { pts, .. } => pts.iter().fold(Rect::EMPTY, |r, p| r.union(&Rect::new(*p, *p))),
                Prim::Text { x, y, size, .. } | Prim::Turned { at: [x, y], size, .. } => Rect::new([*x, y - size], [x + size, *y]),
            };
            Some(Rc::new(Tip { text: v.show().into(), pick: None, link: "".into(), area }))
        }
    };
    l.host.marks.push(Mark { prim, tip });
    Ok(Vals::Zero)
}
