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
    /// Color behind the letters.
    pub back: Color,
    pub under: bool,
}
pub(crate) type Run = (String, Look);

/// Where lines go.
pub(crate) struct Column {
    pub x: f32,
    pub width: f32,
    /// 0 left, 1 center, 2 right
    pub align: u8,
    pub leading: f32,
}

/// Break runs into lines from `y` down and return where they end. A line is as
/// tall as its largest letters, `base` at least. Line breaks in the text count.
pub(crate) fn set_lines(runs: &[Run], base: &Look, at: &Column, y: f32, bullet: Option<&str>, out: &mut Vec<Mark>) -> f32 {
    let mut y = y;
    // Words made of pieces of one look. None is a forced break.
    let mut words: Vec<Option<Vec<Run>>> = vec![Some(vec![])];
    for (text, look) in runs {
        for (l, part) in text.split('\n').enumerate() {
            if l > 0 {
                words.extend([None, Some(vec![])]);
            }
            for (k, part) in part.split(' ').enumerate() {
                if k > 0 {
                    words.push(Some(vec![]));
                }
                if let (false, Some(Some(w))) = (part.is_empty(), words.last_mut()) {
                    w.push((part.into(), look.clone()));
                }
            }
        }
    }
    let mut line: Vec<(String, Look, f32)> = vec![];
    let mut used = 0.0;
    let mut flush = |line: &mut Vec<(String, Look, f32)>, used: f32, y: &mut f32| {
        let size = line.iter().map(|l| l.1.size).fold(base.size, f32::max);
        let slack = (at.width - used).max(0.0);
        let left = at.x + [0.0, slack / 2.0, slack][at.align as usize];
        let (yb, lh) = (*y + base.face.baseline_in(size, at.leading), size * at.leading);
        let last = line.len().saturating_sub(1);
        for (i, (s, look, x)) in line.drain(..).enumerate() {
            let x = left + x;
            let wide = look.face.width(&s, look.size);
            if look.back.visible() {
                let (up, h) = (look.size * 0.95, look.size * 1.25);
                out.push(Prim::Rect { x: x - look.size * 0.15, y: yb - up, w: wide + look.size * 0.3, h, r: look.size * 0.15, ink: Ink::fill(look.back.0) }.into());
            }
            // Page numbers are filled in later, so pin the end that must not move.
            let number = s.contains("{page");
            let (tx, align) = if number && at.align == 2 && i == last { (x + wide, 2) } else { (x, 0) };
            let mut m: Mark = Prim::Text { x: tx, y: yb, s: s.into(), size: look.size, face: look.face, color: look.color, align }.into();
            if !look.link.is_empty() {
                m.tip = Some(Rc::new(Tip { text: "".into(), pick: None, link: look.link.clone(), area: Rect { x0: x, y0: *y, x1: x + wide, y1: *y + lh } }));
            }
            out.push(m);
            if !number && (look.under || !look.link.is_empty()) {
                let u = yb + look.size * 0.14;
                out.push(Prim::Path { pts: [[x, u], [x + wide, u]].into(), closed: false, ink: Ink::line(look.color.0, (look.size * 0.06).max(0.6)) }.into());
            }
        }
        *y += lh;
    };
    if let Some(b) = bullet {
        let w = base.face.width(b, base.size);
        line.push((b.into(), Look { link: "".into(), ..base.clone() }, -(w + base.size * 0.5).max(base.size * 0.85)));
    }
    for word in words {
        let Some(word) = word else {
            flush(&mut line, used, &mut y);
            used = 0.0;
            continue;
        };
        // A space is as wide as the letters before it make it.
        let mut gap = line.last().filter(|_| used > 0.0).map_or(0.0, |l| l.1.face.width(" ", l.1.size));
        let mut hyphen = false;
        for (piece, soft) in pieces(word, at.width) {
            let w = wide(&piece);
            if used > 0.0 && used + gap + w + if soft { piece.last().map_or(0.0, |l| l.1.face.width("-", l.1.size)) } else { 0.0 } > at.width {
                if let (true, Some(l)) = (hyphen, line.last_mut()) {
                    l.0.push('-');
                }
                flush(&mut line, used, &mut y);
                used = 0.0;
            } else {
                used += gap;
            }
            let glued = gap == 0.0 && used > 0.0;
            gap = 0.0;
            hyphen = soft;
            for (s, f) in piece {
                let w = f.face.width(&s, f.size);
                // Join pieces of the same look, so PDF text selects as whole lines.
                match line.last_mut() {
                    Some((prev, pf, x)) if glued && *pf == f && *x >= 0.0 => prev.push_str(&s),
                    Some((prev, pf, x)) if *pf == f && *x >= 0.0 && (*x + f.face.width(prev, f.size) + f.face.width(" ", f.size) - used).abs() < 0.01 => {
                        prev.push(' ');
                        prev.push_str(&s);
                    }
                    _ => line.push((s, f, used)),
                }
                used += w;
            }
        }
    }
    flush(&mut line, used, &mut y);
    y
}

