//! LaTeX: articles and reports with sections, lists, formulas, figures,
//! tables, theorems, footnotes, references and a list of sources. Macros made
//! with \newcommand are put in; packages that draw are not run.
use super::{cells, image, lua, plain, top, Beside};
use std::collections::HashMap;

pub fn read(stem: &str, src: &str, beside: Beside) -> String {
    let src = gather(src, beside, 0);
    let (head, body) = src.split_once("\\begin{document}").unwrap_or(("", &src));
    let body = body.split_once("\\end{document}").map_or(body, |b| b.0);
    let mut t = Tex { beside, macros: vec![], theorems: HashMap::new(), count: HashMap::new(), known: HashMap::new(), math: String::new(), title: String::new(), author: String::new(), date: String::new(), sources: vec![], bib: String::new(), deep: 0 };
    t.head(head);
    t.head(body);
    let class = head.split_once("\\documentclass").map_or("", |c| c.1.split('}').next().unwrap_or(""));
    let mut page = String::new();
    if class.contains("twocolumn") || head.contains("{multicol}") && body.contains("\\begin{multicols}") {
        page += ", columns = 2, gap = 9";
    }
    if body.contains("\\section{") || body.contains("\\chapter{") {
        page += ", numbers = true";
    }
    let title = if t.title.is_empty() { stem.to_string() } else { super::markdown::strip(&t.words(&t.title.clone()).replace('\n', " ")) };
    let size = if class.contains("12pt") { 15.0 } else if class.contains("11pt") { 14.0 } else { 13.0 };
    let mut out = top(&title, &page) + &format!("theme{{ font = \"serif\", size = {size} }}\n");
    let blocks = t.blocks(body);
    if !blocks.contains("-- maketitle") && !t.title.is_empty() {
        out += &t.front();
    }
    out += &blocks.replace("-- maketitle\n", &t.front());
    if !t.sources.is_empty() && !out.contains("\nsources{") {
        out += &t.list();
    }
    settled(&out, &t.known)
}
/// Labels of what has no element here, such as a theorem, become their number,
/// and those that lead nowhere become ?? as LaTeX prints them.
fn settled(s: &str, known: &HashMap<String, String>) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(i) = rest.find("ref(\"") {
        let Some(n) = rest[i + 5..].find("\")") else { break };
        let id = &rest[i + 5..i + 5 + n];
        out += &rest[..i];
        match known.get(id) {
            Some(k) => out += &lua(k),
            None if s.contains(&format!("id = {}", lua(id))) => out += &rest[i..i + n + 7],
            None => out += "\"??\"",
        }
        rest = &rest[i + n + 7..];
    }
    out += rest;
    // Cited, but in no list of sources.
    if let Some(at) = out.find("\nsources{\n").map(|i| i + 10) {
        let ids: Vec<String> = out.split("cite(").skip(1).filter_map(|c| c.split_once(')')).flat_map(|c| c.0.split(", ").map(String::from).collect::<Vec<_>>()).filter(|id| id.starts_with('"')).collect();
        for id in ids {
            let line = format!("  [{id}] = ");
            if !out.contains(&line) { out.insert_str(at, &format!("{line}\"?\",\n")); }
        }
    }
    out
}

/// Files it takes in, and no comments.
fn gather(src: &str, beside: Beside, deep: u32) -> String {
    let mut out = String::new();
    let mut raw = false;
    for l in src.lines() {
        if ["verbatim", "lstlisting", "minted"].iter().any(|e| l.contains(&format!("\\begin{{{e}"))) { raw = true; }
        if ["verbatim", "lstlisting", "minted"].iter().any(|e| l.contains(&format!("\\end{{{e}"))) { raw = false; }
        let cut = if raw { None } else { l.char_indices().find(|(i, c)| *c == '%' && !l[..*i].ends_with('\\')).map(|c| c.0) };
        let t = cut.map_or(l, |c| &l[..c]);
        // A comment takes the line break with it, and a line of its own disappears.
        if cut.is_some() && t.trim().is_empty() { continue; }
        out += t;
        if cut.is_none() { out.push('\n'); }
    }
    for cmd in ["\\input{", "\\include{", "\\subfile{"] {
        while let Some(i) = out.find(cmd).filter(|_| deep < 6) {
            let end = out[i..].find('}').map_or(out.len(), |n| i + n);
            let name = out[i + cmd.len()..end].trim().to_string();
            let b = beside(&name).or_else(|| beside(&format!("{name}.tex"))).map(|b| gather(&String::from_utf8_lossy(&b), beside, deep + 1)).unwrap_or_default();
            out.replace_range(i..(end + 1).min(out.len()), &b);
        }
    }
    out
}

