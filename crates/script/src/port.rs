//! Turns documents of other tools into scripts: Word, Photoshop, SVG, Excel,
//! Markdown, Jupyter notebooks, LaTeX and web pages. What comes out is ordinary script,
//! meant to be read and changed.
mod markdown;
mod notebook;
mod page;
pub mod pdf;
pub mod places;
pub mod mover;
mod photoshop;
mod tex;
pub mod word;

/// Gives a file that stands beside the document, such as a picture.
pub type Beside<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

pub const KINDS: [&str; 17] = ["pdf", "svg", "docx", "docm", "psd", "psb", "xlsx", "md", "markdown", "qmd", "ipynb", "tex", "html", "htm", "csv", "tsv", "txt"];

/// The same for files that aren't text. Those that are go to `port`.
pub fn port_bytes(name: &str, bytes: &[u8], beside: Beside) -> Result<String, String> {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = file.rsplit_once('.').map_or(file, |f| f.0).replace(['_', '-'], " ");
    if bytes.starts_with(b"8BPS") {
        return photoshop::photoshop(&stem, bytes);
    }
    if bytes[..bytes.len().min(1024)].windows(4).any(|w| w == b"%PDF") {
        let s = pdf::shell(&stem, bytes)?;
        // At once in the engine, so that it looks right from the beginning.
        for f in &s.fonts { let _ = lilavati_core::fonts::add(&f.1, None); }
        return Ok(s.script);
    }
    if bytes.starts_with(b"PK") {
        let zip = lilavati_core::zip::Zip::open(bytes)?;
        if zip.names().any(|n| n.starts_with("xl/")) {
            let mut out = top(&stem, "") + &format!("heading({})\n", lua(&stem));
            for (n, csv) in word::sheets(bytes)? {
                out += &word::sheet(&n, &csv);
                if word::library(&csv).is_none() {
                    out += &format!("table{{ {} }}\n", lua(&word::called(&n)));
                }
            }
            return Ok(out);
        }
        return word::word(&stem, bytes, beside);
    }
    if bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) {
        return Err("this is an old Word or Excel file. Save it as .docx or .xlsx".into());
    }
    port(name, &String::from_utf8_lossy(bytes), beside)
}

/// The script for a document. What kind it is, its name says, or else what is in it.
pub fn port(name: &str, src: &str, beside: Beside) -> Result<String, String> {
    let src = &src.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let (stem, ext) = file.rsplit_once('.').map_or((file, String::new()), |(s, e)| (s, e.to_ascii_lowercase()));
    // One of our own scripts comes over as it is.
    if ext == "lua" { return if src.trim().is_empty() { Err("there is nothing in it".into()) } else { Ok(src.to_string()) } }
    let stem = stem.replace(['_', '-'], " ");
    let start = src.trim_start();
    let kind = match &*ext {
        "markdown" | "qmd" | "rmd" | "md" | "txt" => "md",
        "htm" | "html" | "xhtml" => "html",
        "ipynb" | "tex" | "csv" | "tsv" | "svg" => &ext,
        _ if start.starts_with("<svg") || start.starts_with("<?xml") && src.contains("<svg") => "svg",
        _ if start.starts_with('{') && src.contains("\"cells\"") || src.contains("\"worksheets\"") => "ipynb",
        _ if src.contains("\\begin{document}") || src.contains("\\documentclass") => "tex",
        _ if start.starts_with("<!") || start.starts_with("<html") || start.starts_with("<div") => "html",
        _ => "md",
    };
    let s = match kind {
        "ipynb" => notebook::read(&stem, src, beside)?,
        "tex" => tex::read(&stem, src, beside),
        "html" => page::read(&stem, src, beside),
        "svg" => drawing(&stem, src)?,
        "csv" | "tsv" if word::library(src).is_some() => top(&stem, "") + &word::sheet("library", src) + &format!("heading({})\ntext(\"Open Texts to read, try and translate them.\")\n", lua(&stem)),
        "csv" | "tsv" => page::sheet(&stem, src)?,
        _ => markdown::read(&stem, src, beside),
    };
    if s.trim().is_empty() { Err("there is nothing in it".into()) } else { Ok(s) }
}

