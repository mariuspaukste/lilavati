//! How an element looks: what its tag says, then what the style sheets and
//! its own style say, in the order CSS gives them.
use super::Page;
use crate::css::{color, declarations, edge, filled, length, parts, Said};
use crate::dom::{El, BLOCKS};
use crate::model::Color;
use crate::rich::{Look, Tall};
use std::rc::Rc;

/// What children take over from their parents.
#[derive(Clone)]
pub(super) struct Style {
    pub look: Look,
    pub align: u8,
    pub tall: Tall,
    pub white: White,
    /// 1 LARGE, 2 small, 3 First Letters
    pub caps: u8,
    pub wrap: crate::rich::Wrap,
    pub mark: Rc<str>,
    /// Least lines before and after the end of a page.
    pub lines: [u8; 2],
    pub vars: Rc<Vec<(String, String)>>,
    pub hyphens: bool,
    /// Tables: whether cells share borders, if that is said, and the space between them.
    pub joint: Option<bool>,
    pub spacing: Option<[f32; 2]>,
    /// Captions stand below.
    pub under: bool,
    /// Cells with nothing in them have no frame.
    pub hollow: bool,
    /// Written from right to left.
    pub rtl: bool,
}
/// What something is in a table.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Role {
    None,
    Table,
    Caption,
    Head,
    Body,
    Foot,
    Row,
    Cell,
    Col,
    Cols,
}
impl Role {
    fn of(tag: &str) -> Role {
        match tag {
            "table" => Role::Table,
            "caption" => Role::Caption,
            "thead" => Role::Head,
            "tbody" => Role::Body,
            "tfoot" => Role::Foot,
            "tr" => Role::Row,
            "td" | "th" => Role::Cell,
            "col" => Role::Col,
            "colgroup" => Role::Cols,
            _ => Role::None,
        }
    }
}
/// What happens to spaces and line breaks, and whether long lines are broken.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct White {
    pub spaces: bool,
    pub ends: bool,
    pub wraps: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Show {
    None,
    Inline,
    Block,
    Flex,
    Grid,
}
/// Where things go in room that is left over.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Fit {
    Start,
    Center,
    End,
    Between,
    Around,
    Evenly,
    Stretch,
    Baseline,
}
/// The width of a column of a grid.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Track {
    Fixed(f32),
    Part(f32),
    Auto,
}
#[derive(Clone)]
pub(super) struct Shape {
    pub show: Show,
    pub role: Role,
    /// A width as a part of the whole, 0 to 1.
    pub share: Option<f32>,
    /// A table whose columns go by its first row only.
    pub steady: bool,
    /// A cell whose first line stands on one line with those of others.
    pub base: bool,
    /// Sides where nothing is drawn, whatever the neighbors say.
    pub hidden: [bool; 4],
    /// A box that stands in a line.
    pub within: bool,
    pub margin: [f32; 4],
    /// Margins that take what room is left.
    pub auto: [bool; 4],
    pub pad: [f32; 4],
    pub border: [(f32, Color); 4],
    pub back: Color,
    pub radius: f32,
    /// Whether sizes include padding and borders.
    pub whole_box: bool,
    /// The width is a share of the room. For a cell that takes in its padding.
    pub part: bool,
    pub width: Option<f32>,
    pub least: Option<f32>,
    pub most: Option<f32>,
    pub height: Option<f32>,
    pub low: f32,
    pub opacity: f32,
    /// In a row: how much of the free room it takes, how much it gives, and its first size.
    pub grow: f32,
    pub shrink: f32,
    pub basis: Option<f32>,
    /// Between rows and between columns.
    pub gap: [f32; 2],
    pub upright: bool,
    /// The last one comes first.
    pub turned: bool,
    /// Its place among its neighbors, if not that in the text.
    pub order: i32,
    /// Names of the parts of a grid, row by row, and the one it goes to. New ones go down first.
    pub areas: Vec<Vec<String>>,
    pub area: Option<String>,
    pub down: bool,
    pub wraps: bool,
    pub justify: Fit,
    pub items: Fit,
    pub own: Option<Fit>,
    pub cols: Vec<Track>,
    pub rows: Vec<Track>,
    /// First line and how many tracks, for columns and for rows. 0 is anywhere.
    pub cell: [(i32, usize); 2],
    /// Where a table cell puts what it holds: 0 top, 0.5 middle, 1 bottom.
    pub fall: Option<f32>,
    /// Margins of what is inside don't reach out of it.
    pub closed: bool,
    /// What sticks out is hidden, so it may be narrower than its words.
    pub clips: bool,
    /// Whether a page ends before, after and inside it: yes, no, or as it comes.
    pub before: Option<bool>,
    pub after: Option<bool>,
    pub whole: bool,
    pub place: Place,
    /// Top, right, bottom and left: how far, and whether that is a share.
    pub from: [Option<(f32, bool)>; 4],
    pub layer: i32,
    /// A height as a part of the box around it, for what is taken out of the flow.
    pub high_share: Option<f32>,
}
/// CSS Positioned Layout.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) enum Place { #[default] Flow, Moved, Apart }
impl Shape {
    pub fn new(show: Show) -> Shape {
        Shape {
            show, role: Role::None, share: None, steady: false, base: false, hidden: [false; 4], within: false, margin: [0.0; 4], auto: [false; 4], pad: [0.0; 4], border: [(0.0, Color(0)); 4], back: Color(0), radius: 0.0, whole_box: false, part: false,
            width: None, least: None, most: None, height: None, low: 0.0, opacity: 1.0, grow: 0.0, shrink: 1.0, basis: None, gap: [0.0; 2], upright: false, turned: false, order: 0, areas: vec![], area: None, down: false, wraps: false,
            justify: Fit::Start, items: Fit::Stretch, own: None, cols: vec![], rows: vec![], cell: [(0, 1); 2], fall: None, closed: false, clips: false, before: None, after: None, whole: false, place: Place::Flow, from: [None; 4], layer: 0, high_share: None,
        }
    }
    /// The space between the cells of a table, if they don't share their borders.
    /// They do unless something else is said, other than in CSS.
    pub fn apart(&self, st: &Style) -> Option<[f32; 2]> {
        (st.joint == Some(false) || st.joint.is_none() && st.spacing.is_some()).then(|| st.spacing.unwrap_or([2.0; 2]))
    }
    /// Padding and borders at the left and right, and at the top and bottom.
    pub fn sides(&self) -> [f32; 2] {
        [self.pad[1] + self.pad[3] + self.border[1].0 + self.border[3].0, self.pad[0] + self.pad[2] + self.border[0].0 + self.border[2].0]
    }
    fn full(&self, v: f32, side: usize) -> f32 {
        if self.whole_box { v.max(self.sides()[side]) } else { v + self.sides()[side] }
    }
    /// A width kept within its limits, padding and borders included.
    pub fn bound(&self, w: f32) -> f32 {
        w.min(self.most.map_or(f32::MAX, |m| self.full(m, 0))).max(self.least.map_or(0.0, |m| self.full(m, 0)))
    }
    /// The width it asks for.
    pub fn wide(&self) -> Option<f32> {
        self.width.map(|w| self.bound(self.full(w, 0)))
    }
    /// The height it asks for, and the least it has.
    pub fn high(&self) -> Option<f32> {
        self.height.map(|h| self.full(h, 1))
    }
    pub fn lowest(&self) -> f32 {
        if self.low > 0.0 { self.full(self.low, 1) } else { 0.0 }
    }
    /// Whether margins at its top and bottom join those of what is inside.
    pub fn open(&self) -> [bool; 2] {
        let free = !self.closed && !self.within && self.show == Show::Block;
        [free && self.pad[0] == 0.0 && self.border[0].0 == 0.0, free && self.pad[2] == 0.0 && self.border[2].0 == 0.0 && self.height.is_none() && self.low == 0.0]
    }
}

