//! Text with styles inside it: templates, light markup and line breaking.
use crate::art::{Ink, Mark, Prim, Script, Tip};
use crate::data::Data;
use crate::font::Face;
use crate::model::*;
use std::rc::Rc;

/// Text with {% lua %} blocks as one Lua expression, or what's wrong with it.
pub fn template(s: &str, html: bool) -> Result<String, String> {
    let mut lua = String::from("(function() local _o = {} ");
    let say = |lua: &mut String, t: &str| {
        if !t.is_empty() {
            lua.push_str("_o[#_o + 1] = \"");
            for c in t.chars() {
                match c {
                    '"' | '\\' => lua.extend(['\\', c]),
                    '\n' => lua.push_str("\\n"),
                    '\r' => {}
                    c => lua.push(c),
                }
            }
            lua.push_str("\" ");
            // Mistakes are told with their line.
            lua.extend(t.chars().filter(|c| *c == '\n'));
        }
    };
    // Whether a new line starts here, as far as the text itself goes.
    let mut fresh = true;
    let mut rest = s;
    while let Some(i) = [rest.find("{%"), rest.find("{{")].into_iter().flatten().min() {
        say(&mut lua, &rest[..i]);
        let code = rest[i..].starts_with("{%");
        let (body, after) = rest[i + 2..].split_once(if code { "%}" } else { "}}" }).ok_or(if code { "{% has no %}" } else { "{{ has no }}. If there is a quotation mark inside of it, the text ended there: write {{ money(x, 'EUR') }} or put the whole text in [[ ]]" })?;
        if code {
            lua += &format!("{body} ");
            // A line holding only a block leaves no empty line behind.
            let alone = if i == 0 { fresh } else { rest[..i].ends_with('\n') };
            let cut = after.strip_prefix('\n').filter(|_| alone);
            if cut.is_some() {
                lua.push('\n');
            }
            fresh = alone;
            rest = cut.unwrap_or(after);
        } else {
            lua += &format!("_o[#_o + 1] = {}({body}) ", if html { "_esc" } else { "_show" });
            fresh = false;
            rest = after;
        }
    }
    say(&mut lua, rest);
    Ok(lua + "return table.concat(_o) end)()")
}

/// Replace each {{ expression }} with its value, and run {% lua %} blocks:
/// {% for _, r in ipairs(rows(t)) do %}...{% end %}. In HTML, values can't bring tags along.
pub(crate) fn expand(s: &str, data: &Data, script: &mut dyn Script, html: bool) -> String {
    if s.contains("{%") {
        return match template(s, html).and_then(|l| script.eval(&l, data)) {
            // A loop at the end leaves the line break of its last round.
            Ok(v) => v.to_string().trim_end_matches('\n').to_string(),
            Err(e) => format!("[{e}]"),
        };
    }
    if !s.contains("{{") {
        return s.into();
    }
    let lang = data.lang();
    let mut out = String::new();
    let mut rest = s;
    while let Some((a, b)) = rest.split_once("{{") {
        let Some((e, after)) = b.split_once("}}") else { break };
        out.push_str(a);
        match script.eval(e, data) {
            Ok(v) if html => out.push_str(&crate::dom::esc(&v.show(&lang))),
            Ok(v) => out.push_str(&v.show(&lang)),
            Err(e) => {
                out.push_str("⟨");
                out.push_str(&e);
                out.push_str("⟩");
            }
        }
        rest = after;
    }
    out.push_str(rest);
    out.replace('⟨', "[").replace('⟩', "]")
}

/// How a run of letters looks and where it leads.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Look {
    pub face: Face,
    pub size: f32,
    pub color: Color,
    pub link: Rc<str>,
    pub under: bool,
    pub strike: bool,
    /// How far above the line it stands, and how far its letters are apart.
    pub rise: f32,
    pub spacing: f32,
    /// Lines may break only at its spaces.
    pub solid: bool,
    pub skin: Option<Rc<Skin>>,
}
/// What is behind words: a color with room above and below. Words share one
/// if they came from one element.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Skin {
    pub id: usize,
    pub ink: Ink,
    pub radius: f32,
    pub room: [f32; 2],
}
impl Look {
    pub fn new(face: Face, size: f32, color: Color) -> Look {
        Look { face, size, color, link: "".into(), under: false, strike: false, rise: 0.0, spacing: 0.0, solid: false, skin: None }
    }
    fn width(&self, s: &str) -> f32 {
        // The number of a page isn't known yet. Most have one digit or two.
        if let Some(i) = s.find("{page") {
            let end = s[i..].find('}').map_or(s.len(), |e| i + e + 1);
            return self.width(&s[..i]) + self.width("8") + self.width(&s[end..]);
        }
        if self.spacing == 0.0 { return self.face.width(s, self.size) }
        // Each letter is placed by itself.
        let f = self.face.font();
        if crate::shape::any(s) { return crate::shape::parts(s).map(|p| self.face.width(p, self.size) + self.spacing).sum(); }
        s.chars().map(|c| f.advance(c) * self.size + self.spacing).sum()
    }
}

/// A thing that stands in a line like a letter does.
#[derive(Debug)]
pub(crate) struct Thing {
    pub w: f32,
    /// How far it reaches above and below the line that letters stand on.
    pub up: f32,
    pub down: f32,
    pub art: Vec<Mark>,
}
/// What lines are made of.
#[derive(Clone, Debug)]
pub(crate) enum Bit {
    Text(String, Look),
    /// Empty room, such as the padding of what is inside a line.
    Room(f32, Look),
    Thing(Rc<Thing>),
    /// The same, but words next to it stay with it, as with a formula.
    Glued(Rc<Thing>),
}
impl Bit {
    fn width(&self) -> f32 {
        match self { Bit::Text(s, l) => l.width(s), Bit::Room(w, _) => *w, Bit::Thing(t) | Bit::Glued(t) => t.w }
    }
    fn look(&self) -> Option<&Look> {
        match self { Bit::Text(_, l) | Bit::Room(_, l) => Some(l), Bit::Thing(_) | Bit::Glued(_) => None }
    }
}

