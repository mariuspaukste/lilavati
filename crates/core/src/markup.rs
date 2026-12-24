//! The still version of web content. Everyday HTML and CSS (text, lists,
//! tables, boxes, rows) is laid out here, so it looks the same on the page and
//! in a PDF. Anything else sets `foreign`: the web page then runs the real
//! thing in a frame, and paper gets the best stand-in we can draw.
use crate::lang::Lang;
use crate::art::{label, place, Ink, Mark, Prim, Tip};
use crate::font::{wrap, Face};
use crate::image::{base64, size};
use crate::model::*;
use crate::rich::{set_lines, Column, Look, Run};
use std::rc::Rc;

const MAX: usize = 20_000;
const VOID: [&str; 12] = ["br", "hr", "img", "input", "meta", "link", "source", "track", "wbr", "col", "area", "base"];
const BLOCKS: [&str; 27] = [
    "p", "div", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "li", "table", "hr", "pre", "blockquote", "section", "article", "header", "footer", "main", "figure",
    "figcaption", "address", "nav", "aside", "dl", "dd",
];

#[derive(Debug, Default)]
pub(crate) struct El {
    pub tag: String,
    attrs: Vec<(String, String)>,
    kids: Vec<Item>,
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
    fn text(&self) -> String {
        self.kids.iter().map(|k| match k {
            Item::Text(t) => t.clone(),
            Item::El(e) => e.text(),
        }).collect()
    }
}

