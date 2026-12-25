//! Markdown: CommonMark, tables, footnotes, formulas, and the front matter of
//! Quarto and others.
use super::{cells, esc, image, lua, plain, top, Beside};
use std::collections::HashMap;

pub fn read(stem: &str, src: &str, beside: Beside) -> String {
    let mut src = src;
    let mut title = String::new();
    let mut by = vec![];
    if let Some((front, rest)) = src.strip_prefix("---\n").and_then(|r| r.split_once("\n---").map(|(f, r)| (f, r.split_once('\n').map_or("", |x| x.1)))) {
        for l in front.lines() {
            let Some((k, v)) = l.split_once(':') else { continue };
            let v = v.trim().trim_matches(['"', '\'']).to_string();
            match k.trim() { "title" => title = v, "author" | "date" | "subtitle" if !v.is_empty() => by.push(v), _ => {} }
        }
        src = rest;
    }
    let named = !title.is_empty();
    let mut p = Writer::new(src, beside);
    let blocks = p.blocks(src);
    if title.is_empty() {
        title = p.first.clone().unwrap_or_else(|| stem.into());
    }
    let mut out = top(&title, "");
    if named && p.first.as_deref() != Some(&*title) {
        out += &format!("heading({})\n", lua(&plain(&title)));
        if !by.is_empty() {
            out += &format!("note({})\n", lua(&plain(&by.join(", "))));
        }
    }
    out + &blocks
}

pub struct Writer<'a> {
    beside: Beside<'a>,
    links: HashMap<String, String>,
    notes: HashMap<String, String>,
    /// Pictures that come with it, by name.
    pub inside: HashMap<String, String>,
    pub first: Option<String>,
    tables: usize,
}

fn fence(l: &str) -> Option<(char, usize, &str)> {
    let t = l.trim_start();
    let c = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = t.chars().take_while(|x| *x == c).count();
    (n >= 3 && l.len() - t.len() < 4).then(|| (c, n, t[n..].trim())).filter(|f| c == '~' || !f.2.contains('`'))
}
fn rule(l: &str) -> bool {
    let t: String = l.chars().filter(|c| !c.is_whitespace()).collect();
    t.len() >= 3 && ["-", "*", "_"].iter().any(|c| t.replace(c, "").is_empty())
}
/// "- a", "* a", "1. a": how far in, whether it is numbered, and where the words begin.
fn item(l: &str) -> Option<(usize, Option<u32>, usize)> {
    let t = l.trim_start();
    let pad = l.len() - t.len();
    if let Some(r) = t.strip_prefix(['-', '*', '+']) {
        return (r.starts_with([' ', '\t']) || r.is_empty()).then(|| (pad, None, pad + 1 + r.len() - r.trim_start().len().max(r.len().saturating_sub(4))));
    }
    let n = t.chars().take_while(char::is_ascii_digit).count();
    let r = t.get(n..)?.strip_prefix(['.', ')'])?;
    (n > 0 && n < 10 && (r.starts_with(' ') || r.is_empty())).then(|| (pad, t[..n].parse().ok(), pad + n + 2))
}
fn row(l: &str) -> Vec<String> {
    let t = l.trim().trim_start_matches('|');
    let t = t.strip_suffix('|').filter(|r| !r.ends_with('\\')).unwrap_or(t);
    let (mut out, mut now, mut code, mut back) = (vec![], String::new(), false, false);
    for c in t.chars() {
        match c {
            '|' if !code && !back => out.push(std::mem::take(&mut now).trim().to_string()),
            '|' if back => { now.pop(); now.push('|'); }
            _ => { if c == '`' { code = !code } now.push(c); }
        }
        back = c == '\\' && !back;
    }
    out.push(now.trim().to_string());
    out
}

