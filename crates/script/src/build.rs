//! Runs a document script: Lua that says what is in the document, from top to
//! bottom, and which settings others may change. `prelude.lua` has the words.
use crate::hook::Live;
use lilavati_core::art;
use lilavati_core::data::{Cell, Data, Table};
use lilavati_core::editor::Editor;
use lilavati_core::json::Json;
use lilavati_core::model::Kind;
use lilavati_lua::Value;
use std::collections::HashMap;
use std::rc::Rc;

// One chunk, since the second part uses what the first keeps to itself.
const PRELUDE: &str = concat!(include_str!("prelude.lua"), "\n", include_str!("insights.lua"));
const STEPS: u64 = 60_000_000;

pub struct Built {
    /// The document, laid out.
    pub ed: Editor,
    /// Which line made each element.
    pub lines: Vec<(u32, u32)>,
    /// It reads inputs or filters, and wants to run again when they change.
    pub asked: bool,
    /// Inputs and the values that the script wants them to start with.
    pub starts: Vec<(Rc<str>, Cell)>,
    /// Components it can use: name, line, options.
    pub parts: Json,
}
pub struct Mistake {
    /// 0 when no line can be named.
    pub line: u32,
    pub what: String,
}
fn mistake(e: String, at: u32) -> Mistake {
    // Mistakes in the use of our own words are told where they were used.
    if let Some((_, m)) = e.split_once('\u{1}') {
        return Mistake { line: at, what: m.into() };
    }
    if e.contains("stack overflow") {
        return Mistake { line: at, what: "this never ends: a function or a component makes itself again and again".into() };
    }
    let n = e.strip_prefix("line ").and_then(|r| r.split_once(": ")).and_then(|(n, m)| Some((n.parse().ok()?, m.to_string())));
    n.map_or(Mistake { line: 0, what: e.clone() }, |(line, what)| Mistake { line, what })
}

fn fill(to: &str, s: &str) -> Result<Option<String>, String> {
    let html = matches!(to, "html" | "web");
    if !(html || matches!(to, "text" | "heading" | "note" | "kpi" | "footer" | "header" | "title")) || !(s.contains("{{") || s.contains("{%")) {
        return Ok(None);
    }
    let code = lilavati_core::rich::template(s, html)?;
    Ok(Some(code.replacen("(function() ", "(function() _asked() ", 1)))
}

/// A mistake inside a shared document: its lines aren't the lines of this one.
fn inside(name: &str, e: String) -> lilavati_lua::Error {
    format!("\u{1}in {name}, {}", e.trim_start_matches('\u{1}')).into()
}

/// Like `build`, and once more if inputs start with other values than the ones
/// they had. `begun` remembers those, so that a reader's choice stays.
pub fn begin(src: &str, data: &mut Data, begun: &mut Vec<(Rc<str>, Cell)>) -> Result<Built, Mistake> {
    let mut b = build(src, data)?;
    let new: Vec<_> = b.starts.iter().filter(|s| !begun.contains(s)).cloned().collect();
    if new.is_empty() {
        b.starts.clear();
        return Ok(b);
    }
    for (n, v) in &new {
        for list in [&mut data.inputs, &mut *begun] {
            list.retain(|(k, _)| k != n);
            list.push((n.clone(), v.clone()));
        }
    }
    if b.asked {
        b = build(src, data)?;
    }
    b.starts = new;
    Ok(b)
}

