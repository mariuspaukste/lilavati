//! XML as a tree: what Word, Excel and translation programs write. Names keep
//! their prefix, such as w:p. No entities of its own are read, so a small file
//! can't become a huge one.
#[derive(Debug, Default, Clone)]
pub struct Tag {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Node>,
}
#[derive(Debug, Clone)]
pub enum Node {
    Tag(Tag),
    Text(String),
}

impl Tag {
    pub fn get(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == k).map(|a| &*a.1)
    }
    pub fn tags(&self) -> impl Iterator<Item = &Tag> {
        self.kids.iter().filter_map(|k| if let Node::Tag(t) = k { Some(t) } else { None })
    }
    /// The first one inside with this name.
    pub fn child(&self, name: &str) -> Option<&Tag> {
        self.tags().find(|t| t.name == name)
    }
    /// One inside another inside another.
    pub fn at(&self, path: &[&str]) -> Option<&Tag> {
        path.iter().try_fold(self, |t, n| t.child(n))
    }
    /// All with this name, however deep.
    pub fn all<'a>(&'a self, name: &str, out: &mut Vec<&'a Tag>) {
        for t in self.tags() {
            if t.name == name {
                out.push(t);
            }
            t.all(name, out);
        }
    }
    pub fn attrs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.attrs.iter().map(|a| (&*a.0, &*a.1))
    }
    /// What is inside, written as XML again.
    pub fn inner(&self) -> String {
        self.kids.iter().map(|k| match k {
            Node::Text(t) => escape(t),
            Node::Tag(t) => format!("<{0}{1}>{2}</{0}>", t.name, t.attrs().map(|(k, v)| format!(" {k}=\"{}\"", escape(v))).collect::<String>(), t.inner()),
        }).collect()
    }
    pub fn text(&self) -> String {
        self.kids.iter().map(|k| match k { Node::Text(t) => t.clone(), Node::Tag(t) => t.text() }).collect()
    }
}

pub fn escape(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).fold(String::with_capacity(s.len()), |mut o, c| {
        match c { '&' => o += "&amp;", '<' => o += "&lt;", '>' => o += "&gt;", '"' => o += "&quot;", c => o.push(c) }
        o
    })
}
fn plain(s: &str) -> String {
    if !s.contains('&') {
        return s.into();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out += &rest[..i];
        let end = rest[i..].find(';').filter(|n| *n < 12);
        let name = end.map_or("", |n| &rest[i + 1..i + n]);
        let c = match name {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        };
        match (c, end) {
            (Some(c), Some(n)) => { out.push(c); rest = &rest[i + n + 1..]; }
            _ => { out.push('&'); rest = &rest[i + 1..]; }
        }
    }
    out + rest
}

/// `&amp;`, `&nbsp;` and all others that HTML has.
pub fn unescape(s: &str) -> String { crate::dom::decode(s) }

/// The outermost element.
pub fn parse(src: &str) -> Result<Tag, String> {
    let mut open: Vec<Tag> = vec![Tag::default()];
    let mut rest = src.trim_start_matches('\u{feff}');
    while let Some(i) = rest.find('<') {
        if i > 0 {
            open.last_mut().unwrap().kids.push(Node::Text(plain(&rest[..i])));
        }
        rest = &rest[i..];
        let skip = |rest: &'_ str, end: &str| rest.find(end).map(|n| n + end.len()).ok_or("the XML ends in the middle".to_string());
        if rest.starts_with("<!--") {
            rest = &rest[skip(rest, "-->")?..];
        } else if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let n = r.find("]]>").ok_or("the XML ends in the middle")?;
            open.last_mut().unwrap().kids.push(Node::Text(r[..n].into()));
            rest = &r[n + 3..];
        } else if rest.starts_with("<?") || rest.starts_with("<!") {
            rest = &rest[skip(rest, ">")?..];
        } else if rest.starts_with("</") {
            rest = &rest[skip(rest, ">")?..];
            if open.len() < 2 {
                return Err("the XML closes more than it opens".into());
            }
            let t = open.pop().unwrap();
            open.last_mut().unwrap().kids.push(Node::Tag(t));
        } else {
            // A > may stand in quotes.
            let (mut quote, mut end) = (None, None);
            for (k, c) in rest.char_indices() {
                match (quote, c) { (None, '>') => { end = Some(k); break; } (None, '"' | '\'') => quote = Some(c), (Some(q), c) if q == c => quote = None, _ => {} }
            }
            let end = end.ok_or("the XML ends in the middle")?;
            let (inner, alone) = rest[1..end].strip_suffix('/').map_or((&rest[1..end], false), |r| (r, true));
            let (name, mut a) = inner.split_at(inner.find(char::is_whitespace).unwrap_or(inner.len()));
            let mut t = Tag { name: name.into(), ..Tag::default() };
            while let Some((k, r)) = a.split_once('=') {
                let r = r.trim_start();
                let Some(q) = r.chars().next().filter(|c| matches!(c, '"' | '\'')) else { break };
                let Some(n) = r[1..].find(q) else { break };
                t.attrs.push((k.trim().into(), plain(&r[1..n + 1])));
                a = &r[n + 2..];
            }
            rest = &rest[end + 1..];
            if alone {
                open.last_mut().unwrap().kids.push(Node::Tag(t));
            } else if open.len() > 400 {
                return Err("the XML is nested too deeply".into());
            } else {
                open.push(t);
            }
        }
    }
    if open.len() > 1 {
        return Err(format!("the XML never closes {}", open.last().unwrap().name));
    }
    open.pop().unwrap().kids.into_iter().find_map(|k| if let Node::Tag(t) = k { Some(t) } else { None }).ok_or("there is no XML in it".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    // spec: web.xml
    #[test]
    fn trees() {
        let t = parse("<?xml version='1.0'?><!DOCTYPE x><a k=\"1 > 0 &amp; more\"><b>x&#233;<![CDATA[<raw>]]></b><!-- no --><c/></a>").unwrap();
        assert_eq!((t.get("k"), t.child("b").unwrap().text().as_str(), t.tags().count()), (Some("1 > 0 & more"), "xé<raw>", 2));
        for bad in ["", "<a>", "</a>", "<a", "<a><b></a>x</b></c></d>", "<!--"] { assert!(parse(bad).is_err(), "{bad}"); }
    }
}