/// How tall lines are: so many times their letters, or always the same.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Tall {
    Times(f32),
    Fixed(f32),
}
impl Tall {
    /// How far a line of these letters reaches above and below where they stand.
    pub fn around(self, face: Face, size: f32) -> (f32, f32) {
        let times = match self { Tall::Times(t) => t, Tall::Fixed(h) => h / size.max(0.1) };
        let up = face.baseline_in(size, times);
        (up, size * times - up)
    }
}
/// Where lines go.
pub(crate) struct Column {
    pub x: f32,
    pub width: f32,
    /// 0 left, 1 center, 2 right
    pub align: u8,
    pub tall: Tall,
    pub wrap: Wrap,
    /// Whether it is read from right to left. None if the first letter decides.
    pub rtl: Option<bool>,
    /// How far to the left the sign of a list stands, if somebody said it.
    pub hang: f32,
}
/// How lines are chosen where both edges needn't be straight.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Wrap {
    /// As much on each line as fits, as browsers and word processors do.
    #[default]
    Plain,
    /// The same, but the last line isn't one short word.
    Pretty,
    /// All lines about as wide, for headings.
    Balance,
}
/// What lines took.
pub(crate) struct Lines {
    pub end: f32,
    pub right: f32,
}

#[derive(Default)]
struct Word {
    /// Where in all of the text it begins.
    at: usize,
    bits: Vec<Bit>,
    /// The spaces before it, by the look of the first, and how many.
    gap: Option<(Look, usize)>,
    /// On a new line in any case.
    new: bool,
}

/// Words that are cut and measured. Lines of any width can be made of them by
/// adding up numbers, so this is done once, however often the width changes.
pub(crate) struct Ready {
    units: Vec<Unit>,
    /// Line breaks at the very end.
    after: u32,
}
/// Break what is in a column into lines, from `y` down. A line is as tall as
/// what stands in it, and as a line of `base` at least.
pub(crate) fn set_lines(bits: Vec<Bit>, base: &Look, at: &Column, y: f32, bullet: Option<&str>, lang: &str, out: &mut Vec<Mark>) -> Lines {
    ready(bits, lang, true).set(base, at, y, bullet, lang, out)
}
fn ready(bits: Vec<Bit>, lang: &str, strict: bool) -> Ready {
    // Letters that a font lacks are taken from another one.
    let bits: Vec<Bit> = bits.into_iter().flat_map(|b| match &b {
        Bit::Text(s, l) => match crate::fonts::split(s, l.face) { Some(p) => p.into_iter().map(|(s, face)| Bit::Text(s, Look { face, ..l.clone() })).collect(), None => vec![b] },
        _ => vec![b],
    }).collect();
    // The rules look at everything around a place, whatever it looks like.
    let all: Vec<char> = bits.iter().flat_map(|b| match b { Bit::Text(s, _) => s.chars().collect::<Vec<_>>(), Bit::Thing(_) => vec!['\u{fffc}'], _ => vec![] }).collect();
    let may = crate::breaks::habits(&all, lang, strict);
    let may = may.as_deref();
    let mut at = 0;
    let mut words = vec![Word::default()];
    for bit in bits {
        match bit {
            Bit::Text(text, look) => for (l, part) in text.split('\n').enumerate() {
                if l > 0 {
                    at += 1;
                    words.push(Word { new: true, at, ..Word::default() });
                }
                for (k, part) in part.split(' ').enumerate() {
                    if k > 0 {
                        at += 1;
                        // Spaces where no line may end belong to the word.
                        let next = (at..all.len()).find(|i| all[*i] != ' ');
                        if let (Some(m), Some(n), Some(w)) = (may, next, words.last_mut()) {
                            if !m[n] && all[n] != '\n' && !w.bits.is_empty() {
                                w.bits.push(Bit::Text(" ".into(), look.clone()));
                                if !part.is_empty() { w.bits.push(Bit::Text(part.into(), look.clone())); at += part.chars().count(); }
                                continue;
                            }
                        }
                        words.push(Word { gap: Some((look.clone(), 1)), at, ..Word::default() });
                    }
                    at += if part.is_ascii() { part.len() } else { part.chars().count() };
                    if let (false, Some(w)) = (part.is_empty(), words.last_mut()) {
                        // Most words are one piece: room for four would cost more than the word.
                        w.bits.reserve_exact(1);
                        w.bits.push(Bit::Text(part.into(), look.clone()));
                    }
                }
            },
            Bit::Thing(t) => {
                // A line may end on both sides of it.
                if words.last().is_some_and(|w| !w.bits.is_empty()) {
                    words.push(Word { at, ..Word::default() });
                }
                words.last_mut().unwrap().bits.push(Bit::Thing(t));
                at += 1;
                words.push(Word { at, ..Word::default() });
            }
            room => words.last_mut().unwrap().bits.push(room),
        }
    }
    let mut units: Vec<Unit> = vec![];
    let (mut gap, mut new): (Option<(Look, usize)>, u32) = (None, 0);
    for word in words {
        if word.new {
            (gap, new) = (None, new + 1);
        }
        gap = match (gap, word.gap) { (Some((l, n)), Some((_, m))) => Some((l, n + m)), (a, b) => a.or(b) };
        if word.bits.is_empty() {
            continue;
        }
        let mut space = gap.take();
        for (bits, soft) in pieces(word.bits, may, word.at) {
            let dash = bits.last().filter(|_| soft).and_then(Bit::look).map_or(0.0, |l| l.width("-"));
            let w = bits.iter().map(Bit::width).sum();
            // Letters at both sides of a space may stand closer to it.
            let edge = |b: Option<&Bit>, l: &Look, last: bool| match b { Some(Bit::Text(s, o)) if o == l && l.spacing == 0.0 => if last { s.chars().next_back() } else { s.chars().next() }, _ => None };
            let near = |l: &Look| edge(units.last().and_then(|u: &Unit| u.bits.last()), l, true).map_or(0.0, |c| l.face.between(c, ' ')) + edge(bits.first(), l, false).map_or(0.0, |c| l.face.between(' ', c));
            let room = space.as_ref().map_or(0.0, |(l, n)| l.width(" ") * *n as f32 + near(l) * l.size);
            units.push(Unit { w, dash, room, space: space.take(), bits, new: std::mem::take(&mut new) });
        }
    }
    Ready { units, after: new }
}
impl Ready {
    fn set(&self, base: &Look, at: &Column, y: f32, bullet: Option<&str>, lang: &str, out: &mut Vec<Mark>) -> Lines {
        // What is wider than all of a line has to be cut.
        let cut: Vec<Unit>;
        let units = if self.units.iter().any(|u| u.w > at.width + 0.5) { cut = self.units.iter().flat_map(|u| u.cut(at.width, lang)).collect(); &cut } else { &self.units };
        let rtl = at.rtl.unwrap_or_else(|| crate::bidi::from_right(lang) || crate::bidi::right(units.iter().flat_map(|u| &u.bits).filter_map(|b| if let Bit::Text(s, _) = b { Some(s) } else { None }).flat_map(|s| s.chars())));
        // Then it begins at the right, and so does the sign of a list.
        let turned = Column { align: if at.align == 0 { 2 } else { at.align }, x: if bullet.is_some() { 0.0 } else { at.x }, tall: at.tall, ..*at };
        let at = if rtl && at.rtl.is_none() { &turned } else { at };
        let mut set = Setter { rtl, base, at, y, right: at.x, line: vec![], used: 0.0, more: 0.0, out };
        if let Some(b) = bullet {
            let look = Look { link: "".into(), skin: None, ..base.clone() };
            let w = look.width(b);
            set.line.push((Bit::Text(b.into(), look), if at.hang > 0.0 { -at.hang } else { -(w + base.size * 0.5).max(base.size * 0.85) }));
        }
        // The first of each line.
        let first = if at.align == JUSTIFY { evenly(units, at.width) } else { fair(units, at.width, at.wrap) };
        let mut from = 0;
        for end in first.iter().skip(1).copied().chain([units.len()]) {
            let line = &units[from..end];
            let last = end == units.len() || units[end].new > 0;
            for _ in 0..line.first().map_or(0, |u| u.new) {
                // Of breaks that come together, each is a line.
                set.flush();
            }
            let gaps = line.iter().skip(1).filter(|u| u.space.is_some()).count();
            let used: f32 = line.iter().enumerate().map(|(i, u)| u.w + if i > 0 { u.room } else { 0.0 }).sum::<f32>() + if last { 0.0 } else { line.last().map_or(0.0, |u| u.dash) };
            set.more = if at.align == JUSTIFY && !last && gaps > 0 { ((at.width - used) / gaps as f32).max(-0.05 * base.size) } else { 0.0 };
            for (i, u) in line.iter().enumerate() {
                set.add(u, i > 0);
            }
            if let (true, Some((Bit::Text(s, _), _))) = (!last && line.last().is_some_and(|u| u.dash > 0.0), set.line.last_mut()) {
                s.push('-');
            }
            if !last {
                set.flush();
            }
            from = end;
        }
        for _ in 0..self.after {
            set.flush();
        }
        set.flush();
        Lines { end: set.y, right: set.right }
    }
}
/// Both edges straight.
pub(crate) const JUSTIFY: u8 = 3;

