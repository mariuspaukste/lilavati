//! The Model Context Protocol, without saying how messages travel or where
//! files are kept: the command line server and the one in the cloud add that.
use lilavati_core::editor::Editor;
use lilavati_core::json::Json;

pub fn tool(name: &str, help: &str, props: &str, need: &str) -> Json {
    let schema = format!(r#"{{"type":"object","properties":{{{props}}},"required":[{need}]}}"#);
    Json::obj().with("name", name).with("description", help).with("inputSchema", Json::parse(&schema).unwrap())
}

/// The tools for the document that is open.
pub fn tools() -> Vec<Json> {
    let mut t = lilavati_script::tools();
    for c in &mut t {
        // MCP spells this key differently from the Claude API.
        if let Json::Obj(o) = c {
            for (k, _) in o.iter_mut().filter(|(k, _)| k == "input_schema") {
                *k = "inputSchema".into();
            }
        }
    }
    t
}
pub fn call(ed: &mut Editor, name: &str, a: &Json) -> Result<String, String> {
    match lilavati_script::call_tool(ed, name, a)? {
        Json::Null => Ok("done".into()),
        Json::Str(s) => Ok(if s.is_empty() { "done".into() } else { s }),
        j => Ok(j.to_string()),
    }
}

/// Answer one message. Notifications get no answer.
pub fn handle(line: &str, instructions: &str, tools: impl FnOnce() -> Vec<Json>, call: impl FnOnce(&str, &Json) -> Result<String, String>) -> Option<Json> {
    let reply = |id: Json| Json::obj().with("jsonrpc", "2.0").with("id", id);
    let error = |id, code: f64, m: String| reply(id).with("error", Json::obj().with("code", code).with("message", m));
    let m = match Json::parse(line) {
        Ok(m) => m,
        Err(e) => return Some(error(Json::Null, -32700.0, e)),
    };
    let method = m.get("method").and_then(Json::str)?;
    let id = m.get("id")?.clone();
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
            let r = match p.get("name").and_then(Json::str) {
                Some(n) => call(n, p.get("arguments").unwrap_or(&none)),
                None => return Some(error(id, -32602.0, "name is missing".into())),
            };
            let bad = r.is_err();
            let text = Json::obj().with("type", "text").with("text", r.unwrap_or_else(|e| e));
            Json::obj().with("content", vec![text]).with("isError", bad)
        }
        _ => return Some(error(id, -32601.0, format!("unknown method {method}"))),
    };
    Some(reply(id).with("result", result))
}