/// `data` brings the day, the payload, inputs and filters of the moment, and
/// tables from outside, which take the place of the script's own by that name.
pub fn build(src: &str, data: &Data) -> Result<Built, Mistake> {
    let mut live = Live::default();
    let outside = data.tables.clone();
    let given = Data { tables: data.tables.clone(), payload: data.payload.clone(), filters: data.filters.clone(), inputs: data.inputs.clone(), today: data.today, lang: data.lang.clone(), reader: data.reader.clone(), library: data.library.clone(), languages: data.languages.clone(), ..Data::default() };
    let s = live.state(&given);
    let l = &mut s.lua;
    l.set_native("_line", |l, _| Ok(Value::Int(l.at as i64).into()));
    l.set_native("_json", |_, a| Ok(Value::from(crate::to_json(a.first().unwrap_or(&Value::Nil), 0)?.to_string()).into()));
    l.set_native("_asked", |l, _| {
        l.host.asked = true;
        Ok(Value::Nil.into())
    });
    // From here on, helpers write in the language of the document.
    l.set_native("_language", |l, a| {
        let of = |i: usize| a.get(i).map_or(Ok(Json::Null), |v| crate::to_json(v, 0));
        let (lang, own) = (of(0)?, of(1)?);
        let mut d = Data { payload: l.host.payload.clone(), inputs: l.host.inputs.clone(), reader: l.host.reader.clone(), ..Data::default() };
        if lang.str().is_some_and(|s| s.contains("input.")) {
            l.host.asked = true;
        }
        d.lang = lang.str().unwrap_or("").into();
        let mut known = lilavati_core::lang::built_in().to_vec();
        for o in own.arr().unwrap_or(&[]) {
            let n = Rc::new(lilavati_core::lang::Lang::new(o, &known)?);
            known.insert(1, n.clone());
            d.languages = d.languages.iter().cloned().chain([n]).collect();
        }
        l.host.lang = d.lang();
        Ok(Value::from(&*l.host.lang.code).into())
    });
    let base = l.globals.clone();
    l.keep("base", Value::Table(base));
    l.set_native("_define", |l, a| {
        if let (Value::Table(b), Some(n), Some(f)) = (l.hidden("base"), a.first().and_then(Value::text), a.get(1)) {
            b.borrow_mut().set_str(&n, f.clone());
        }
        Ok(Value::Nil.into())
    });
    l.set_native("_langname", |_, a| {
        let c = a.first().map_or(String::new(), |v| v.show().to_string());
        Ok(lilavati_core::lang::find(&[], &c).map_or(Value::from(&*c), |l| Value::from(&*l.name)).into())
    });
    // The parts of another document. What goes wrong in there is told with its name.
    l.set_native("_run", |l, a| {
        let name = a.first().map_or(String::new(), |v| v.show().to_string());
        let src = match l.host.library.iter().find(|d| *d.0 == *name) {
            Some((_, Ok(s))) => s.clone(),
            Some((_, Err(e))) => return Err(format!("\u{1}{e}").into()),
            None => return Err(format!("\u{1}\"{name}\" isn't here yet").into()),
        };
        let f = l.load(&src).map_err(|e| inside(&name, e.to_string()))?;
        l.call(&f, &[]).map_err(|e| inside(&name, e.to_string()))?;
        Ok(Value::Nil.into())
    });
    l.set_native("_within", |l, a| {
        let name = a.first().map_or(String::new(), |v| v.show().to_string());
        let r = l.call(&a[1].clone(), &a[2..].to_vec()).map_err(|e| inside(&name, e.to_string()))?;
        Ok(r.into_iter().next().unwrap_or(Value::Nil).into())
    });
    l.set_native("_payload", |l, a| {
        let none = *l.host.payload == Json::Null;
        if none {
            let j = crate::to_json(a.first().unwrap_or(&Value::Nil), 0)?;
            l.host.payload = Rc::new(lilavati_core::data::tidy(&j, 0)?);
        }
        l.lenient = true;
        Ok(Value::Bool(none).into())
    });
    // Rows are there for the rest of the script at once. Gives what is wrong.
    l.set_native("_table", |l, a| {
        let j = crate::to_json(a.first().unwrap_or(&Value::Nil), 0)?;
        let name = j.get("name").and_then(Json::str).unwrap_or("").to_string();
        if l.host.given.contains(&name) {
            return Ok(Value::Nil.into());
        }
        let t = match (j.get("csv").and_then(Json::str), j.get("lua").and_then(Json::str), j.get("rows")) {
            (Some(c), _, _) => Table::from_csv(&name, c),
            (_, Some(code), _) => (|| {
                let f = l.load(code).map_err(|e| e.to_string())?;
                let v = l.call(&f, &[]).map_err(|e| e.to_string())?;
                let j = crate::to_json(v.first().unwrap_or(&Value::Nil), 0)?;
                Table::from_json(&name, j.get("cols"), j.get("rows").unwrap_or(&j))
            })(),
            (_, _, Some(r)) => Table::from_json(&name, j.get("cols"), r),
            _ => Ok(Table::from_columns(&name, vec![], vec![])),
        };
        Ok(match t {
            Ok(t) => {
                let mut all: Vec<Rc<Table>> = l.host.tables.iter().filter(|o| *o.name != *name).cloned().collect();
                all.push(Rc::new(t));
                l.host.tables = all.into();
                Value::Nil
            }
            Err(e) => Value::from(e),
        }.into())
    });
    l.set_budget(STEPS);
    l.run(PRELUDE).map_err(|e| Mistake { line: 0, what: format!("prelude: {e}") })?;
    l.at = 0;
    // {{ }} and {% %} in texts and HTML see everything the script does.
    s.lua.fill = Some(fill);
    let v = s.run(src, false, &[], STEPS).map_err(|e| mistake(e, s.lua.at))?;
    let finish = s.base.borrow().get_str("_finish");
    s.lua.set_budget(STEPS);
    let out = s.lua.call(&finish, &[v]).map_err(|e| mistake(e.to_string(), 0))?;
    let mut j = crate::to_json(out.first().unwrap_or(&Value::Nil), 0).map_err(|what| Mistake { line: 0, what })?;
    let asked = s.lua.host.asked;
    let mut lines = vec![];
    let mut starts = vec![];
    let mut pull = |k: &str| if let Json::Obj(o) = &mut j { o.iter().position(|(n, _)| n == k).map(|i| o.remove(i).1) } else { None };
    let parts = pull("parts").unwrap_or(Json::Arr(vec![]));
    let heads: Option<Rc<[(u32, u8)]>> = pull("heads").as_ref().and_then(Json::arr).map(|a| a.iter().filter_map(|h| Some((h.arr()?.first()?.num()? as u32, h.arr()?.get(1)?.num()? as u8))).collect());
    let gaps: Vec<String> = pull("gaps").as_ref().and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::str).map(String::from).collect();
    if let Json::Obj(o) = &mut j {
        if let Some(i) = o.iter().position(|(k, _)| k == "starts") {
            for s in o.remove(i).1.arr().unwrap_or(&[]) {
                if let Some([n, v]) = s.arr() {
                    starts.push((n.str().unwrap_or("").into(), Cell::from_json(v)));
                }
            }
        }
    }
    let tree = if let Json::Obj(o) = &mut j {
        let t = o.iter().position(|(k, _)| k == "tree").map(|i| o.remove(i).1);
        if t.is_some() {
            for n in o.iter_mut().filter(|(k, _)| k == "nodes").filter_map(|(_, v)| if let Json::Arr(a) = v { Some(a) } else { None }).flatten() {
                if let Json::Obj(n) = n {
                    if let (Some(Json::Num(id)), Some(i)) = (n.iter().find(|(k, _)| k == "id").map(|(_, v)| v.clone()), n.iter().position(|(k, _)| k == "at")) {
                        if let Json::Num(l) = n.remove(i).1 {
                            lines.push((id as u32, l as u32));
                        }
                    }
                }
            }
        }
        t
    } else {
        None
    };
    let mut ed = crate::editor();
    ed.doc.data.lang = data.lang.clone();
    ed.doc.data.tall = data.tall.clone();
    ed.doc.data.reader = data.reader.clone();
    ed.doc.data.library = data.library.clone();
    ed.gaps = gaps;
    ed.set_today(data.today);
    let load = |ed: &mut Editor, j: &Json| -> Result<(), Mistake> {
        let wrong = |what| Mistake { line: 0, what };
        ed.load(j).map_err(wrong)?;
        for t in outside.iter() {
            if ed.doc.data.table(&t.name).is_none() {
                ed.exec("data", &Json::obj().with("name", &*t.name).with("cols", vec![Json::from("a")]).with("rows", Json::Arr(vec![]))).map_err(wrong)?;
            }
            ed.reload(&t.name, (**t).clone()).map_err(wrong)?;
        }
        Ok(())
    };
    load(&mut ed, &j)?;
    if let Some(t) = tree {
        // Heights are known once everything has been drawn.
        let mut place = Place { ed: &mut ed, at: HashMap::new() };
        let (count, tall) = place.pages(&t);
        let at = place.at;
        if let Json::Obj(o) = &mut j {
            for (k, v) in o.iter_mut() {
                match (&**k, v) {
                    ("nodes", Json::Arr(a)) => for n in a {
                        if let (Some(id), Json::Obj(o)) = (n.get("id").and_then(Json::num), &mut *n) {
                            if let Some((y, h)) = at.get(&(id as u32)) {
                                o.retain(|(k, _)| k != "y" && k != "h");
                                o.push(("y".into(), Json::from(*y)));
                                o.push(("h".into(), Json::from(*h)));
                            }
                        }
                    },
                    ("page", Json::Obj(p)) => {
                        p.retain(|(k, _)| k != "count" && (k != "h" || tall.is_none()));
                        p.push(("count".into(), Json::from(count)));
                        if let Some(h) = tall {
                            p.push(("h".into(), Json::from(h)));
                        }
                    }
                    _ => {}
                }
            }
        }
        load(&mut ed, &j)?;
        // With things placed freely, only their places tell what belongs together.
        if t.get("free").is_none() {
            ed.doc.groups = Some(Rc::new(lilavati_core::reflow::Groups::read(&t)));
        }
    }
    ed.doc.heads = heads;
    Ok(Built { ed, lines, asked, starts, parts })
}