/// What stays on one line.
struct Unit {
    bits: Vec<Bit>,
    w: f32,
    /// The width of the hyphen it gets if a line ends with it.
    dash: f32,
    space: Option<(Look, usize)>,
    room: f32,
    /// Line breaks before it.
    new: u32,
}
impl Unit {
    /// In parts that fit, if it is too wide for a line.
    fn cut(&self, width: f32, lang: &str) -> Vec<Unit> {
        // Better at a syllable than anywhere.
        if let ([Bit::Text(s, l)], true) = (&self.bits[..], self.w > width + 0.5 && width >= self.bits[0].look().map_or(0.0, |l| l.size * 3.0)) {
            let soft = if l.solid || s.contains("{page") { String::new() } else { crate::hyphen::soft(s, lang) };
            let mut lines: Vec<String> = vec![];
            let mut now = String::new();
            for p in soft.split('\u{ad}') {
                if !now.is_empty() && l.width(&now) + l.width(p) + l.width("-") > width { lines.push(std::mem::take(&mut now)); }
                now.push_str(p);
            }
            lines.push(now);
            if lines.len() > 1 && lines.iter().all(|p| l.width(p) + l.width("-") <= width + 0.5) {
                let last = lines.len() - 1;
                return lines.into_iter().enumerate().map(|(i, p)| Unit {
                    w: l.width(&p), bits: vec![Bit::Text(p, l.clone())], dash: if i == last { self.dash } else { l.width("-") },
                    space: self.space.clone().filter(|_| i == 0), room: if i == 0 { self.room } else { 0.0 }, new: if i == 0 { self.new } else { 0 },
                }).collect();
            }
        }
        let parts = if self.w > width + 0.5 { cut(self.bits.clone(), width) } else { vec![self.bits.clone()] };
        let last = parts.len() - 1;
        parts.into_iter().enumerate().map(|(i, bits)| Unit {
            w: bits.iter().map(Bit::width).sum(),
            bits,
            dash: if i == last { self.dash } else { 0.0 },
            space: self.space.clone().filter(|_| i == 0),
            room: if i == 0 { self.room } else { 0.0 },
            new: if i == 0 { self.new } else { 0 },
        }).collect()
    }
}
/// As much on each line as fits.
fn greedy(units: &[Unit], width: f32) -> Vec<usize> {
    let (mut out, mut used) = (vec![], 0.0);
    for (i, u) in units.iter().enumerate() {
        if i == 0 || u.new > 0 || used > 0.0 && used + u.room + u.w + u.dash > width + 0.01 {
            out.push(i);
            used = u.w;
        } else {
            used += u.room + u.w;
        }
    }
    out
}
/// The same number of lines as that, but better divided if wished.
fn fair(units: &[Unit], width: f32, wrap: Wrap) -> Vec<usize> {
    let mut first = greedy(units, width);
    if wrap == Wrap::Plain || first.len() < 2 {
        return first;
    }
    let wide = |a: usize, b: usize| units[a..b].iter().enumerate().map(|(i, u)| u.w + if i > 0 { u.room } else { 0.0 }).sum::<f32>();
    // Each stretch between breaks that the author made.
    let ends: Vec<usize> = first.iter().copied().filter(|i| units[*i].new > 0 && *i > 0).chain([units.len()]).collect();
    let mut from = 0;
    for end in ends {
        let lines: Vec<usize> = first.iter().copied().filter(|i| (from..end).contains(i)).collect();
        let n = lines.len();
        let begin = from;
        from = end;
        // A page number is filled in later, so its width isn't known.
        if n < 2 || end - begin > 4000 {
            continue;
        }
        let last = wide(lines[n - 1], end);
        // How many of the last lines make up for a short one, and how short is too short.
        let (some, bad) = if wrap == Wrap::Balance { (n, true) } else { (n.min(4), last < width * 0.12 || last < width * 0.33 && end - lines[n - 1] == 1) };
        if !bad {
            continue;
        }
        let a = lines[n - some];
        let count = end - a;
        // The best way to make k lines of the first j units: every slack squared.
        let mut best = vec![vec![(f32::MAX, 0usize); count + 1]; some + 1];
        best[0][0].0 = 0.0;
        for k in 1..=some {
            for i in 0..count {
                let had = best[k - 1][i].0;
                if had == f32::MAX { continue; }
                let mut w = 0.0;
                for j in i..count {
                    let u = &units[a + j];
                    w += u.w + if j > i { u.room } else { 0.0 };
                    let ended = j + 1 == count;
                    if w + if ended { 0.0 } else { u.dash } > width + 0.01 && j > i { break; }
                    let slack = ((width - w) / width).max(0.0);
                    // In a paragraph the last line may be short, but not that short.
                    let cost = if ended && wrap == Wrap::Pretty { let few = if j == i { 0.33 } else { 0.2 }; if w < width * few { 4.0 * (few - w / width) + 0.5 } else { 0.0 } } else { slack * slack };
                    let hyphen = if !ended && units[a + j + 1].space.is_none() { 0.05 } else { 0.0 };
                    if k == some && !ended || k < some && ended { continue; }
                    if had + cost + hyphen < best[k][j + 1].0 { best[k][j + 1] = (had + cost + hyphen, i); }
                }
            }
        }
        if best[some][count].0 == f32::MAX { continue; }
        let mut j = count;
        for k in (1..=some).rev() {
            j = best[k][j].1;
            let at = first.iter().position(|x| *x == lines[n - some + k - 1]).unwrap();
            first[at] = a + j;
        }
    }
    first
}
/// The way TeX does it (Knuth and Plass, 1981): of all ways to break a whole
/// paragraph, the one whose spaces differ least from what they should be.
fn evenly(units: &[Unit], width: f32) -> Vec<usize> {
    let n = units.len();
    let mut out = vec![];
    let mut from = 0;
    while from < n {
        let end = (from + 1..n).find(|i| units[*i].new > 0).unwrap_or(n);
        // The least that all lines up to here can cost, and where the last of them began.
        let mut best = vec![(f32::MAX, from); end + 1];
        best[from].0 = 0.0;
        for i in from..end {
            if best[i].0 == f32::MAX {
                continue;
            }
            let (mut used, mut spaces) = (0.0f32, 0.0f32);
            for j in i..end {
                let u = &units[j];
                if j > i {
                    used += u.room;
                    spaces += u.room;
                }
                used += u.w;
                let last = j + 1 == end;
                let slack = width - used - if last { 0.0 } else { u.dash };
                // Spaces give way by a sixth at most.
                if slack < -spaces / 6.0 - 0.01 && j > i {
                    break;
                }
                // Between two pieces of a word without a hyphen is a poor place too.
                let glued = !last && units[j + 1].space.is_none();
                let bad = if last && slack >= 0.0 { 0.0 } else {
                    let ratio = slack / (spaces * if slack < 0.0 { 1.0 / 6.0 } else { 0.5 }).max(0.05 * width / 10.0);
                    100.0 * ratio.abs().powi(3)
                };
                // TeX's prices for hyphens one below another, and in the last line but one.
                let above = i > from && units[i].space.is_none();
                let mut cost = best[i].0 + (1.0 + bad.min(1e7)).powi(2).min(1e13) + if glued { 2500.0 } else { 0.0 };
                if above && glued { cost += 10_000.0; }
                if above && last { cost += 5_000.0; }
                if last && i > from && used < 0.12 * width { cost += 10_000.0; }
                if cost < best[j + 1].0 {
                    best[j + 1] = (cost, i);
                }
            }
        }
        let mut firsts = vec![];
        let mut at = end;
        while at > from {
            at = best[at].1;
            firsts.push(at);
        }
        out.extend(firsts.into_iter().rev());
        from = end;
    }
    out
}