impl<'a> Writer<'a> {
    pub fn new(src: &str, beside: Beside<'a>) -> Writer<'a> {
        let (mut links, mut notes) = (HashMap::new(), HashMap::new());
        let mut open: Option<String> = None;
        for l in src.lines() {
            if let Some((k, v)) = l.trim_start().strip_prefix('[').and_then(|r| r.split_once("]:")) {
                match k.strip_prefix('^') {
                    Some(k) => { notes.insert(k.to_string(), v.trim().to_string()); open = Some(k.into()); continue; }
                    None => { links.insert(k.to_lowercase(), v.split_whitespace().next().unwrap_or("").trim_matches(['<', '>']).to_string()); }
                }
            } else if let (Some(k), true) = (&open, l.starts_with("    ") && !l.trim().is_empty()) {
                let n: &mut String = notes.get_mut(k).unwrap();
                *n += " ";
                *n += l.trim();
                continue;
            }
            if !l.trim().is_empty() { open = None; }
        }
        Writer { beside, links, notes, inside: HashMap::new(), first: None, tables: 0 }
    }

    pub fn blocks(&mut self, src: &str) -> String {
        let lines: Vec<&str> = src.lines().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < lines.len() {
            let l = lines[i];
            let t = l.trim();
            if t.is_empty() { i += 1; continue; }
            // What was read before: notes and addresses of links.
            if t.starts_with('[') && t.contains("]:") && (t.starts_with("[^") || !t.contains("](")) {
                i += 1;
                while t.starts_with("[^") && lines.get(i).is_some_and(|l| l.starts_with("    ") && !l.trim().is_empty()) { i += 1; }
                continue;
            }
            if let Some((c, n, info)) = fence(l) {
                let pad = l.len() - l.trim_start().len();
                let from = i + 1;
                i = from;
                while i < lines.len() && !fence(lines[i]).is_some_and(|f| f.0 == c && f.1 >= n && f.2.is_empty()) { i += 1; }
                let body = lines[from..i.min(lines.len())].iter().map(|l| l.get(pad.min(l.len() - l.trim_start().len())..).unwrap_or(l)).collect::<Vec<_>>().join("\n");
                i += 1;
                let lang = info.trim_matches(['{', '}', '.']).split([' ', ',', '}']).next().unwrap_or("").to_lowercase();
                if lang == "math" || lang == "latex" && !body.contains("\\begin{document}") { out += &format!("formula({})\n", lua(&body)); } else { out += &code(&body, &lang); }
                continue;
            }
            if t.starts_with("$$") || t.starts_with("\\[") {
                let (a, z) = if t.starts_with("$$") { ("$$", "$$") } else { ("\\[", "\\]") };
                let mut body = t[a.len()..].to_string();
                while !body.contains(z) && i + 1 < lines.len() { i += 1; body += "\n"; body += lines[i]; }
                let (tex, _) = body.split_once(z).unwrap_or((&body, ""));
                out += &format!("formula({})\n", lua(tex.trim()));
                i += 1;
                continue;
            }
            if t.starts_with('#') && t.trim_start_matches('#').starts_with([' ', '\t']) && t.len() - t.trim_start_matches('#').len() < 7 {
                let level = t.len() - t.trim_start_matches('#').len();
                let words = t.trim_start_matches('#').trim().trim_end_matches('#').trim_end();
                out += &self.heading(words, level);
                i += 1;
                continue;
            }
            if rule(t) { out += "line()\n"; i += 1; continue; }
            if l.starts_with("    ") || l.starts_with('\t') {
                let from = i;
                while i < lines.len() && (lines[i].starts_with("    ") || lines[i].starts_with('\t') || lines[i].trim().is_empty()) { i += 1; }
                let body = lines[from..i].iter().map(|l| l.strip_prefix("    ").or(l.strip_prefix('\t')).unwrap_or(l)).collect::<Vec<_>>().join("\n");
                out += &code(body.trim_end(), "");
                continue;
            }
            if t.starts_with('>') {
                let mut body = vec![];
                while i < lines.len() && !lines[i].trim().is_empty() { let l = lines[i].trim_start(); body.push(l.strip_prefix('>').map_or(l, |r| r.strip_prefix(' ').unwrap_or(r)).to_string()); i += 1; }
                // Such as > [!NOTE]
                let call = body[0].trim().strip_prefix("[!").and_then(|r| r.split_once(']')).map(|r| r.0.to_string());
                if let Some(k) = call {
                    let c = match &*k.to_uppercase() { "WARNING" | "CAUTION" => "#fdf1e7", "TIP" => "#eaf6ee", _ => "#eef4fd" };
                    let name = k[..1].to_uppercase() + &k[1..].to_lowercase();
                    out += &format!("card{{ text({}), text({}), color = \"{c}\" }}\n", lua(&format!("**{name}**")), lua(&self.words(&body[1..].join(" "))));
                } else {
                    out += &format!("quote({})\n", lua(&plain(&strip(&body.join(" ")))));
                }
                continue;
            }
            if item(l).is_some() {
                let from = i;
                i += 1;
                // Another sign for its items begins another list.
                let sign = |l: &str| item(l).map(|m| (m.0, if m.1.is_some() { '1' } else { l.trim_start().chars().next().unwrap_or('-') }));
                let first = sign(l);
                while i < lines.len() {
                    let l = lines[i];
                    if sign(l).zip(first).is_some_and(|(a, b)| a.0 <= b.0 + 1 && a.1 != b.1) { break; }
                    let next = lines.get(i + 1).copied().unwrap_or("");
                    if l.trim().is_empty() && !(item(next).is_some() || next.starts_with("  ") && !next.trim().is_empty()) { break; }
                    if !l.trim().is_empty() && item(l).is_none() && !l.starts_with(' ') && lines[i - 1].trim().is_empty() { break; }
                    i += 1;
                }
                out += &self.list(&lines[from..i]);
                continue;
            }
            if t.contains('|') && lines.get(i + 1).is_some_and(|l| l.contains('-') && l.chars().all(|c| "|-: \t".contains(c)) && row(l).len() == row(t).len()) {
                let head = row(t);
                let from = i + 2;
                i = from;
                while i < lines.len() && !lines[i].trim().is_empty() && lines[i].contains('|') { i += 1; }
                let mut rows = vec![head.iter().map(|c| strip(c)).collect::<Vec<_>>()];
                rows.extend(lines[from..i].iter().map(|l| { let mut r: Vec<String> = row(l).iter().map(|c| strip(c)).collect(); r.resize(head.len(), String::new()); r }));
                out += &self.table(&rows);
                continue;
            }
            // Tags on a line of their own begin HTML, which goes on to an empty line.
            if t.starts_with('<') && t[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '!' || c == '/') && !t.starts_with("<http") {
                let from = i;
                while i < lines.len() && !lines[i].trim().is_empty() { i += 1; }
                let body = lines[from..i].join("\n");
                if !body.trim().starts_with("<!--") { out += &format!("html({})\n", lua(&super::page::pictures(&body.replace("{{", "&#123;{").replace("{%", "&#123;%"), self.beside))); }
                continue;
            }
            // A paragraph, up to an empty line or something else.
            let from = i;
            i += 1;
            let mut level = 0;
            while i < lines.len() {
                let (l, t) = (lines[i], lines[i].trim());
                if t.is_empty() { break; }
                if t.chars().all(|c| c == '=') || t.len() > 1 && t.chars().all(|c| c == '-') { level = if t.starts_with('=') { 1 } else { 2 }; break; }
                if fence(l).is_some() || t.starts_with("$$") || t.starts_with('>') || t.starts_with('#') && t.trim_start_matches('#').starts_with(' ') || item(l).is_some_and(|m| m.1.is_none_or(|n| n == 1)) || rule(t) { break; }
                i += 1;
            }
            // Two spaces or a backslash at the end of a line break it.
            let body = lines[from..i].iter().map(|l| { let hard = l.ends_with("  ") || l.ends_with('\\'); l.trim().trim_end_matches('\\').to_string() + if hard { "\n" } else { " " } }).collect::<String>();
            if level > 0 { out += &self.heading(body.trim(), level); i += 1; continue; }
            out += &self.paragraph(body.trim());
        }
        out
    }

    fn heading(&mut self, words: &str, level: usize) -> String {
        // "Methods {#methods}"
        let (words, id) = words.rsplit_once("{#").and_then(|(w, i)| Some((w.trim_end(), i.strip_suffix('}')?))).map_or((words, None), |(w, i)| (w, Some(i)));
        let w = plain(&strip(words));
        self.first.get_or_insert_with(|| w.clone());
        let mut o = vec![];
        if level != 2 || self.first.as_ref() == Some(&w) && level != 1 { o.push(format!("level = {level}")); }
        if let Some(i) = id { o.push(format!("id = {}", lua(i))); }
        format!("{}heading({}{})\n", if level < 3 { "\n" } else { "" }, lua(&w), if o.is_empty() { String::new() } else { format!(", {{ {} }}", o.join(", ")) })
    }

    pub fn table(&mut self, rows: &[Vec<String>]) -> String {
        self.tables += 1;
        let n = self.tables;
        format!("data(\"table{n}\", {})\ntable{{ \"table{n}\" }}\n", lua(&("\n".to_string() + &cells(rows))).replacen("\n\n", "\n", 1))
    }

    fn paragraph(&mut self, s: &str) -> String {
        // Pictures leave the words and stand by themselves.
        let mut out = String::new();
        let mut rest = s;
        let mut words = String::new();
        while let Some(i) = rest.find("![") {
            let Some((alt, r)) = rest[i + 2..].split_once("](") else { break };
            let Some((to, after)) = r.split_once(')') else { break };
            words += rest[..i].trim_end_matches('[');
            if !words.trim().is_empty() { out += &format!("text({})\n", lua(&self.words(words.trim()))); }
            words.clear();
            let (src, _) = to.trim().split_once([' ', '\t']).unwrap_or((to.trim(), ""));
            let src = src.strip_prefix("attachment:").and_then(|a| self.inside.get(a)).cloned().unwrap_or_else(|| src.trim_matches(['<', '>']).to_string());
            out += &image(&src, &strip(alt), self.beside);
            out.push('\n');
            // A picture that is a link.
            rest = after.strip_prefix("](").and_then(|a| a.split_once(')')).map_or(after, |a| a.1);
        }
        words += rest;
        if !words.trim().is_empty() { out += &format!("text({})\n", lua(&self.words(words.trim()))); }
        out
    }

    fn list(&mut self, lines: &[&str]) -> String {
        let all: Vec<_> = lines.iter().map(|l| item(l)).collect();
        // A paragraph of its own or code in an item needs HTML. Words alone don't.
        let apart = lines.windows(2).any(|w| w[0].trim().is_empty() && item(w[1]).is_none() && !w[1].trim().is_empty());
        let flat = !apart && lines.iter().all(|l| fence(l).is_none()) && !lines.iter().any(|l| l.contains("$$"));
        if flat {
            let mut items: Vec<String> = vec![];
            // Where each level begins, and its last number.
            let mut levels: Vec<(usize, usize)> = vec![];
            for (l, m) in lines.iter().zip(&all) {
                match m {
                    Some((x, n, at)) => {
                        while levels.len() > 1 && levels.last().is_some_and(|v| *x < v.0) { levels.pop(); }
                        if levels.last().is_none_or(|v| *x > v.0 + 1) { levels.push((*x, n.map_or(0, |n| n as usize - 1))); }
                        let pad = "  ".repeat(levels.len() - 1);
                        let k = levels.last_mut().map_or(1, |v| { v.1 += 1; v.1 });
                        let w = l.get(*at..).unwrap_or("").trim();
                        let w = w.strip_prefix("[ ]").map(|r| format!("☐{r}")).or(w.strip_prefix("[x]").or(w.strip_prefix("[X]")).map(|r| format!("☑{r}"))).unwrap_or(w.into());
                        items.push(match n { Some(_) => format!("{pad}{k}. {w}"), None => format!("{pad}- {w}") });
                    }
                    None if !l.trim().is_empty() => if let Some(i) = items.last_mut() { *i += " "; *i += l.trim(); },
                    None => {}
                }
            }
            let ticks = items.iter().any(|i| i.contains(['☐', '☑']));
            if !ticks { return format!("text({})\n", lua(&self.words(&items.join("\n")))); }
        }
        format!("html({})\n", lua(&self.nested(lines)))
    }
    /// A list in a list, as HTML.
    fn nested(&mut self, lines: &[&str]) -> String {
        let Some(first) = lines.iter().find_map(|l| item(l)) else { return String::new() };
        let (base, tag) = (first.0, if first.1.is_some() { "ol" } else { "ul" });
        let mut out = format!("<{tag}{}>", first.1.filter(|n| *n != 1).map_or(String::new(), |n| format!(" start=\"{n}\"")));
        let mut i = 0;
        while i < lines.len() {
            let at = item(lines[i]).map_or(base + 2, |m| m.2);
            let mut body = vec![lines[i].get(at..).unwrap_or("").to_string()];
            i += 1;
            while i < lines.len() && !item(lines[i]).is_some_and(|m| m.0 <= base + 1) {
                let l = lines[i];
                body.push(l.get(at.min(l.len() - l.trim_start().len())..).unwrap_or(l).to_string());
                i += 1;
            }
            let part: Vec<&str> = body.iter().map(|s| &**s).collect();
            let inner = part.iter().skip(1).position(|l| item(l).is_some()).map(|p| p + 1);
            let (words, rest) = part.split_at(inner.unwrap_or(part.len()));
            let mut html = String::new();
            let mut k = 0;
            let mut text: Vec<&str> = vec![];
            while k < words.len() {
                if let Some((c, n, _)) = fence(words[k]) {
                    let from = k + 1;
                    k = from;
                    while k < words.len() && !fence(words[k]).is_some_and(|f| f.0 == c && f.1 >= n) { k += 1; }
                    html += &self.html(&text.join(" "));
                    text.clear();
                    html += &format!("<pre>{}</pre>", esc(&words[from..k.min(words.len())].join("\n")));
                } else { text.push(words[k].trim()); }
                k += 1;
            }
            html += &self.html(&text.join(" "));
            out += &format!("\n<li>{}{}</li>", html.trim().replace("[ ]", "☐").replace("[x]", "☑"), if rest.is_empty() { String::new() } else { self.nested(rest) });
        }
        out + &format!("\n</{tag}>")
    }

    /// Words as texts have them: **bold**, *slanted*, `code`, [link](address), $x$ and ^[notes].
    pub fn words(&self, s: &str) -> String {
        let mut out = String::new();
        let mut rest = s;
        while let Some(c) = rest.chars().next() {
            let before = out.chars().last();
            if c == '`' {
                let n = rest.len() - rest.trim_start_matches('`').len();
                if let Some(e) = rest[n..].find(&"`".repeat(n)) {
                    let code = rest[n..n + e].trim().replace('`', "'");
                    out += &format!("`{}`", plain(&code));
                    rest = &rest[n + e + n..];
                    continue;
                }
            }
            if c == '$' {
                // Formulas stay as they are.
                if let Some(e) = rest[1..].find('$').filter(|e| *e > 0) { out += &rest[..e + 2]; rest = &rest[e + 2..]; continue; }
            }
            if let Some(r) = rest.strip_prefix("\\(") {
                if let Some((tex, after)) = r.split_once("\\)") { out += &format!("${}$", tex.trim()); rest = after; continue; }
            }
            if c == '\\' && rest[1..].starts_with(|c: char| c.is_ascii_punctuation()) {
                out.push_str(&rest[1..2]);
                rest = &rest[2..];
                continue;
            }
            if let Some(r) = rest.strip_prefix("[^") {
                if let Some((k, after)) = r.split_once(']') {
                    if let Some(n) = self.notes.get(k) { out += &format!("^[{}]", self.words(n)); rest = after; continue; }
                }
            }
            if c == '[' {
                if let Some((w, to, after)) = self.link(rest) {
                    out += &if to.starts_with("http") || to.starts_with("mailto:") { format!("[{}]({to})", strip(&w)) } else { self.words(&w) };
                    rest = after;
                    continue;
                }
            }
            if c == '<' {
                if let Some((to, after)) = rest[1..].split_once('>') {
                    if to.starts_with("http") { out += &format!("[{to}]({to})"); rest = after; continue; }
                    let tag = to.trim_matches('/').split([' ', '/']).next().unwrap_or("").to_lowercase();
                    let mark = match &*tag { "b" | "strong" => "**", "i" | "em" => "*", "code" | "kbd" => "`", "br" => "\n", "span" | "u" | "a" | "small" | "font" | "div" | "p" | "center" | "img" => "", _ => { out.push('<'); rest = &rest[1..]; continue; } };
                    out += mark;
                    rest = after;
                    continue;
                }
            }
            if rest.starts_with("__") && (before.is_none_or(|c| !c.is_alphanumeric()) || !rest[2..].starts_with(char::is_alphanumeric)) { out += "**"; rest = &rest[2..]; continue; }
            if c == '_' && (before.is_none_or(|c| !c.is_alphanumeric()) || !rest[1..].starts_with(char::is_alphanumeric)) && (rest[1..].contains('_') || out.contains('*')) { out.push('*'); rest = &rest[1..]; continue; }
            if let Some(r) = rest.strip_prefix("~~") { rest = r; continue; }
            if let Some((n, k)) = ["&amp;", "&lt;", "&gt;", "&nbsp;", "&quot;"].iter().zip(["&", "<", ">", "\u{a0}", "\""]).find(|(n, _)| rest.starts_with(**n)) { out += k; rest = &rest[n.len()..]; continue; }
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
        plain(&out)
    }
    /// "[words](address)" or "[words][name]".
    fn link<'s>(&self, s: &'s str) -> Option<(String, String, &'s str)> {
        let mut depth = 0;
        let end = s.char_indices().find(|(_, c)| { depth += (*c == '[') as i32 - (*c == ']') as i32; depth == 0 })?.0;
        let (words, after) = (&s[1..end], &s[end + 1..]);
        if let Some(r) = after.strip_prefix('(') {
            let mut depth = 1;
            let z = r.char_indices().find(|(_, c)| { depth += (*c == '(') as i32 - (*c == ')') as i32; depth == 0 })?.0;
            let to = r[..z].split_whitespace().next().unwrap_or("").trim_matches(['<', '>']);
            return Some((words.into(), to.into(), &r[z + 1..]));
        }
        let (k, after) = match after.strip_prefix('[').and_then(|r| r.split_once(']')) { Some((k, a)) => (if k.is_empty() { words } else { k }, a), None => (words, after) };
        self.links.get(&k.to_lowercase()).map(|to| (words.to_string(), to.clone(), after))
    }
    /// The same words as HTML.
    pub fn html(&self, s: &str) -> String {
        let w = esc(&self.words(s).replace('\u{200b}', ""));
        let mut out = String::new();
        let (mut bold, mut slanted) = (false, false);
        let mut rest = &*w;
        while let Some(c) = rest.chars().next() {
            if let Some(r) = rest.strip_prefix("**") { out += if bold { "</b>" } else { "<b>" }; bold = !bold; rest = r; continue; }
            if c == '*' && (slanted || rest[1..].contains('*')) { out += if slanted { "</i>" } else { "<i>" }; slanted = !slanted; rest = &rest[1..]; continue; }
            if c == '`' { if let Some((code, r)) = rest[1..].split_once('`') { out += &format!("<code>{code}</code>"); rest = r; continue; } }
            if c == '[' { if let Some((w, r)) = rest[1..].split_once("](") { if let Some((to, r)) = r.split_once(')') { if !w.contains('[') { out += &format!("<a href=\"{to}\">{w}</a>"); rest = r; continue; } } } }
            if c == '\n' { out += "<br>"; rest = &rest[1..]; continue; }
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
        out + if bold { "</b>" } else { "" } + if slanted { "</i>" } else { "" }
    }
}
pub fn code(body: &str, lang: &str) -> String {
    let lang = match lang { "python3" | "ipython" | "ipython3" | "py" => "python", "javascript" | "jsx" | "tsx" | "typescript" | "ts" => "js", "shell" | "zsh" | "console" => "sh", l => l };
    format!("code({}{})\n", lua(&("\n".to_string() + body.trim_end() + "\n")).replacen("\n\n", "\n", 1), if lang.is_empty() || lang == "text" { String::new() } else { format!(", {{ lang = {} }}", lua(lang)) })
}
/// Words without their marks.
pub fn strip(s: &str) -> String {
    let w = Writer { beside: &|_| None, links: HashMap::new(), notes: HashMap::new(), inside: HashMap::new(), first: None, tables: 0 }.words(s);
    let mut out = w.replace("**", "").replace(['`', '\u{200b}'], "");
    if out.matches('*').count() % 2 == 0 { out = out.replace('*', ""); }
    while let Some((a, b)) = out.split_once("](") {
        let Some((x, w)) = a.rsplit_once('[') else { break };
        let Some((_, after)) = b.split_once(')') else { break };
        out = format!("{x}{w}{after}");
    }
    out.trim().to_string()
}
