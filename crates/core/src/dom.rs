//! HTML as a tree, read the way browsers do when something isn't closed.
/// Elements of one page that are read at most.
const MAX: usize = 20_000;
const VOID: [&str; 12] = ["br", "hr", "img", "input", "meta", "link", "source", "track", "wbr", "col", "area", "base"];
pub(crate) const BLOCKS: [&str; 27] = [
    "p", "div", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "li", "table", "hr", "pre", "blockquote", "section", "article", "header", "footer", "main", "figure",
    "figcaption", "address", "nav", "aside", "dl", "dd",
];

#[derive(Debug, Default)]
pub(crate) struct El {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Item>,
    /// Its number among the elements beside it, from the start and from the
    /// end, then the same among those with its tag.
    pub nth: [i32; 4],
}
#[derive(Debug)]
pub(crate) enum Item {
    El(El),
    Text(String),
}
impl El {
    pub fn get(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == k).map(|a| &*a.1)
    }
    pub fn els(&self) -> impl Iterator<Item = &El> {
        self.kids.iter().filter_map(|k| if let Item::El(e) = k { Some(e) } else { None })
    }
    pub fn text(&self) -> String {
        self.kids.iter().map(|k| match k {
            Item::Text(t) => t.clone(),
            Item::El(e) => e.text(),
        }).collect()
    }
}

