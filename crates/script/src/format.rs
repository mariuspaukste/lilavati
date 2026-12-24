//! Documents are Lua files that return a table. Saved ones are plain data;
//! handwritten ones may use loops and functions. Loading runs the file with
//! no access to the editor, files or network.
use lilavati_core::editor::Editor;
use lilavati_core::json::Json;
use lilavati_lua::Lua;

pub fn load(ed: &mut Editor, src: &str) -> Result<(), String> {
    if let Some(j) = plain(src)? {
        ed.load(&j)?;
        ed.by_hand = false;
        return Ok(());
    }
    let mut l = Lua::new(());
    // Enough for a hundred thousand elements, and over in a few seconds if
    // someone sends a program that never ends.
    l.set_budget(40_000_000);
    let v = l.run(src).map_err(|e| e.to_string())?;
    let j = crate::to_json(v.first().ok_or("the file must return a table")?, 0)?;
    ed.load(&j)?;
    ed.by_hand = true;
    Ok(())
}

/// Any document file as plain values, also a handwritten one.
pub fn read(src: &str) -> Result<Json, String> {
    if let Some(j) = plain(src)? {
        return Ok(j);
    }
    let mut ed = crate::editor();
    load(&mut ed, src)?;
    Ok(ed.save())
}
/// Take over another state of the document as one undo step.
pub fn adopt(ed: &mut Editor, j: &Json) -> Result<(), String> {
    let mut other = crate::editor();
    other.set_today(ed.doc.data.today);
    other.load(j)?;
    ed.adopt(other);
    Ok(())
}
/// Bring in what someone else made of `base`, while this document went on as
/// well. Returns what both changed, where this document's version stays.
pub fn join(ed: &mut Editor, base: &str, theirs: &str) -> Result<Vec<String>, String> {
    let (j, clashes) = lilavati_core::merge::merge(&read(base)?, &ed.save(), &read(theirs)?);
    adopt(ed, &j)?;
    Ok(clashes)
}

/// The document as values, if the file is plain data in Lua or JSON.
fn plain(src: &str) -> Result<Option<Json>, String> {
    let s = src.trim_start_matches('\u{feff}').trim_start();
    if s.starts_with('{') {
        return Json::parse(s).map(Some);
    }
    Ok(crate::literal::read(s))
}

pub fn save(ed: &Editor) -> String {
    text(&ed.save())
}
/// The same document as JSON, for programs that don't read Lua. An element a line.
pub fn json_text(j: &Json) -> String {
    let Json::Obj(o) = j else { return j.to_string() };
    let mut s = String::from("{");
    for (i, (k, v)) in o.iter().enumerate() {
        s += if i > 0 { ",\n" } else { "\n" };
        s += &format!("{}: ", Json::from(&**k));
        match v {
            Json::Arr(a) if !a.is_empty() => {
                s += "[\n  ";
                s += &a.iter().map(Json::to_string).collect::<Vec<_>>().join(",\n  ");
                s += "\n]";
            }
            v => s += &v.to_string(),
        }
    }
    s + "\n}\n"
}
/// Any document value as a Lua file.
pub fn text(j: &Json) -> String {
    let mut o = String::from("-- Lilavati document\nreturn ");
    write(j, 0, &mut o);
    o.push('\n');
    o
}

fn ident(s: &str) -> bool {
    const WORDS: &str = " and break do else elseif end false for function goto if in local nil not or repeat return then true until while ";
    s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && s.bytes().next().is_some_and(|c| !c.is_ascii_digit())
        && !WORDS.contains(&format!(" {s} "))
}

fn string(s: &str, o: &mut String) {
    // Several lines read best as they are: code, paragraphs.
    if s.contains('\n') && !s.chars().any(|c| c.is_control() && c != '\n') {
        let mut eq = String::new();
        while s.contains(&format!("]{eq}]")) || s.ends_with(&format!("]{eq}")) {
            eq.push('=');
        }
        o.push_str(&format!("[{eq}[\n{s}]{eq}]"));
        return;
    }
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 32 || c == '\x7f' => o.push_str(&format!("\\{:03}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
}

fn write(j: &Json, level: usize, o: &mut String) {
    let pad = |o: &mut String, n: usize| (0..n).for_each(|_| o.push_str("  "));
    match j {
        Json::Null => o.push_str("nil"),
        Json::Str(s) => string(s, o),
        Json::Arr(a) => {
            // One table, row or element a line keeps diffs readable.
            let lines = matches!(a.first(), Some(Json::Arr(_) | Json::Obj(_))) && level < 5;
            o.push('{');
            for (i, v) in a.iter().enumerate() {
                if lines {
                    o.push('\n');
                    pad(o, level + 1);
                } else if i > 0 {
                    o.push(' ');
                }
                write(v, level + 1, o);
                if lines || i + 1 < a.len() {
                    o.push(',');
                }
            }
            if lines {
                o.push('\n');
                pad(o, level);
            }
            o.push('}');
        }
        Json::Obj(m) => {
            let lines = level == 0 || m.iter().any(|(k, _)| k == "rows");
            o.push('{');
            for (i, (k, v)) in m.iter().enumerate() {
                if lines {
                    o.push('\n');
                    pad(o, level + 1);
                } else {
                    o.push(' ');
                }
                if ident(k) {
                    o.push_str(k);
                } else {
                    o.push('[');
                    // "[[" would start a long string.
                    let mut q = String::new();
                    string(&k.replace('\n', " "), &mut q);
                    o.push_str(&q);
                    o.push(']');
                }
                o.push_str(" = ");
                write(v, level + 1, o);
                if lines || i + 1 < m.len() {
                    o.push(',');
                }
            }
            if lines {
                o.push('\n');
                pad(o, level);
            } else if !m.is_empty() {
                o.push(' ');
            }
            o.push('}');
        }
        other => other.write(o),
    }
}
