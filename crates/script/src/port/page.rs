//! Web pages and spreadsheets.
use super::{lua, picture, top, Beside};

/// Values of attributes, such as src="…": where each begins and ends.
fn values(s: &str, name: &str) -> Vec<(usize, usize)> {
    let low = s.to_ascii_lowercase();
    let mut out = vec![];
    for (i, _) in low.match_indices(&format!("{name}=")) {
        let from = i + name.len() + 1;
        // Not in the middle of another name, and inside of a tag.
        if !s[..i].ends_with(char::is_whitespace) || s[..i].rfind('<') < s[..i].rfind('>') { continue; }
        let q = s[from..].chars().next().filter(|c| "\"'".contains(*c));
        let a = from + q.is_some() as usize;
        let n = s[a..].find(|c: char| q.map_or(c.is_whitespace() || c == '>', |q| c == q)).unwrap_or(s.len() - a);
        out.push((a, a + n));
    }
    out
}
/// The page with the pictures that stand beside it put in.
pub fn pictures(s: &str, beside: Beside) -> String {
    let mut out = s.to_string();
    for (a, z) in values(s, "src").into_iter().rev() {
        let src = &s[a..z];
        if !src.starts_with("data:") && !src.contains("://") && s[..a].rfind('<').is_some_and(|i| s[i..].to_ascii_lowercase().starts_with("<img")) {
            out.replace_range(a..z, &picture(src, beside));
        }
    }
    out
}
/// What is between `<tag …>` and `</tag>`, with the tag, for each of them.
fn parts<'s>(s: &'s str, tag: &str) -> Vec<(usize, usize, &'s str)> {
    let low = s.to_ascii_lowercase();
    let (mut out, mut at) = (vec![], 0);
    while let Some(i) = low[at..].find(&format!("<{tag}")).map(|i| i + at) {
        let Some(open) = low[i..].find('>').map(|n| i + n + 1) else { break };
        if !low[i + tag.len() + 1..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/') { at = i + 1; continue; }
        let end = low[open..].find(&format!("</{tag}")).map_or(s.len(), |n| open + n);
        let z = low[end..].find('>').map_or(s.len(), |n| end + n + 1);
        out.push((i, z, &s[open..end]));
        at = z;
    }
    out
}
/// Without scripts.
pub fn still(s: &str) -> String {
    let mut out = s.to_string();
    for tag in ["script", "noscript"] {
        for (a, z, _) in parts(&out.clone(), tag).into_iter().rev() { out.replace_range(a..z, ""); }
    }
    out
}

pub fn read(stem: &str, src: &str, beside: Beside) -> String {
    let title = parts(src, "title").first().map(|t| t.2.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| stem.into());
    let mut styles = String::new();
    // Style sheets beside the page, then those in it.
    for (a, z) in values(src, "href") {
        let tag = src[..a].rfind('<').map_or("", |i| &src[i..src[a..].find('>').map_or(src.len(), |n| a + n)]).to_ascii_lowercase();
        if tag.starts_with("<link") && tag.contains("stylesheet") {
            match beside(&src[a..z]) { Some(b) => styles += &format!("{}\n", String::from_utf8_lossy(&b).trim()), None => styles += &format!("/* {} is not here */\n", &src[a..z]) }
        }
    }
    for (_, _, s) in parts(src, "style") { styles += s.trim(); styles.push('\n'); }
    let body = parts(src, "body").first().map_or_else(|| {
        let mut s = src.to_string();
        for tag in ["style", "title", "head"] { for (a, z, _) in parts(&s.clone(), tag).into_iter().rev() { s.replace_range(a..z, ""); } }
        s
    }, |b| { let mut s = b.2.to_string(); for (a, z, _) in parts(&s.clone(), "style").into_iter().rev() { s.replace_range(a..z, ""); } s });
    // With scripts it needs a browser. Without, it is drawn, and its words are in the PDF.
    let runs = !parts(&body, "script").is_empty() || !parts(src, "script").is_empty();
    let head: String = if runs { parts(src, "script").into_iter().filter(|p| src[..p.0].to_ascii_lowercase().rfind("<body").is_none()).map(|p| src[p.0..p.1].to_string() + "\n").collect() } else { String::new() };
    let whole = format!("{}{head}{}", if styles.trim().is_empty() { String::new() } else { format!("<style>\n{}</style>\n", styles) }, body.trim());
    let whole = pictures(&whole, beside);
    // {{ and {% are ours.
    let whole = whole.replace("{{", if runs { "{ {" } else { "&#123;{" }).replace("{%", if runs { "{ %" } else { "&#123;%" });
    let e = lua(&("\n".to_string() + &whole + "\n"));
    top(&title, "").replacen("size = \"A4\"", "size = \"web\", margin = 0", 1) + &format!("{}({})\n", if runs { "web" } else { "html" }, e.replacen("\n\n", "\n", 1))
}

/// A table with a chart above it, if there is something to compare.
pub fn sheet(stem: &str, src: &str) -> Result<String, String> {
    use lilavati_core::data::Cell;
    let (t, _) = lilavati_core::csv::read("rows", src)?;
    let number = |i: usize| t.len > 0 && (0..t.len).all(|r| matches!(t.columns[i].get(r), Cell::Num(_)));
    let x = (0..t.cols.len()).find(|i| !number(*i) && t.columns[*i].distinct().len() == t.len);
    let y = (0..t.cols.len()).find(|i| number(*i));
    let name: String = stem.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let name = if name.starts_with(|c: char| c.is_ascii_alphabetic()) && !reserved(&name) { name } else { "sheet".into() };
    let mut out = top(stem, "") + &format!("heading({})\ndata(\"{name}\", {})\n", lua(stem), lua(&("\n".to_string() + src.trim() + "\n")).replacen("\n\n", "\n", 1));
    if let (Some(x), Some(y), true) = (x, y, (2..=40).contains(&t.len)) {
        out += &format!("chart{{ \"{name}\", x = {}, y = {}, type = \"{}\" }}\n", lua(&t.cols[x]), lua(&t.cols[y]), if t.len > 12 { "hbar" } else { "bar" });
    }
    Ok(out + &format!("table{{ \"{name}\"{} }}\n", if y.is_some() { ", total = true" } else { "" }))
}
/// Names that mean something else in a script.
pub(super) fn reserved(n: &str) -> bool {
    include_str!("../prelude.lua").split("ipairs{ \"page\"").nth(1).and_then(|s| s.split('}').next()).is_some_and(|s| s.contains(&format!("\"{n}\"")) || n == "page") || ["rows", "local", "function", "end", "for", "if", "then", "else", "nil", "and", "or", "not", "in", "do", "while", "repeat", "until", "return", "break", "goto", "true", "false"].contains(&n)
}