fn decode(s: &str) -> String {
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
            const NAMED: [(&str, char); 24] = [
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

/// Forgiving, like a browser: unclosed tags close themselves.
fn parse(s: &str) -> El {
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
        let mut e = El { tag, attrs, kids: vec![] };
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

/// One step of a selector: tag, id and classes.
#[derive(Default, Clone)]
struct Step {
    tag: String,
    id: String,
    classes: Vec<String>,
}
struct Rule {
    steps: Vec<Step>,
    weight: (usize, usize, usize),
    body: Vec<(String, String)>,
}
impl Step {
    fn fits(&self, e: &El) -> bool {
        (self.tag.is_empty() || self.tag == e.tag)
            && (self.id.is_empty() || e.get("id") == Some(&self.id))
            && self.classes.iter().all(|c| e.get("class").is_some_and(|k| k.split_whitespace().any(|x| x == c)))
    }
}
pub(crate) fn declarations(s: &str) -> Vec<(String, String)> {
    s.split(';').filter_map(|d| d.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().trim_end_matches("!important").trim().to_string())).collect()
}
/// Plain selectors only. Returns whether anything had to be left out.
fn rules(css: &str, to: &mut Vec<Rule>) -> bool {
    let mut css = css.to_string();
    while let Some(i) = css.find("/*") {
        let e = css[i..].find("*/").map_or(css.len(), |e| i + e + 2);
        css.replace_range(i..e, "");
    }
    let mut left = false;
    let mut rest = &*css;
    while let Some((sel, r)) = rest.split_once('{') {
        if sel.trim_start().starts_with('@') {
            // Skip a whole nested block.
            left = true;
            let mut depth = 1;
            let end = r.char_indices().find(|c| {
                depth += (c.1 == '{') as i32 - (c.1 == '}') as i32;
                depth == 0
            });
            rest = end.map_or("", |e| &r[e.0 + 1..]);
            continue;
        }
        let (body, r) = r.split_once('}').unwrap_or((r, ""));
        rest = r;
        let body = declarations(body);
        for sel in sel.split(',') {
            if sel.contains([':', '>', '+', '~', '[', '*']) {
                left = true;
                continue;
            }
            let steps: Vec<Step> = sel
                .split_whitespace()
                .map(|p| {
                    let mut s = Step::default();
                    let mut cuts: Vec<usize> = p.char_indices().filter(|c| ".#".contains(c.1)).map(|c| c.0).collect();
                    cuts.push(p.len());
                    s.tag = p[..cuts[0]].to_ascii_lowercase();
                    for w in cuts.windows(2) {
                        let name = p[w[0] + 1..w[1]].to_string();
                        if p[w[0]..].starts_with('#') { s.id = name } else { s.classes.push(name) }
                    }
                    s
                })
                .collect();
            let n = |f: fn(&Step) -> usize| steps.iter().map(f).sum();
            let weight = (n(|s| !s.id.is_empty() as usize), n(|s| s.classes.len()), n(|s| !s.tag.is_empty() as usize));
            to.push(Rule { steps, weight, body: body.clone() });
        }
    }
    left
}

pub(crate) fn color(s: &str) -> Option<Color> {
    let s = s.trim().to_ascii_lowercase();
    if let Ok(c) = Color::parse(&s) {
        return Some(c);
    }
    if let Some(a) = s.strip_prefix("rgba(").or(s.strip_prefix("rgb(")) {
        let v: Vec<f32> = a.trim_end_matches(')').split([',', ' ', '/']).filter(|p| !p.is_empty()).map(|p| if let Some(x) = p.strip_suffix('%') { x.parse::<f32>().map(|n| n / 100.0) } else { p.parse() }.unwrap_or(0.0)).collect();
        let [r, g, b] = v[..].first_chunk::<3>()?.map(|c| c.clamp(0.0, 255.0) as u32);
        return Some(Color(r << 24 | g << 16 | b << 8 | (v.get(3).unwrap_or(&1.0).clamp(0.0, 1.0) * 255.0).round() as u32));
    }
    const NAMES: [(&str, u32); 26] = [
        ("black", 0), ("white", 0xffffff), ("red", 0xff0000), ("green", 0x008000), ("blue", 0x0000ff), ("gray", 0x808080), ("grey", 0x808080), ("silver", 0xc0c0c0), ("orange", 0xffa500),
        ("yellow", 0xffff00), ("purple", 0x800080), ("teal", 0x008080), ("navy", 0x000080), ("maroon", 0x800000), ("olive", 0x808000), ("lime", 0x00ff00), ("aqua", 0x00ffff), ("cyan", 0x00ffff),
        ("pink", 0xffc0cb), ("brown", 0xa52a2a), ("gold", 0xffd700), ("tomato", 0xff6347), ("crimson", 0xdc143c), ("lightgray", 0xd3d3d3), ("lightgrey", 0xd3d3d3), ("whitesmoke", 0xf5f5f5),
    ];
    NAMES.iter().find(|n| n.0 == s).map(|n| Color(n.1 << 8 | 0xFF))
}
/// "1px solid #ccc" as a width and a color.
fn edge(v: &str, size: f32, ink: Color) -> (f32, Color) {
    let (mut w, mut c) = (1.0, ink);
    for p in v.split_whitespace() {
        if ["none", "0", "0px", "hidden"].contains(&p) {
            return (0.0, c);
        }
        w = length(p, size, 0.0).unwrap_or(w);
        c = color(p).unwrap_or(c);
    }
    (w, c)
}
/// A length in pixels. Percentages are of `whole`.
fn length(s: &str, em: f32, whole: f32) -> Option<f32> {
    let s = s.trim();
    let n = s.find(|c: char| c.is_ascii_alphabetic() || c == '%').unwrap_or(s.len());
    let v: f32 = s[..n].parse().ok().filter(|v: &f32| v.is_finite() && v.abs() < 1e5)?;
    Some(match &s[n..] {
        "" | "px" => v,
        "em" => v * em,
        "rem" => v * 16.0,
        "pt" => v / 0.75,
        "cm" => v * 96.0 / 2.54,
        "mm" => v * 96.0 / 25.4,
        "%" => v / 100.0 * whole,
        _ => return None,
    })
}

#[derive(Clone)]
struct Style {
    look: Look,
    align: u8,
    leading: f32,
    pre: bool,
    upper: bool,
    /// Least lines before and after the end of a page.
    lines: [u8; 2],
}
#[derive(Clone, Copy, PartialEq)]
enum Show {
    None,
    Inline,
    Block,
    Row,
}
#[derive(Clone)]
struct Shape {
    show: Show,
    margin: [f32; 4],
    pad: [f32; 4],
    border: [(f32, Color); 4],
    back: Color,
    radius: f32,
    width: Option<f32>,
    height: f32,
    grow: f32,
    gap: f32,
    /// Where a table cell puts what it holds: 0 top, 0.5 middle, 1 bottom.
    fall: Option<f32>,
    /// Center a box narrower than its room.
    middle: bool,
    between: bool,
    /// Whether a page ends before, after and inside it: yes, no, or as it comes.
    before: Option<bool>,
    after: Option<bool>,
    whole: bool,
}

struct Page<'a> {
    assets: &'a mut Vec<Rc<str>>,
    paper: Option<Rc<Lang>>,
    rules: Vec<Rule>,
    foreign: bool,
    paging: Paging,
    /// Above zero while measuring, and inside of what is side by side.
    quiet: u32,
}

/// What HTML looks like without a browser.
pub(crate) struct Still {
    pub art: Vec<Mark>,
    pub height: f32,
    /// Whether a browser would show more than this.
    pub foreign: bool,
    pub paging: Paging,
}

/// What a rule about the end of a page asks for.
fn breaks(v: &str) -> Option<bool> {
    match v {
        "page" | "always" | "left" | "right" | "recto" | "verso" => Some(true),
        "avoid" | "avoid-page" => Some(false),
        _ => None,
    }
}

pub(crate) fn still(html: &str, w: f32, ink: Color, paper: Option<Rc<Lang>>, assets: &mut Vec<Rc<str>>) -> Still {
    let root = parse(html);
    let mut p = Page { assets, paper, rules: vec![], foreign: false, paging: Paging::default(), quiet: 0 };
    p.collect(&root);
    p.rules.sort_by_key(|r| r.weight);
    let look = Look { face: Face::default(), size: 16.0, color: ink, link: "".into(), back: Color(0), under: false };
    let base = Style { look, align: 0, leading: 1.4, pre: false, upper: false, lines: [2, 2] };
    let mut art = vec![];
    let height = p.fill(&root, &base, 0.0, 0.0, w, &mut art, &mut vec![]);
    Still { art, height, foreign: p.foreign, paging: p.paging }
}

pub(crate) fn shift(m: &mut [Mark], dx: f32, dy: f32) {
    if dx != 0.0 || dy != 0.0 {
        let mut n = crate::props::blank("rect").unwrap();
        (n.x, n.y) = (dx, dy);
        m.iter_mut().for_each(|m| *m = place(m, &n));
    }
}
/// How far right the marks reach.
fn reach(m: &[Mark]) -> f32 {
    m.iter().map(|m| match &m.prim {
        Prim::Text { x, s, size, face, .. } => x + face.width(s, *size),
        Prim::Rect { x, w, .. } | Prim::Image { x, w, .. } | Prim::Ellipse { x, w, .. } => x + w,
        Prim::Path { pts, .. } => pts.iter().map(|p| p[0]).fold(0.0, f32::max),
    }).fold(0.0, f32::max)
}

impl<'a> Page<'a> {
    fn collect(&mut self, e: &El) {
        for k in e.els() {
            if k.tag == "style" {
                self.foreign |= rules(&k.text(), &mut self.rules);
            } else {
                self.collect(k);
            }
        }
    }

    fn style(&mut self, e: &El, up: &Style, room: f32, path: &[&'a El]) -> (Style, Shape) {
        let mut st = up.clone();
        st.look.back = Color(0);
        let t = &*e.tag;
        let mut b = Shape {
            fall: None,
            show: if BLOCKS.contains(&t) { Show::Block } else { Show::Inline },
            margin: [0.0; 4], pad: [0.0; 4], border: [(0.0, st.look.color); 4], back: Color(0), radius: 0.0, width: None, height: 0.0, grow: 0.0, gap: 0.0, middle: false, between: false, before: None, after: None, whole: false,
        };
        let mut size = st.look.size;
        let mut outer = 0.0;
        match t {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                b.after = Some(false);
                let i = (t.as_bytes()[1] - b'1') as usize;
                size *= [2.0, 1.5, 1.17, 1.0, 0.83, 0.67][i];
                outer = [0.67, 0.83, 1.0, 1.33, 1.67, 2.33][i];
                st.look.face.bold = true;
                st.leading = st.leading.min(1.25);
            }
            "p" | "blockquote" | "figure" | "dl" | "pre" => outer = 1.0,
            "ul" | "ol" => {
                outer = if path.iter().any(|p| p.tag == "li") { 0.0 } else { 1.0 };
                b.pad[3] = 28.0;
            }
            "b" | "strong" | "th" => st.look.face.bold = true,
            "i" | "em" | "cite" | "var" | "address" => st.look.face.italic = true,
            "code" | "kbd" | "samp" => st.look.face.font = 2,
            "u" | "ins" => st.look.under = true,
            "small" => size *= 0.83,
            "big" => size *= 1.2,
            "mark" => st.look.back = Color(0xfff0_7aff),
            "a" => {
                if let Some(h) = e.get("href").filter(|h| !h.is_empty() && crate::props::safe_link(h)) {
                    st.look.link = h.into();
                    st.look.color = Color(0x1a56_c4ff);
                }
            }
            "center" => (b.show, st.align) = (Show::Block, 1),
            "script" | "style" | "head" | "title" | "template" | "noscript" | "datalist" => b.show = Show::None,
            "span" | "br" | "img" | "td" | "tr" | "thead" | "tbody" | "tfoot" | "caption" | "body" | "html" | "abbr" | "time" | "wbr" | "dt" | "label" | "font" | "col" | "colgroup" | "sub" | "sup" | "s" | "q" => {}
            t if BLOCKS.contains(&t) => {}
            // Decided by what is in it.
            "svg" => {}
            _ => self.foreign = true,
        }
        if t == "script" || e.attrs.iter().any(|a| a.0.starts_with("on")) {
            self.foreign = true;
        }
        if ["body", "html", "dt"].contains(&t) {
            b.show = Show::Block;
        }
        if t == "pre" {
            (st.pre, st.look.face.font) = (true, 2);
        }
        if t == "blockquote" || t == "figure" {
            (b.margin[1], b.margin[3]) = (28.0, 28.0);
        }
        if t == "dd" {
            b.margin[3] = 28.0;
        }
        if t == "td" || t == "th" {
            b.pad = [2.0; 4];
            st.align = if t == "th" { 1 } else { up.align };
        }
        if let Some(a) = e.get("align").and_then(|a| ["left", "center", "right"].iter().position(|x| *x == a)) {
            st.align = a as u8;
        }
        let mut css: Vec<(String, String)> = vec![];
        for r in &self.rules {
            let mut at = path.len();
            let (last, before) = r.steps.split_last().unwrap_or((&ANY, &[]));
            let hit = !r.steps.is_empty() && last.fits(e) && before.iter().rev().all(|s| {
                while at > 0 {
                    at -= 1;
                    if s.fits(path[at]) {
                        return true;
                    }
                }
                false
            });
            if hit {
                css.extend(r.body.iter().cloned());
            }
        }
        css.extend(e.get("style").map(declarations).unwrap_or_default());
        // Other lengths may be counted in letter sizes, so that comes first.
        for (_, v) in css.iter().filter(|c| c.0 == "font-size") {
            size = length(v, up.look.size, up.look.size).unwrap_or(size).clamp(1.0, 1000.0);
        }
        st.look.size = size;
        (b.margin[0], b.margin[2]) = (outer * size, outer * size);
        let sides = |v: &str, to: &mut [f32; 4]| {
            let l: Vec<f32> = v.split_whitespace().map(|p| length(p, size, room).unwrap_or(0.0)).collect();
            *to = match l[..] {
                [a] => [a; 4],
                [a, b] => [a, b, a, b],
                [a, b, c] => [a, b, c, b],
                [a, b, c, d] => [a, b, c, d],
                _ => *to,
            };
        };
        const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];
        let mut foreign = false;
        for (k, v) in &css {
            let v = &**v;
            match &**k {
                "font-size" => {}
                "color" => st.look.color = color(v).unwrap_or(st.look.color),
                "background" | "background-color" => match color(v) {
                    Some(c) => b.back = c,
                    None => foreign = true,
                },
                "font-weight" => st.look.face.bold = v == "bold" || v == "bolder" || v.parse::<f32>().is_ok_and(|n| n >= 600.0),
                "font-style" => st.look.face.italic = v != "normal",
                "font-family" => {
                    let v = v.to_ascii_lowercase();
                    st.look.face.font = if v.contains("mono") || v.contains("courier") { 2 } else if v.contains("sans") || v.contains("arial") || v.contains("helvetica") { 0 } else if ["serif", "georgia", "times"].iter().any(|f| v.contains(f)) { 1 } else { 0 };
                }
                "vertical-align" => b.fall = Some(match v { "top" => 0.0, "bottom" => 1.0, _ => 0.5 }),
                "text-align" => st.align = ["left", "center", "right"].iter().position(|x| *x == v).unwrap_or(0) as u8,
                "text-decoration" => st.look.under = v.contains("underline"),
                "text-transform" => st.upper = v == "uppercase",
                "line-height" => st.leading = v.parse().ok().or_else(|| length(v, size, size).map(|l| l / size)).unwrap_or(st.leading).clamp(0.5, 5.0),
                "white-space" => st.pre = v.starts_with("pre"),
                "margin" => {
                    sides(v, &mut b.margin);
                    b.middle = v.contains("auto");
                }
                "padding" => sides(v, &mut b.pad),
                "border" => b.border = [edge(v, size, st.look.color); 4],
                "border-radius" => b.radius = length(v, size, 40.0).unwrap_or(0.0),
                "border-color" => b.border.iter_mut().for_each(|e| e.1 = color(v).unwrap_or(e.1)),
                "width" => b.width = length(v, size, room),
                "max-width" => b.width = length(v, size, room).filter(|w| *w < room).or(b.width),
                "min-height" | "height" => b.height = length(v, size, 0.0).unwrap_or(0.0),
                "flex" => b.grow = v.split_whitespace().next().and_then(|n| n.parse().ok()).unwrap_or(0.0),
                "flex-grow" => b.grow = v.parse().unwrap_or(0.0),
                "gap" => b.gap = length(v, size, room).unwrap_or(0.0),
                "justify-content" => b.between = v == "space-between",
                "display" => {
                    b.show = match v {
                        "none" => Show::None,
                        "block" | "list-item" | "flow-root" => Show::Block,
                        "flex" => Show::Row,
                        "inline" => Show::Inline,
                        _ => {
                            foreign = true;
                            b.show
                        }
                    }
                }
                // Tables here always share their borders, and boxes include theirs.
                "border-collapse" | "border-spacing" | "box-sizing" | "list-style" | "list-style-type" | "align-items" | "font-variant-numeric" => {}
                "break-inside" | "page-break-inside" => b.whole = v.starts_with("avoid"),
                "break-before" | "page-break-before" => b.before = breaks(v),
                "break-after" | "page-break-after" => b.after = breaks(v),
                "orphans" => st.lines[0] = v.parse().unwrap_or(2).clamp(1, 99),
                "widows" => st.lines[1] = v.parse().unwrap_or(2).clamp(1, 99),
                k => {
                    let side = |p: &str| k.strip_prefix(p).and_then(|s| SIDES.iter().position(|x| *x == s));
                    if let Some(i) = side("margin-") {
                        b.margin[i] = length(v, size, room).unwrap_or(0.0);
                        b.middle |= v == "auto";
                    } else if let Some(i) = side("padding-") {
                        b.pad[i] = length(v, size, room).unwrap_or(0.0);
                    } else if let Some((i, part)) = k.strip_prefix("border-").and_then(|r| r.split_once('-')).and_then(|(s, p)| Some((SIDES.iter().position(|x| *x == s)?, p))) {
                        match part {
                            "color" => b.border[i].1 = color(v).unwrap_or(b.border[i].1),
                            "width" => b.border[i].0 = length(v, size, 0.0).unwrap_or(0.0),
                            "style" => {}
                            _ => foreign = true,
                        }
                    } else if let Some(i) = side("border-") {
                        b.border[i] = edge(v, size, st.look.color);
                    } else {
                        foreign = true;
                    }
                }
            }
        }
        self.foreign |= foreign;
        if b.show == Show::Inline && b.back.visible() {
            st.look.back = b.back;
        }
        (st, b)
    }

    /// A box with everything in it, `w` wide at most. Returns its height.
    fn boxed(&mut self, e: &'a El, st: &Style, b: &Shape, x: f32, y: f32, w: f32, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> f32 {
        let at = out.len();
        let (bw, pad) = (b.border.map(|e| e.0), b.pad);
        let inner = (w - pad[1] - pad[3] - bw[1] - bw[3]).max(1.0);
        path.push(e);
        let (ix, iy) = (x + pad[3] + bw[3], y + pad[0] + bw[0]);
        let ih = match &*e.tag {
            "table" => self.table(e, st, ix, iy, inner, b.width.is_some(), out, path),
            "hr" => 1.0,
            _ if b.show == Show::Row => self.row(e, st, b, ix, iy, inner, out, path),
            _ => self.fill(e, st, ix, iy, inner, out, path),
        };
        path.pop();
        let h = (ih + pad[0] + pad[2] + bw[0] + bw[2]).max(b.height);
        self.frame(b, x, y, w, h, at, out);
        if e.tag == "hr" && bw == [0.0; 4] && !b.back.visible() {
            out.push(Prim::Rect { x, y, w, h: 1.0, r: 0.0, ink: Ink::fill(0xb8bc_c4ff) }.into());
        }
        h
    }
    /// Background and borders go under what was drawn since `at`.
    fn frame(&self, b: &Shape, x: f32, y: f32, w: f32, h: f32, at: usize, out: &mut Vec<Mark>) {
        let mut under: Vec<Mark> = vec![];
        let e = b.border;
        let even = e.iter().all(|x| *x == e[0]) && e[0].0 > 0.0;
        if b.back.visible() || even {
            let d = if even { e[0].0 / 2.0 } else { 0.0 };
            let ink = Ink { fill: b.back, stroke: if even { e[0].1 } else { Color(0) }, width: e[0].0, dash: 0.0 };
            under.push(Prim::Rect { x: x + d, y: y + d, w: w - 2.0 * d, h: h - 2.0 * d, r: b.radius, ink }.into());
        }
        if !even {
            let bars = [(x, y, w, e[0].0), (x + w - e[1].0, y, e[1].0, h), (x, y + h - e[2].0, w, e[2].0), (x, y, e[3].0, h)];
            for (s, (x, y, w, h)) in e.iter().zip(bars).filter(|(s, _)| s.0 > 0.0) {
                under.push(Prim::Rect { x, y, w, h, r: 0.0, ink: Ink::fill(s.1 .0) }.into());
            }
        }
        out.splice(at..at, under);
    }

    /// Everything inside `e`, from the top down. Returns the height.
    fn fill(&mut self, e: &'a El, st: &Style, x: f32, y: f32, w: f32, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> f32 {
        let top = y;
        let mut y = y;
        // Margins between neighbours overlap, and vanish at the edges of the page.
        let mut gap = 0.0f32;
        let mut runs: Vec<Run> = vec![];
        let edge = path.is_empty();
        let mut first = edge;
        // Top of what has to stay with the next one.
        let mut stays: Option<f32> = None;
        let mut nr = e.get("start").and_then(|s| s.parse::<i32>().ok()).unwrap_or(1);
        let col = Column { x, width: w, align: st.align, leading: st.leading };
        for k in &e.kids {
            match k {
                Item::Text(t) => self.words(t, st, &mut runs),
                Item::El(k) => {
                    let (s, b) = self.style(k, st, w, path);
                    if b.show == Show::None {
                        continue;
                    }
                    let solid = ["img", "video", "audio", "iframe", "canvas", "svg", "object", "embed", "input", "select", "textarea", "button", "progress", "meter"].contains(&&*k.tag);
                    if b.show == Show::Inline && k.tag != "table" && !solid && !self.holds_blocks(k) {
                        self.inline(k, &s, w, &mut runs, path);
                        continue;
                    }
                    if self.flush(&mut runs, st, &col, &mut y, &mut gap, first, out, &mut stays) {
                        first = false;
                    }
                    gap = if first { 0.0 } else { gap.max(b.margin[0]) };
                    y += gap;
                    let room = (w - b.margin[1] - b.margin[3]).max(1.0);
                    let bw = if solid { room } else { b.width.unwrap_or(room).min(room) };
                    let bx = x + if b.middle && bw < room { (w - bw) / 2.0 } else { b.margin[3] };
                    let start = y;
                    self.begins(y, &mut stays, &b);
                    if solid {
                        y += self.solid(k, &s, &b, bx, y, room, out);
                    } else {
                        if k.tag == "li" {
                            let mark = if e.tag == "ol" { format!("{nr}.") } else { "•".into() };
                            nr = nr.saturating_add(1);
                            let c = Column { x: bx, width: bw, align: 0, leading: s.leading };
                            let count = out.len();
                            set_lines(&[], &s.look, &c, y + b.pad[0], Some(&mark), out);
                            debug_assert!(out.len() > count);
                        }
                        y += self.boxed(k, &s, &b, bx, y, bw, out, path);
                    }
                    self.ends(start, y, &b, solid, &mut stays);
                    gap = b.margin[2];
                    first = false;
                }
            }
        }
        self.flush(&mut runs, st, &col, &mut y, &mut gap, first, out, &mut stays);
        if !edge {
            y += gap;
        }
        y - top
    }
    /// A block begins at `y`.
    fn begins(&mut self, y: f32, stays: &mut Option<f32>, b: &Shape) {
        if self.quiet > 0 {
            return;
        }
        if b.before == Some(true) {
            *stays = None;
            self.paging.must.push(y);
        }
        self.paging.can.push(y);
        if b.before == Some(false) {
            self.paging.no.push([y - 1.0, y + 1.0]);
        }
        if let Some(top) = stays.take() {
            self.paging.no.push([top, y + 1.0]);
        }
        // Not between the edge of a box and what is in it.
        let edge = b.pad[0] + b.border[0].0;
        if edge > 0.0 {
            self.paging.no.push([y, y + edge + 1.0]);
        }
    }
    fn ends(&mut self, start: f32, y: f32, b: &Shape, solid: bool, stays: &mut Option<f32>) {
        if self.quiet > 0 {
            return;
        }
        if solid || b.whole {
            self.paging.no.push([start, y]);
        }
        match b.after {
            Some(true) => self.paging.must.push(y),
            Some(false) => *stays = Some(start),
            None => {}
        }
    }
    /// Set the words so far as lines, and say where they may be divided.
    #[allow(clippy::too_many_arguments)]
    fn flush(&mut self, runs: &mut Vec<Run>, st: &Style, at: &Column, y: &mut f32, gap: &mut f32, first: bool, out: &mut Vec<Mark>, stays: &mut Option<f32>) -> bool {
        let top = *y + if first { 0.0 } else { *gap };
        if !flush(runs, st, at, y, gap, first, out) {
            return false;
        }
        if self.quiet == 0 {
            let line = st.look.size * st.leading;
            self.paging.can.push(top);
            self.paging.no.push([top, (top + line * (st.lines[0] as f32 - 0.5)).min(*y)]);
            self.paging.no.push([(*y - line * (st.lines[1] as f32 - 0.5)).max(top), *y]);
            if let Some(from) = stays.take() {
                self.paging.no.push([from, top + 1.0]);
            }
        }
        true
    }
    /// Inline elements with blocks inside act as blocks.
    fn holds_blocks(&self, e: &El) -> bool {
        e.els().any(|k| BLOCKS.contains(&&*k.tag) || ["img", "video", "iframe", "canvas", "svg", "button"].contains(&&*k.tag) || self.holds_blocks(k))
    }
    fn words(&self, t: &str, st: &Style, runs: &mut Vec<Run>) {
        let t = if st.upper { t.to_uppercase() } else { t.to_string() };
        if st.pre {
            return runs.push((t.replace('\t', "    ").replace(' ', "\u{a0}"), st.look.clone()));
        }
        // Any space is one space, and none at the start of a line.
        let mut s = String::new();
        let mut gap = runs.last().is_none_or(|r| r.0.ends_with([' ', '\n']));
        for c in t.chars() {
            if c.is_ascii_whitespace() {
                if !gap {
                    s.push(' ');
                }
                gap = true;
            } else {
                s.push(c);
                gap = false;
            }
        }
        if !s.is_empty() {
            runs.push((s, st.look.clone()));
        }
    }
    fn inline(&mut self, e: &'a El, st: &Style, w: f32, runs: &mut Vec<Run>, path: &mut Vec<&'a El>) {
        if e.tag == "br" {
            return runs.push(("\n".into(), st.look.clone()));
        }
        path.push(e);
        for k in &e.kids {
            match k {
                Item::Text(t) => self.words(t, st, runs),
                Item::El(k) => {
                    let (s, b) = self.style(k, st, w, path);
                    if b.show != Show::None {
                        self.inline(k, &s, w, runs, path);
                    }
                }
            }
        }
        path.pop();
    }

    /// Children side by side.
    fn row(&mut self, e: &'a El, st: &Style, b: &Shape, x: f32, y: f32, w: f32, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> f32 {
        let kids: Vec<(&'a El, Style, Shape)> = e.els().map(|k| (k, self.style(k, st, w, path))).map(|(k, (s, b))| (k, s, b)).filter(|k| k.2.show != Show::None).collect();
        let n = kids.len().max(1) as f32;
        self.quiet += 1;
        let mut wide: Vec<f32> = kids.iter().map(|(k, s, b)| {
            let side = b.margin[1] + b.margin[3];
            side + if let Some(w) = b.width { w } else if b.grow > 0.0 { 0.0 } else {
                let mut m = vec![];
                let free = Shape { back: Color(0), border: b.border.map(|e| (e.0, Color(0))), ..b.clone() };
                self.boxed(k, &Style { align: 0, ..s.clone() }, &free, 0.0, 0.0, 1e5, &mut m, path);
                reach(&m.into_iter().filter(|m| !matches!(m.prim, Prim::Rect { w, .. } if w > 9e4)).collect::<Vec<_>>()) + b.pad[1] + b.border[1].0 + 1.0
            }
        }).collect();
        let room = w - b.gap * (n - 1.0);
        let (sum, grow) = (wide.iter().sum::<f32>(), kids.iter().map(|k| k.2.grow).sum::<f32>());
        if sum > room {
            wide.iter_mut().for_each(|v| *v *= room / sum);
        } else if grow > 0.0 {
            wide.iter_mut().zip(&kids).for_each(|(v, k)| *v += (room - sum) * k.2.grow / grow);
        }
        let spread = if b.between && grow == 0.0 && n > 1.0 { (room - sum).max(0.0) / (n - 1.0) } else { 0.0 };
        let mut cx = x;
        let mut tall = 0.0f32;
        let mut cells = vec![];
        for ((k, s, kb), cw) in kids.iter().zip(&wide) {
            let bw = (cw - kb.margin[1] - kb.margin[3]).max(1.0);
            let mut m = vec![];
            let plain = Shape { back: Color(0), border: kb.border.map(|e| (e.0, Color(0))), ..kb.clone() };
            let h = self.boxed(k, s, &plain, cx + kb.margin[3], y + kb.margin[0], bw, &mut m, path);
            tall = tall.max(h + kb.margin[0] + kb.margin[2]);
            cells.push((m, cx + kb.margin[3], bw, kb));
            cx += cw + b.gap + spread;
        }
        // Boxes in a row are equally tall.
        for (m, bx, bw, kb) in cells {
            let at = out.len();
            out.extend(m);
            self.frame(kb, bx, y + kb.margin[0], bw, tall - kb.margin[0] - kb.margin[2], at, out);
        }
        self.quiet -= 1;
        if self.quiet == 0 {
            self.paging.no.push([y, y + tall]);
        }
        tall
    }

    #[allow(clippy::too_many_arguments)]
    fn table(&mut self, e: &'a El, st: &Style, x: f32, y: f32, w: f32, full: bool, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> f32 {
        // With the columns and rows it covers, and the column it begins in.
        type Cell<'b> = (&'b El, Style, Shape, usize, usize, usize);
        let mut rows: Vec<Vec<Cell<'a>>> = vec![];
        let lines = e.get("border").is_some_and(|b| b != "0");
        let own = e.get("width").is_some() || full;
        // Rows in the order they show: footers last, wherever they were written.
        let mut lines_of: Vec<(&'a El, Style, Shape, Vec<&'a El>)> = vec![];
        let mut feet = vec![];
        let mut here = path.clone();
        here.push(e);
        for k in e.els() {
            let (s, b) = self.style(k, st, w, &here);
            if k.tag == "tr" {
                lines_of.push((k, s, b, here.clone()));
            } else if ["thead", "tbody", "tfoot"].contains(&&*k.tag) {
                let mut s = s;
                s.look.back = b.back;
                let mut inside = here.clone();
                inside.push(k);
                for r in k.els().filter(|r| r.tag == "tr") {
                    let (mut rs, rb) = self.style(r, &s, w, &inside);
                    rs.look.back = b.back;
                    if k.tag == "tfoot" { &mut feet } else { &mut lines_of }.push((r, rs, rb, inside.clone()));
                }
            }
        }
        let lead = e.els().filter(|k| k.tag == "thead").flat_map(|k| k.els()).filter(|r| r.tag == "tr").count();
        lines_of.extend(feet);
        let asked: Vec<(Option<bool>, Option<bool>)> = lines_of.iter().map(|l| (l.2.before, l.2.after)).collect();
        for (r, mut s, b, mut p) in lines_of {
            // A row's color shows behind its cells, and a group's behind its rows.
            let behind = if b.back.visible() { b.back } else { s.look.back };
            s.look.back = Color(0);
            p.push(r);
            rows.push(r.els().filter(|c| c.tag == "td" || c.tag == "th").map(|c| {
                let (cs, mut cb) = self.style(c, &s, w, &p);
                if !cb.back.visible() {
                    cb.back = behind;
                }
                for (have, row) in cb.border.iter_mut().zip([b.border[0], (0.0, Color(0)), b.border[2], (0.0, Color(0))]) {
                    if have.0 == 0.0 {
                        *have = row;
                    }
                }
                if lines && cb.border[0].0 == 0.0 {
                    cb.border = [(1.0, Color(0x9aa0_aaff)); 4];
                }
                (c, cs, cb, c.get("colspan").and_then(|n| n.parse().ok()).unwrap_or(1usize).clamp(1, 50), c.get("rowspan").and_then(|n| n.parse().ok()).unwrap_or(1usize), 0)
            }).collect());
        }
        // Cells from rows above take places in the rows they reach into.
        let count = rows.len();
        let mut busy: Vec<usize> = vec![];
        for (at, r) in rows.iter_mut().enumerate() {
            let mut i = 0;
            for c in r.iter_mut() {
                while busy.get(i).is_some_and(|b| *b > at) {
                    i += 1;
                }
                c.4 = if c.4 == 0 { count - at } else { c.4.min(count - at) };
                c.5 = i;
                if busy.len() < i + c.3 {
                    busy.resize(i + c.3, 0);
                }
                busy[i..i + c.3].fill(at + c.4);
                i += c.3;
            }
        }
        let n = rows.iter().flatten().map(|c| c.5 + c.3).max().unwrap_or(0usize);
        if n == 0 || path.iter().filter(|p| p.tag == "table").count() > 4 {
            return 0.0;
        }
        self.quiet += 1;
        // The least and the most each column could use.
        let (mut least, mut most) = (vec![0.0f32; n], vec![0.0f32; n]);
        // Columns with a width of their own keep it while the others share the rest.
        let mut set = vec![0.0f32; n];
        for r in &rows {
            for (c, s, b, span, _, i) in r {
                let i = *i;
                let side = b.pad[1] + b.pad[3] + b.border[1].0.max(b.border[3].0);
                let s = Style { align: 0, ..s.clone() };
                for (to, room) in [(&mut least, 1.0), (&mut most, 1e5)] {
                    let mut m = vec![];
                    self.fill(c, &s, 0.0, 0.0, room, &mut m, path);
                    let need = b.width.filter(|_| room > 1.0).unwrap_or(reach(&m).min(5e4) + side + 0.5) / *span as f32;
                    to[i..(i + span).min(n)].iter_mut().for_each(|v| *v = v.max(need));
                }
                if let (Some(w), 1, true) = (b.width, *span, i < n) {
                    set[i] = set[i].max(w);
                }
            }
        }
        for i in 0..n {
            if set[i] > 0.0 {
                most[i] = set[i].max(least[i]);
            }
        }
        let set: Vec<bool> = set.iter().map(|s| *s > 0.0).collect();
        let (lo, hi) = (least.iter().sum::<f32>(), most.iter().sum::<f32>());
        let target = if own { w } else { hi.min(w) };
        let cols: Vec<f32> = if hi <= target {
            let own: f32 = most.iter().zip(&set).filter(|s| *s.1).map(|m| m.0).sum();
            let k = if own < hi - 1.0 { (target - own) / (hi - own) } else { target / hi.max(1.0) };
            let all = own >= hi - 1.0;
            most.iter().zip(&set).map(|(m, s)| if *s && !all { *m } else { m * k }).collect()
        } else if lo < target {
            least.iter().zip(&most).map(|(a, b)| a + (b - a).max(0.0) * (target - lo) / (hi - lo).max(0.01)).collect()
        } else {
            least.iter().map(|m| m * target / lo).collect()
        };
        let mut cells = vec![];
        let mut tall = vec![0.0f32; count];
        for (at, r) in rows.iter().enumerate() {
            for (c, s, b, span, down, i) in r {
                let cx = x + cols[..*i].iter().sum::<f32>();
                let cw: f32 = cols[*i..(i + span).min(n)].iter().sum();
                let edge = b.border.map(|e| e.0);
                let mut m = vec![];
                path.push(c);
                let h = self.fill(c, s, cx + b.pad[3] + edge[3], b.pad[0] + edge[0], (cw - b.pad[1] - b.pad[3] - edge[1].max(edge[3])).max(1.0), &mut m, path) + b.pad[0] + b.pad[2] + edge[0].max(edge[2]);
                path.pop();
                if *down == 1 {
                    tall[at] = tall[at].max(h).max(b.height);
                }
                cells.push((m, cx, cw, h, b, at, *down));
            }
        }
        // What a cell over several rows still needs goes to the last of them.
        for (_, _, _, h, b, at, down) in cells.iter().filter(|c| c.6 > 1) {
            let have: f32 = tall[*at..at + down].iter().sum();
            tall[at + down - 1] += (h.max(b.height) - have).max(0.0);
        }
        for (mut m, bx, bw, h, b, at, down) in cells {
            let yy = y + tall[..at].iter().sum::<f32>();
            let tall: f32 = tall[at..at + down].iter().sum();
            shift(&mut m, 0.0, yy + (tall - h) * b.fall.unwrap_or(0.5));
            let at = out.len();
            out.extend(m);
            // Neighbours share their border.
            let half = b.border.map(|e| e.0 / 2.0);
            // Colors reach a little under the next cell, or a thin line shows between them.
            let more = if b.back.0 & 255 == 255 && b.border[1].0 == 0.0 && bx + bw < x + cols.iter().sum::<f32>() - 1.0 { 0.6 } else { 0.0 };
            self.frame(b, bx - half[3], yy - half[0], bw + half[1] + half[3] + more, tall + half[0] + half[2], at, out);
        }
        self.quiet -= 1;
        let all: f32 = tall.iter().sum();
        if self.quiet == 0 {
            // Rows stay whole, those with a cell in common stay together, and
            // two of them stay with the headings.
            let mut at = vec![y];
            for t in &tall {
                at.push(at.last().unwrap() + t);
            }
            for (i, (row, ask)) in rows.iter().zip(&asked).enumerate() {
                let end = row.iter().map(|c| i + c.4).max().unwrap_or(i + 1);
                self.paging.no.push([at[i], at[end]]);
                self.paging.can.push(at[i]);
                if ask.0 == Some(true) || i > 0 && asked[i - 1].1 == Some(true) {
                    self.paging.must.push(at[i]);
                }
            }
            let some = (lead + 2).min(count);
            self.paging.no.push([y, at[some]]);
            self.paging.no.push([at[count.saturating_sub(2).max(lead.min(count))], at[count]]);
            if lead > 0 && lead < count && at[lead] - y < 200.0 {
                self.paging.heads.push([y, y + all, at[lead] - y]);
            }
        }
        all
    }

    /// Pictures, controls, and stand-ins for what only a browser can show.
    fn solid(&mut self, e: &El, st: &Style, b: &Shape, x: f32, y: f32, room: f32, out: &mut Vec<Mark>) -> f32 {
        let ask = |k: &str| e.get(k).and_then(|v| length(v, 16.0, room));
        let (aw, ah) = (b.width.or(ask("width")), Some(b.height).filter(|h| *h > 0.0).or(ask("height")));
        let src = e.get("src").or_else(|| e.els().find(|s| s.tag == "source").and_then(|s| s.get("src"))).unwrap_or("");
        let at = |w: f32| x + [0.0, (room - w) / 2.0, room - w][st.align as usize].max(0.0);
        match &*e.tag {
            "img" => {
                let data = src.split_once("base64,").filter(|_| src.starts_with("data:image/"));
                if let Some((iw, ih)) = data.and_then(|d| size(&base64(d.1))) {
                    let k = ih as f32 / iw as f32;
                    let w = aw.or(ah.map(|h| h / k)).unwrap_or(iw as f32).min(room);
                    let h = if aw.is_some_and(|a| a > room) { w * k } else { ah.unwrap_or(w * k) };
                    out.push(Prim::Image { x: at(w), y, w, h, asset: asset(self.assets, src) }.into());
                    return h;
                }
                // The address isn't fetched here, so say what the picture shows.
                self.foreign = true;
                let (w, alt) = (aw.unwrap_or(240.0).min(room), e.get("alt").unwrap_or(""));
                let h = ah.unwrap_or(if alt.is_empty() { 0.0 } else { w * 0.6 });
                if h > 0.0 {
                    note(alt, at(w), y, w, h, src, out);
                }
                h
            }
            "video" | "audio" | "iframe" | "embed" | "object" => {
                let w = aw.unwrap_or(if e.tag == "audio" { 300.0 } else { 480.0 }).min(room);
                let h = if e.tag == "audio" { 90.0 } else { ah.map_or(w * 0.5625, |h| h * w / aw.unwrap_or(w).max(1.0)) };
                let poster = e.get("poster").filter(|p| p.starts_with("data:image/")).map(|p| asset(self.assets, p));
                let mut m = film(src, e.get("title").or(e.get("aria-label")).unwrap_or(""), poster, w, h, self.paper.clone(), self.assets);
                shift(&mut m, at(w), y);
                out.extend(m);
                h
            }
            "input" | "select" | "textarea" | "button" => {
                let ty = e.get("type").unwrap_or("text");
                if ty == "hidden" {
                    return 0.0;
                }
                let option = e.els().find(|o| o.get("selected").is_some()).or(e.els().next()).map(El::text);
                let s = if e.tag == "button" { e.text() } else { option.or(e.get("value").or(e.get("placeholder")).map(String::from)).unwrap_or_default() };
                let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
                let fs = st.look.size;
                let small = ty == "checkbox" || ty == "radio";
                let w = if small { fs } else { aw.unwrap_or(if e.tag == "button" { st.look.face.width(&s, fs) + fs * 2.0 } else { 220.0 }).min(room) };
                let h = if small { fs } else { ah.unwrap_or(fs * 2.1) };
                let ink = Ink { fill: b.back, stroke: Color(0x8d94_a0ff), width: 1.0, dash: 0.0 };
                out.push(Prim::Rect { x: at(w), y, w, h, r: b.radius.max(if ty == "radio" { fs / 2.0 } else { 4.0 }), ink }.into());
                if !small {
                    let (tx, al) = if e.tag == "button" { (at(w) + w / 2.0, 1) } else { (at(w) + fs * 0.6, 0) };
                    out.push(label(tx, y + h / 2.0 + fs * 0.35, s, fs, st.look.face, st.look.color.0, al));
                }
                h + 6.0
            }
            "svg" => {
                let b: Vec<f32> = e.get("viewbox").unwrap_or("").split([' ', ',']).filter_map(|v| v.parse().ok()).collect();
                let k = if b.len() == 4 && b[2] > 0.0 && b[3] > 0.0 { b[3] / b[2] } else { 0.5 };
                let w = aw.or(ah.map(|h| h / k)).unwrap_or(300.0).min(room);
                let h = if aw.is_some_and(|a| a > room) { w * k } else { ah.unwrap_or(w * k) };
                self.foreign |= !crate::svg::draw(e, at(w), y, w, h, st.look.color, out);
                h
            }
            // A drawing we can't run. What it says about itself, if anything.
            _ => {
                let alt = e.get("aria-label").unwrap_or("");
                if alt.is_empty() {
                    return 0.0;
                }
                let w = aw.unwrap_or(300.0).min(room);
                let h = ah.unwrap_or(w * 0.5);
                note(alt, at(w), y, w, h, "", out);
                h
            }
        }
    }
}

