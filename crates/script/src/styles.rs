//! Styles by name: which there are, and a script with another one. The styles
//! themselves are in styles.lua.
use crate::desk::Desk;

/// Name and what it is for, in the order in which they are shown.
pub fn styles() -> &'static [(&'static str, &'static str)] {
    static ALL: std::sync::OnceLock<Vec<(&'static str, &'static str)>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| include_str!("styles.lua").lines().filter_map(|l| {
        let (name, rest) = l.strip_prefix("  ")?.split_once(" = { about = \"")?;
        Some((name, rest.split_once('"')?.0))
    }).collect())
}

/// The same script in another style. What stands beside the name, such as a brand color, stays.
pub fn restyle(src: &str, name: &str) -> Result<String, String> {
    if !styles().iter().any(|s| s.0 == name) {
        return Err(format!("there is no style {name}. There are {}", styles().iter().map(|s| s.0).collect::<Vec<_>>().join(", ")));
    }
    let mut at = 0;
    let mut first = None;
    // Only lines of the script itself, not those inside of long texts.
    let mut long: Option<String> = None;
    for l in src.split_inclusive('\n') {
        let open = long.clone();
        let mut rest = l;
        loop {
            match &long {
                Some(end) => match rest.find(&**end) { Some(i) => { rest = &rest[i + end.len()..]; long = None; } None => break },
                None => {
                    let Some(i) = rest.find('[') else { break };
                    let eq = rest[i + 1..].bytes().take_while(|b| *b == b'=').count();
                    if rest[i + 1 + eq..].starts_with('[') { long = Some(format!("]{}]", "=".repeat(eq))); rest = &rest[i + 2 + eq..]; } else { rest = &rest[i + 1..]; }
                }
            }
        }
        if open.is_none() {
            let bare = l.trim_start();
            if let Some(r) = bare.strip_prefix("style") {
                let r2 = r.trim_start().trim_start_matches(['(', '{']).trim_start();
                if r.trim_start().starts_with(['(', '{', '"', '\'']) {
                    let from = at + (l.len() - r2.len());
                    if let Some(q) = r2.chars().next().filter(|c| matches!(c, '"' | '\'')) {
                        let n = r2[1..].find(q).ok_or("the name in style has no end")?;
                        return Ok(format!("{}{q}{name}{q}{}", &src[..from], &src[from + n + 2..]));
                    }
                    return Err("this document takes its style from a value and not from a name in the script. Change it there, for example in its settings".into());
                }
            }
            // What the editor and other documents need at the top stays there.
            if first.is_none() && !bare.trim().is_empty() && !bare.starts_with("--") && !bare.starts_with("customized") && !bare.starts_with("library") && !bare.starts_with("use") { first = Some(at); }
        }
        at += l.len();
    }
    let at = first.unwrap_or(src.len());
    Ok(format!("{}{}style(\"{name}\")\n{}", &src[..at], if at > 0 && !src[..at].ends_with('\n') { "\n" } else { "" }, &src[at..]))
}

impl Desk {
    /// Another version of the open document, with the same data, that doesn't touch it.
    pub fn aside(&self, script: &str) -> Result<Desk, String> {
        let mut d = Desk::default();
        let own = &self.ed.doc.data;
        d.ed.set_today(own.today);
        d.ed.doc.data.library = own.library.clone();
        d.ed.doc.data.charts = own.charts.clone();
        d.ed.doc.data.reader = own.reader.clone();
        d.payload = self.payload.clone();
        d.open(script)?;
        Ok(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // spec: script.styles
    #[test]
    fn a_style_is_put_in_and_changed() {
        assert!(styles().len() >= 9 && styles()[0].0 == "clean" && styles().iter().all(|s| s.1.len() > 20));
        for (src, want) in [
            ("page{ size = \"A4\" }\ntext(\"a\")\n", "style(\"bold\")\npage{ size = \"A4\" }\ntext(\"a\")\n"),
            ("style(\"calm\", { accent = c })\ntext(\"a\")\n", "style(\"bold\", { accent = c })\ntext(\"a\")\n"),
            ("style{ 'calm', accent = c }\n", "style{ 'bold', accent = c }\n"),
            ("-- mine\ncustomized{ a = 1 }\n\npage{}\n", "-- mine\ncustomized{ a = 1 }\n\nstyle(\"bold\")\npage{}\n"),
            ("text([[\nstyle(\"calm\")\n]])\n", "style(\"bold\")\ntext([[\nstyle(\"calm\")\n]])\n"),
            ("", "style(\"bold\")\n"),
            ("library()", "library()\nstyle(\"bold\")\n"),
        ] { assert_eq!(restyle(src, "bold").unwrap(), want); }
        assert!(restyle("", "blue").unwrap_err().contains("editorial"));
        assert!(restyle("style(setting(\"look\", \"calm\"))\n", "bold").unwrap_err().contains("settings"));
    }
}
