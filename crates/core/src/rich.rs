//! Text with styles inside it: templates, light markup and line breaking.
use crate::art::{Ink, Mark, Prim, Script, Tip};
use crate::data::Data;
use crate::font::{may_break, Face};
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
        let (body, after) = rest[i + 2..].split_once(if code { "%}" } else { "}}" }).ok_or(if code { "{% has no %}" } else { "{{ has no }}" })?;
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
            Ok(v) if html => out.push_str(&crate::html::esc(&v.show(&lang))),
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
        self.face.width(s, self.size) + if self.spacing != 0.0 { self.spacing * s.chars().count() as f32 } else { 0.0 }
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
}
impl Bit {
    fn width(&self) -> f32 {
        match self { Bit::Text(s, l) => l.width(s), Bit::Room(w, _) => *w, Bit::Thing(t) => t.w }
    }
    fn look(&self) -> Option<&Look> {
        match self { Bit::Text(_, l) | Bit::Room(_, l) => Some(l), Bit::Thing(_) => None }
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
}
/// What lines took.
pub(crate) struct Lines {
    pub end: f32,
    pub right: f32,
}

#[derive(Default)]
struct Word {
    bits: Vec<Bit>,
    /// The spaces before it, by the look of the first, and how many.
    gap: Option<(Look, usize)>,
    /// On a new line in any case.
    new: bool,
}

/// Break what is in a column into lines, from `y` down. A line is as tall as
/// what stands in it, and as a line of `base` at least.
pub(crate) fn set_lines(bits: Vec<Bit>, base: &Look, at: &Column, y: f32, bullet: Option<&str>, out: &mut Vec<Mark>) -> Lines {
    let mut words = vec![Word::default()];
    for bit in bits {
        match bit {
            Bit::Text(text, look) => for (l, part) in text.split('\n').enumerate() {
                if l > 0 {
                    words.push(Word { new: true, ..Word::default() });
                }
                for (k, part) in part.split(' ').enumerate() {
                    if k > 0 {
                        words.push(Word { gap: Some((look.clone(), 1)), ..Word::default() });
                    }
                    if let (false, Some(w)) = (part.is_empty(), words.last_mut()) {
                        w.bits.push(Bit::Text(part.into(), look.clone()));
                    }
                }
            },
            Bit::Thing(t) => {
                // A line may end on both sides of it.
                if words.last().is_some_and(|w| !w.bits.is_empty()) {
                    words.push(Word::default());
                }
                words.last_mut().unwrap().bits.push(Bit::Thing(t));
                words.push(Word::default());
            }
            room => words.last_mut().unwrap().bits.push(room),
        }
    }
    let mut set = Setter { base, at, y, right: at.x, line: vec![], used: 0.0, out };
    if let Some(b) = bullet {
        let look = Look { link: "".into(), skin: None, ..base.clone() };
        let w = look.width(b);
        set.line.push((Bit::Text(b.into(), look), -(w + base.size * 0.5).max(base.size * 0.85)));
    }
    let mut gap: Option<(Look, usize)> = None;
    for word in words {
        if word.new {
            set.flush();
            gap = None;
        }
        gap = match (gap, word.gap) { (Some((l, n)), Some((_, m))) => Some((l, n + m)), (a, b) => a.or(b) };
        if word.bits.is_empty() {
            continue;
        }
        let mut space = gap.take().filter(|_| set.used > 0.0);
        let mut hyphen = false;
        for (piece, soft) in pieces(word.bits, at.width) {
            let w: f32 = piece.iter().map(Bit::width).sum();
            let room = space.as_ref().map_or(0.0, |(l, n)| l.width(" ") * *n as f32);
            let dash = piece.last().filter(|_| soft).and_then(Bit::look).map_or(0.0, |l| l.width("-"));
            if set.used > 0.0 && set.used + room + w + dash > at.width + 0.01 {
                if let (true, Some((Bit::Text(s, _), _))) = (hyphen, set.line.last_mut()) {
                    s.push('-');
                }
                set.flush();
                space = None;
            }
            set.add(space.take(), piece);
            hyphen = soft;
        }
    }
    set.flush();
    Lines { end: set.y, right: set.right }
}

/// Puts one line after another.
struct Setter<'a> {
    base: &'a Look,
    at: &'a Column,
    y: f32,
    right: f32,
    /// What is in the line so far, with where each begins.
    line: Vec<(Bit, f32)>,
    used: f32,
    out: &'a mut Vec<Mark>,
}
impl Setter<'_> {
    fn add(&mut self, space: Option<(Look, usize)>, piece: Vec<Bit>) {
        let glued = space.is_none() && self.used > 0.0;
        let (space, n) = space.map_or((None, 0), |(l, n)| (Some(l), n));
        if let Some(l) = &space {
            self.used += l.width(" ") * n as f32;
        }
        for bit in piece {
            let w = bit.width();
            // Join pieces of the same look, so PDF text selects as whole lines.
            match (self.line.last_mut(), &bit) {
                (Some((Bit::Text(had, look), x)), Bit::Text(s, l)) if look == l && *x >= 0.0 && (glued || space.as_ref() == Some(l)) => {
                    if !glued {
                        had.extend(std::iter::repeat_n(' ', n));
                    }
                    had.push_str(s);
                }
                _ => self.line.push((bit, self.used)),
            }
            self.used += w;
        }
    }
    fn flush(&mut self) {
        let at = self.at;
        let (mut up, mut down) = at.tall.around(self.base.face, self.base.size);
        for (b, _) in &self.line {
            let (u, d) = match b {
                Bit::Text(_, l) => { let (u, d) = at.tall.around(l.face, l.size); (u + l.rise, d - l.rise) }
                Bit::Thing(t) => (t.up, t.down),
                Bit::Room(..) => continue,
            };
            (up, down) = (up.max(u), down.max(d));
        }
        let slack = (at.width - self.used).max(0.0);
        let left = at.x + [0.0, slack / 2.0, slack][at.align as usize];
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
                Bit::Thing(t) => {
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
                s.split_inclusive(|_| true).map(|c| { let m = text(to, c, 0); to += look.width(c); m }).collect()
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
            if !number && (look.under || !look.link.is_empty()) {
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
/// get a hyphen then. A part too long for any line is cut where it has to be.
fn pieces(word: Vec<Bit>, width: f32) -> Vec<(Vec<Bit>, bool)> {
    let push = |part: &mut Vec<Bit>, c: char, look: &Look| match part.last_mut() {
        Some(Bit::Text(s, l)) if l == look => s.push(c),
        _ => part.push(Bit::Text(c.into(), look.clone())),
    };
    let mut out: Vec<(Vec<Bit>, bool)> = vec![(vec![], false)];
    let (mut before, mut last) = (None, None);
    for bit in word {
        match bit {
            // Page numbers are filled in later.
            Bit::Text(s, look) if !s.contains("{page") => for c in s.chars() {
                if !look.solid && last.is_some_and(|l| may_break(before, l, c)) {
                    out.last_mut().unwrap().1 = last == Some('\u{ad}');
                    out.push((vec![], false));
                }
                (before, last) = (last, Some(c));
                if !matches!(c, '\u{ad}' | '\u{200b}') {
                    push(&mut out.last_mut().unwrap().0, c, &look);
                }
            },
            bit => out.last_mut().unwrap().0.push(bit),
        }
    }
    let wide = |p: &[Bit]| p.iter().map(Bit::width).sum::<f32>();
    let mut cut = vec![];
    for (part, soft) in out {
        // Where only the widest word is wanted, words stay whole.
        let whole = |b: &Bit| match b { Bit::Text(s, l) => l.solid || s.contains("{page") || width < l.size * 3.0, Bit::Room(..) => false, Bit::Thing(_) => true };
        if wide(&part) <= width + 0.5 || part.iter().any(whole) {
            cut.push((part, soft));
            continue;
        }
        let (mut now, mut used): (Vec<Bit>, f32) = (vec![], 0.0);
        for bit in part {
            let Bit::Text(s, look) = bit else { used += bit.width(); now.push(bit); continue };
            for c in s.chars() {
                let w = look.width(c.encode_utf8(&mut [0; 4]));
                if used + w > width && used > 0.0 {
                    cut.push((std::mem::take(&mut now), false));
                    used = 0.0;
                }
                used += w;
                push(&mut now, c, &look);
            }
        }
        cut.push((now, soft));
    }
    cut
}

/// Text with light markup: **bold**, *italic*, `code`, [link](address),
/// [styled]{#c00 20}, "# " headings, "- " bullets.
pub(crate) fn rich(s: &str, t: &Text, color: Color, width: f32) -> (Vec<Mark>, f32) {
    let mut out: Vec<Mark> = vec![];
    let mut y = 0.0;
    for (i, para) in s.split('\n').enumerate() {
        let (scale, body, bullet) = match para {
            p if p.starts_with("# ") => (1.7, &p[2..], false),
            p if p.starts_with("## ") => (1.35, &p[3..], false),
            p if p.starts_with("### ") => (1.1, &p[4..], false),
            p if p.starts_with("- ") => (1.0, &p[2..], true),
            p => (1.0, p, false),
        };
        let size = t.size * scale;
        let base = Look::new(Face { bold: t.face.bold || scale > 1.0, ..t.face }, size, color);
        if scale > 1.0 && i > 0 {
            y += size * 0.35;
        }
        let indent = if bullet { size * 1.1 } else { 0.0 };
        let at = Column { x: indent, width: width - indent, align: t.align, tall: Tall::Times(t.leading) };
        y = set_lines(spans(body, &base), &base, &at, y, bullet.then_some("•"), &mut out).end;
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