/// Puts one line after another.
struct Setter<'a> {
    rtl: bool,
    base: &'a Look,
    at: &'a Column,
    y: f32,
    right: f32,
    /// What is in the line so far, with where each begins.
    line: Vec<(Bit, f32)>,
    used: f32,
    /// What each space gets on top, so that both edges are straight.
    more: f32,
    out: &'a mut Vec<Mark>,
}
impl Setter<'_> {
    /// The next thing in a line, after its space unless the line begins with it.
    fn add(&mut self, u: &Unit, spaced: bool) {
        let space = u.space.as_ref().filter(|_| spaced);
        let glued = space.is_none() && self.used > 0.0;
        if space.is_some() {
            self.used += u.room + self.more;
        }
        for (i, bit) in u.bits.iter().enumerate() {
            // The space is before the first piece only.
            let (space, glued) = if i == 0 { (space, glued) } else { (None, self.used > 0.0) };
            let w = if u.bits.len() == 1 { u.w } else { bit.width() };
            // Join pieces of the same look, so PDF text selects as whole lines.
            match (self.line.last_mut(), bit) {
                (Some((Bit::Text(had, look), x)), Bit::Text(s, l)) if look == l && *x >= 0.0 && (glued || space.is_some_and(|s| s.0 == *l) && self.more == 0.0) => {
                    if let Some((_, n)) = space {
                        had.extend(std::iter::repeat_n(' ', *n));
                    }
                    if glued && l.spacing == 0.0 {
                        if let (Some(a), Some(b)) = (had.chars().next_back(), s.chars().next()) { self.used += l.face.between(a, b) * l.size; }
                    }
                    had.push_str(s);
                }
                _ => self.line.push((bit.clone(), self.used)),
            }
            self.used += w;
        }
    }
    /// What was put in as it is read, in the places where it stands.
    fn turn(&mut self) {
        use crate::bidi;
        let sign = self.line.first().is_some_and(|l| l.1 < 0.0).then(|| self.line.remove(0));
        let line = std::mem::take(&mut self.line);
        // Each sign with its piece. Room between pieces is a piece too.
        let mut chars: Vec<(usize, char)> = vec![];
        let mut bits: Vec<Bit> = vec![];
        let mut end = 0.0;
        for (bit, x) in line {
            if x > end + 0.01 { chars.push((bits.len(), ' ')); bits.push(Bit::Room(x - end, self.base.clone())); }
            end = x + bit.width();
            match &bit { Bit::Text(s, _) => chars.extend(s.chars().map(|c| (bits.len(), c))), Bit::Room(..) => chars.push((bits.len(), ' ')), _ => chars.push((bits.len(), '\u{fffc}')) }
            bits.push(bit);
        }
        let levels = bidi::levels(&chars.iter().map(|c| c.1).collect::<Vec<_>>(), self.rtl);
        let mut parts: Vec<(usize, u8, String)> = vec![];
        for ((i, c), l) in chars.iter().zip(&levels) { match parts.last_mut() { Some(p) if p.0 == *i && p.1 == *l => p.2.push(*c), _ => parts.push((*i, *l, c.to_string())) } }
        // Spaces at the ends of a piece are room of their own: a browser would put them elsewhere.
        let parts: Vec<(usize, u8, String)> = parts.into_iter().flat_map(|(i, l, s)| {
            let (a, z) = (s.len() - s.trim_start_matches(' ').len(), s.trim_end_matches(' ').len());
            if l & 1 == 0 || a >= z || a == 0 && z == s.len() { return vec![(i, l, s)]; }
            [&s[..a], &s[a..z], &s[z..]].into_iter().filter(|p| !p.is_empty()).map(|p| (i, l, p.to_string())).collect()
        }).collect();
        let mut x = 0.0;
        for k in bidi::order(&parts.iter().map(|p| p.1).collect::<Vec<_>>()) {
            let (i, level, s) = &parts[k];
            let bit = match &bits[*i] {
                Bit::Text(_, l) if level & 1 == 1 && !s.trim().is_empty() => Bit::Text(format!("{}{s}{}", bidi::RTL, bidi::END), l.clone()),
                Bit::Text(_, l) => Bit::Text(s.clone(), l.clone()),
                b => b.clone(),
            };
            let w = bit.width();
            self.line.push((bit, x));
            x += w;
        }
        self.used = x;
        if let Some((b, x)) = sign { let w = b.width(); self.line.insert(0, if self.rtl { (b, self.used - x - w) } else { (b, x) }); }
    }
    fn flush(&mut self) {
        let at = self.at;
        if self.rtl || self.line.iter().any(|l| matches!(&l.0, Bit::Text(s, _) if crate::bidi::any(s))) { self.turn(); }
        let (mut up, mut down) = at.tall.around(self.base.face, self.base.size);
        for (b, _) in &self.line {
            let (u, d) = match b {
                Bit::Text(_, l) => { let (u, d) = at.tall.around(l.face, l.size); (u + l.rise, d - l.rise) }
                Bit::Thing(t) | Bit::Glued(t) => (t.up, t.down),
                Bit::Room(..) => continue,
            };
            (up, down) = (up.max(u), down.max(d));
        }
        let slack = (at.width - self.used).max(0.0);
        let left = at.x + [0.0, slack / 2.0, slack, 0.0][at.align as usize];
        self.right = self.right.max(left + self.used);
        let yb = self.y + up;
        // What is behind words comes first.
        let mut i = 0;
        while i < self.line.len() {
            let Some(skin) = self.line[i].0.look().and_then(|l| l.skin.clone()) else { i += 1; continue };
            let n = self.line[i..].iter().take_while(|b| b.0.look().and_then(|l| l.skin.as_ref()).is_some_and(|s| s.id == skin.id)).count();
            let all = &self.line[i..i + n];
            let look = all.iter().find_map(|b| if let Bit::Text(_, l) = &b.0 { Some(l) } else { None }).unwrap_or(self.base);
            let f = look.face.font();
            let (x, end) = (left + all[0].1, left + all[n - 1].1 + all[n - 1].0.width());
            let (top, foot) = (yb - look.rise - f.ascent * look.size - skin.room[0], yb - look.rise - f.descent * look.size + skin.room[1]);
            self.out.push(Prim::Rect { x, y: top, w: end - x, h: foot - top, r: skin.radius, ink: skin.ink }.into());
            i += n;
        }
        let last = self.line.len().saturating_sub(1);
        for (i, (bit, x)) in std::mem::take(&mut self.line).into_iter().enumerate() {
            let x = left + x;
            let wide = bit.width();
            let (s, look) = match bit {
                Bit::Text(s, look) => (s, look),
                Bit::Room(..) => continue,
                Bit::Thing(t) | Bit::Glued(t) => {
                    let mut art = t.art.clone();
                    crate::markup::shift(&mut art, x, yb - t.up);
                    self.out.extend(art);
                    continue;
                }
            };
            let y = yb - look.rise;
            let text = |x: f32, s: &str, align: u8| -> Mark { Prim::Text { x, y, s: s.into(), size: look.size, face: look.face, color: look.color, align }.into() };
            // Page numbers are filled in later, so pin the end that must not move.
            let number = s.contains("{page");
            let mut m: Vec<Mark> = if look.spacing != 0.0 && !number {
                let mut to = x;
                let s = crate::bidi::visual(&s, look.face.font());
                crate::shape::parts(&s).map(|c| { let m = text(to, c, 0); to += look.width(c); m }).collect()
            } else if number && at.align == 2 && i == last {
                vec![text(x + wide, &s, 2)]
            } else {
                vec![text(x, &s, 0)]
            };
            if !look.link.is_empty() {
                m[0].tip = Some(Rc::new(Tip { text: "".into(), pick: None, link: look.link.clone(), area: Rect { x0: x, y0: self.y, x1: x + wide, y1: self.y + up + down } }));
            }
            self.out.extend(m);
            let line = |y: f32| -> Mark { Prim::Path { pts: [[x, y], [x + wide, y]].into(), closed: false, ink: Ink::line(look.color.0, (look.size * 0.06).max(0.6)) }.into() };
            // Where something is told by its number, as in "see Figure 3", no line is needed.
            let quiet = look.link.starts_with('#') && look.link.contains(':');
            if !number && (look.under || !look.link.is_empty() && !quiet) {
                self.out.push(line(y + look.size * 0.14));
            }
            if !number && look.strike {
                self.out.push(line(y - look.size * 0.27));
            }
        }
        self.y += up + down;
        self.used = 0.0;
    }
}