struct Place<'a> {
    ed: &'a mut Editor,
    /// Where each element goes: y and height.
    at: HashMap<u32, (f32, f32)>,
}
fn num(j: &Json, k: &str) -> Option<f32> {
    j.get(k).and_then(Json::num).map(|v| v as f32)
}
fn items(j: &Json) -> &[Json] {
    j.get("items").and_then(Json::arr).unwrap_or(&[])
}

impl Place<'_> {
    fn natural(&self, id: u32, asked: Option<f32>) -> f32 {
        let Some(n) = self.ed.doc.node(id) else { return 0.0 };
        match (&n.kind, asked) {
            (Kind::Text(_), _) => n.h,
            (_, Some(h)) => h,
            (Kind::Table(t), _) => art::table_height(t, &self.ed.doc.data, 0),
            (Kind::Chart(_), _) => 260.0,
            (Kind::Image { asset }, _) => self.ed.doc.assets.get(*asset as usize).and_then(|a| lilavati_core::image::size(&lilavati_core::image::base64(a.split_once(",")?.1))).map_or(200.0, |(w, h)| n.w * h as f32 / w.max(1) as f32),
            (Kind::Html(_), _) => n.h,
            (Kind::Video { .. }, _) => n.w * 9.0 / 16.0,
            _ => n.h,
        }
    }
    /// Put something at `y` and say how tall it is.
    fn put(&mut self, t: &Json, y: f32) -> f32 {
        let id = num(t, "n").unwrap_or(0.0) as u32;
        match t.get("k").and_then(Json::str) {
            Some("space") => num(t, "h").unwrap_or(0.0),
            Some("column") => self.stack(t, y),
            Some("card") => {
                let pad = num(t, "pad").unwrap_or(0.0);
                let h = (self.stack(t, y + pad) + 2.0 * pad).max(num(t, "h").unwrap_or(0.0));
                self.at.insert(id, (y, h));
                h
            }
            Some("row") => {
                let hs: Vec<f32> = items(t).iter().map(|i| self.put(i, y)).collect();
                let tall = hs.iter().copied().fold(0.0, f32::max);
                let align = t.get("align").and_then(Json::str).unwrap_or("top");
                for (i, h) in items(t).iter().zip(hs) {
                    if i.get("k").and_then(Json::str) == Some("card") {
                        // Cards side by side end on one line.
                        self.at.insert(num(i, "n").unwrap_or(0.0) as u32, (y, tall));
                    } else if align != "top" {
                        self.put(i, y + (tall - h) * if align == "bottom" { 1.0 } else { 0.5 });
                    }
                }
                tall
            }
            Some("node") => {
                let h = self.natural(id, num(t, "h"));
                self.at.insert(id, (y, h));
                h
            }
            _ => 0.0,
        }
    }
    fn stack(&mut self, t: &Json, y: f32) -> f32 {
        let gap = num(t, "gap").unwrap_or(0.0);
        let mut at = y;
        for (i, c) in items(t).iter().enumerate() {
            if i > 0 {
                at += gap + num(c, "before").unwrap_or(0.0);
            }
            at += self.put(c, at);
        }
        at - y
    }
    /// Fill pages from top to bottom. Gives their number, and the height of a
    /// page that is as tall as its content.
    fn pages(&mut self, t: &Json) -> (u32, Option<f32>) {
        let page = self.ed.doc.page;
        let (gap, margin) = (num(t, "gap").unwrap_or(0.0), num(t, "margin").unwrap_or(0.0));
        let paged = page.flow == lilavati_core::model::Flowing::Pages;
        let is = |c: &Json, k: &str| c.get("k").and_then(Json::str) == Some(k);
        let (mut n, mut y, mut tall) = (0, margin, 0.0f32);
        let list = items(t);
        for (i, c) in list.iter().enumerate() {
            if is(c, "break") {
                tall = tall.max(y);
                (n, y) = (n + 1, margin);
                continue;
            }
            if y > margin {
                y += gap + num(c, "before").unwrap_or(0.0);
            }
            let mut h = self.put(c, 0.0);
            // A heading goes along with what it is about.
            let mut with = 0.0;
            if c.get("stay").and_then(Json::bool) == Some(true) {
                // A short note under the heading belongs to it.
                for next in list[i + 1..].iter().take(3).take_while(|n| !is(n, "break")) {
                    let h = self.put(next, 0.0);
                    with += gap + h.min(page.h * 0.5);
                    let note = is(next, "node") && h < 50.0 && self.ed.doc.node(num(next, "n").unwrap_or(0.0) as u32).is_some_and(|n| matches!(n.kind, Kind::Text(_)));
                    if !note {
                        break;
                    }
                }
            }
            let end = page.h - margin;
            let table = is(c, "node") && self.ed.doc.node(num(c, "n").unwrap_or(0.0) as u32).is_some_and(|n| matches!(n.kind, Kind::Table(_)));
            if paged && y > margin && y + h + with > end {
                if table && end - y > 160.0 {
                    // Its other rows go on by themselves on the next page.
                    h = end - y;
                } else {
                    (n, y) = (n + 1, margin);
                }
            }
            let top = page.rect(n).y0;
            self.put(c, top + y);
            if table && h > end - y && paged {
                h = end - y;
            }
            if let (true, Some(id)) = (is(c, "node"), num(c, "n")) {
                self.at.insert(id as u32, (top + y, h));
            }
            y += h;
        }
        let tall = tall.max(y) + margin;
        (n + 1, (!paged && page.flow == lilavati_core::model::Flowing::Taller).then_some(tall.max(page.h * 0.4)))
    }
}
