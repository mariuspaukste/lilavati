//! Runs a document script: Lua that says what is in the document, from top to
//! bottom, and which settings others may change. `prelude.lua` has the words.
use crate::hook::Live;
use crate::place::arranged;
use lilavati_core::data::{Cell, Data, Table};
use lilavati_core::editor::Editor;
use lilavati_core::json::Json;
use lilavati_lua::Value;
use std::rc::Rc;

// One chunk, since the second part uses what the first keeps to itself.
const PRELUDE: &str = concat!(include_str!("prelude.lua"), "\n", include_str!("styles.lua"), "\n", include_str!("insights.lua"), "\n", include_str!("paper.lua"));
const STEPS: u64 = 60_000_000;

pub struct Built {
    /// The document, laid out.
    pub ed: Editor,
    /// Names that are there for everybody once it has run.
    pub known: Vec<String>,
    /// Which line made each element.
    pub lines: Vec<(u32, u32)>,
    /// It reads inputs or filters, and wants to run again when they change.
    pub asked: bool,
    /// Inputs and the values that the script wants them to start with.
    pub starts: Vec<(Rc<str>, Cell)>,
    /// Components it can use: name, line, options.
    pub parts: Json,
    /// Elements that people put in: which stands where, and what they saved for later.
    pub placed: Json,
    /// Tables of texts: name, line, csv, and the document they are from.
    pub texts: Json,
    /// Which of them were said: [name, row].
    pub told: Json,
}
pub struct Mistake {
    /// 0 when no line can be named.
    pub line: u32,
    pub what: String,
}
/// The words of the guide that can be called.
pub(crate) fn words() -> &'static [String] {
    static ALL: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut live = Live::default();
        let Ok(s) = ready(&mut live, &Data::default()) else { return vec![] };
        let b = s.base.borrow();
        b.fields().filter_map(|(k, _)| k.text()).chain(["payload", "input", "filter", "reader", "prop"].map(String::from)).collect()
    })
}
/// The word that somebody meant who called one that isn't there.
fn meant(wrong: &str) -> Option<&'static str> {
    let all: Vec<&'static str> = include_str!("guide.md").lines().filter_map(|l| l.strip_prefix("## ")).map(|l| l.split([' ', '{']).next().unwrap_or("")).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_lowercase() || c == '_')).collect();
    meant_among(wrong, &mut all.into_iter())
}
/// The same among any words.
pub(crate) fn meant_among<'a>(wrong: &str, among: &mut dyn Iterator<Item = &'a str>) -> Option<&'a str> {
    let all: Vec<&str> = among.collect();
    let far = |a: &str, b: &str| {
        let b: Vec<char> = b.chars().collect();
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, x) in a.chars().enumerate() {
            let mut last = std::mem::replace(&mut row[0], i + 1);
            for (j, y) in b.iter().enumerate() {
                let new = (last + (x != *y) as usize).min(row[j] + 1).min(row[j + 1] + 1);
                last = std::mem::replace(&mut row[j + 1], new);
            }
        }
        // Two letters that changed places are one slip.
        let letters = |s: &mut dyn Iterator<Item = char>| { let mut v: Vec<char> = s.collect(); v.sort(); v };
        if row[b.len()] == 2 && letters(&mut a.chars()) == letters(&mut b.iter().copied()) { 1 } else { row[b.len()] }
    };
    let w = wrong.to_lowercase();
    let words = || all.iter().copied();
    let begun = |a: &str, b: &str| a.len() > 2 && b.starts_with(a);
    let longer = words().filter(|n| begun(&w, n)).min_by_key(|n| n.len());
    longer.or_else(|| words().map(|n| (far(&w, n), n)).filter(|(d, n)| *d <= 1 + (n.len() > 4) as usize && *d < n.len().min(w.len())).min().map(|n| n.1)).or_else(|| words().filter(|n| begun(n, &w)).max_by_key(|n| n.len()))
}
fn mistake(e: String, at: u32) -> Mistake {
    // Mistakes in the use of our own words are told where they were used.
    if let Some((_, m)) = e.split_once('\u{1}') {
        return Mistake { line: at, what: m.into() };
    }
    if e.contains("stack overflow") {
        return Mistake { line: at, what: "this never ends: a function or a component makes itself again and again".into() };
    }
    let e = match e.split_once("attempt to call '").and_then(|(a, r)| Some((a, r.strip_suffix("', which is nil")?))) {
        Some((a, w)) => format!("{a}there is no word {w}.{}", meant(w).map_or(String::new(), |m| format!(" Did you mean {m}?"))),
        None => e,
    };
    let n = e.strip_prefix("line ").and_then(|r| r.split_once(": ")).and_then(|(n, m)| Some((n.parse().ok()?, m.to_string())));
    n.map_or(Mistake { line: 0, what: e.clone() }, |(line, what)| Mistake { line, what })
}