/// Top, right, bottom and left from one to four values.
fn four(v: &str) -> Option<[&str; 4]> {
    Some(match parts(v)[..] { [a] => [a; 4], [a, b] => [a, b, a, b], [a, b, c] => [a, b, c, b], [a, b, c, d] => [a, b, c, d], _ => return None })
}
/// How far from an edge. A share is settled when the box around it is known.
fn far(v: &str, size: f32) -> Option<(f32, bool)> {
    if let Some(p) = v.strip_suffix('%') { return Some((p.trim().parse::<f32>().ok()? / 100.0, true)) }
    length(v, size, 0.0).map(|l| (l, false))
}
/// What a rule about the end of a page asks for.
fn breaks(v: &str) -> Option<bool> {
    match v {
        "page" | "always" | "left" | "right" | "recto" | "verso" => Some(true),
        "avoid" | "avoid-page" => Some(false),
        _ => None,
    }
}
fn fit(v: &str) -> Option<Fit> {
    Some(match v.trim_start_matches("safe ") {
        "flex-start" | "start" | "left" | "self-start" => Fit::Start,
        "center" => Fit::Center,
        "flex-end" | "end" | "right" | "self-end" => Fit::End,
        "space-between" => Fit::Between,
        "space-around" => Fit::Around,
        "space-evenly" => Fit::Evenly,
        "stretch" | "normal" => Fit::Stretch,
        "baseline" | "first baseline" => Fit::Baseline,
        _ => return None,
    })
}
/// "1fr 2fr", "repeat(3, 1fr)", "repeat(auto-fit, minmax(120px, 1fr))".
fn tracks(v: &str, em: f32, room: f32, gap: f32) -> Vec<Track> {
    let one = |p: &str| -> Track {
        if let Some(n) = p.strip_suffix("fr").and_then(|n| n.parse().ok()) {
            return Track::Part(n);
        }
        length(p, em, room).map_or(Track::Auto, Track::Fixed)
    };
    let mut out = vec![];
    for p in parts(v) {
        if let Some(r) = p.strip_prefix("repeat(").and_then(|r| r.strip_suffix(')')) {
            let Some((n, what)) = r.split_once(',') else { continue };
            let inner = tracks(what, em, room, gap);
            let n = n.trim().parse::<usize>().unwrap_or_else(|_| {
                // As many as there is room for.
                let each: f32 = parts(what).iter().map(|p| p.strip_prefix("minmax(").and_then(|m| m.split_once(',')).map_or(*p, |m| m.0)).filter_map(|p| length(p, em, room)).sum();
                if each > 0.0 { ((room + gap) / (each + gap * inner.len() as f32) + 0.001) as usize } else { 1 }
            });
            for _ in 0..n.clamp(1, 60) {
                out.extend(inner.iter().copied());
            }
        } else if let Some((least, most)) = p.strip_prefix("minmax(").and_then(|m| m.strip_suffix(')')).and_then(|m| m.split_once(',')) {
            out.push(match one(most.trim()) { Track::Auto => one(least.trim()), t => t });
        } else if !p.starts_with('[') {
            out.push(one(p));
        }
    }
    out.truncate(200);
    out
}
/// "2", "span 2", "1 / 3", "1 / -1", "2 / span 2".
fn lines(v: &str, count: usize) -> (i32, usize) {
    let (a, b) = v.split_once('/').map_or((v.trim(), ""), |(a, b)| (a.trim(), b.trim()));
    let span = |s: &str| s.strip_prefix("span").and_then(|n| n.trim().parse::<usize>().ok()).map(|n| n.clamp(1, 200));
    let line = |s: &str| s.parse::<i32>().ok().map(|n| if n < 0 { count as i32 + 2 + n } else { n }.clamp(1, 1000));
    match (line(a), span(a), line(b), span(b)) {
        (Some(a), _, Some(b), _) => (a.min(b), a.abs_diff(b).max(1) as usize),
        (Some(a), _, _, s) => (a, s.unwrap_or(1)),
        (_, Some(s), Some(b), _) => ((b - s as i32).max(1), s),
        (_, s, _, t) => (0, s.or(t).unwrap_or(1)),
    }
}

