//! MCP server for Lilavati documents, over stdin and stdout.
//!
//!     lilavati-mcp [folder]
//!
//! Files are only read and written inside the folder (default: where it starts).
use lilavati_core::json::Json;
use lilavati_script::Desk;
use lilavati_mcp::{call, handle, hint, tool, tools, Answer};
use std::io::{BufRead, Write};
use std::path::{Component, Path, PathBuf};

const HELP: &str = "Reports, dashboards and small websites, each made by one Lua script. Read help once, then open a file or write_script. Expose what others may change, such as colors and names, as settings. Look at the picture and fix what the check finds. Finish with save (.lua) and export_pdf.";

struct Server {
    desk: Desk,
    root: PathBuf,
}

impl Server {
    fn tools() -> Vec<Json> {
        let file = r#""file":{"type":"string","description":"path inside the working folder"}"#;
        let t = vec![
            tool("documents", "The documents in the working folder.", "", ""),
            tool("open", "Open a Lilavati document (.lua or packed .lila), replacing the current one.", file, r#""file""#),
            tool("save", "Save the document. .lua is readable and suits git; .lila is much smaller for large data.", file, r#""file""#),
            tool("export_pdf", "Write the document to a .pdf file. Long tables continue on extra pages.", file, r#""file""#),
            tool("export_html", "Write the document as a plain web page (.html) with a wide and a phone layout. It needs no scripts, but filters and inputs are fixed at their current values.", file, r#""file""#),
        ];
        let reads = |t: &Json| t.get("name").and_then(Json::str) == Some("documents");
        t.into_iter().map(|t| { let r = reads(&t); hint(t, r, false) }).chain(tools()).collect()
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

    fn gather(&mut self, src: &str) {
        let mut desk = std::mem::take(&mut self.desk);
        desk.gather(src, |n| {
            let file = if n.ends_with(".lua") { n.to_string() } else { format!("{n}.lua") };
            std::fs::read_to_string(self.path(&Json::obj().with("file", file), &["lua"])?).map_err(|_| format!("there is no document \"{n}\" in the folder"))
        });
        self.desk = desk;
    }
    /// Documents in the folder and the folders in it.
    fn documents(&self) -> Vec<String> {
        let (mut out, mut todo) = (vec![], vec![self.root.clone()]);
        while let Some(d) = todo.pop().filter(|_| out.len() < 200) {
            let mut here: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).collect();
            here.sort();
            for p in here {
                if p.is_dir() && !p.is_symlink() && !p.ends_with("node_modules") && !p.ends_with("target") {
                    todo.push(p);
                } else if p.extension().is_some_and(|e| e == "lua" || e == "lila") {
                    out.push(p.strip_prefix(&self.root).unwrap_or(&p).to_string_lossy().into_owned());
                }
            }
        }
        out
    }
    fn call(&mut self, name: &str, a: &Json) -> Result<Answer, String> {
        self.act(name, a).unwrap_or_else(|| call(&mut self.desk, name, a))
    }
    /// The tools that have to do with files. None for the others.
    fn act(&mut self, name: &str, a: &Json) -> Option<Result<Answer, String>> {
        // Old reports are many and large, so they are read from where they are.
        if let ("port", Some(f)) = (name, a.get("folder").and_then(Json::str)) {
            let p = Path::new(f);
            if !p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) { return Some(Err("folder must be inside the working folder".into())); }
            let files = || -> Result<Vec<(String, Vec<u8>)>, String> {
                let mut v: Vec<PathBuf> = std::fs::read_dir(self.root.join(p)).map_err(|e| format!("{f}: {e}"))?.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect(); v.sort();
                v.into_iter().map(|p| std::fs::read(&p).map(|b| (p.file_name().unwrap_or_default().to_string_lossy().to_string(), b)).map_err(|e| e.to_string())).collect()
            };
            let check = a.get("do").and_then(Json::str) == Some("check");
            return Some(files().and_then(|l| self.desk.move_over(&l, a.get("rules"), a.get("name").and_then(Json::str).unwrap_or("Report"), check)).map(Into::into));
        }
        if !matches!(name, "documents" | "open" | "save" | "export_pdf" | "export_html") {
            // A new script may use the components of another file.
            if let Some(s) = a.get("script").and_then(Json::str) {
                self.gather(s);
            }
            for e in a.get("edits").and_then(Json::arr).unwrap_or(&[]) {
                self.gather(e.get("new").and_then(Json::str).unwrap_or(""));
            }
            return None;
        }
        Some(self.file(name, a).map(Into::into))
    }
    fn file(&mut self, name: &str, a: &Json) -> Result<String, String> {
        let io = |e: std::io::Error| e.to_string();
        match name {
            "documents" => {
                let d = self.documents();
                Ok(if d.is_empty() { "None yet. Write one with write_script, then save it.".into() } else { d.join("\n") })
            }
            "open" => {
                let p = self.path(a, &["lua", "lila"])?;
                let b = std::fs::read(p).map_err(|_| { let d = self.documents(); format!("there is no such file. {}", if d.is_empty() { "The folder has no documents yet".into() } else { format!("There are: {}", d.join(", ")) }) })?;
                if lilavati_core::pack::is_packed(&b) {
                    self.desk.unpack(&b)?;
                } else {
                    let src = String::from_utf8(b).map_err(|_| "the file isn't text")?;
                    self.gather(&src);
                    self.desk.resume(&src);
                }
                self.desk.tool("look", a)
            }
            "save" => {
                let p = self.path(a, &["lua", "lila"])?;
                let b = if p.extension().is_some_and(|e| e == "lila") { self.desk.ed.pack() } else { self.desk.text().into_bytes() };
                std::fs::write(p, b).map_err(io)?;
                Ok("saved".into())
            }
            "export_pdf" => {
                let pdf = self.desk.ed.pdf();
                std::fs::write(self.path(a, &["pdf"])?, &pdf.bytes).map_err(io)?;
                let mut s = format!("wrote {} page{}, {} KB", pdf.pages, if pdf.pages == 1 { "" } else { "s" }, pdf.bytes.len().div_ceil(1024));
                if !pdf.missing.is_empty() {
                    s += &format!("; the built-in fonts lack these characters: {}", pdf.missing.iter().collect::<String>());
                }
                Ok(s)
            }
            "export_html" => {
                std::fs::write(self.path(a, &["html"])?, self.desk.ed.html()).map_err(io)?;
                Ok("written".into())
            }
            _ => Err(format!("there is no tool {name}")),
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
    let mut s = Server { desk: Desk::default(), root };
    s.desk.ed.set_today(lilavati_script::today());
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
