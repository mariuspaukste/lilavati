//! Turns documents of other tools into scripts: Markdown, Jupyter notebooks,
//! LaTeX, web pages and spreadsheets. What comes out is ordinary script,
//! meant to be read and changed.
mod markdown;
mod notebook;
mod page;
mod tex;

/// Gives a file that stands beside the document, such as a picture.
pub type Beside<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

pub const KINDS: [&str; 10] = ["md", "markdown", "qmd", "ipynb", "tex", "html", "htm", "csv", "tsv", "txt"];

/// The script for a document. What kind it is, its name says, or else what is in it.
pub fn port(name: &str, src: &str, beside: Beside) -> Result<String, String> {
    let src = &src.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let (stem, ext) = file.rsplit_once('.').map_or((file, String::new()), |(s, e)| (s, e.to_ascii_lowercase()));
    let stem = stem.replace(['_', '-'], " ");
    let start = src.trim_start();
    let kind = match &*ext {
        "markdown" | "qmd" | "rmd" | "md" | "txt" => "md",
        "htm" | "html" | "xhtml" => "html",
        "ipynb" | "tex" | "csv" | "tsv" => &ext,
        _ if start.starts_with('{') && src.contains("\"cells\"") || src.contains("\"worksheets\"") => "ipynb",
        _ if src.contains("\\begin{document}") || src.contains("\\documentclass") => "tex",
        _ if start.starts_with("<!") || start.starts_with("<html") || start.starts_with("<div") => "html",
        _ => "md",
    };
    let s = match kind {
        "ipynb" => notebook::read(&stem, src, beside)?,
        "tex" => tex::read(&stem, src, beside),
        "html" => page::read(&stem, src, beside),
        "csv" | "tsv" => page::sheet(&stem, src)?,
        _ => markdown::read(&stem, src, beside),
    };
    if s.trim().is_empty() { Err("there is nothing in it".into()) } else { Ok(s) }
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