/// The parts of a word that may stand on lines of their own, and which of them
/// get a hyphen then.
fn pieces(word: Vec<Bit>, may: Option<&[bool]>, mut at: usize) -> Vec<(Vec<Bit>, bool)> {
    // Where nothing special is in the text, words stay whole.
    let Some(may) = may else { return vec![(word, false)] };
    let mut out: Vec<(Vec<Bit>, bool)> = vec![(vec![], false)];
    let mut last = None;
    for bit in word {
        match bit {
            // Page numbers are filled in later.
            Bit::Text(s, look) if !s.contains("{page") => for c in s.chars() {
                if !look.solid && last.is_some_and(|l| l != ' ') && c != ' ' && may[at] {
                    out.last_mut().unwrap().1 = last == Some('\u{ad}');
                    out.push((vec![], false));
                }
                last = Some(c);
                at += 1;
                if !matches!(c, '\u{ad}' | '\u{200b}') {
                    grow(&mut out.last_mut().unwrap().0, c, &look);
                }
            },
            bit => {
                at += match &bit { Bit::Text(s, _) => s.chars().count(), Bit::Thing(_) => 1, _ => 0 };
                out.last_mut().unwrap().0.push(bit);
            }
        }
    }
    out
}
/// Something too long for any line, cut where it has to be.
fn cut(part: Vec<Bit>, width: f32) -> Vec<Vec<Bit>> {
    // Where only the widest word is wanted, words stay whole.
    let whole = |b: &Bit| match b { Bit::Text(s, l) => l.solid || s.contains("{page") || width < l.size * 3.0, Bit::Room(..) => false, Bit::Thing(_) | Bit::Glued(_) => true };
    if part.iter().any(whole) {
        return vec![part];
    }
    let mut out = vec![];
    let (mut now, mut used): (Vec<Bit>, f32) = (vec![], 0.0);
    for bit in part {
        let Bit::Text(s, look) = bit else { used += bit.width(); now.push(bit); continue };
        for p in crate::shape::parts(&s) {
            let w = look.width(p);
            if used + w > width && used > 0.0 {
                out.push(std::mem::take(&mut now));
                used = 0.0;
            }
            used += w;
            p.chars().for_each(|c| grow(&mut now, c, &look));
        }
    }
    out.push(now);
    out
}
fn grow(part: &mut Vec<Bit>, c: char, look: &Look) {
    match part.last_mut() {
        Some(Bit::Text(s, l)) if l == look => s.push(c),
        _ => part.push(Bit::Text(c.into(), look.clone())),
    }
}

