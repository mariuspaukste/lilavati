//! Lua for Lilavati: live expressions, custom widgets, editing scripts and
//! the document file format.
mod build;
mod desk;
mod figures;
mod format;
pub mod guide;
mod hook;
mod literal;
pub mod narrative;
mod place;
mod styles;
pub mod port;
pub mod texts;
mod tips;
pub mod trial;
mod tools;
/// Lines as far in as what they stand in.
pub fn tidy(src: &str) -> std::result::Result<String, String> { lilavati_lua::names::tidy(src) }

use lilavati_core::commands::COMMANDS;
use lilavati_core::editor::Editor;
use lilavati_core::json::Json;
use lilavati_lua::{Lua, Result, TableRef, Value, Vals};

pub use format::{adopt, join, json_text, load, read, save, text};
pub use build::{build, Built, Mistake};
pub use desk::{join as join_texts, said, Desk, shares, uses};
pub use hook::Live;
pub use styles::{restyle, styles};
pub use tools::desk_tools;

/// Today in UTC, for programs with a system clock.
#[cfg(not(target_arch = "wasm32"))]
pub fn today() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64 / 86_400)
}

/// An editor with Lua expressions switched on.
pub fn editor() -> Editor {
    Editor::new(Box::new(Live::default()))
}

pub(crate) fn to_json(v: &Value, depth: u32) -> std::result::Result<Json, String> {
    if depth > 32 {
        return Err("a table is nested too deeply, or contains itself".into());
    }
    Ok(match v {
        Value::Nil => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::Num(*i as f64),
        Value::Num(n) => Json::Num(*n),
        Value::Str(_) => Json::Str(v.text().unwrap()),
        Value::Table(t) => {
            let t = t.borrow();
            if t.fields().next().is_none() && !t.arr.is_empty() {
                Json::Arr(t.arr.iter().map(|v| to_json(v, depth + 1)).collect::<std::result::Result<_, _>>()?)
            } else {
                let mut o = vec![];
                for (i, v) in t.arr.iter().enumerate() {
                    o.push(((i + 1).to_string(), to_json(v, depth + 1)?));
                }
                for (k, v) in t.fields() {
                    o.push((k.show(), to_json(v, depth + 1)?));
                }
                Json::Obj(o)
            }
        }
        v => return Err(format!("a {} can't be stored in a document", v.type_name())),
    })
}

pub(crate) fn from_json<H>(l: &mut Lua<H>, j: &Json) -> Value {
    match j {
        Json::Null => Value::Nil,
        Json::Bool(b) => Value::Bool(*b),
        Json::Num(n) => Value::from(*n),
        Json::Str(s) => Value::from(&**s),
        Json::Arr(a) => {
            let t = l.table();
            for (i, v) in a.iter().enumerate() {
                let v = from_json(l, v);
                t.borrow_mut().set(&Value::Int(i as i64 + 1), v);
            }
            Value::Table(t)
        }
        Json::Obj(o) => {
            let t = l.table();
            for (k, v) in o {
                let v = from_json(l, v);
                t.borrow_mut().set(&Value::from(&**k), v);
            }
            Value::Table(t)
        }
    }
}

struct Host<'a>(&'a mut Editor);

fn command<'e, const I: usize>(l: &mut Lua<Host<'e>>, a: &[Value]) -> Result<Vals> {
    let name = COMMANDS[I].name;
    if name == "undo" || name == "redo" {
        return Err("a script is one undo step, so it can't undo or redo".into());
    }
    let mut args = Json::obj();
    for v in a {
        match (to_json(v, 0)?, &mut args) {
            (Json::Num(id), Json::Obj(o)) => o.push(("id".into(), Json::Num(id))),
            (Json::Obj(p), Json::Obj(o)) => o.extend(p),
            // A bare list means ids: doc.delete{1, 2}
            (list @ Json::Arr(_), Json::Obj(o)) => o.push(("ids".into(), list)),
            (Json::Null, _) => {}
            _ => return Err(format!("doc.{name} takes an id, a table of properties, or both").into()),
        }
    }
    let r = l.host.0.run(name, &args)?;
    Ok(from_json(l, &r).into())
}

macro_rules! table { ($($i:literal)*) => { [$(command::<$i>),*] } }

const PRELUDE: &str = "
for _, k in ipairs{'rect','ellipse','line','path','text','image','chart','table','custom','html','video'} do
  doc[k] = function(p) p = p or {} p.kind = k return doc.add(p) end
end
function doc.control(p) p.kind = 'input' return doc.add(p) end
";

/// Run an editing script as one undo step. An error undoes all of it.
/// Returns what the script printed, and its result if it has one.
pub fn run(ed: &mut Editor, src: &str) -> std::result::Result<String, String> {
    ed.commit();
    let (r, mut out) = {
        let mut l = Lua::new(Host(ed));
        let t: TableRef = l.table();
        let all: [_; COMMANDS.len()] = table!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21);
        for (c, f) in COMMANDS.iter().zip(all) {
            let v = l.native(f);
            t.borrow_mut().set_str(c.name, v);
        }
        l.globals.borrow_mut().set_str("doc", Value::Table(t));
        l.set_budget(100_000_000);
        let r = l.run(PRELUDE).and_then(|_| l.run(src));
        (r, std::mem::take(&mut l.output))
    };
    match r {
        Ok(v) => {
            ed.commit();
            for v in v.iter().filter(|v| !v.is_nil()) {
                out.push_str(&to_json(v, 0).map_or_else(|_| v.show(), |j| j.str().map_or_else(|| j.to_string(), String::from)));
                out.push('\n');
            }
            Ok(out)
        }
        Err(e) => {
            ed.rollback();
            Err(e.to_string())
        }
    }
}

/// Every command, plus `run_lua`, described for Claude.
pub fn tools() -> Vec<Json> {
    let mut t = lilavati_core::commands::tools();
    let schema = Json::parse(r#"{"type":"object","properties":{"code":{"type":"string"}},"required":["code"]}"#).unwrap();
    t.push(
        Json::obj()
            .with("name", "run_lua")
            .with("description", "Run a Lua script that edits the document, best for making many elements at once. Every command is doc.<name>{...}; \
doc.rect, doc.ellipse, doc.line, doc.path, doc.text, doc.image, doc.chart, doc.table, doc.custom and doc.control (inputs) add that kind and return its id. \
doc.set(id, {...}) changes one. print() and return values come back as the result. The script is one undo step, and an error undoes all of it.")
            .with("input_schema", schema),
    );
    t
}

pub fn call_tool(ed: &mut Editor, name: &str, args: &Json) -> std::result::Result<Json, String> {
    if name == "run_lua" {
        let code = args.get("code").and_then(Json::str).ok_or("run_lua needs code")?;
        return run(ed, code).map(Json::Str);
    }
    ed.exec(name, args)
}