fn wide(word: &[Run]) -> f32 {
    word.iter().map(|(s, f)| f.face.width(s, f.size)).sum()
}
/// The parts of a word that may stand on lines of their own, and which of them
/// get a hyphen then. A part too long for any line is cut where it has to be.
fn pieces(word: Vec<Run>, width: f32) -> Vec<(Vec<Run>, bool)> {
    let mut out: Vec<(Vec<Run>, bool)> = vec![(vec![], false)];
    let (mut before, mut last) = (None, None);
    for (s, look) in word {
        // Page numbers are filled in later.
        if s.contains("{page") {
            out.last_mut().unwrap().0.push((s, look));
            continue;
        }
        for c in s.chars() {
            if last.is_some_and(|l| may_break(before, l, c)) {
                out.last_mut().unwrap().1 = last == Some('\u{ad}');
                out.push((vec![], false));
            }
            (before, last) = (last, Some(c));
            if matches!(c, '\u{ad}' | '\u{200b}') {
                continue;
            }
            let part = &mut out.last_mut().unwrap().0;
            match part.last_mut() {
                Some((s, l)) if *l == look => s.push(c),
                _ => part.push((c.into(), look.clone())),
            }
        }
    }
    // Where only the widest word is wanted, words stay whole.
    if out.iter().all(|p| wide(&p.0) <= width || p.0.first().is_none_or(|r| width < r.1.size * 3.0)) {
        return out;
    }
    let mut cut = vec![];
    for (part, soft) in out {
        if wide(&part) <= width + 0.5 || part.iter().any(|r| r.0.contains("{page")) {
            cut.push((part, soft));
            continue;
        }
        let (mut now, mut used): (Vec<Run>, f32) = (vec![], 0.0);
        for (s, look) in part {
            for c in s.chars() {
                let w = look.face.width(c.encode_utf8(&mut [0; 4]), look.size);
                if used + w > width && used > 0.0 {
                    cut.push((std::mem::take(&mut now), false));
                    used = 0.0;
                }
                used += w;
                match now.last_mut() {
                    Some((s, l)) if *l == look => s.push(c),
                    _ => now.push((c.into(), look.clone())),
                }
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
        let base = Look { face: Face { bold: t.face.bold || scale > 1.0, ..t.face }, size, color, link: "".into(), back: Color(0), under: false };
        if scale > 1.0 && i > 0 {
            y += size * 0.35;
        }
        let indent = if bullet { size * 1.1 } else { 0.0 };
        let at = Column { x: indent, width: width - indent, align: t.align, leading: t.leading };
        y = set_lines(&spans(body, &base), &base, &at, y, bullet.then_some("•"), &mut out);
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

fn spans(s: &str, base: &Look) -> Vec<Run> {
    let mut out: Vec<Run> = vec![];
    let mut cur = String::new();
    let (mut bold, mut italic) = (false, false);
    let mut rest = s;
    let look = |bold: bool, italic: bool| Look { face: Face { bold: base.face.bold || bold, italic: base.face.italic || italic, ..base.face }, ..base.clone() };
    while let Some(c) = rest.chars().next() {
        // A marker opens before a letter and needs a partner further on.
        let opens = |m: &str| rest[m.len()..].starts_with(|c: char| !c.is_whitespace()) && rest[m.len()..].contains(m);
        if rest.starts_with("**") && (bold || opens("**")) {
            out.push((std::mem::take(&mut cur), look(bold, italic)));
            bold = !bold;
            rest = &rest[2..];
        } else if c == '*' && !rest.starts_with("**") && (italic || opens("*")) {
            out.push((std::mem::take(&mut cur), look(bold, italic)));
            italic = !italic;
            rest = &rest[1..];
        } else if let Some(e) = rest.strip_prefix('`').and_then(|r| r.find('`')) {
            let l = look(bold, italic);
            out.push((std::mem::take(&mut cur), l.clone()));
            out.push((rest[1..1 + e].into(), Look { face: Face { font: 2, ..l.face }, ..l }));
            rest = &rest[e + 2..];
        } else if let Some((words, inner, len)) = bracket(rest, &look(bold, italic)) {
            out.push((std::mem::take(&mut cur), look(bold, italic)));
            out.extend(spans(words, &inner));
            rest = &rest[len..];
        } else {
            cur.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out.push((cur, look(bold, italic)));
    out
}