/// Paragraphs that were cut and measured lately, by their words and looks.
/// When there are many, those not asked for since the last clearing go.
#[derive(Default)]
struct Lately { now: Kept, before: Kept }
type Kept = std::collections::HashMap<(String, Face, [u32; 3], bool, String), Rc<Ready>>;
thread_local!(static LATELY: std::cell::RefCell<Lately> = Default::default());

fn paragraph(body: &str, base: &Look, justify: bool, lang: &str) -> Rc<Ready> {
    let key = (body.to_string(), base.face, [base.size.to_bits(), base.color.0, crate::fonts::rev()], justify, lang.to_string());
    LATELY.with_borrow_mut(|k| {
        if let Some(r) = k.now.get(&key) { return r.clone(); }
        let r = k.before.remove(&key).unwrap_or_else(|| {
            let mut bits = spans(body, base);
            if justify {
                for b in &mut bits {
                    if let Bit::Text(s, l) = b { if l.face.font != 2 { *s = crate::hyphen::soft(s, lang); } }
                }
            }
            Rc::new(ready(bits, lang, false))
        });
        if k.now.len() >= 2000 { k.before = std::mem::take(&mut k.now); }
        k.now.insert(key, r.clone());
        r
    })
}

/// Text with light markup: **bold**, *italic*, `code`, [link](address),
/// [styled]{#c00 20}, "# " headings, "- " bullets, "1. " numbers.
pub(crate) fn rich(s: &str, t: &Text, color: Color, width: f32, lang: &str) -> (Vec<Mark>, f32) {
    paragraphs(s, t, color, width, lang, &mut vec![])
}
/// What one paragraph is, for those who divide a text.
struct Part { first: usize, leads: bool }
/// Where a text may end on one page: heights of the places that keep the
/// rules, and of all places. A paragraph has so many lines at least before the
/// end of a page and after it. A heading, and a line that ends in a colon,
/// don't stand there without what follows.
pub(crate) fn stops(s: &str, t: &Text, width: f32, lang: &str, orphans: usize, widows: usize) -> [Vec<f32>; 2] {
    let mut parts = vec![];
    let (art, _) = paragraphs(s, t, Color(0xff), width, lang, &mut parts);
    let mut lines: Vec<(usize, f32, f32)> = vec![];
    for (i, m) in art.iter().enumerate() {
        let crate::art::Prim::Text { y, size, .. } = &m.prim else { continue };
        let p = parts.partition_point(|p| p.first <= i) - 1;
        match lines.last_mut() {
            // Letters above and below the line belong to it.
            Some(l) if l.0 == p && (l.1 - y).abs() < t.size * 0.5 => { l.1 = l.1.max(*y); l.2 = l.2.max(*size); }
            _ => lines.push((p, *y, *size)),
        }
    }
    let free = crate::art::line_tops(&art, true);
    let mut out = [vec![], vec![]];
    for i in 1..lines.len() {
        let (a, b) = (lines[i - 1], lines[i]);
        let top = b.1 - b.2;
        let Some(top) = free.iter().copied().find(|y| (y - top).abs() < b.2 * 0.6) else { continue };
        let above = lines[..i].iter().rev().take_while(|l| l.0 == b.0).count();
        let below = lines[i..].iter().take_while(|l| l.0 == b.0).count();
        if if a.0 == b.0 { above >= orphans && below >= widows } else { !parts[a.0].leads } { out[0].push(top); }
        out[1].push(top);
    }
    out
}
fn paragraphs(s: &str, t: &Text, color: Color, width: f32, lang: &str, parts: &mut Vec<Part>) -> (Vec<Mark>, f32) {
    let mut out: Vec<Mark> = vec![];
    let mut y = 0.0;
    for (i, para) in s.split('\n').enumerate() {
        let bare = para.trim_end_matches(['*', ' ']);
        parts.push(Part { first: out.len(), leads: bare.starts_with('#') || bare.ends_with(':') || bare.starts_with("**") && para.trim_end().ends_with("**") && !bare[2..].contains("**") });
        // A formula by itself: $$x = 1$$, and after it what it is called.
        if let Some((tex, name)) = para.trim().strip_prefix("$$").and_then(|p| p.split_once("$$")) {
            let look = Look::new(t.face, t.size, color);
            let mut f = crate::math::formula(tex, t.size * 1.1, color, true);
            let side = if name.trim().is_empty() { 0.0 } else { look.width(name.trim()) + t.size };
            let room = width - 2.0 * side;
            let k = (room / f.w).min(1.0);
            if k < 1.0 {
                // Too wide for the page, so all of it gets smaller.
                f = crate::math::formula(tex, t.size * 1.1 * k, color, true);
            }
            let gap = t.size * 0.35;
            let x = match t.align { 0 | JUSTIFY | 1 => (width - f.w) / 2.0, _ => width - side - f.w };
            let mut art = f.art;
            crate::markup::shift(&mut art, x, y + gap);
            out.extend(art);
            if side > 0.0 {
                out.push(Prim::Text { x: width, y: y + gap + f.up, s: name.trim().into(), size: t.size, face: t.face, color, align: 2 }.into());
            }
            y += f.up + f.down + 2.0 * gap;
            continue;
        }
        // "- " and "1. " begin an item of a list, and two spaces before them go one level deeper.
        let (deep, item) = (para.len() - para.trim_start_matches(' ').len(), para.trim_start_matches(' '));
        let number = item.bytes().take_while(u8::is_ascii_digit).count();
        let number = ((1..=3).contains(&number) && item[number..].starts_with(". ")).then(|| &item[..=number]);
        let para = if number.is_some() || item.starts_with("- ") { item } else { para };
        let (scale, body, bullet) = match para {
            p if p.starts_with("# ") => (1.7, &p[2..], None),
            p if p.starts_with("## ") => (1.35, &p[3..], None),
            p if p.starts_with("### ") => (1.1, &p[4..], None),
            p if p.starts_with("- ") => (1.0, &p[2..], Some(["•", "–"][deep / 2 % 2])),
            p => (1.0, &p[number.map_or(0, |n| n.len() + 1)..], number),
        };
        let size = t.size * scale;
        let base = Look::new(Face { bold: t.face.bold || scale > 1.0, ..t.face }, size, color);
        if scale > 1.0 && i > 0 {
            y += size * 0.35;
        }
        let indent = match (bullet, number) {
            (None, _) => 0.0,
            (_, Some(n)) => base.width(n) + size * 0.5,
            _ => size * 1.1,
        };
        let hang = if bullet.is_some() { t.indent } else { 0.0 };
        let indent = if hang > 0.0 { hang * (1 + deep / 2) as f32 } else if bullet.is_some() { indent + size * 1.1 * (deep / 2) as f32 } else { 0.0 };
        let at = Column { rtl: None, hang, x: indent, width: width - indent, align: t.align, tall: Tall::Times(t.leading), wrap: if scale > 1.0 && t.wrap == Wrap::Pretty { Wrap::Balance } else { t.wrap } };
        y = paragraph(body, &base, t.align == JUSTIFY, lang).set(&base, &at, y, bullet, lang, &mut out).end;
        if scale > 1.0 {
            y += size * 0.15;
        }
    }
    (out, y)
}