pub(crate) fn decode(s: &str) -> String {
    if !s.contains('&') {
        return s.into();
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.char_indices().take(12).find(|c| c.1 == ';').map(|c| c.0);
        let c = end.and_then(|e| {
            let n = &rest[1..e];
            if let Some(x) = n.strip_prefix('#') {
                let v = x.strip_prefix(['x', 'X']).map_or_else(|| x.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?;
                return char::from_u32(v);
            }
            const NAMED: [(&str, char); 79] = [
                ("shy", '\u{ad}'), ("ensp", '\u{2002}'), ("emsp", '\u{2003}'), ("thinsp", '\u{2009}'), ("zwnj", '\u{200c}'), ("zwj", '\u{200d}'), ("sect", '§'), ("para", '¶'), ("plusmn", '±'), ("divide", '÷'),
                ("minus", '−'), ("frac12", '½'), ("frac14", '¼'), ("frac34", '¾'), ("sup2", '²'), ("sup3", '³'), ("pound", '£'), ("yen", '¥'), ("cent", '¢'), ("micro", 'µ'), ("ordm", 'º'), ("ordf", 'ª'), ("iexcl", '¡'), ("iquest", '¿'),
                ("lsquo", '‘'), ("rsquo", '’'), ("sbquo", '‚'), ("dagger", '†'), ("permil", '‰'), ("uarr", '↑'), ("darr", '↓'), ("harr", '↔'), ("ne", '≠'), ("le", '≤'), ("ge", '≥'), ("asymp", '≈'), ("infin", '∞'), ("radic", '√'), ("sum", '∑'), ("prime", '′'),
                ("eacute", 'é'), ("egrave", 'è'), ("agrave", 'à'), ("aacute", 'á'), ("auml", 'ä'), ("Auml", 'Ä'), ("ouml", 'ö'), ("Ouml", 'Ö'), ("uuml", 'ü'), ("Uuml", 'Ü'), ("szlig", 'ß'), ("aring", 'å'), ("oslash", 'ø'), ("ntilde", 'ñ'), ("ccedil", 'ç'),
                ("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("apos", '\''), ("nbsp", '\u{a0}'), ("euro", '€'), ("copy", '©'), ("reg", '®'), ("trade", '™'), ("deg", '°'), ("times", '×'),
                ("middot", '·'), ("bull", '•'), ("hellip", '…'), ("ndash", '–'), ("mdash", '—'), ("laquo", '«'), ("raquo", '»'), ("ldquo", '“'), ("rdquo", '”'), ("bdquo", '„'), ("rarr", '→'), ("larr", '←'),
            ];
            NAMED.iter().find(|x| x.0 == n).map(|x| x.1)
        });
        match (c, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// Number the elements, so that nobody has to count them again.
fn number(e: &mut El) {
    let mut tags: std::collections::HashMap<String, i32> = Default::default();
    let mut n = 0;
    let mut els: Vec<&mut El> = e.kids.iter_mut().filter_map(|k| if let Item::El(e) = k { Some(e) } else { None }).collect();
    for k in els.iter_mut() {
        n += 1;
        let t = tags.entry(k.tag.clone()).or_default();
        *t += 1;
        (k.nth[0], k.nth[2]) = (n, *t);
        number(k);
    }
    for k in els {
        (k.nth[1], k.nth[3]) = (n + 1 - k.nth[0], tags[&k.tag] + 1 - k.nth[2]);
    }
}
pub(crate) fn parse(s: &str) -> El {
    let mut root = read(s);
    number(&mut root);
    root
}

/// Forgiving, like a browser: unclosed tags close themselves.
fn read(s: &str) -> El {
    let mut open: Vec<El> = vec![El::default()];
    fn shut(open: &mut Vec<El>) {
        if open.len() > 1 {
            let e = open.pop().unwrap();
            open.last_mut().unwrap().kids.push(Item::El(e));
        }
    }
    let mut rest = s;
    let mut count = 0;
    while !rest.is_empty() && count < MAX {
        count += 1;
        let Some(i) = rest.find('<') else {
            open.last_mut().unwrap().kids.push(Item::Text(decode(rest)));
            break;
        };
        if i > 0 {
            open.last_mut().unwrap().kids.push(Item::Text(decode(&rest[..i])));
            rest = &rest[i..];
        }
        if let Some(c) = rest.strip_prefix("<!--") {
            rest = c.split_once("-->").map_or("", |x| x.1);
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            rest = rest.split_once('>').map_or("", |x| x.1);
            continue;
        }
        let end = rest.starts_with("</");
        let b = &rest[1 + end as usize..];
        let len = b.find(|c: char| !c.is_ascii_alphanumeric() && c != '-').unwrap_or(b.len());
        if len == 0 || !b.as_bytes()[0].is_ascii_alphabetic() {
            open.last_mut().unwrap().kids.push(Item::Text("<".into()));
            rest = &rest[1..];
            continue;
        }
        let tag = b[..len].to_ascii_lowercase();
        rest = &b[len..];
        // Attributes, up to the closing bracket.
        let mut attrs = vec![];
        let mut closed = false;
        loop {
            rest = rest.trim_start();
            if let Some(r) = rest.strip_prefix('>') {
                rest = r;
                break;
            }
            if let Some(r) = rest.strip_prefix('/') {
                closed = r.starts_with('>');
                rest = r;
                continue;
            }
            if rest.is_empty() {
                break;
            }
            let n = rest.find(|c: char| c.is_whitespace() || "=>/".contains(c)).unwrap_or(rest.len()).max(rest.chars().next().map_or(1, char::len_utf8));
            let name = rest[..n].to_ascii_lowercase();
            rest = rest[n..].trim_start();
            let mut value = "";
            if let Some(r) = rest.strip_prefix('=') {
                let r = r.trim_start();
                if let Some(q) = r.chars().next().filter(|c| "\"'".contains(*c)) {
                    (value, rest) = r[1..].split_once(q).unwrap_or((&r[1..], ""));
                } else {
                    let n = r.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(r.len());
                    (value, rest) = r.split_at(n);
                }
            }
            attrs.push((name, decode(value)));
        }
        if end {
            if let Some(k) = open.iter().rposition(|e| e.tag == tag).filter(|k| *k > 0) {
                while open.len() > k {
                    shut(&mut open);
                }
            }
            continue;
        }
        let up_to = |open: &mut Vec<El>, what: &[&str], stop: &[&str]| {
            if let Some(k) = open.iter().rposition(|e| what.contains(&&*e.tag)) {
                if !open[k + 1..].iter().any(|e| stop.contains(&&*e.tag)) {
                    while open.len() > k {
                        shut(open);
                    }
                }
            }
        };
        match &*tag {
            "li" => up_to(&mut open, &["li"], &["ul", "ol"]),
            "td" | "th" => up_to(&mut open, &["td", "th"], &["table"]),
            "tr" => up_to(&mut open, &["tr"], &["table"]),
            t if BLOCKS.contains(&t) => up_to(&mut open, &["p"], &["table", "li"]),
            _ => {}
        }
        let mut e = El { tag, attrs, ..El::default() };
        if ["script", "style", "textarea", "title"].contains(&&*e.tag) {
            let low = rest.to_ascii_lowercase();
            let at = low.find(&format!("</{}", e.tag)).unwrap_or(rest.len());
            e.kids.push(Item::Text(rest[..at].into()));
            rest = rest[at..].split_once('>').map_or("", |x| x.1);
            open.last_mut().unwrap().kids.push(Item::El(e));
        } else if closed || VOID.contains(&&*e.tag) || open.len() > 60 {
            open.last_mut().unwrap().kids.push(Item::El(e));
        } else {
            open.push(e);
        }
    }
    while open.len() > 1 {
        shut(&mut open);
    }
    open.pop().unwrap()
}

/// Text made safe to put inside HTML.
pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 32 && c != '\n' && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}