pub(crate) fn fill(to: &str, s: &str) -> Result<Option<String>, String> {
    let html = matches!(to, "html" | "web" | "svg");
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

/// A state with all words of a script in it, before the script itself runs.
fn ready<'a>(live: &'a mut Live, data: &Data) -> Result<&'a mut crate::hook::State, Mistake> {
    let given = Data { tables: data.tables.clone(), payload: data.payload.clone(), filters: data.filters.clone(), inputs: data.inputs.clone(), today: data.today, lang: data.lang.clone(), reader: data.reader.clone(), library: data.library.clone(), languages: data.languages.clone(), ..Data::default() };
    let s = live.state(&given);
    let l = &mut s.lua;
    l.set_native("_line", |l, _| Ok(Value::Int(l.at as i64).into()));
    l.set_native("_json", |_, a| Ok(Value::from(crate::to_json(a.first().unwrap_or(&Value::Nil), 0)?.to_string()).into()));
    // The option of a chart, for a library that tells lists from objects.
    l.set_native("_option", |_, a| {
        fn tidy(j: Json, name: &str) -> Json {
            match j {
                Json::Obj(o) if o.is_empty() && matches!(name, "data" | "links" | "nodes" | "edges" | "children" | "source" | "categories" | "indicator") => Json::Arr(vec![]),
                Json::Obj(o) => Json::Obj(o.into_iter().map(|(k, v)| { let v = tidy(v, &k); (k, v) }).collect()),
                Json::Arr(a) => Json::Arr(a.into_iter().map(|v| tidy(v, "")).collect()),
                j => j,
            }
        }
        let j = crate::to_json(a.first().unwrap_or(&Value::Nil), 0).map_err(|e| if e.starts_with("a function") { "\u{1}echarts gets values and text, but no functions. A formatter is text such as \"{b}: {c}\"; work out anything else in Lua before".to_string() } else { e })?;
        // Nothing in it may end the tag that it stands in, or look like a value to fill in.
        Ok(Value::from(tidy(j, "").to_string().replace('<', "\\u003c").replace("{{", "{\\u007b").replace("{%", "{\\u0025")).into())
    });
    l.set_native("_texts", |l, a| {
        let of = |i: usize| a.get(i).map_or(String::new(), |v| v.show().to_string());
        let bands = a.get(2).map_or(Ok(Json::Null), |v| crate::to_json(v, 0))?;
        Ok(match crate::texts::Texts::with(&of(1), &bands) {
            Ok(t) => {
                let all: Vec<Json> = t.languages().into_iter().map(Json::from).collect();
                l.host.texts.retain(|x| x.0 != of(0));
                l.host.texts.push((of(0), Rc::new(t)));
                crate::from_json(l, &Json::Arr(all))
            }
            Err(e) => Value::from(e),
        }.into())
    });
    // The rows that fit: what they say, how exactly they fit, and whether it is in the language of the moment.
    l.set_native("_say", |l, a| {
        let name = a.first().map_or(String::new(), |v| v.show().to_string());
        let Some(t) = l.host.texts.iter().find(|t| t.0 == name).map(|t| t.1.clone()) else { return Ok(Value::Nil.into()) };
        let facts = a.get(1).cloned().unwrap_or(Value::Nil);
        let (found, lost) = t.told(&l.host.lang.code, &|k| if let Value::Table(f) = &facts { let v = f.borrow().get_str(k); (!matches!(v, Value::Nil)).then(|| v.show().to_string()) } else { None });
        let (ids, code) = (t.named(), l.host.lang.code.clone());
        let all = found.into_iter().map(|(i, w)| { let (s, own) = t.text(i, &code); Json::obj().with("text", s).with("id", &*ids[i]).with("row", i).with("weight", w).with("own", own) }).collect::<Vec<_>>();
        let lost: Vec<Json> = lost.into_iter().map(|i| Json::from(&*ids[i])).collect();
        Ok(lilavati_lua::Vals::Many(vec![crate::from_json(l, &Json::Arr(all)), crate::from_json(l, &Json::Arr(lost))]))
    });
    l.set_native("_none", |l, _| Ok(Value::from(l.host.lang.words.none.clone()).into()));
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
    l.set_native("_answer", |l, a| {
        let name = a.first().map_or(String::new(), |v| v.show().to_string());
        match l.host.library.iter().find(|d| d.0.strip_prefix(crate::desk::QUERY) == Some(&*name)) {
            Some((_, Ok(s))) => Ok(Value::from(&**s).into()),
            Some((_, Err(e))) => Err(format!("\u{1}{e}").into()),
            None => Err(format!("\u{1}the answer to \"{name}\" isn't here yet").into()),
        }
    });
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
    Ok(s)
}
/// Run a script to see what a name is: how often it came by, its first values, and its fields.
pub(crate) fn look_inside(src: &str, data: &Data, path: Vec<String>) -> Json {
    fn short(v: &Value, room: usize) -> String {
        let cut = |s: String| if s.chars().count() > room { s.chars().take(room).collect::<String>() + "…" } else { s };
        match v {
            Value::Nil => "nothing".into(),
            Value::Str(_) => format!("\"{}\"", cut(v.show().replace('\n', " "))),
            Value::Table(t) => {
                let t = t.borrow();
                let named: Vec<(String, Value)> = t.fields().filter_map(|(k, v)| Some((k.text()?, v.clone()))).filter(|(k, _)| !k.starts_with('_')).collect();
                if !t.arr.is_empty() { let of = if room > 20 { short(&t.arr[0], 24) } else { String::new() }; return if t.arr.len() == 1 { format!("1 × {of}") } else { format!("{} × {of}", t.arr.len()) }.trim_end_matches(['×', ' ']).to_string(); }
                if named.is_empty() { return "{ }".into(); }
                let mut s = String::from("{ ");
                for (i, (k, v)) in named.iter().enumerate() {
                    if s.chars().count() > room || i > 5 { s += "…"; return s + " }"; }
                    if i > 0 { s += ", "; }
                    s += &format!("{k} = {}", if matches!(v, Value::Table(_)) { "{…}".into() } else { short(v, 16) });
                }
                s + " }"
            }
            Value::Func(_) | Value::Native(_) => "function".into(),
            v => cut(v.show()),
        }
    }
    let mut live = Live::default();
    let Ok(s) = ready(&mut live, data) else { return Json::Null };
    s.lua.host.seen = Some((path, 0, vec![]));
    let seen = s.lua.native(|l, a| {
        let mut v = a.first().cloned().unwrap_or(Value::Nil);
        let Some((path, n, had)) = l.host.seen.as_mut() else { return Ok(Value::Nil.into()) };
        *n += 1;
        if had.len() >= 12 { return Ok(Value::Nil.into()); }
        for k in path.clone() { v = l.index(&v, &Value::from(&*k)).unwrap_or(Value::Nil); }
        let mut j = Json::obj().with("text", short(&v, 60));
        if let Value::Table(t) = &v {
            let t = t.borrow();
            let of = |t: &lilavati_lua::Table| Json::from(t.fields().filter_map(|(k, v)| Some((k.text()?, v))).filter(|(k, _)| !k.starts_with('_')).take(80).map(|(k, v)| Json::from(vec![Json::from(k), Json::from(short(v, 24))])).collect::<Vec<_>>());
            j = j.with("fields", of(&t));
            if let Some(Value::Table(first)) = t.arr.first() { j = j.with("rows", of(&first.borrow())); }
        }
        if let Some(h) = l.host.seen.as_mut() { h.2.push(j); }
        Ok(Value::Nil.into())
    });
    s.base.borrow_mut().set_str("_seen", seen);
    // Also what came by before a mistake is worth showing.
    let _ = s.run(src, false, &[], STEPS / 4);
    let (_, n, had) = s.lua.host.seen.take().unwrap_or_default();
    if n == 0 { return Json::Null; }
    Json::obj().with("count", n as u32).with("values", had)
}