/// Reads "[words](address)" or "[words]{color size}" at the start of `s`.
/// Returns the words, how they look, and how much that takes.
fn bracket<'a>(s: &'a str, l: &Look) -> Option<(&'a str, Look, usize)> {
    let (words, after) = s.strip_prefix('[')?.split_once(']')?;
    if words.is_empty() || words.contains('[') {
        return None;
    }
    let mut look = l.clone();
    let arg = if let Some(r) = after.strip_prefix('(') {
        let arg = r.split_once(')')?.0;
        if arg.is_empty() || !crate::props::safe_link(arg) {
            return None;
        }
        look.link = arg.into();
        arg
    } else {
        let arg = after.strip_prefix('{')?.split_once('}')?.0;
        if arg.trim().is_empty() {
            return None;
        }
        for a in arg.split_whitespace() {
            // Above or below the line, and smaller.
            if a == "^" || a == "_" {
                look.rise += if a == "^" { l.size * 0.36 } else { -l.size * 0.16 };
                look.size = l.size * 0.72;
                continue;
            }
            match a.parse::<f32>() {
                Ok(n) if (1.0..=500.0).contains(&n) => look.size = n,
                _ => look.color = Color::parse(a).ok()?,
            }
        }
        arg
    };
    Some((words, look, words.len() + arg.len() + 4))
}

