//! MCP server for Lilavati documents, over stdin and stdout.
//!
//!     lilavati-mcp [folder]
//!
//! Files are only read and written inside the folder (default: where it starts).
use lilavati_core::editor::Editor;
use lilavati_core::json::Json;
use lilavati_mcp::{call, handle, tool, tools};
use std::io::{BufRead, Write};
use std::path::{Component, Path, PathBuf};

const HELP: &str = "Builds reports and dashboards. Start with list. Add data first, then charts, tables and text that use it. Use run_lua for layouts with many elements. Finish with save (.lua) and export_pdf.";

struct Server {
    ed: Editor,
    root: PathBuf,
}

impl Server {
    fn tools() -> Vec<Json> {
        let file = r#""file":{"type":"string","description":"path inside the working folder"}"#;
        let mut t = vec![
            tool("open", "Open a Lilavati document (.lua or packed .lila), replacing the current one.", file, r#""file""#),
            tool("save", "Save the document. .lua is readable and suits git; .lila is much smaller for large data.", file, r#""file""#),
            tool("export_pdf", "Write the document to a .pdf file. Long tables continue on extra pages.", file, r#""file""#),
            tool("export_html", "Write the document as a plain web page (.html) with a wide and a phone layout. It needs no scripts, but filters and inputs are fixed at their current values.", file, r#""file""#),
            tool("load_csv", "Load a CSV file from the working folder as a data table.", &format!(r#"{file},"name":{{"type":"string"}}"#), r#""file","name""#),
        ];
        t.extend(tools());
        t
    }

    /// A path inside the folder, following links to make sure it stays there.
    fn path(&self, a: &Json, ext: &[&str]) -> Result<PathBuf, String> {
        let f = a.get("file").and_then(Json::str).ok_or("file is missing")?;
        let p = Path::new(f);
        if !p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) || p.extension().is_none_or(|e| !ext.iter().any(|x| e == *x)) {
            return Err(format!("file must be a .{} path inside the working folder", ext.join(" or .")));
        }
        let full = self.root.join(p);
        // For a new file, check the folder it goes in.
        let real = if full.symlink_metadata().is_ok() { full.canonicalize() } else { full.parent().unwrap_or(&self.root).canonicalize() };
        match real {
            Ok(r) if r.starts_with(&self.root) => Ok(full),
            Ok(_) => Err("that path leads outside the working folder".into()),
            Err(e) => Err(format!("{f}: {e}")),
        }
    }

    fn call(&mut self, name: &str, a: &Json) -> Result<String, String> {
        let io = |e: std::io::Error| e.to_string();
        match name {
            "open" => {
                let b = std::fs::read(self.path(a, &["lua", "lila"])?).map_err(io)?;
                if lilavati_core::pack::is_packed(&b) {
                    self.ed.unpack(&b)?;
                } else {
                    lilavati_script::load(&mut self.ed, &String::from_utf8(b).map_err(|_| "the file isn't text")?)?;
                }
                Ok(self.ed.exec("list", &Json::obj())?.to_string())
            }
            "save" => {
                let p = self.path(a, &["lua", "lila"])?;
                let b = if p.extension().is_some_and(|e| e == "lila") { self.ed.pack() } else { lilavati_script::save(&self.ed).into_bytes() };
                std::fs::write(p, b).map_err(io)?;
                Ok("saved".into())
            }
            "export_pdf" => {
                let pdf = self.ed.pdf();
                std::fs::write(self.path(a, &["pdf"])?, &pdf.bytes).map_err(io)?;
                let mut s = format!("wrote {} page(s)", pdf.pages);
                if !pdf.missing.is_empty() {
                    s += &format!("; the built-in fonts lack these characters: {}", pdf.missing.iter().collect::<String>());
                }
                Ok(s)
            }
            "export_html" => {
                std::fs::write(self.path(a, &["html"])?, self.ed.html()).map_err(io)?;
                Ok("written".into())
            }
            "load_csv" => {
                let s = std::fs::read_to_string(self.path(a, &["csv"])?).map_err(io)?;
                let n = a.get("name").and_then(Json::str).ok_or("name is missing")?;
                Ok(self.ed.exec("data", &Json::obj().with("name", n).with("csv", s))?.to_string())
            }
            _ => call(&mut self.ed, name, a),
        }
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let root = match Path::new(&dir).canonicalize() {
        Ok(p) if p.is_dir() => p,
        _ => {
            eprintln!("lilavati-mcp: {dir} is not a folder");
            std::process::exit(1);
        }
    };
    let mut s = Server { ed: lilavati_script::editor(), root };
    s.ed.set_today(lilavati_script::today());
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(r) = handle(&line, HELP, Server::tools, |n, a| s.call(n, a)) {
            if writeln!(out, "{r}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
}
