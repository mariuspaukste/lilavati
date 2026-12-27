//! The Model Context Protocol, without saying how messages travel or where
//! files are kept: the command line server and the one in the cloud add that.
use lilavati_core::json::Json;
use lilavati_core::picture::{sheet, View};
use lilavati_script::Desk;

pub fn tool(name: &str, help: &str, props: &str, need: &str) -> Json {
    let schema = format!(r#"{{"type":"object","properties":{{{props}}},"required":[{need}]}}"#);
    Json::obj().with("name", name).with("description", help).with("inputSchema", Json::parse(&schema).unwrap())
}

/// What a tool gives back: words, and sometimes a picture.
pub struct Answer {
    pub text: String,
    pub png: Option<Vec<u8>>,
}
impl From<String> for Answer {
    fn from(text: String) -> Answer {
        Answer { text, png: None }
    }
}

/// Hints for programs that ask before a tool changes something.
pub fn hint(t: Json, reads: bool, destroys: bool) -> Json {
    // "write_script" is shown as "Write script".
    let name = t.get("name").and_then(Json::str).unwrap_or("-").to_string();
    t.with("title", name[..1].to_uppercase() + &name[1..].replace('_', " ")).with("annotations", Json::obj().with("readOnlyHint", reads).with("destructiveHint", destroys).with("openWorldHint", false))
}

/// Do what a tool does to the document that is open.
pub fn call(desk: &mut Desk, name: &str, a: &Json) -> Result<Answer, String> {
    if name == "styles" { return styles(desk, a); }
    if name != "picture" {
        return desk.tool(name, a).map(Into::into);
    }
    if let Some(m) = desk.mistake.as_ref().map(lilavati_script::said) {
        return Err(format!("The script stops, so there is nothing new to see. {m}"));
    }
    if a.get("view").and_then(Json::str) == Some("all") {
        // All pages at once shows whether they go together.
        const MOST: u32 = 12;
        let p = desk.ed.doc.page;
        let from = a.get("page").and_then(Json::num).map_or(0, |n| n.max(1.0) as u32 - 1).min(p.count.max(1) - 1);
        let wide = if p.w > p.h { 460.0 } else { 340.0 };
        let mut tiles = vec![];
        for i in from..p.count.min(from + MOST) { tiles.push((format!("Page {}", i + 1), desk.ed.tile(View::Page, i, wide, 0.0, 700.0).0)); }
        let n = tiles.len() as u32;
        return Ok(Answer { text: format!("Pages {} to {} of {}.{}", from + 1, from + n, p.count, if from + n < p.count { format!(" Go on with page = {}.", from + n + 1) } else { String::new() }), png: Some(sheet(&tiles, if p.w > p.h { 2 } else { 4 })) });
    }
    let view = match a.get("view").and_then(Json::str).unwrap_or("page") {
        "page" => View::Page,
        "phone" => View::Phone,
        "pdf" | "paper" => View::Paper,
        v => return Err(format!("view is page, all, phone or pdf, not {v}")),
    };
    let num = |k: &str| a.get(k).and_then(|v| v.num().or_else(|| v.str()?.parse().ok()));
    let wide = desk.ed.doc.page.w;
    // Large enough to read, small enough to look at in one go.
    let width = if view == View::Phone { 560.0 } else { wide.clamp(700.0, 1100.0) };
    let s = desk.ed.shot(view, (num("page").unwrap_or(1.0).max(1.0) - 1.0) as u32, width, num("top").unwrap_or(0.0) as f32, 1500.0);
    let asked = num("page").unwrap_or(1.0) as u32;
    let mut text = if asked > s.pages { format!("There is no page {asked}. This is the last one, {}. ", s.pages) } else if s.pages > 1 { format!("Page {} of {}. ", (num("page").unwrap_or(1.0).max(1.0) as u32).min(s.pages), s.pages) } else { String::new() };
    if s.to < s.tall - 1.0 || s.from > 0.0 {
        text += &format!("From {:.0} to {:.0} of {:.0} px. ", s.from, s.to, s.tall);
        if s.to < s.tall - 1.0 {
            text += &format!("Go on with top = {:.0}. ", s.to);
        }
    }
    if s.web {
        text += "Web content is drawn simply here. A browser shows its styles and scripts in full.";
    }
    Ok(Answer { text: if text.is_empty() { "All of it.".into() } else { text.trim_end().into() }, png: Some(s.png) })
}

/// The document in other styles beside each other, or in one of them from now on.
fn styles(desk: &mut Desk, a: &Json) -> Result<Answer, String> {
    if let Some(s) = a.get("style").and_then(Json::str).filter(|s| !s.is_empty()) {
        let script = lilavati_script::restyle(&desk.text(), s)?;
        return desk.tool("write_script", &Json::obj().with("script", script)).map(Into::into);
    }
    if !desk.scripted() { return Err("this document has no script, so it has no styles".into()); }
    let only: Vec<&str> = a.get("only").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::str).collect();
    if let Some(s) = only.iter().find(|s| !lilavati_script::styles().iter().any(|x| x.0 == **s)) { lilavati_script::restyle("", s)?; }
    let page = a.get("page").and_then(Json::num).map_or(0, |n| n.max(1.0) as u32 - 1);
    let (mut tiles, mut text) = (vec![], String::from("The same page in each style:"));
    let src = desk.text();
    for (name, about) in lilavati_script::styles().iter().filter(|s| only.is_empty() || only.contains(&s.0)) {
        let mut d = desk.aside(&lilavati_script::restyle(&src, name)?)?;
        let p = d.ed.doc.page;
        let wide = if !only.is_empty() && only.len() < 4 { 520.0 } else { 340.0 };
        let (t, .., pages, _) = d.ed.tile(View::Page, page, wide, 0.0, (wide * p.h / p.w).min(wide * 1.45));
        tiles.push((name.to_string(), t));
        text += &format!("\n- {name}: {about}. {pages} page{}", if pages == 1 { "" } else { "s" });
    }
    desk.ed.doc.page.begin();
    let n = tiles.len();
    Ok(Answer { text: text + "\nTake one with style.", png: Some(sheet(&tiles, if n > 4 { 5 } else { n })) })
}

