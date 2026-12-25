//! Jupyter notebooks (nbformat 3 and 4): cells of Markdown, code, and what
//! came out of it, the richest form that can be drawn.
use super::markdown::{code, Writer};
use super::{lua, picture, plain, top, Beside};
use lilavati_core::json::Json;

/// Text is one string or a list of lines.
fn text(j: Option<&Json>) -> String {
    match j {
        Some(Json::Str(s)) => s.clone(),
        Some(Json::Arr(a)) => {
            let all: Vec<&str> = a.iter().filter_map(Json::str).collect();
            // Old notebooks leave out the line breaks.
            let bare = all.len() > 1 && all[..all.len() - 1].iter().all(|l| !l.ends_with('\n'));
            all.join(if bare { "\n" } else { "" })
        }
        _ => String::new(),
    }
}
/// Colors for terminals mean nothing here.
fn bare(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some((a, b)) = rest.split_once('\u{1b}') {
        out += a;
        rest = b.strip_prefix('[').map_or(b, |b| b.find(|c: char| c.is_ascii_alphabetic()).map_or("", |i| &b[i + 1..]));
    }
    out += rest;
    // Lines that were written over, as progress bars do.
    out.lines().map(|l| l.rsplit('\r').next().unwrap_or(l)).collect::<Vec<_>>().join("\n")
}
fn shown(s: &str) -> String {
    let s = bare(s);
    let lines: Vec<&str> = s.trim_end().lines().collect();
    if lines.is_empty() {
        return String::new();
    }
    let body = if lines.len() > 80 { format!("{}\n… {} lines more", lines[..60].join("\n"), lines.len() - 60) } else { lines.join("\n") };
    format!("code({}, {{ lang = \"text\", plain = true }})\n", lua(&("\n".to_string() + &body + "\n")).replacen("\n\n", "\n", 1))
}

pub fn read(stem: &str, src: &str, beside: Beside) -> Result<String, String> {
    let j = Json::parse(src).map_err(|e| format!("this notebook can't be read: {e}"))?;
    let cells = j.get("cells").and_then(Json::arr).or_else(|| j.get("worksheets").and_then(Json::arr).and_then(|w| w.first()).and_then(|w| w.get("cells")).and_then(Json::arr)).ok_or("this isn't a notebook: it has no cells")?;
    let meta = |a: &str, b: &str| j.get("metadata").and_then(|m| m.get(a)).and_then(|k| k.get(b)).and_then(Json::str).map(str::to_lowercase);
    let lang = meta("language_info", "name").or(meta("kernelspec", "language")).unwrap_or_else(|| "python".into());
    let all: String = cells.iter().filter(|c| c.get("cell_type").and_then(Json::str) == Some("markdown")).map(|c| text(c.get("source")) + "\n\n").collect();
    let mut w = Writer::new(&all, beside);
    let mut out = String::new();
    for c in cells {
        let source = text(c.get("source").or(c.get("input")));
        match c.get("cell_type").and_then(Json::str) {
            Some("markdown") => {
                if let Some(Json::Obj(a)) = c.get("attachments") {
                    for (name, kinds) in a {
                        if let Json::Obj(k) = kinds {
                            if let Some((kind, b)) = k.first() {
                                w.inside.insert(name.clone(), format!("data:{kind};base64,{}", text(Some(b)).replace(['\n', ' '], "")));
                            }
                        }
                    }
                }
                out += &w.blocks(&source);
            }
            Some("heading") => out += &w.blocks(&format!("{} {}", "#".repeat(c.get("level").and_then(Json::num).unwrap_or(1.0) as usize), source.replace('\n', " "))),
            Some("code") => {
                let has = |t: &str| c.get("metadata").and_then(|m| m.get("tags")).and_then(Json::arr).is_some_and(|a| a.iter().any(|x| x.str().is_some_and(|x| x.replace('-', "_") == t)));
                if has("remove_cell") {
                    continue;
                }
                // Magic lines say nothing to a reader.
                let body: String = source.lines().filter(|l| !l.starts_with("%matplotlib") && !l.starts_with("%load_ext") && !l.starts_with("%config")).collect::<Vec<_>>().join("\n");
                if !body.trim().is_empty() && !has("remove_input") && !has("hide_input") {
                    let l = c.get("language").and_then(Json::str).unwrap_or(&lang);
                    out += &code(body.trim_matches('\n'), l);
                }
                for o in c.get("outputs").and_then(Json::arr).unwrap_or(&[]) {
                    out += &output(o, &mut w, beside);
                }
            }
            _ => {}
        }
    }
    let title = w.first.clone().unwrap_or_else(|| stem.into());
    Ok(top(&title, "") + &out)
}

fn output(o: &Json, w: &mut Writer, beside: Beside) -> String {
    match o.get("output_type").and_then(Json::str) {
        Some("stream") => return shown(&text(o.get("text"))),
        Some("error" | "pyerr") => {
            let last = format!("{}: {}", text(o.get("ename")), text(o.get("evalue")));
            return format!("text({}, {{ color = \"#a3261d\", font = \"mono\", size = 12, md = false }})\n", lua(&plain(&bare(&last))));
        }
        _ => {}
    }
    // Older notebooks have the forms at the top, under short names.
    let form = |k: &str, old: &str| Some(text(o.get("data").and_then(|d| d.get(k)).or(o.get(old)))).filter(|s| !s.trim().is_empty());
    for (k, old, kind) in [("image/png", "png", "png"), ("image/jpeg", "jpeg", "jpeg")] {
        if let Some(b) = form(k, old) {
            let src = format!("data:image/{kind};base64,{}", b.replace(['\n', ' '], ""));
            // As wide as it was in the notebook, where that is known.
            let wide = o.get("metadata").and_then(|m| m.get(k)).and_then(|m| m.get("width")).and_then(Json::num).or_else(|| lilavati_core::image::size(&lilavati_core::image::base64(src.split_once(',')?.1)).map(|s| s.0 as f64));
            let w = wide.filter(|w| *w < 660.0 && *w > 0.0).map_or(String::new(), |w| format!(", {{ w = {w}, place = \"center\" }}"));
            return format!("image({}{w})\n", lua(&picture(&src, beside)));
        }
    }
    if let Some(s) = form("image/svg+xml", "svg") {
        return format!("html({})\n", lua(&s[s.find("<svg").unwrap_or(0)..].replace("{{", "{ {")));
    }
    if let Some(s) = form("text/latex", "latex") {
        let t = s.trim().trim_matches('$').trim();
        if !t.contains("tabular") {
            return format!("formula({})\n", lua(t));
        }
    }
    if let Some(s) = form("text/html", "html") {
        let s = super::page::still(&s);
        if !s.trim().is_empty() {
            let look = if s.contains("dataframe") { "<style>.dataframe { font-size: 12px; font-family: sans-serif } .dataframe th, .dataframe td { padding: 4px 9px; text-align: right; border: 0; border-bottom: 1px solid #e3e6eb } .dataframe thead th { border-bottom: 1px solid #8d94a0 }</style>\n" } else { "" };
            return format!("html({})\n", lua(&(look.to_string() + &super::page::pictures(&s.replace("{{", "&#123;{").replace("{%", "&#123;%"), beside).replace(" border=\"1\"", ""))));
        }
    }
    if let Some(s) = form("text/markdown", "markdown") {
        return w.blocks(&s);
    }
    form("text/plain", "text").map_or(String::new(), |s| shown(&s))
}