/// `data` brings the day, the payload, inputs and filters of the moment, and
/// tables from outside, which take the place of the script's own by that name.
pub fn build(src: &str, data: &Data) -> Result<Built, Mistake> {
    let mut live = Live::default();
    let outside = data.tables.clone();
    let s = ready(&mut live, data)?;
    let v = s.run(src, false, &[], STEPS).map_err(|e| mistake(e, s.lua.at))?;
    let mut known = std::mem::take(&mut s.own);
    known.extend(s.base.borrow().fields().filter_map(|(k, _)| k.text()).filter(|k| !k.starts_with('_')));
    let finish = s.base.borrow().get_str("_finish");
    s.lua.set_budget(STEPS);
    let out = s.lua.call(&finish, &[v]).map_err(|e| mistake(e.to_string(), 0))?;
    let mut j = crate::to_json(out.first().unwrap_or(&Value::Nil), 0).map_err(|what| Mistake { line: 0, what })?;
    let asked = s.lua.host.asked;
    let mut lines = vec![];
    let mut starts = vec![];
    let mut pull = |k: &str| if let Json::Obj(o) = &mut j { o.iter().position(|(n, _)| n == k).map(|i| o.remove(i).1) } else { None };
    let parts = pull("parts").unwrap_or(Json::Arr(vec![]));
    let placed = Json::obj().with("placed", pull("placed").unwrap_or(Json::Arr(vec![]))).with("saved", pull("saved").unwrap_or(Json::Arr(vec![])));
    let texts = pull("texts").unwrap_or(Json::Arr(vec![]));
    let told = pull("said").unwrap_or(Json::Arr(vec![]));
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
    ed.doc.data.charts = data.charts.clone();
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
    // Everything is measured in the font of the document.
    lilavati_core::fonts::set_like(j.get("page").and_then(|p| p.get("like")).and_then(Json::str).and_then(|l| lilavati_core::fonts::LIKES.iter().position(|x| *x == l)).unwrap_or(0) as u8);
    lilavati_core::fonts::set_kerning(j.get("page").and_then(|p| p.get("kerning")).and_then(Json::bool).unwrap_or(true));
    lilavati_core::fonts::set_base(j.get("page").and_then(|p| p.get("font")).and_then(Json::str).and_then(|n| lilavati_core::fonts::number(n).ok()).unwrap_or(0));
    load(&mut ed, &j)?;
    if let Some(t) = tree {
        // What is only for the screen takes no room on paper, and the other way.
        let differs = ed.doc.nodes().iter().any(|n| n.on != 0);
        let paper = if differs { Some(arranged(&mut ed, j.clone(), &t, true, &mut lines.clone())) } else { None };
        let j = arranged(&mut ed, j, &t, false, &mut lines);
        load(&mut ed, &j)?;
        if let Some(p) = paper {
            let mut other = crate::editor();
            other.set_today(data.today);
            other.doc.data.lang = data.lang.clone();
            other.doc.data.library = data.library.clone();
            other.doc.data.tall = data.tall.clone();
            other.doc.data.charts = data.charts.clone();
            load(&mut other, &p)?;
            ed.sheet = Some(Box::new(other.doc));
        }
        // With things placed freely, only their places tell what belongs together.
        if t.get("free").is_none() {
            ed.doc.groups = Some(Rc::new(lilavati_core::reflow::Groups::read(&t)));
        }
    }
    ed.doc.heads = heads;
    ed.doc.scripted = true;
    Ok(Built { ed, known, lines, asked, starts, parts, placed, texts, told })
}

#[cfg(test)]
mod tests {
    // spec: help.slips
    #[test]
    fn the_word_that_was_meant() {
        for (w, m) in [("date", Some("datefmt")), ("heding", Some("heading")), ("Text", Some("text")), ("tabel", Some("table")), ("newPage", Some("newpage")), ("zzz", None), ("qrcodes", None)] { assert_eq!(super::meant(w), m, "{w}"); }
    }
}