/// The tools for the document that is open.
pub fn tools() -> Vec<Json> {
    let mut t = lilavati_script::desk_tools();
    let see = r#""view":{"enum":["page","all","phone","pdf"],"description":"page is the default. all shows up to 12 pages side by side"},"page":{"type":"integer","description":"from 1"},"top":{"type":"integer","description":"where to begin on a tall page, in pixels"}"#;
    t.push(tool("picture", "See the page as a picture, the way a reader does. Look at it after you made or changed something, also with view = phone: it shows what the check can't tell, such as balance, empty space and colors.", see, ""));
    t.push(tool("styles", "How the whole report looks, by one name: letters, headings, cards, tables, paper and chart colors. Without style: a picture of this document in all styles side by side, and what each is for. Use it when a new report is done, or when the person wants another look: name two or three that suit it, and let them choose. They see the same choice with show, view = styles. With style: takes that one. The words, the data and a brand color stay as they are.", r#""style":{"type":"string","description":"the one to take"},"only":{"type":"array","items":{"type":"string"},"description":"compare only these, larger"},"page":{"type":"integer","description":"which page to show, from 1"}"#, ""));
    for c in &mut t {
        // MCP spells this key differently from the Claude API.
        if let Json::Obj(o) = c {
            for (k, _) in o.iter_mut().filter(|(k, _)| k == "input_schema") {
                *k = "inputSchema".into();
            }
        }
    }
    t.into_iter().map(|t| {
        let name = t.get("name").and_then(Json::str).unwrap_or("").to_string();
        hint(t, matches!(&*name, "help" | "read_script" | "look" | "check" | "picture" ), name == "write_script" || name == "import")
    }).collect()
}
/// Answer one message, or a list of them. Notifications get no answer.
pub fn handle(line: &str, instructions: &str, tools: impl Fn() -> Vec<Json>, mut call: impl FnMut(&str, &Json) -> Result<Answer, String>) -> Option<Json> {
    answer(line, instructions, &tools, &mut call)
}
type Call<'a> = &'a mut dyn FnMut(&str, &Json) -> Result<Answer, String>;
fn answer(line: &str, instructions: &str, tools: &dyn Fn() -> Vec<Json>, call: Call) -> Option<Json> {
    let reply = |id: Json| Json::obj().with("jsonrpc", "2.0").with("id", id);
    let error = |id, code: f64, m: String| reply(id).with("error", Json::obj().with("code", code).with("message", m));
    let m = match Json::parse(line) {
        Ok(m) => m,
        Err(e) => return Some(error(Json::Null, -32700.0, e)),
    };
    if let Some(all) = m.arr().filter(|a| !a.is_empty()) {
        let out: Vec<Json> = all.iter().filter_map(|m| answer(&m.to_string(), instructions, tools, call)).collect();
        return if out.is_empty() { None } else { Some(Json::Arr(out)) };
    }
    let id = m.get("id").cloned();
    let known = matches!(id, Some(Json::Str(_) | Json::Num(_)));
    let method = match m.get("method").and_then(Json::str) {
        Some(method) if known => method,
        // Notifications, and answers to what we never ask.
        Some(_) if id.is_none() => return None,
        None if m.get("result").or(m.get("error")).is_some() => return None,
        _ => return Some(error(id.filter(|_| known).unwrap_or_default(), -32600.0, "this is no request of JSON-RPC 2.0".into())),
    };
    let id = id.unwrap_or_default();
    let none = Json::obj();
    let p = m.get("params").unwrap_or(&none);
    let result = match method {
        "initialize" => {
            const KNOWN: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
            let v = p.get("protocolVersion").and_then(Json::str).filter(|v| KNOWN.contains(v)).unwrap_or(KNOWN[0]);
            Json::obj()
                .with("protocolVersion", v)
                .with("capabilities", Json::obj().with("tools", Json::obj()))
                .with("serverInfo", Json::obj().with("name", "lilavati").with("version", env!("CARGO_PKG_VERSION")))
                .with("instructions", instructions)
        }
        "ping" => Json::obj(),
        "tools/list" => Json::obj().with("tools", tools()),
        "tools/call" => {
            let Some(n) = p.get("name").and_then(Json::str) else { return Some(error(id, -32602.0, "name is missing".into())) };
            if !tools().iter().any(|t| t.get("name").and_then(Json::str) == Some(n)) {
                return Some(error(id, -32602.0, format!("there is no tool {n}")));
            }
            let r = call(n, p.get("arguments").filter(|a| matches!(a, Json::Obj(_))).unwrap_or(&none));
            let bad = r.is_err();
            let a = r.unwrap_or_else(Into::into);
            let mut content = vec![];
            if let Some(p) = a.png {
                content.push(Json::obj().with("type", "image").with("data", lilavati_core::image::to_base64(&p)).with("mimeType", "image/png"));
            }
            content.push(Json::obj().with("type", "text").with("text", a.text));
            Json::obj().with("content", content).with("isError", bad)
        }
        _ => return Some(error(id, -32601.0, format!("unknown method {method}"))),
    };
    Some(reply(id).with("result", result))
}