/// The fields of a design as a payload to start with.
fn example(fields: &[(String, String)]) -> String {
    if fields.is_empty() { return String::new(); }
    let mut all = lilavati_core::json::Json::obj();
    for (k, v) in fields { word::put(&mut all, &[], k, lilavati_core::json::Json::from(v.as_str())); }
    format!("-- What a program sends. These are examples from the design.\nsample{}\n", word::literal(&all, 0))
}
/// A drawing from Figma, Illustrator, Inkscape or any other tool, as a page of
/// its size. {name} in its words is a field of the payload.
fn drawing(stem: &str, src: &str) -> Result<String, String> {
    let i = src.find("<svg").ok_or("there is no drawing in this file")?;
    let t = lilavati_core::xml::parse(&src[i..])?;
    let size = |k: &str| t.get(k).filter(|v| !v.ends_with('%')).map(|v| (v.trim_end_matches(|c: char| c.is_ascii_alphabetic()), v)).and_then(|(n, v)| Some(n.trim().parse::<f32>().ok()? * if v.ends_with("mm") { 96.0 / 25.4 } else if v.ends_with("cm") { 96.0 / 2.54 } else if v.ends_with("in") { 96.0 } else if v.ends_with("pt") { 4.0 / 3.0 } else { 1.0 }));
    let vb: Vec<f32> = t.get("viewBox").unwrap_or("").split([' ', ',']).filter_map(|v| v.parse().ok()).collect();
    let w = size("width").or(vb.get(2).copied()).unwrap_or(800.0).clamp(16.0, 10_000.0);
    let h = size("height").or(vb.get(2).zip(vb.get(3)).map(|v| w * v.1 / v.0)).unwrap_or(600.0).clamp(16.0, 10_000.0);
    let mut fields = vec![];
    let s = photoshop::filled(&src[i..], &mut fields);
    let sample = example(&fields);
    Ok(format!("page{{ w = {w}, h = {h}, margin = 0, flow = \"off\", title = {} }}\n{sample}\nsvg({}, {{ x = 0, y = 0, w = {w}, h = {h} }})\n", lua(stem), lua(&s)))
}

/// Words as Lua has them, in quotes if they are short.
fn lua(s: &str) -> String {
    if !s.contains(['\n', '\\']) && s.len() < 100 && !(s.contains('"') && s.contains('\'')) {
        return if s.contains('"') { format!("'{s}'") } else { format!("\"{s}\"") };
    }
    let n = (0..9).find(|n| !s.contains(&format!("]{}]", "=".repeat(*n))) && !s.ends_with(']')).or((1..9).find(|n| !s.contains(&format!("]{}]", "=".repeat(*n))))).unwrap_or(9);
    let e = "=".repeat(n);
    // A line break right after the bracket doesn't count.
    format!("[{e}[{}{s}]{e}]", if s.starts_with('\n') { "\n" } else { "" })
}
/// Words that must not be taken for {{ code }}.
fn plain(s: &str) -> String {
    s.replace("{{", "{\u{200b}{").replace("{%", "{\u{200b}%")
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('{', "&#123;")
}
/// A picture beside the document becomes part of it.
fn picture(src: &str, beside: Beside) -> String {
    if src.starts_with("data:") || src.starts_with("https://") || src.starts_with("http://") {
        return src.into();
    }
    let Some(b) = beside(src) else { return src.into() };
    let kind = if b.starts_with(b"\x89PNG") { "png" } else if b.starts_with(&[0xff, 0xd8]) { "jpeg" } else if b.starts_with(b"GIF8") { "gif" } else if src.to_ascii_lowercase().ends_with(".svg") { "svg+xml" } else { "png" };
    format!("data:image/{kind};base64,{}", lilavati_core::image::to_base64(&b))
}
/// An image element, or a note where the picture can't be had.
fn image(src: &str, alt: &str, beside: Beside) -> String {
    let src = picture(src, beside);
    if src.starts_with("data:image/svg") {
        return format!("html({})", lua(&format!("<img src=\"{src}\" style=\"width:100%\">")));
    }
    if src.starts_with("data:") || src.starts_with("https://") {
        let name = if alt.is_empty() { String::new() } else { format!(", {{ name = {} }}", lua(&alt.replace('\n', " "))) };
        return format!("image({}{name})", lua(&src));
    }
    format!("box{{ h = 120, color = \"#eef0f4\" }} -- picture: {src}\nnote({}, {{ align = \"center\" }})", lua(&plain(if alt.is_empty() { &src } else { alt })))
}
/// The first lines of a script.
fn top(title: &str, page: &str) -> String {
    format!("page{{ size = \"A4\", title = {}{page} }}\n", lua(&title.replace('\n', " ")))
}
/// Cells as CSV.
fn cells(rows: &[Vec<String>]) -> String {
    let one = |c: &String| if c.contains([',', '"', '\n', ';']) || c.trim() != c { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() };
    rows.iter().map(|r| r.iter().map(one).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("\n") + "\n"
}