fn spans(s: &str, base: &Look) -> Vec<Bit> {
    let mut out: Vec<Bit> = vec![];
    let mut cur = String::new();
    let (mut bold, mut italic) = (false, false);
    let mut rest = s;
    let look = |bold: bool, italic: bool| Look { face: Face { bold: base.face.bold || bold, italic: base.face.italic || italic, ..base.face }, ..base.clone() };
    while let Some(c) = rest.chars().next() {
        // Up to the next sign that could mean something.
        let n = rest.find(['$', '\\', '*', '`', '[']).unwrap_or(rest.len());
        if n > 0 {
            cur.push_str(&rest[..n]);
            rest = &rest[n..];
            continue;
        }
        // Formulas stand between dollar signs. So that prices don't become some,
        // there is no space inside of them and no digit after the second.
        if let Some(tex) = rest.strip_prefix('$').filter(|r| !r.starts_with(|c: char| c.is_whitespace() || c == '$')) {
            let end = tex.match_indices('$').map(|m| m.0).find(|i| !tex[..*i].ends_with('\\')).filter(|i| *i > 0 && !tex[..*i].ends_with(char::is_whitespace) && !tex[*i + 1..].starts_with(|c: char| c.is_ascii_digit()));
            if let Some(end) = end {
                let l = look(bold, italic);
                out.push(Bit::Text(std::mem::take(&mut cur), l.clone()));
                let mut f = crate::math::formula(&tex[..end], l.size, l.color, false);
                // Room for lines above and below, as for words.
                let (up, down) = Tall::Times(1.15).around(l.face, l.size);
                let more = (up - f.up).max(0.0);
                crate::markup::shift(&mut f.art, 0.0, more);
                (f.up, f.down) = (f.up + more, f.down.max(down));
                // It stays with the words around it.
                out.push(Bit::Glued(Rc::new(f)));
                rest = &tex[end + 1..];
                continue;
            }
        }
        // A sign after a backslash is only itself.
        if let Some(sign) = rest.strip_prefix('\\').and_then(|r| r.chars().next()).filter(|c| "$*[`".contains(*c)) {
            cur.push(sign);
            rest = &rest[2..];
            continue;
        }
        // A marker opens before a letter and needs a partner further on.
        let opens = |m: &str| rest[m.len()..].starts_with(|c: char| !c.is_whitespace()) && rest[m.len()..].contains(m);
        if rest.starts_with("**") && (bold || opens("**")) {
            out.push(Bit::Text(std::mem::take(&mut cur), look(bold, italic)));
            bold = !bold;
            rest = &rest[2..];
        } else if c == '*' && !rest.starts_with("**") && (italic || opens("*")) {
            out.push(Bit::Text(std::mem::take(&mut cur), look(bold, italic)));
            italic = !italic;
            rest = &rest[1..];
        } else if let Some(e) = rest.strip_prefix('`').and_then(|r| r.find('`')) {
            let l = look(bold, italic);
            out.push(Bit::Text(std::mem::take(&mut cur), l.clone()));
            out.push(Bit::Text(rest[1..1 + e].into(), Look { face: Face { font: 2, ..l.face }, ..l }));
            rest = &rest[e + 2..];
        } else if let Some((words, inner, len)) = bracket(rest, &look(bold, italic)) {
            out.push(Bit::Text(std::mem::take(&mut cur), look(bold, italic)));
            out.extend(spans(words, &inner));
            rest = &rest[len..];
        } else {
            cur.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out.push(Bit::Text(cur, look(bold, italic)));
    out
}

#[cfg(test)]
mod speed {
    /// cargo test --release -p lilavati-core speed -- --ignored --nocapture
    // spec: document.rich
    #[test]
    #[ignore = "it only measures"]
    fn five_hundred_texts() {
        let words = "Most people who work together well agree early on what matters, and say plainly when it changes. Šiandien oras **gražus**, bet rytoj *lis*; see [the plan](https://example.com/a) for 2026-12-25. ";
        let all: Vec<String> = (0..500).map(|i| format!("{i} {}", words.repeat(1 + i % 3))).collect();
        let letters: usize = all.iter().map(|s| s.chars().count()).sum();
        for (name, align) in [("left", 0), ("justified", super::JUSTIFY)] {
            let t = super::Text { text: "".into(), size: 14.0, face: super::Face::default(), align, md: true, leading: 1.4, wrap: super::Wrap::Pretty, indent: 0.0, cut: [0.0; 2] };
            let run = |what: &str, widths: &[f32]| {
                let at = std::time::Instant::now();
                let mut n = 0;
                for w in widths { for s in &all { n += super::rich(s, &t, super::Color(0x000000ff), *w, "en").0.len(); } }
                println!("{name:<10}{what:<22}{:>8.2} ms for 500 texts, {letters} letters ({n})", at.elapsed().as_secs_f64() * 1e3 / widths.len() as f64);
            };
            run("the first time", &[400.0]);
            run("at another width", &[300.0, 320.0, 340.0, 360.0, 380.0, 410.0, 450.0, 500.0]);
        }
        let f = super::Face::default();
        let at = std::time::Instant::now();
        let mut w = 0.0;
        for _ in 0..20 { for s in &all { w += f.width(s, 14.0); } }
        println!("widths alone: {:.2} ns a letter ({w})", at.elapsed().as_secs_f64() * 1e9 / 20.0 / letters as f64);
    }
}