impl<'a> Page<'a> {
    /// Everything said about an element, the strongest last.
    fn said(&self, e: &El, path: &[&'a El]) -> Vec<Said> {
        let mut all: Vec<Said> = self.rules.iter().filter(|r| r.fits(e, path)).flat_map(|r| r.body.iter().cloned()).collect();
        all.extend(e.get("style").map(declarations).unwrap_or_default());
        // Keeps the order of those that are equally strong.
        all.sort_by_key(|d| d.2);
        all
    }

    pub(super) fn style(&mut self, e: &El, up: &Style, room: f32, path: &[&'a El]) -> (Style, Shape) {
        let mut st = up.clone();
        st.look.skin = None;
        let t = &*e.tag;
        let mut b = Shape::new(if BLOCKS.contains(&t) { Show::Block } else { Show::Inline });
        b.role = Role::of(t);
        let mut size = up.look.size;
        let mut outer = 0.0;
        match t {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                b.after = Some(false);
                let i = (t.as_bytes()[1] - b'1') as usize;
                size *= [2.0, 1.5, 1.17, 1.0, 0.83, 0.67][i];
                outer = [0.67, 0.83, 1.0, 1.33, 1.67, 2.33][i];
                st.look.face.bold = true;
                st.tall = Tall::Times(1.25);
            }
            "p" | "blockquote" | "figure" | "dl" | "pre" => outer = 1.0,
            "ul" | "ol" => {
                outer = if path.iter().any(|p| p.tag == "li") { 0.0 } else { 1.0 };
                b.pad[3] = 28.0;
                st.mark = if t == "ol" { "decimal".into() } else { "disc".into() };
            }
            "b" | "strong" | "th" => st.look.face.bold = true,
            "i" | "em" | "cite" | "var" | "address" | "dfn" => st.look.face.italic = true,
            "code" | "kbd" | "samp" => st.look.face.font = 2,
            "u" | "ins" => st.look.under = true,
            "s" | "del" | "strike" => st.look.strike = true,
            "small" => size *= 0.83,
            "big" => size *= 1.2,
            "sub" | "sup" => {
                st.look.rise += if t == "sub" { -0.2 * size - 1.0 } else { size / 3.0 + 1.0 };
                size *= 0.8333;
            }
            "mark" => b.back = Color(0xfff0_7aff),
            "a" => {
                if let Some(h) = e.get("href").filter(|h| !h.is_empty() && crate::props::safe_link(h)) {
                    st.look.link = h.into();
                    st.look.color = Color(0x1a56_c4ff);
                }
            }
            "center" => (b.show, st.align) = (Show::Block, 1),
            "script" | "style" | "head" | "title" | "template" | "noscript" | "datalist" => b.show = Show::None,
            "span" | "br" | "img" | "td" | "tr" | "thead" | "tbody" | "tfoot" | "caption" | "abbr" | "time" | "wbr" | "label" | "font" | "col" | "colgroup" | "q" | "bdi" | "data" => {}
            "body" | "html" | "dt" => b.show = Show::Block,
            t if BLOCKS.contains(&t) => {}
            // Decided by what is in it.
            "svg" => {}
            _ => self.foreign = true,
        }
        if t == "script" || e.attrs.iter().any(|a| a.0.starts_with("on")) {
            self.foreign = true;
        }
        match t {
            "pre" => {
                st.white = White { spaces: true, ends: true, wraps: true };
                st.look.face.font = 2;
            }
            "blockquote" | "figure" => (b.margin[1], b.margin[3]) = (28.0, 28.0),
            "dd" => b.margin[3] = 28.0,
            "td" | "th" => {
                b.pad = [2.0; 4];
                if t == "th" {
                    st.align = 1;
                }
            }
            "caption" => (b.show, st.align) = (Show::Block, 1),
            _ => {}
        }
        // What tables say in attributes, as in mails and in what Word saves.
        if b.role != Role::None {
            let len = |v: &str| v.trim().trim_end_matches("px").trim().parse::<f32>().ok();
            let table = path.iter().rev().find(|p| p.tag == "table");
            if let Some(v) = e.get("width").filter(|_| t != "tr") {
                match v.trim().strip_suffix('%').and_then(len) {
                    Some(p) => (b.share, b.part, b.width) = (Some(p / 100.0), true, if self.loose { None } else { Some(room * p / 100.0) }),
                    None => b.width = len(v).filter(|v| *v > 0.0),
                }
                b.whole_box = t == "table";
            }
            if let Some(h) = e.get("height").and_then(len).filter(|h| *h > 0.0) { b.height = Some(h); b.whole_box |= t == "table"; }
            if let Some(c) = e.get("bgcolor").and_then(color) { b.back = c; }
            match e.get("valign") { Some("top") => b.fall = Some(0.0), Some("middle") => b.fall = Some(0.5), Some("bottom") => b.fall = Some(1.0), Some("baseline") => b.base = true, _ => {} }
            if t == "table" {
                (st.joint, st.spacing) = (None, None);
                if let Some(s) = e.get("cellspacing").and_then(len) { st.spacing = Some([s; 2]); }
                if let Some(n) = e.get("border").map(|b| len(b).unwrap_or(1.0)).filter(|n| *n > 0.0) { b.border = [(n, Color(0x9aa0_aaff)); 4]; }
                match e.get("align") { Some("center") => (b.auto[1], b.auto[3]) = (true, true), Some("right") => b.auto[3] = true, _ => {} }
            }
            if t == "td" || t == "th" {
                if let Some(p) = table.and_then(|t| t.get("cellpadding")).and_then(len) { b.pad = [p; 4]; }
                if table.is_some_and(|t| t.get("border").is_some_and(|b| b.trim() != "0")) { b.border = [(1.0, Color(0x9aa0_aaff)); 4]; }
                if e.get("nowrap").is_some() { st.white.wraps = false; st.look.solid = true; }
            }
        }
        if let Some(d) = e.get("dir") {
            (st.rtl, st.align) = match d { "rtl" => (true, 2), "ltr" => (false, 0), _ => (st.rtl, st.align) };
        }
        if let Some(a) = e.get("align").filter(|_| t != "table").and_then(|a| ["left", "center", "right"].iter().position(|x| *x == a)) {
            st.align = a as u8;
        }
        let mut css = self.said(e, path);
        if css.iter().any(|d| d.0.starts_with("--")) {
            let mut vars = st.vars.to_vec();
            for (k, v, _) in css.iter().filter(|d| d.0.starts_with("--")) {
                if let Some(v) = filled(v, &vars, 0) {
                    vars.retain(|x| x.0 != *k);
                    vars.push((k.clone(), v));
                }
            }
            st.vars = Rc::new(vars);
        }
        // "20px / 1" is the same as "20px/1".
        css.iter_mut().filter(|d| d.0 == "font" && d.1.contains("/ ")).for_each(|d| d.1 = d.1.replace(" /", "/").replace("/ ", "/"));
        css.retain_mut(|d| !d.0.starts_with("--") && match filled(&d.1, &st.vars, 0) { Some(v) => { d.1 = v; true } None => false });
        // Other lengths may be counted in letter sizes, so that comes first.
        for (k, v, _) in &css {
            let v = match &**k {
                "font-size" => &**v,
                // "italic bold 12px/1.5 serif"
                "font" => parts(v).into_iter().find(|p| p.starts_with(|c: char| c.is_ascii_digit()) && !p.bytes().all(|c| c.is_ascii_digit())).map_or("", |p| p.split('/').next().unwrap_or("")),
                _ => continue,
            };
            size = match v {
                "small" => 13.0,
                "medium" => 16.0,
                "large" => 18.0,
                "x-large" => 24.0,
                "smaller" => up.look.size / 1.2,
                "larger" => up.look.size * 1.2,
                v => length(v, up.look.size, up.look.size).unwrap_or(size),
            }
            .clamp(0.0, 1000.0);
        }
        st.look.size = size;
        b.border = b.border.map(|e| if e.0 > 0.0 { e } else { (0.0, st.look.color) });
        (b.margin[0], b.margin[2]) = (outer * size, outer * size);
        let mut foreign = false;
        for (k, v, _) in &css {
            foreign |= !self.set(k, v, &mut st, &mut b, up, room);
        }
        self.foreign |= foreign;
        // How many columns there is room for depends on the gap, wherever that is said.
        if let Some(d) = css.iter().rev().find(|d| d.0 == "grid-template-columns" && d.1.contains("auto-fi")) {
            self.set(&d.0, &d.1, &mut st, &mut b, up, room);
        }
        (st, b)
    }

    /// Take in one declaration. Returns whether it is one that is drawn.
    fn set(&self, k: &str, v: &str, st: &mut Style, b: &mut Shape, up: &Style, room: f32) -> bool {
        const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];
        let size = st.look.size;
        // Percentages mean nothing while the room isn't known.
        let len = |v: &str| length(v, size, room).filter(|_| !(self.loose && v.contains('%')));
        let two = |v: &str| { let p = parts(v); let a = p.first().and_then(|p| len(p)).unwrap_or(0.0); [a, p.get(1).and_then(|p| len(p)).unwrap_or(a)] };
        let margin = |b: &mut Shape, i: usize, v: &str| {
            b.auto[i] = v == "auto";
            b.margin[i] = len(v).unwrap_or(0.0);
        };
        let family = |v: &str| {
            if let Some(f) = crate::fonts::among(v) { return f; }
            let v = v.to_ascii_lowercase();
            if v.contains("mono") || v.contains("courier") { 2 } else if v.contains("sans") || v.contains("arial") || v.contains("helvetica") { 0 } else { ["serif", "georgia", "times"].iter().any(|f| v.contains(f)) as u8 }
        };
        let bold = |v: &str| v == "bold" || v == "bolder" || v.parse::<f32>().is_ok_and(|n| n >= 600.0);
        let tall = |v: &str| match v.parse::<f32>() {
            _ if v == "normal" => Some(Tall::Times(1.15)),
            Ok(n) => Some(Tall::Times(n.clamp(0.0, 10.0))),
            _ => length(v, size, size).map(|l| Tall::Fixed(l.clamp(0.0, 5000.0))),
        };
        match k {
            "font-size" => {}
            "color" => st.look.color = color(v).unwrap_or(st.look.color),
            "opacity" => b.opacity = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 1.0),
            "background" | "background-color" => match color(v).or_else(|| parts(v).into_iter().find_map(color)) {
                Some(c) => b.back = c,
                None if v == "none" => b.back = Color(0),
                None => {
                    // Of a gradient, its first color.
                    b.back = v.find("gradient(").and_then(|i| v[i + 9..].split_inclusive([',', ')']).find_map(|p| color(p.trim().trim_end_matches([',', ')'])).or_else(|| color(p.split_whitespace().next()?.trim_end_matches([',', ')']))))).unwrap_or(b.back);
                    return false;
                }
            },
            "font-weight" => st.look.face.bold = bold(v),
            "font-style" => st.look.face.italic = v != "normal",
            "font-family" => st.look.face.font = family(v),
            "font" => {
                let all = parts(v);
                let at = all.iter().position(|p| p.starts_with(|c: char| c.is_ascii_digit()) && !p.bytes().all(|c| c.is_ascii_digit())).unwrap_or(0);
                st.look.face.bold = all[..at].iter().any(|p| bold(p));
                st.look.face.italic = all[..at].iter().any(|p| *p == "italic" || *p == "oblique");
                st.tall = all.get(at).and_then(|p| p.split_once('/')).and_then(|p| tall(p.1)).unwrap_or(Tall::Times(1.15));
                st.look.face.font = family(&all[(at + 1).min(all.len())..].join(" "));
            }
            "vertical-align" => {
                b.fall = match v { "top" | "text-top" => Some(0.0), "middle" => Some(0.5), "bottom" | "text-bottom" => Some(1.0), _ => None };
                b.base = b.fall.is_none() && b.role != Role::None;
                st.look.rise = up.look.rise + match v {
                    "sub" => -0.2 * up.look.size - 1.0,
                    "super" => up.look.size / 3.0 + 1.0,
                    v => length(v, size, size).unwrap_or(0.0),
                };
            }
            "text-align" => st.align = match v { "center" => 1, "right" | "end" => 2, "justify" => crate::rich::JUSTIFY, _ => 0 },
            "text-decoration" | "text-decoration-line" => (st.look.under, st.look.strike) = (v.contains("underline"), v.contains("line-through")),
            "text-wrap" | "text-wrap-style" => st.wrap = if v.contains("balance") { crate::rich::Wrap::Balance } else if v.contains("pretty") { crate::rich::Wrap::Pretty } else { crate::rich::Wrap::Plain },
            "text-transform" => st.caps = match v { "uppercase" => 1, "lowercase" => 2, "capitalize" => 3, _ => 0 },
            "letter-spacing" => st.look.spacing = length(v, size, size).unwrap_or(0.0),
            "line-height" => st.tall = tall(v).unwrap_or(st.tall),
            "white-space" => {
                st.white = White { spaces: v.starts_with("pre") && v != "pre-line" || v == "break-spaces", ends: v.starts_with("pre") || v == "break-spaces", wraps: v != "nowrap" };
                st.look.solid = !st.white.wraps;
            }
            "list-style" | "list-style-type" => {
                if let Some(m) = parts(v).into_iter().find(|p| !["inside", "outside"].contains(p) && !p.starts_with("url(")) {
                    st.mark = m.into();
                }
            }
            "box-sizing" => b.whole_box = v == "border-box",
            "margin" => if let Some(f) = four(v) { (0..4).for_each(|i| margin(b, i, f[i])) },
            "margin-inline" | "margin-block" => {
                let p = parts(v);
                let (a, z) = (p.first().unwrap_or(&"0"), p.last().unwrap_or(&"0"));
                let i = if k == "margin-inline" { [3, 1] } else { [0, 2] };
                margin(b, i[0], a);
                margin(b, i[1], z);
            }
            "padding" => if let Some(f) = four(v) { b.pad = f.map(|p| len(p).unwrap_or(0.0).max(0.0)) },
            "padding-inline" => [b.pad[3], b.pad[1]] = two(v),
            "padding-block" => [b.pad[0], b.pad[2]] = two(v),
            "border" => { b.border = [edge(v, size, st.look.color); 4]; if v.contains("hidden") { (b.hidden, b.border) = ([true; 4], [(0.0, Color(0)); 4]); } }
            "border-width" => if let Some(f) = four(v) { (0..4).for_each(|i| b.border[i].0 = if b.border[i].0 > 0.0 { len(f[i]).unwrap_or(b.border[i].0) } else { 0.0 }) },
            "border-style" if v.contains("hidden") => {
                if let Some(f) = four(v) { for i in 0..4 { if f[i] == "hidden" { (b.hidden[i], b.border[i].0) = (true, 0.0); } } }
            }
            "border-style" => b.border.iter_mut().for_each(|e| e.0 = if v == "none" || v == "hidden" { 0.0 } else if e.0 > 0.0 { e.0 } else { 3.0 }),
            "border-color" => if let Some(f) = four(v) { (0..4).for_each(|i| b.border[i].1 = color(f[i]).unwrap_or(b.border[i].1)) },
            "border-radius" => b.radius = parts(v).first().and_then(|v| length(v, size, 100.0)).unwrap_or(0.0),
            "width" => {
                b.width = len(v);
                b.part = v.ends_with('%');
                b.share = v.strip_suffix('%').and_then(|p| p.trim().parse::<f32>().ok()).map(|p| p / 100.0).filter(|p| *p > 0.0);
            }
            "min-width" => b.least = len(v).filter(|_| b.role == Role::None || !v.ends_with('%')),
            "max-width" => b.most = len(v),
            "height" => { b.high_share = v.strip_suffix('%').and_then(|p| p.trim().parse::<f32>().ok()).map(|p| p / 100.0); b.height = length(v, size, 0.0).filter(|_| !v.contains('%')) }
            "min-height" => b.low = length(v, size, 0.0).unwrap_or(0.0),
            "flex" => {
                let p = parts(v);
                (b.grow, b.shrink, b.basis) = (1.0, 1.0, Some(0.0));
                match p[..] {
                    ["none"] => (b.grow, b.shrink, b.basis) = (0.0, 0.0, None),
                    ["auto"] => b.basis = None,
                    ["initial"] => (b.grow, b.basis) = (0.0, None),
                    _ => {
                        let mut n = p.iter().filter_map(|p| p.parse::<f32>().ok());
                        (b.grow, b.shrink) = (n.next().unwrap_or(1.0), n.next().unwrap_or(1.0));
                        if let Some(l) = p.last().filter(|p| p.parse::<f32>().is_err() || p.len() > 1 && p.ends_with("px")) {
                            b.basis = len(l);
                        }
                    }
                }
            }
            "flex-grow" => b.grow = v.parse().unwrap_or(0.0),
            "flex-shrink" => b.shrink = v.parse().unwrap_or(1.0),
            "flex-basis" => b.basis = len(v),
            "flex-direction" | "flex-wrap" | "flex-flow" => {
                for p in parts(v) {
                    match p {
                        "column" | "column-reverse" => (b.upright, b.turned) = (true, p != "column"),
                        "row" | "row-reverse" => (b.upright, b.turned) = (false, p != "row"),
                        "wrap" => b.wraps = true,
                        "nowrap" => b.wraps = false,
                        _ => return false,
                    }
                }
            }
            "order" => b.order = v.parse().unwrap_or(0),
            "grid-template-areas" => b.areas = v.split(['"', '\'']).skip(1).step_by(2).map(|r| r.split_whitespace().map(String::from).collect()).collect(),
            "grid-area" => {
                let p: Vec<&str> = v.split('/').map(str::trim).collect();
                if p.len() == 1 && !p[0].starts_with(|c: char| c.is_ascii_digit() || c == '-') {
                    b.area = Some(v.trim().into());
                } else {
                    b.cell[1] = lines(&[p[0], p.get(2).copied().unwrap_or("auto")].join(" / "), 1000);
                    b.cell[0] = lines(&[p.get(1).copied().unwrap_or("auto"), p.get(3).copied().unwrap_or("auto")].join(" / "), 1000);
                }
            }
            "grid-auto-flow" => { b.down = v.contains("column"); return !v.contains("dense"); }
            "gap" => b.gap = two(v),
            "row-gap" => b.gap[0] = len(v).unwrap_or(0.0),
            "column-gap" => b.gap[1] = len(v).unwrap_or(0.0),
            "justify-content" => b.justify = fit(v).unwrap_or(b.justify),
            "align-items" => b.items = fit(v).unwrap_or(b.items),
            "place-items" => b.items = parts(v).first().and_then(|v| fit(v)).unwrap_or(b.items),
            "align-self" => b.own = fit(v),
            "align-content" => return v == "start" || v == "flex-start" || v == "normal" || v == "stretch",
            "grid-template-columns" => b.cols = tracks(v, size, room, b.gap[1]),
            "grid-template-rows" => b.rows = tracks(v, size, 0.0, b.gap[0]),
            // How many columns there are is known only by the grid, which counts from the end itself.
            "grid-column" => b.cell[0] = lines(v, 1000),
            "grid-row" => b.cell[1] = lines(v, 1000),
            "display" => {
                b.show = match v {
                    "none" => Show::None,
                    "block" | "list-item" => Show::Block,
                    "table" | "inline-table" => { b.role = Role::Table; Show::Block }
                    "flow-root" => { b.closed = true; Show::Block }
                    "flex" => Show::Flex,
                    "grid" => Show::Grid,
                    "inline" => Show::Inline,
                    "inline-block" => Show::Block,
                    "inline-flex" => Show::Flex,
                    "inline-grid" => Show::Grid,
                    "table-cell" => { b.role = Role::Cell; Show::Block }
                    "table-row" => { b.role = Role::Row; Show::Block }
                    "table-row-group" => { b.role = Role::Body; Show::Block }
                    "table-header-group" => { b.role = Role::Head; Show::Block }
                    "table-footer-group" => { b.role = Role::Foot; Show::Block }
                    "table-caption" => { b.role = Role::Caption; Show::Block }
                    "table-column" => { b.role = Role::Col; Show::Block }
                    "table-column-group" => { b.role = Role::Cols; Show::Block }
                    _ => return false,
                };
                if b.role != Role::None && !v.contains("table") && v != "none" { b.role = Role::None; }
                b.within = v.starts_with("inline-");
            }
            "overflow" | "overflow-x" | "overflow-y" => b.closed |= v != "visible",
            "border-collapse" => st.joint = Some(v == "collapse"),
            "border-spacing" => st.spacing = Some(two(v)),
            "caption-side" => st.under = v == "bottom",
            "empty-cells" => st.hollow = v == "hide",
            "table-layout" => b.steady = v == "fixed",
            "direction" => { st.rtl = v == "rtl"; if st.rtl { st.align = 2; } }
            "font-variant-numeric" | "font-kerning" | "text-size-adjust" | "-webkit-text-size-adjust" | "-webkit-font-smoothing" | "cursor" | "print-color-adjust" | "-webkit-print-color-adjust" | "overflow-wrap" | "word-break" | "word-wrap" => {}
            "hyphens" => st.hyphens = v == "auto",
            // What would stay while the page moves has no meaning on paper, and is where it begins.
            "position" => b.place = match v { "static" => Place::Flow, "relative" | "sticky" => Place::Moved, "absolute" | "fixed" => Place::Apart, _ => return false },
            "top" | "right" | "bottom" | "left" => { let i = SIDES.iter().position(|s| *s == k).unwrap_or(0); b.from[i] = far(v, size); }
            "inset" => if let Some(f) = four(v) { b.from = f.map(|v| far(v, size)) },
            "z-index" => b.layer = v.parse().unwrap_or(0),
            "break-inside" | "page-break-inside" => b.whole = v.starts_with("avoid"),
            "break-before" | "page-break-before" => b.before = breaks(v),
            "break-after" | "page-break-after" => b.after = breaks(v),
            "orphans" => st.lines[0] = v.parse().unwrap_or(2).clamp(1, 99),
            "widows" => st.lines[1] = v.parse().unwrap_or(2).clamp(1, 99),
            k => {
                let side = |p: &str| k.strip_prefix(p).and_then(|s| SIDES.iter().position(|x| *x == s));
                if let Some(i) = side("margin-") {
                    margin(b, i, v);
                } else if let Some(i) = side("padding-") {
                    b.pad[i] = len(v).unwrap_or(0.0).max(0.0);
                } else if let Some((i, part)) = k.strip_prefix("border-").and_then(|r| r.split_once('-')).and_then(|(s, p)| Some((SIDES.iter().position(|x| *x == s)?, p))) {
                    match part {
                        "color" => b.border[i].1 = color(v).unwrap_or(b.border[i].1),
                        "width" => b.border[i].0 = len(v).unwrap_or(0.0),
                        "style" => if v == "none" { b.border[i].0 = 0.0 },
                        _ => return false,
                    }
                } else if let Some(i) = side("border-") {
                    b.border[i] = edge(v, size, st.look.color);
                } else {
                    return false;
                }
            }
        }
        true
    }
}