static ANY: Step = Step { tag: String::new(), id: String::new(), classes: vec![] };

/// Set the words gathered so far as lines. Returns whether there were any.
fn flush(runs: &mut Vec<Run>, st: &Style, at: &Column, y: &mut f32, gap: &mut f32, first: bool, out: &mut Vec<Mark>) -> bool {
    while let Some(l) = runs.last_mut() {
        let t = l.0.trim_end_matches([' ', '\n']).len();
        l.0.truncate(t);
        if t > 0 {
            break;
        }
        runs.pop();
    }
    if runs.is_empty() {
        return false;
    }
    *y += if first { 0.0 } else { *gap };
    *gap = 0.0;
    *y = set_lines(runs, &st.look, at, *y, None, out);
    runs.clear();
    true
}

/// A gray box with words in the middle, leading to `link`.
pub(crate) fn note(s: &str, x: f32, y: f32, w: f32, h: f32, link: &str, out: &mut Vec<Mark>) {
    let ink = Ink { fill: Color(0xf1f2_f5ff), stroke: Color(0xc9cd_d6ff), width: 1.0, dash: 0.0 };
    let mut m: Mark = Prim::Rect { x, y, w, h, r: 4.0, ink }.into();
    if link.starts_with("https://") {
        m.tip = Some(Rc::new(Tip { text: "".into(), pick: None, link: link.into(), area: Rect { x0: x, y0: y, x1: x + w, y1: y + h } }));
    }
    out.push(m);
    let lines = wrap(s, Face::default(), 13.0, (w - 20.0).max(10.0));
    let top = y + (h - lines.len() as f32 * 17.0) / 2.0 + 13.0;
    for (i, l) in lines.iter().enumerate().take((h / 17.0) as usize) {
        out.push(label(x + w / 2.0, top + i as f32 * 17.0, *l, 13.0, Face::default(), 0x59606c_ff, 1));
    }
}