struct Tex<'a> {
    beside: Beside<'a>,
    macros: Vec<(String, usize, Option<String>, String)>,
    /// Kinds of theorems and what they are called.
    theorems: HashMap<String, String>,
    count: HashMap<String, usize>,
    /// Labels of theorems and their numbers.
    known: HashMap<String, String>,
    /// Macros as formulas need them.
    math: String,
    title: String,
    author: String,
    date: String,
    sources: Vec<(String, String)>,
    bib: String,
    deep: u32,
}
/// A group that begins here, and what comes after it.
fn group(s: &str) -> Option<(&str, &str)> {
    let t = s.trim_start();
    let r = t.strip_prefix('{')?;
    let (mut depth, mut back) = (1, false);
    for (i, c) in r.char_indices() {
        match c { _ if back => {} '{' => depth += 1, '}' => depth -= 1, _ => {} }
        back = c == '\\' && !back;
        if depth == 0 { return Some((&r[..i], &r[i + 1..])); }
    }
    None
}
fn option(s: &str) -> (Option<&str>, &str) {
    let t = s.trim_start();
    let Some(r) = t.strip_prefix('[') else { return (None, s) };
    let mut depth = 0;
    for (i, c) in r.char_indices() {
        match c { '{' => depth += 1, '}' => depth -= 1, ']' if depth == 0 => return (Some(&r[..i]), &r[i + 1..]), _ => {} }
    }
    (None, s)
}
fn command(s: &str) -> (&str, &str) {
    let n = s.find(|c: char| !c.is_ascii_alphabetic() && c != '@').unwrap_or(s.len());
    if n == 0 { let k = s.chars().next().map_or(0, char::len_utf8); (&s[..k], &s[k..]) } else { (&s[..n], &s[n..]) }
}
/// What is inside an environment that has just begun, and what comes after it.
fn inside<'s>(s: &'s str, name: &str) -> (&'s str, &'s str) {
    let (open, close) = (format!("\\begin{{{name}}}"), format!("\\end{{{name}}}"));
    let (mut at, mut depth) = (0, 1);
    loop {
        let Some(z) = s[at..].find(&close).map(|i| i + at) else { return (s, "") };
        depth += s[at..z].matches(&open).count() as i32 - 1;
        if depth <= 0 { return (&s[..z], &s[z + close.len()..]); }
        at = z + close.len();
    }
}
/// The words of a label, if there is one, and the text without it.
fn label(s: &str) -> (Option<String>, String) {
    let Some(i) = s.find("\\label") else { return (None, s.into()) };
    let Some((l, _)) = group(&s[i + 6..]) else { return (None, s.into()) };
    let whole = format!("\\label{{{l}}}");
    (Some(l.trim().to_string()), s.replacen(&whole, "", 1))
}