/// QR modules as marks: each row's dark runs as one bar.
pub fn qr(s: &str, x: f32, y: f32, w: f32, ink: Color) -> Option<Vec<Mark>> {
    let (n, dark) = crate::qr::encode(s)?;
    let u = w / n as f32;
    let mut out = vec![];
    for (r, row) in dark.chunks(n).enumerate() {
        let mut c = 0;
        while c < n {
            let len = row[c..].iter().take_while(|d| **d).count();
            if len > 0 {
                // A hair taller, so rows touch at any zoom.
                out.push(Prim::Rect { x: x + c as f32 * u, y: y + r as f32 * u, w: len as f32 * u, h: u * 1.06, r: 0.0, ink: Ink::fill(ink.0) }.into());
            }
            c += len.max(1);
        }
    }
    Some(out)
}

/// A video, sound or web page that isn't running. On screen it invites a tap.
/// On paper it carries a code to scan.
pub(crate) fn film(src: &str, title: &str, poster: Option<u32>, w: f32, h: f32, paper: Option<Rc<Lang>>, assets: &[Rc<str>]) -> Vec<Mark> {
    const WHITE: u32 = 0xffff_ffff;
    let mut m: Vec<Mark> = vec![Prim::Rect { x: 0.0, y: 0.0, w, h, r: 0.0, ink: Ink::fill(0x1b20_2cff) }.into()];
    let web = src.starts_with("https://") || src.starts_with("http://");
    if web {
        m[0].tip = Some(Rc::new(Tip { text: "".into(), pick: None, link: src.into(), area: Rect { x0: 0.0, y0: 0.0, x1: w, y1: h } }));
    }
    let picture = poster.and_then(|p| assets.get(p as usize).and_then(|s| s.split_once("base64,")).and_then(|d| size(&base64(d.1))).map(|s| (p, s)));
    if let Some((asset, (iw, ih))) = picture {
        let k = (w / iw as f32).min(h / ih as f32);
        let (pw, ph) = (iw as f32 * k, ih as f32 * k);
        m.push(Prim::Image { x: (w - pw) / 2.0, y: (h - ph) / 2.0, w: pw, h: ph, asset }.into());
    }
    let code = (h * 0.55).clamp(56.0, 120.0);
    let scan = paper.filter(|_| web && w > code * 1.6 && h > code + 8.0);
    if !(scan.is_some() && picture.is_none()) {
        let r = (w.min(h) * 0.13).clamp(12.0, 44.0);
        let (cx, cy) = (w / 2.0, h / 2.0);
        m.push(Prim::Ellipse { x: cx - r, y: cy - r, w: 2.0 * r, h: 2.0 * r, ink: Ink::fill(0xffff_ffe0) }.into());
        let pts = [[cx - r * 0.3, cy - r * 0.45], [cx - r * 0.3, cy + r * 0.45], [cx + r * 0.5, cy]].into();
        m.push(Prim::Path { pts, closed: true, ink: Ink::fill(0x1b20_2cff) }.into());
    }
    let mut room = w - 24.0;
    if scan.is_some() {
        let (x, y) = (w - code - 8.0, h - code - 8.0);
        if let Some(q) = qr(src, x + code * 0.09, y + code * 0.09, code * 0.82, Color(0xff)) {
            m.push(Prim::Rect { x, y, w: code, h: code, r: 3.0, ink: Ink::fill(WHITE) }.into());
            m.extend(q);
            room -= code + 8.0;
        }
    }
    let host = src.split("//").nth(1).and_then(|s| s.split('/').next()).unwrap_or("").trim_start_matches("www.");
    let words = match (title, scan) {
        ("", Some(l)) => format!("{}: {host}", l.words.scan),
        (t, Some(l)) => format!("{t}. {}: {host}", l.words.scan),
        (t, None) => t.into(),
    };
    let lines = wrap(&words, Face { bold: true, ..Face::default() }, 14.0, room.max(20.0));
    let n = lines.len().min((h / 19.0) as usize);
    if picture.is_some() && n > 0 && !words.is_empty() {
        m.insert(2, Prim::Rect { x: 0.0, y: h - n as f32 * 19.0 - 14.0, w, h: n as f32 * 19.0 + 14.0, r: 0.0, ink: Ink::fill(0x1b20_2cb0) }.into());
    }
    for (i, l) in lines.iter().take(n).enumerate() {
        m.push(label(12.0, h - 12.0 - (n - 1 - i) as f32 * 19.0, *l, 14.0, Face { bold: true, ..Face::default() }, WHITE, 0));
    }
    m
}