impl Tex<'_> {
    /// Titles and macros, wherever they are.
    fn head(&mut self, s: &str) {
        let mut rest = s;
        while let Some(i) = rest.find('\\') {
            let (name, after) = command(&rest[i + 1..]);
            rest = after;
            match name {
                "title" | "author" | "date" => if let Some((v, r)) = group(option(after).1) {
                    *match name { "title" => &mut self.title, "author" => &mut self.author, _ => &mut self.date } = v.trim().to_string();
                    rest = r;
                },
                "newcommand" | "renewcommand" | "providecommand" | "DeclareMathOperator" => {
                    let after = after.trim_start_matches('*');
                    let Some((n, r)) = group(after).or_else(|| after.trim_start().strip_prefix('\\').map(command)) else { continue };
                    let (count, r) = option(r);
                    let (first, r) = option(r);
                    let Some((b, r)) = group(r) else { continue };
                    let n = n.trim().trim_start_matches('\\').to_string();
                    let count = count.and_then(|c| c.parse().ok()).unwrap_or(0usize);
                    if name == "DeclareMathOperator" { self.math += &format!("\\newcommand{{\\{n}}}{{\\operatorname{{{b}}}}}"); } else { self.macros.push((n, count, first.map(String::from), b.to_string())); }
                    rest = r;
                }
                "def" => if let Some((n, r)) = after.trim_start().strip_prefix('\\').map(command) { if let Some((b, r)) = group(r) { self.macros.push((n.into(), 0, None, b.into())); rest = r; } },
                "newtheorem" => {
                    let Some((k, r)) = group(after.trim_start_matches('*')) else { continue };
                    let (_, r) = option(r);
                    if let Some((v, r)) = group(r) { self.theorems.insert(k.into(), v.into()); rest = r; }
                }
                _ => {}
            }
        }
    }
    fn front(&mut self) -> String {
        let mut out = String::new();
        if !self.title.is_empty() { out += &format!("heading({}, {{ wide = true, align = \"center\", size = 24 }})\n", lua(&super::markdown::strip(&self.words(&self.title.clone()).replace('\n', " ")))); }
        let who = self.author.replace("\\and", ", ").replace("\\\\", ", ");
        let who = self.words(&who);
        let date = if self.date.trim() == "\\today" || self.date.is_empty() { String::new() } else { self.words(&self.date.clone()) };
        let line = [who, date].into_iter().filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join("\n").replace(" ,", ",").replace(",,", ",");
        if !line.is_empty() { out += &format!("text({}, {{ align = \"center\", wide = true }})\n", lua(&line)); }
        out
    }
    /// The macros put in, once.
    fn expand(&self, name: &str, after: &str) -> Option<(String, usize)> {
        let (_, count, first, body) = self.macros.iter().rev().find(|m| m.0 == name)?;
        let mut body = body.clone();
        let mut rest = after;
        for k in 1..=*count {
            let a = match (k, first) {
                (1, Some(d)) => { let (o, r) = option(rest); rest = if o.is_some() { r } else { rest }; o.unwrap_or(d) }
                _ => match group(rest) { Some((a, r)) => { rest = r; a } None => { let t = rest.trim_start(); let n = t.chars().next().map_or(0, char::len_utf8); rest = &t[n..]; &t[..n] } },
            };
            body = body.replace(&format!("#{k}"), a);
        }
        Some((body, after.len() - rest.len()))
    }

    /// Words with marks, notes and references as our texts have them.
    fn words(&mut self, s: &str) -> String {
        self.deep += 1;
        let mut out = String::new();
        let mut rest = s;
        if self.deep > 40 { self.deep -= 1; return String::new(); }
        while let Some(c) = rest.chars().next() {
            let r = &rest[c.len_utf8()..];
            match c {
                '$' => {
                    let two = r.starts_with('$');
                    let r = if two { &r[1..] } else { r };
                    let z = if two { "$$" } else { "$" };
                    let (m, after) = r.split_once(z).unwrap_or((r, ""));
                    out += &format!("${}$", self.formula(m));
                    rest = after;
                }
                '~' => { out.push('\u{a0}'); rest = r; }
                '{' => match group(rest) {
                    Some((g, after)) => {
                        // {\bf words}
                        let mark = match command(g.trim_start().trim_start_matches('\\')).0 { "bf" | "bfseries" if g.trim_start().starts_with('\\') => "**", "it" | "em" | "itshape" | "sl" if g.trim_start().starts_with('\\') => "*", _ => "" };
                        let w = self.words(g);
                        out += &if mark.is_empty() || w.trim().is_empty() { w } else { format!("{mark}{}{mark}", w.trim()) };
                        rest = after;
                    }
                    None => rest = r,
                },
                '}' => rest = r,
                '`' if r.starts_with('`') => { out.push('“'); rest = &r[1..]; }
                '\'' if r.starts_with('\'') => { out.push('”'); rest = &r[1..]; }
                '`' => { out.push('‘'); rest = r; }
                '-' if r.starts_with("--") => { out.push('—'); rest = &r[2..]; }
                '-' if r.starts_with('-') => { out.push('–'); rest = &r[1..]; }
                '\n' => { out.push(' '); rest = r; }
                '*' => { out.push('∗'); rest = r; }
                '\\' => rest = self.known(r, &mut out),
                c => { out.push(c); rest = r; }
            }
        }
        self.deep -= 1;
        // Several spaces are one.
        let mut t = String::new();
        for c in out.chars() { if !(c == ' ' && t.ends_with([' ', '\n'])) { t.push(c); } }
        t
    }
    /// A formula with the macros it uses put in.
    fn formula(&self, s: &str) -> String {
        let mut out = String::new();
        let mut now = s.to_string();
        for _ in 0..6 {
            let mut changed = false;
            out.clear();
            let mut rest = &*now;
            while let Some(i) = rest.find('\\') {
                out += &rest[..i];
                let (name, after) = command(&rest[i + 1..]);
                match self.expand(name, after) {
                    Some((b, n)) => { out += &format!("{{{b}}}"); rest = &after[n..]; changed = true; }
                    None => { out.push('\\'); out += name; rest = after; }
                }
            }
            out += rest;
            if !changed { break; }
            now = out.clone();
        }
        let out = if self.math.is_empty() || !self.math.split("\\newcommand{\\").skip(1).any(|m| out.contains(&format!("\\{}", m.split('}').next().unwrap_or("\0")))) { out } else { self.math.clone() + &out };
        out.replace('\n', " ").trim().to_string()
    }
    fn known<'s>(&mut self, s: &'s str, out: &mut String) -> &'s str {
        let (name, after) = command(s);
        // The space after a command belongs to it.
        let gone = if name.starts_with(|c: char| c.is_ascii_alphabetic()) { after.strip_prefix([' ', '\n']).unwrap_or(after) } else { after };
        if let Some((b, n)) = self.expand(name, after) { let w = self.words(&b); *out += &w; return &after[n..]; }
        let mut marked = |t: &mut Self, a: &str, z: &str| -> Option<&'s str> { let (g, r) = group(after)?; let w = t.words(g); if !w.trim().is_empty() { *out += &format!("{a}{}{z}", w.trim()); } Some(r) };
        let done = match name {
            "textbf" | "bm" => marked(self, "**", "**"),
            "emph" | "textit" | "textsl" => marked(self, "*", "*"),
            "texttt" => marked(self, "`", "`"),
            "footnote" | "thanks" => marked(self, "^[", "]"),
            "textsuperscript" => marked(self, "[", "]{^}"),
            "textsubscript" => marked(self, "[", "]{_}"),
            "underline" | "textsc" | "textrm" | "textsf" | "text" | "mbox" | "hbox" | "uline" | "textnormal" | "enquote" | "textcolor" => {
                let after = if name == "textcolor" { group(after).map_or(after, |g| g.1) } else { after };
                group(after).map(|(g, r)| { let w = self.words(g); *out += &if name == "enquote" { format!("“{w}”") } else { w }; r })
            }
            "href" => group(after).and_then(|(to, r)| group(r).map(|(g, r)| (to, g, r))).map(|(to, g, r)| { let w = self.words(g); *out += &format!("[{}]({to})", w.trim()); r }),
            "url" | "nolinkurl" => group(after).map(|(to, r)| { *out += &if to.starts_with("http") { format!("[{to}]({to})") } else { to.into() }; r }),
            "verb" => after.chars().next().and_then(|q| after[q.len_utf8()..].split_once(q)).map(|(v, r)| { *out += &format!("`{}`", v.replace('`', "'")); r }),
            "ref" | "eqref" | "autoref" | "cref" | "Cref" | "pageref" => group(after).map(|(id, r)| { *out += &id.split(',').map(|i| format!("\u{e001}{}\u{e002}", i.trim())).collect::<Vec<_>>().join(", "); r }),
            "cite" | "citep" | "citet" | "parencite" | "textcite" | "autocite" => {
                let (_, r) = option(after);
                let (_, r) = option(r);
                group(r).map(|(ids, r)| { *out += &format!("\u{e004}{}\u{e002}", ids.split(',').map(str::trim).collect::<Vec<_>>().join(",")); r })
            }
            "label" | "vspace" | "hspace" | "index" | "bibliographystyle" | "thispagestyle" | "pagestyle" | "setlength" | "addtolength" | "phantom" | "input" | "color" | "fontsize" | "selectlanguage" | "graphicspath" | "setcounter" | "hypersetup" | "usepackage" => {
                let mut r = option(after.trim_start_matches('*')).1;
                r = group(r).map_or(r, |g| g.1);
                if ["setlength", "addtolength", "setcounter", "fontsize"].contains(&name) { r = group(r).map_or(r, |g| g.1); }
                Some(r)
            }
            "title" | "author" | "date" => group(option(after).1).map(|g| g.1),
            _ => None,
        };
        if let Some(r) = done { return r; }
        let sign = match name {
            "%" | "&" | "#" | "_" | "{" | "}" => name,
            "$" => "\\$",
            "," | ";" | ":" | "thinspace" => "\u{a0}",
            " " | "\n" | "quad" | "qquad" | "enspace" => " ",
            "\\" | "newline" | "linebreak" => "\n",
            "-" => "\u{ad}",
            "ldots" | "dots" | "textellipsis" => "…",
            "LaTeX" => "LaTeX", "TeX" => "TeX", "LaTeXe" => "LaTeX2e",
            "S" => "§", "P" => "¶", "copyright" => "©", "pounds" => "£", "euro" | "texteuro" => "€", "textdegree" | "degree" => "°", "textendash" => "–", "textemdash" => "—", "textbar" => "|", "textbackslash" | "backslash" => "\\", "textasciitilde" => "~", "textless" => "<", "textgreater" => ">",
            "ss" => "ß", "ae" => "æ", "AE" => "Æ", "o" => "ø", "O" => "Ø", "aa" => "å", "AA" => "Å", "l" => "ł", "L" => "Ł", "i" => "ı", "oe" => "œ", "today" => "",
            "(" => { let (m, r) = after.split_once("\\)").unwrap_or((after, "")); *out += &format!("${}$", self.formula(m)); return r; }
            "'" | "`" | "^" | "\"" | "~" | "=" | "." | "c" | "v" | "u" | "H" | "k" | "r" | "d" | "b" => {
                // Accents.
                let (g, r) = group(after).unwrap_or_else(|| { let t = after.trim_start(); let n = if let Some(x) = t.strip_prefix('\\') { 1 + command(x).0.len() } else { t.chars().next().map_or(0, char::len_utf8) }; (&t[..n], &t[n..]) });
                let base = g.trim().trim_start_matches('\\');
                let c = base.chars().next().unwrap_or(' ');
                *out += &accent(name, c);
                out.push_str(&base[c.len_utf8().min(base.len())..]);
                return r;
            }
            _ => "",
        };
        *out += sign;
        if matches!(name, "\\") { option(after.trim_start_matches('*')).1 } else { gone }
    }
    /// A Lua expression for words, with ref("…") and cite("…") outside of the quotes.
    fn say(&mut self, s: &str) -> String {
        let w = plain(self.words(s).trim());
        joined(&w)
    }

    fn blocks(&mut self, s: &str) -> String {
        self.deep += 1;
        let mut out = String::new();
        let mut words = String::new();
        let mut rest = s;
        if self.deep > 30 { self.deep -= 1; return out; }
        let flush = |t: &mut Self, words: &mut String, out: &mut String| {
            for p in std::mem::take(words).split("\n\n").flat_map(|p| p.split("\\par ")) {
                let p = p.trim();
                if p.is_empty() { continue; }
                let e = t.say(p);
                if e != "\"\"" { *out += &format!("text({e}, {{ align = \"justify\" }})\n"); }
            }
        };
        while !rest.is_empty() {
            // Two empty lines are as one.
            let i = rest.find(['\\', '$']).unwrap_or(rest.len());
            words += &rest[..i].split('\n').map(|l| if l.trim().is_empty() { "" } else { l }).collect::<Vec<_>>().join("\n");
            rest = &rest[i..];
            if rest.is_empty() { break; }
            if let Some(r) = rest.strip_prefix("$$") {
                flush(self, &mut words, &mut out);
                let (m, after) = r.split_once("$$").unwrap_or((r, ""));
                out += &format!("formula({})\n", lua(&self.formula(m)));
                rest = after;
                continue;
            }
            if let Some(r) = rest.strip_prefix('$') {
                let (m, after) = r.split_once('$').unwrap_or((r, ""));
                words += &format!("${m}$");
                rest = after;
                continue;
            }
            let (name, after) = command(&rest[1..]);
            match name {
                "[" => {
                    flush(self, &mut words, &mut out);
                    let (m, r) = after.split_once("\\]").unwrap_or((after, ""));
                    out += &format!("formula({})\n", lua(&self.formula(m)));
                    rest = r;
                }
                "maketitle" => { flush(self, &mut words, &mut out); out += "-- maketitle\n"; rest = after; }
                "part" | "chapter" | "section" | "subsection" | "subsubsection" | "paragraph" => {
                    let star = after.starts_with('*');
                    let Some((g, r)) = group(option(after.trim_start_matches('*')).1) else { rest = after; continue };
                    if name == "paragraph" { flush(self, &mut words, &mut out); words += &format!("\\textbf{{{g}}} "); rest = r; continue; }
                    flush(self, &mut words, &mut out);
                    // Its label may come right after.
                    let (mut id, mut r2) = (None, r);
                    if let Some(l) = r.trim_start().strip_prefix("\\label") { if let Some((l, r)) = group(l) { (id, r2) = (Some(l.trim().to_string()), r); } }
                    let level = match name { "part" | "chapter" | "section" => 2, "subsection" => 3, _ => 4 };
                    let mut o = vec![];
                    if level != 2 { o.push(format!("level = {level}")); }
                    if star { o.push("number = false".into()); }
                    if let Some(i) = id { o.push(format!("id = {}", lua(&i))); }
                    let w = super::markdown::strip(&self.words(g));
                    out += &format!("\nheading({}, {{ {} }})\n", lua(&plain(&w)), if o.is_empty() { "level = 2".into() } else { o.join(", ") });
                    rest = r2;
                }
                "tableofcontents" => { flush(self, &mut words, &mut out); out += "contents(\"Contents\")\n"; rest = after; }
                "newpage" | "clearpage" | "cleardoublepage" | "pagebreak" => { flush(self, &mut words, &mut out); out += "newpage()\n"; rest = after; }
                "bigskip" | "medskip" | "smallskip" => { flush(self, &mut words, &mut out); out += "space(12)\n"; rest = after; }
                "hrule" | "hrulefill" => { flush(self, &mut words, &mut out); out += "line()\n"; rest = after; }
                "includegraphics" => { flush(self, &mut words, &mut out); let (_, r) = option(after); let (f, r) = group(r).unwrap_or(("", r)); out += &self.picture(f, ""); out.push('\n'); rest = r; }
                "bibliography" | "addbibresource" => { if let Some((f, r)) = group(after) { self.bibliography(f); rest = r; } else { rest = after; } flush(self, &mut words, &mut out); if name == "bibliography" { out += &self.list(); } }
                "printbibliography" => { flush(self, &mut words, &mut out); out += &self.list(); rest = option(after).1; }
                "begin" => {
                    let Some((env, r)) = group(after) else { rest = after; continue };
                    let (body, r) = inside(r, env);
                    flush(self, &mut words, &mut out);
                    out += &self.environment(env, body);
                    rest = r;
                }
                _ => {
                    // The rest of it is words. Groups stay whole.
                    if let Some((b, n)) = self.expand(name, after) {
                        if b.contains("\\begin") || b.contains("\\[") { flush(self, &mut words, &mut out); out += &self.blocks(&b); } else { words += &format!("{{{b}}}"); }
                        rest = &after[n..];
                        continue;
                    }
                    words.push('\\');
                    words += name;
                    rest = after;
                    while let Some((g, r)) = group(rest).filter(|_| rest.starts_with('{')) { words += &format!("{{{g}}}"); rest = r; }
                }
            }
        }
        flush(self, &mut words, &mut out);
        self.deep -= 1;
        out
    }

    fn picture(&mut self, f: &str, words: &str) -> String {
        let f = f.trim().trim_matches(['{', '}']);
        let found = [f.to_string(), format!("{f}.png"), format!("{f}.jpg"), format!("{f}.jpeg"), format!("{f}.svg"), format!("figures/{f}"), format!("images/{f}"), format!("figures/{f}.png")].into_iter().find(|n| (self.beside)(n).is_some());
        image(&found.unwrap_or(f.into()), words, self.beside)
    }

    fn environment(&mut self, env: &str, body: &str) -> String {
        let name = env.trim_end_matches('*');
        let star = env.ends_with('*');
        match name {
            "equation" | "align" | "gather" | "multline" | "eqnarray" | "flalign" | "displaymath" | "math" | "alignat" => {
                let (id, b) = label(body);
                // Of the labels inside of one block, the first stands for all of it.
                let mut b = b;
                while b.contains("\\label") { let n = label(&b).1; if n == b { break; } b = n; }
                let tex = self.formula(&b);
                let tex = match name { "equation" | "displaymath" | "math" => tex, _ => format!("\\begin{{aligned}}{}\\end{{aligned}}", tex.trim_start_matches(|c: char| name == "alignat" && (c == '{' || c == '}' || c.is_ascii_digit()))) };
                let o = match (&id, star || name == "displaymath" || name == "math") { (Some(i), _) => format!(", {{ id = {} }}", lua(i)), (None, true) => String::new(), (None, false) => ", { number = true }".into() };
                format!("formula({}{o})\n", lua(&tex))
            }
            "itemize" | "enumerate" | "description" => {
                let html = self.items(name, option(body).1);
                match html { Ok(t) => format!("text({}, {{ align = \"justify\" }})\n", joined(&plain(&t))), Err(h) => format!("html({})\n", joined(&h)) }
            }
            "figure" | "table" | "wrapfigure" | "SCfigure" => {
                let b = option(body).1;
                let (id, b) = label(b);
                let (mut caption, mut rest) = (String::new(), b.clone());
                if let Some(i) = b.find("\\caption") {
                    let r = option(b[i + 8..].trim_start_matches('*')).1;
                    if let Some((g, after)) = group(r) { let (_, g) = label(g); caption = self.say(&g); rest = format!("{}{}", &b[..i], after); }
                }
                for cmd in ["\\centering", "\\small", "\\footnotesize", "\\scriptsize", "\\hfill", "\\noindent"] { rest = rest.replace(cmd, " "); }
                let inner = self.blocks(&rest);
                // Notes for data come before the figure, elements go in it.
                let (mut before, mut parts, mut open) = (String::new(), vec![], String::new());
                for l in inner.lines() {
                    if open.is_empty() && l.starts_with("data(") || !before.is_empty() && !before.ends_with(")\n") { before += l; before.push('\n'); continue; }
                    open += l;
                    open.push('\n');
                    if balanced(&open) { parts.push(std::mem::take(&mut open).trim().to_string()); }
                }
                parts.retain(|p| !p.is_empty());
                if parts.is_empty() { return String::new(); }
                format!("{before}figure{{ {}{}{}{} }}\n", parts.iter().map(|p| p.split(" -- picture").next().unwrap_or(p).to_string()).collect::<Vec<_>>().join(", "), if caption.is_empty() || caption == "\"\"" { String::new() } else { format!(", caption = {caption}") }, id.map_or(String::new(), |i| format!(", id = {}", lua(&i))), if name == "table" { ", kind = \"table\"" } else { "" })
            }
            "tabular" | "tabularx" | "longtable" | "tabu" | "array" => self.tabular(name, body),
            "verbatim" | "Verbatim" | "lstlisting" | "minted" | "alltt" => {
                let (o, b) = option(body);
                let (lang, b) = if name == "minted" { group(b).map_or(("", b), |g| (g.0, g.1)) } else { (o.and_then(|o| o.split_once("language=")).map_or("", |l| l.1.split(',').next().unwrap_or("").trim_matches(['{', '}'])), b) };
                super::markdown::code(b.trim_matches('\n'), &lang.to_lowercase())
            }
            "abstract" => format!("text(\"**Abstract**\", {{ align = \"center\" }})\n{}", self.blocks(body)),
            "quote" | "quotation" | "verse" => format!("quote({})\n", lua(&plain(&super::markdown::strip(&self.words(body))))),
            "thebibliography" => {
                let b = group(body).map_or(body, |g| g.1);
                for i in b.split("\\bibitem").skip(1) {
                    let Some((k, t)) = group(option(i).1) else { continue };
                    let w = self.words(&t.replace("\\newblock", " "));
                    self.sources.push((k.trim().into(), w.trim().into()));
                }
                self.list()
            }
            "tikzpicture" | "pgfpicture" | "pspicture" => format!("box{{ h = 120, color = \"#eef0f4\" }}\nnote({}, {{ align = \"center\" }})\n", lua("A drawing made with TikZ. Draw it again with draw, chart or html.")),
            "proof" => format!("text({} .. {} .. \" $\\\\square$\", {{ align = \"justify\" }})\n", "\"*Proof.* \"", self.say(body)),
            n if self.theorems.contains_key(n) => {
                let (title, b) = option(body);
                let (id, b) = label(b);
                let kind = self.theorems[n].clone();
                let k = self.count.entry(kind.clone()).or_default();
                *k += 1;
                let k = *k;
                if let Some(id) = id { self.known.insert(id, k.to_string()); }
                let head = format!("**{kind} {k}{}.** ", title.map_or(String::new(), |t| format!(" ({})", super::markdown::strip(&self.words(t)))));
                let inner = self.blocks(&b);
                // The first words follow the name on its line.
                match inner.strip_prefix("text(") { Some(r) => format!("text({} .. {r}", lua(&head)), None => format!("text({})\n{inner}", lua(&head)) }
            }
            "document" | "center" | "flushleft" | "flushright" | "minipage" | "multicols" | "small" | "footnotesize" | "large" | "spacing" | "adjustwidth" | "threeparttable" | "subfigure" | "landscape" | "titlepage" | "frame" => {
                let mut b = option(body).1;
                while matches!(name, "minipage" | "multicols" | "spacing" | "adjustwidth" | "subfigure") && b.trim_start().starts_with('{') { b = group(b).map_or("", |g| g.1); }
                let out = self.blocks(b);
                if name == "center" { out.replace("{ align = \"justify\" }", "{ align = \"center\" }") } else { out }
            }
            _ => self.blocks(body),
        }
    }
    /// A list as lines of text, if it holds only words and other such lists.
    fn lines(&mut self, name: &str, parts: &[String]) -> Option<Vec<String>> {
        let mut out = vec![];
        for (i, p) in parts.iter().enumerate() {
            let p = option(p).1;
            if p.contains("\\[") || p.contains("$$") { return None; }
            let (words, rest) = p.split_at(p.find("\\begin").unwrap_or(p.len()));
            let w = self.words(words);
            out.push(format!("{} {}", if name == "enumerate" { format!("{}.", i + 1) } else { "-".into() }, w.trim().replace('\n', " ")));
            if rest.is_empty() { continue; }
            let (env, r) = group(&rest[6..])?;
            let (b, r) = inside(r, env);
            if !["itemize", "enumerate"].contains(&env) || !r.trim().is_empty() { return None; }
            out.extend(self.items(env, option(b).1).ok()?.lines().map(|l| format!("  {l}")));
        }
        Some(out)
    }
    /// Lists that hold only words, or HTML for the others.
    fn items(&mut self, name: &str, body: &str) -> Result<String, String> {
        let mut parts: Vec<String> = vec![];
        let (mut depth, mut from, mut at) = (0i32, None, 0);
        while let Some(i) = body[at..].find('\\').map(|i| i + at) {
            let (cmd, after) = command(&body[i + 1..]);
            match cmd {
                "begin" => depth += 1,
                "end" => depth -= 1,
                "item" if depth == 0 => { if let Some(f) = from { parts.push(body[f..i].to_string()); } from = Some(body.len() - after.len()); }
                _ => {}
            }
            at = body.len() - after.len();
        }
        if let Some(f) = from { parts.push(body[f..].to_string()); }
        if let Some(lines) = (name != "description").then(|| self.lines(name, &parts)).flatten() { return Ok(lines.join("\n")); }
        let w = super::markdown::Writer::new("", &|_| None);
        let tag = match name { "enumerate" => "ol", "itemize" => "ul", _ => "dl" };
        let mut out = format!("<{tag}>");
        for p in &parts {
            let (head, p) = option(p);
            let (mut rest, mut html) = (p, String::new());
            while let Some(i) = rest.find("\\begin") {
                html += &w.html(self.words(&rest[..i]).trim());
                let Some((env, r)) = group(&rest[i + 6..]) else { break };
                let (b, r) = inside(r, env);
                html += &if ["itemize", "enumerate", "description"].contains(&env) { match self.items(env, option(b).1) { Ok(t) => { let l = if env == "enumerate" { "ol" } else { "ul" }; format!("<{l}>{}</{l}>", t.lines().map(|l| format!("<li>{}</li>", w.html(l.split_once(' ').map_or(l, |x| x.1)))).collect::<String>()) } Err(h) => h } } else { format!("<div style=\"text-align:center\"><code>{}</code></div>", super::esc(b.trim())) };
                rest = r;
            }
            html += &w.html(self.words(rest).trim());
            out += &match head { Some(h) if tag == "dl" => format!("\n<dt><b>{}</b></dt><dd>{html}</dd>", w.html(&self.words(h))), _ if tag == "dl" => format!("\n<dd>{html}</dd>"), _ => format!("\n<li>{html}</li>") };
        }
        Err(out + &format!("\n</{tag}>"))
    }
    fn tabular(&mut self, name: &str, body: &str) -> String {
        let mut b = option(body).1;
        if name == "tabularx" || name == "tabu" { b = group(b).map_or(b, |g| g.1); }
        let (spec, b) = group(b).unwrap_or(("", b));
        let (_, b) = label(b);
        let mut b = b;
        for cmd in ["\\hline", "\\toprule", "\\midrule", "\\bottomrule", "\\endhead", "\\endfirsthead", "\\centering"] { b = b.replace(cmd, " "); }
        while let Some(i) = b.find("\\cmidrule").or(b.find("\\cline")) { let e = b[i..].find('}').map_or(b.len(), |n| i + n + 1); b.replace_range(i..e, " "); }
        let math = b.contains('$');
        let merged = b.contains("\\multicolumn") || b.contains("\\multirow");
        let mut rows: Vec<Vec<String>> = vec![];
        for l in b.split("\\\\") {
            let l = option(l).1;
            if l.trim().is_empty() { continue; }
            // An ampersand with a backslash is a sign.
            let l = l.replace("\\&", "\u{e005}");
            rows.push(l.split('&').map(|c| c.replace('\u{e005}', "\\&")).collect());
        }
        if rows.is_empty() { return String::new(); }
        if math || merged || rows.len() < 2 {
            // As HTML, with cells over several columns.
            let w = super::markdown::Writer::new("", &|_| None);
            let align: Vec<char> = spec.chars().filter(|c| "lcrpX".contains(*c)).collect();
            let mut h = String::from("<table style=\"margin:0 auto\">");
            for (y, r) in rows.iter().enumerate() {
                h += "\n<tr>";
                let mut x = 0;
                for c in r {
                    let (mut c, mut span) = (c.trim().to_string(), 1);
                    if let Some(m) = c.clone().strip_prefix("\\multicolumn") { if let Some((n, r)) = group(m) { if let Some((_, r)) = group(r) { if let Some((g, _)) = group(r) { span = n.trim().parse().unwrap_or(1); c = g.into(); } } } }
                    if let Some(m) = c.clone().strip_prefix("\\multirow") { if let Some((_, r)) = group(m) { let r = group(r).map_or(r, |g| g.1); if let Some((g, _)) = group(r) { c = g.into(); } } }
                    let a = match align.get(x) { _ if span > 1 => "center", Some('r') => "right", Some('c') => "center", _ => "left" };
                    let t = w.html(self.words(&c).trim());
                    let line = if y == 0 { ";border-bottom:1px solid #8d94a0;font-weight:bold" } else { ";border-bottom:1px solid #e3e6eb" };
                    h += &format!("<td{} style=\"padding:4px 10px;text-align:{a}{line}\">{}</td>", if span > 1 { format!(" colspan=\"{span}\"") } else { String::new() }, t.replace('$', ""));
                    x += span;
                }
                h += "</tr>";
            }
            return format!("html({})\n", joined(&(h + "\n</table>")));
        }
        let n = rows[0].len();
        let all: Vec<Vec<String>> = rows.iter().map(|r| { let mut r: Vec<String> = r.iter().map(|c| super::markdown::strip(&self.words(c))).collect(); r.resize(n, String::new()); r }).collect();
        let k = self.count.entry("\0table".into()).or_default();
        *k += 1;
        format!("data(\"table{k}\", {})\ntable{{ \"table{k}\" }}\n", lua(&("\n".to_string() + &cells(&all))).replacen("\n\n", "\n", 1))
    }

    /// Entries of a .bib file, as they are cited.
    fn bibliography(&mut self, files: &str) {
        for f in files.split(',') {
            let f = f.trim();
            if let Some(b) = (self.beside)(f).or_else(|| (self.beside)(&format!("{f}.bib"))) { self.bib += &String::from_utf8_lossy(&b); }
        }
        let bib = std::mem::take(&mut self.bib);
        for e in bib.split('@').skip(1) {
            let Some((g, _)) = e.find('{').and_then(|i| group(&e[i..])) else { continue };
            let Some((key, mut rest)) = g.split_once(',') else { continue };
            let mut f: HashMap<String, String> = HashMap::new();
            while let Some((k, r)) = rest.split_once('=') {
                let r = r.trim_start();
                let (v, after) = if r.starts_with('{') { group(r).unwrap_or((r, "")) } else if let Some(q) = r.strip_prefix('"') { q.split_once('"').unwrap_or((q, "")) } else { let n = r.find(',').unwrap_or(r.len()); (&r[..n], &r[n..]) };
                f.insert(k.trim().trim_start_matches(',').trim().to_lowercase(), v.trim().into());
                rest = after.trim_start().trim_start_matches(',');
            }
            let get = |k: &str| f.get(k).cloned().unwrap_or_default();
            // "Knuth, Donald and Plass, Michael" as D. Knuth, M. Plass
            let who: Vec<String> = get("author").split(" and ").filter(|a| !a.trim().is_empty()).map(|a| match a.split_once(',') { Some((l, first)) => format!("{}{}", first.split_whitespace().filter_map(|w| w.chars().next()).map(|c| format!("{c}. ")).collect::<String>(), l.trim()), None => a.trim().into() }).collect();
            let place = ["journal", "booktitle", "publisher", "howpublished", "school"].iter().map(|k| get(k)).find(|v| !v.is_empty()).unwrap_or_default();
            let vol = [get("volume"), if get("pages").is_empty() { String::new() } else { format!("pp. {}", get("pages")) }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
            let all = [who.join(", "), format!("\\emph{{{}}}", get("title")), [place, vol, get("year")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "), if get("url").is_empty() { String::new() } else { format!("\\url{{{}}}", get("url")) }];
            let t = all.into_iter().filter(|s| !s.is_empty() && s != "\\emph{}").collect::<Vec<_>>().join(". ");
            let w = self.words(&t);
            self.sources.push((key.trim().into(), w.trim().to_string() + "."));
        }
    }
    fn list(&mut self) -> String {
        if self.sources.is_empty() { return String::new(); }
        let all = std::mem::take(&mut self.sources);
        format!("sources{{\n{}}}\n", all.iter().map(|(k, v)| format!("  [{}] = {},\n", lua(k), lua(&plain(v)))).collect::<String>())
    }
}

/// Whether all brackets of a statement are closed.
fn balanced(s: &str) -> bool {
    let (mut depth, mut rest) = (0i32, s);
    while let Some(c) = rest.chars().next() {
        if c == '[' {
            let n = rest[1..].chars().take_while(|c| *c == '=').count();
            if rest[1 + n..].starts_with('[') {
                match rest.split_once(&format!("]{}]", "=".repeat(n))) { Some((_, r)) => { rest = r; continue; } None => return false }
            }
        }
        if c == '"' || c == '\'' { match rest[1..].split_once(c) { Some((_, r)) => { rest = r; continue; } None => return false } }
        depth += matches!(c, '(' | '{') as i32 - matches!(c, ')' | '}') as i32;
        rest = &rest[c.len_utf8()..];
    }
    depth <= 0
}
/// Words with references among them, joined in Lua.
fn joined(w: &str) -> String {
    let mut parts = vec![];
    let mut rest = w;
    while let Some(i) = rest.find(['\u{e001}', '\u{e004}']) {
        let cites = rest[i..].starts_with('\u{e004}');
        let Some((id, after)) = rest[i + 3..].split_once('\u{e002}') else { break };
        if i > 0 { parts.push(lua(&rest[..i])); }
        parts.push(if cites { format!("cite({})", id.split(',').map(lua).collect::<Vec<_>>().join(", ")) } else { format!("ref({})", lua(id)) });
        rest = after;
    }
    if !rest.is_empty() || parts.is_empty() { parts.push(lua(rest)); }
    parts.join(" .. ")
}
fn accent(mark: &str, c: char) -> String {
    const SETS: [(&str, &str, &str); 13] = [
        ("'", "aeiouycnszlrAEIOUYCNSZLR", "áéíóúýćńśźĺŕÁÉÍÓÚÝĆŃŚŹĹŔ"), ("`", "aeiouAEIOU", "àèìòùÀÈÌÒÙ"), ("^", "aeioucghjswyAEIOU", "âêîôûĉĝĥĵŝŵŷÂÊÎÔÛ"), ("\"", "aeiouyAEIOU", "äëïöüÿÄËÏÖÜ"), ("~", "anoiuANOIU", "ãñõĩũÃÑÕĨŨ"),
        ("=", "aeiouAEIOU", "āēīōūĀĒĪŌŪ"), (".", "ezcgEZCGI", "ėżċġĖŻĊĠİ"), ("c", "cstCST", "çşţÇŞŢ"), ("v", "cszenrdtCSZENRDT", "čšžěňřďťČŠŽĚŇŘĎŤ"), ("u", "agiouAGIOU", "ăğĭŏŭĂĞĬŎŬ"), ("H", "ouOU", "őűŐŰ"), ("k", "aeiuAEIU", "ąęįųĄĘĮŲ"), ("r", "auAU", "åůÅŮ"),
    ];
    SETS.iter().find(|s| s.0 == mark).and_then(|s| s.1.chars().position(|x| x == c).and_then(|i| s.2.chars().nth(i))).map_or(c.to_string(), |c| c.to_string())
}
