//! What was traced as SVG, small and readable: equal shapes are said once,
//! looks are classes, words are words. And the words by themselves, as places
//! that others can fill: which section, what kind, where, how wide.
use super::trace::*;
use crate::image::to_base64;
use std::collections::HashMap;
use std::fmt::Write as _;

/// A line of words with one look for each stretch.
#[derive(Clone, Debug)]
pub struct Piece { pub face: usize, pub size: f64, pub fill: Paint, pub see: f64, pub chars: Vec<(char, f64)>, pub end: f64 }
#[derive(Clone, Debug)]
pub struct Line { pub x: f64, pub y: f64, pub end: f64, pub pieces: Vec<Piece> }
/// A paragraph: its place, its lines, and the words with `**` around what is bold and `*` around what leans.
#[derive(Clone, Debug)]
pub struct Slot { pub page: usize, pub lines: Vec<Line>, pub lead: f64, pub words: String, pub wide: f64, pub room: [f64; 2], pub kind: &'static str, pub section: String, pub id: String, pub name: String }
/// One layer of a page: a drawing, or a picture at its place.
pub enum Layer { Svg(String), Photo { data: usize, x: f64, y: f64, w: f64, h: f64, see: f64 } }
pub struct Shell { pub t: Traced, pub css: String, pub defs: String, pub layers: Vec<Vec<Layer>>, pub slots: Vec<Slot> }

fn n(v: f64) -> String { let mut s = format!("{:.2}", v); if s.contains('.') { s.truncate(s.trim_end_matches('0').trim_end_matches('.').len()); } if s == "-0" { s = "0".into(); } if let Some(r) = s.strip_prefix("0.") { return format!(".{r}"); } if let Some(r) = s.strip_prefix("-0.") { return format!("-.{r}"); } s }
fn hex(c: [u8; 3]) -> String { if c.iter().all(|v| v >> 4 == v & 15) { format!("#{:x}{:x}{:x}", c[0] & 15, c[1] & 15, c[2] & 15) } else { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) } }
pub fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }

/// Lines as SVG writes them, each point from the last one. Rounding never adds up.
fn path(segs: &[Seg], from: P2) -> String {
    let (mut o, mut at, mut start, mut was) = (String::new(), (0i64, 0i64), (0i64, 0i64), ' ');
    let q = |p: &P2| (((p.0 - from.0) * 100.0).round() as i64, ((p.1 - from.1) * 100.0).round() as i64);
    let num = |o: &mut String, v: i64| { let s = n(v as f64 / 100.0); if !o.ends_with(|c: char| c.is_ascii_alphabetic()) && !s.starts_with('-') { o.push(' '); } o.push_str(&s); };
    for (i, s) in segs.iter().enumerate() {
        match s {
            Seg::M(p) => { let p = q(p); if matches!(segs.get(i + 1), None | Some(Seg::M(_))) { continue; } o.push(if o.is_empty() { 'M' } else { 'm' }); num(&mut o, p.0 - at.0); num(&mut o, p.1 - at.1); at = p; start = p; was = 'm'; }
            Seg::L(p) => { let p = q(p); let (x, y) = (p.0 - at.0, p.1 - at.1); if x == 0 && y == 0 { continue; } let k = if y == 0 { 'h' } else if x == 0 { 'v' } else { 'l' }; if was != k { o.push(k); } if k != 'v' { num(&mut o, x); } if k != 'h' { num(&mut o, y); } at = p; was = k; }
            Seg::C(a, b, p) => { if was != 'c' { o.push('c'); } for r in [a, b, p] { let r = q(r); num(&mut o, r.0 - at.0); num(&mut o, r.1 - at.1); } at = q(p); was = 'c'; }
            Seg::Z => if was != 'z' { o.push('z'); at = start; was = 'z'; }
        }
    }
    o
}
fn split(s: &[Seg]) -> Vec<Vec<Seg>> { let mut o: Vec<Vec<Seg>> = vec![]; for s in s { if matches!(s, Seg::M(_)) || o.is_empty() { o.push(vec![]); } if let Some(l) = o.last_mut() { l.push(*s); } } o }
/// Holes by counting, as holes by direction: every second ring runs the other way.
fn wound(s: &[Seg]) -> Vec<Seg> {
    let parts = split(s);
    let pts: Vec<Vec<P2>> = parts.iter().map(|p| p.iter().flat_map(|s| match s { Seg::M(p) | Seg::L(p) => vec![*p], Seg::C(a, b, p) => vec![*a, *b, *p], Seg::Z => vec![] }).collect()).collect();
    let area = |p: &[P2]| (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>();
    let inside = |q: P2, p: &[P2]| (0..p.len()).filter(|i| { let (a, b) = (p[*i], p[(*i + 1) % p.len()]); (a.1 > q.1) != (b.1 > q.1) && q.0 < (b.0 - a.0) * (q.1 - a.1) / (b.1 - a.1) + a.0 }).count() % 2 == 1;
    let mut o = vec![];
    for (i, p) in parts.iter().enumerate() {
        if pts[i].len() < 3 { continue; }
        let deep = (0..parts.len()).filter(|k| *k != i && inside(pts[i][0], &pts[*k])).count();
        if (area(&pts[i]) > 0.0) == (deep % 2 == 0) { o.extend(p.iter().copied()); continue; }
        // Backwards: from the last point to the first.
        let mut ends: Vec<(P2, Option<(P2, P2)>)> = vec![];
        for s in p { match s { Seg::M(q) | Seg::L(q) => ends.push((*q, None)), Seg::C(a, b, q) => ends.push((*q, Some((*a, *b)))), Seg::Z => {} } }
        o.push(Seg::M(ends[ends.len() - 1].0));
        for k in (1..ends.len()).rev() { o.push(match ends[k].1 { Some((a, b)) => Seg::C(b, a, ends[k - 1].0), None => Seg::L(ends[k - 1].0) }); }
        o.push(Seg::Z);
    }
    o
}
fn meet(a: [f64; 4], b: [f64; 4]) -> [f64; 4] { [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])] }
fn within(a: [f64; 4], b: [f64; 4]) -> bool { a[0] >= b[0] - 0.02 && a[1] >= b[1] - 0.02 && a[2] <= b[2] + 0.02 && a[3] <= b[3] + 0.02 }
fn apart(a: [f64; 4], b: [f64; 4]) -> bool { a[2] <= b[0] + 0.001 || b[2] <= a[0] + 0.001 || a[3] <= b[1] + 0.001 || b[3] <= a[1] + 0.001 }

/// Classes, shapes that come again, and shades, for the whole document.
#[derive(Default)]
struct Book { looks: Vec<String>, by: HashMap<String, usize>, shapes: HashMap<String, (usize, usize)>, defs: String }
impl Book {
    fn class(&mut self, s: String) -> String { let i = *self.by.entry(s.clone()).or_insert_with(|| { self.looks.push(s); self.looks.len() - 1 }); short(i) }
}
/// a, b, … z, aa, ab …
fn short(mut i: usize) -> String { let mut s = String::new(); loop { s.insert(0, (b'a' + (i % 26) as u8) as char); if i < 26 { return s; } i = i / 26 - 1; } }
fn paint(p: &Paint) -> String { match p { Paint::No => "none".into(), Paint::Flat(c) => hex(*c), Paint::Blend(i) => format!("url(#g{i})") } }

/// A box as it is seen through all that cuts it, and what else has to cut it.
fn cut(t: &Traced, clip: &[usize], b: [f64; 4], page: [f64; 4]) -> ([f64; 4], Vec<usize>) {
    let (mut open, mut left) = (page, vec![]);
    for i in clip { let (s, _) = &t.clips[*i]; if s.is_empty() { open = [0.0, 0.0, -1.0, -1.0]; continue; } let f = frame(s); open = meet(open, f); if boxed(s).is_none() && !apart(b, f) { left.push(*i); } }
    (open, left)
}
struct Drawn { s: String, look: String, d: Vec<Seg>, boxes: Vec<[f64; 4]>, clip: Vec<usize>, flat: bool }

pub fn shell(t: Traced) -> Shell {
    let mut book = Book::default();
    let (mut pages, mut slots): (Vec<Vec<Vec<Drawn>>>, Vec<Slot>) = (vec![], vec![]);
    let mut photos: Vec<Vec<Layer>> = vec![];
    for (pn, p) in t.pages.iter().enumerate() {
        let whole = [0.0, 0.0, p.w, p.h];
        let (mut layers, mut shots): (Vec<Vec<Drawn>>, Vec<Layer>) = (vec![vec![]], vec![]);
        let mut texts: Vec<&Letters> = vec![];
        for (at, i) in p.items.iter().enumerate() {
            match i {
                Item::Shape(s) => {
                    let mut segs = if s.even { wound(&s.segs) } else { s.segs.clone() };
                    let mut b = frame(&segs);
                    let half = if s.line != Paint::No { s.thick / 2.0 } else { 0.0 };
                    let (open, left) = cut(&t, &s.clip, b, whole);
                    let seen = [b[0] - half, b[1] - half, b[2] + half, b[3] + half];
                    if segs.is_empty() || apart(seen, open) && half == 0.0 || meet(seen, open)[0] > meet(seen, open)[2] || meet(seen, open)[1] > meet(seen, open)[3] || s.see[0] <= 0.0 && s.line == Paint::No { continue; }
                    let mut clip = left;
                    if !within(seen, open) {
                        // A box that is cut by boxes is a smaller box. Lines along the axes only get shorter.
                        if let (Some(_), Paint::No) = (boxed(&segs), &s.line) { b = meet(b, open); segs = vec![Seg::M((b[0], b[1])), Seg::L((b[2], b[1])), Seg::L((b[2], b[3])), Seg::L((b[0], b[3])), Seg::Z]; }
                        else if !within(meet(seen, whole), open) { for i in &s.clip { if let Some(c) = boxed(&t.clips[*i].0) { if !within(meet(seen, whole), c) && !clip.contains(i) { clip.push(*i); } } } }
                    }
                    let mut look = String::new();
                    let _ = write!(look, "fill:{}", paint(&s.fill));
                    if s.see[0] < 1.0 && s.fill != Paint::No { let _ = write!(look, ";fill-opacity:{}", n(s.see[0])); }
                    if s.line != Paint::No { let _ = write!(look, ";stroke:{};stroke-width:{}", paint(&s.line), n(s.thick)); if s.see[1] < 1.0 { let _ = write!(look, ";stroke-opacity:{}", n(s.see[1])); } if s.cap > 0 { look += if s.cap == 1 { ";stroke-linecap:round" } else { ";stroke-linecap:square" }; } if s.join > 0 { look += if s.join == 1 { ";stroke-linejoin:round" } else { ";stroke-linejoin:bevel" }; } if s.dash.iter().any(|d| *d > 0.0) { let _ = write!(look, ";stroke-dasharray:{}", s.dash.iter().map(|d| n(*d)).collect::<Vec<_>>().join(" ")); } }
                    let flat = s.line == Paint::No && s.see[0] >= 1.0 && matches!(s.fill, Paint::Flat(_));
                    let l = layers.last_mut().unwrap();
                    // Shapes with one look that don't touch become one.
                    if let Some(q) = l.last_mut() { if flat && q.flat && q.look == look && q.clip == clip && q.boxes.len() < 60 && q.boxes.iter().all(|x| apart(*x, b)) { q.d.extend(segs); q.boxes.push(b); continue; } }
                    l.push(Drawn { s: String::new(), look, d: segs, boxes: vec![b], clip, flat });
                }
                Item::Photo(q) => {
                    let c = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|c| (q.m[0] * c.0 + q.m[2] * c.1 + q.m[4], q.m[1] * c.0 + q.m[3] * c.1 + q.m[5]));
                    let b = frame(&c.map(Seg::L));
                    let (open, _) = cut(&t, &q.clip, b, whole);
                    if apart(b, open) { continue; }
                    shots.push(Layer::Photo { data: q.data, x: b[0], y: b[1], w: b[2] - b[0], h: b[3] - b[1], see: q.see });
                    layers.push(vec![]);
                }
                Item::Text(l) => {
                    let f = &t.faces[l.face];
                    let level = (l.m[0] - 1.0).abs() < 2e-3 && l.m[1].abs() < 2e-3 && l.m[2].abs() < 2e-3 && (l.m[3] - 1.0).abs() < 2e-3;
                    let b = if level { [l.m[4], l.m[5] - l.size, l.m[4] + l.end, l.m[5] + l.size * 0.3] } else { [l.m[4] - l.end - l.size, l.m[5] - l.end - l.size, l.m[4] + l.end + l.size, l.m[5] + l.end + l.size] };
                    let (open, _) = cut(&t, &l.clip, b, whole);
                    if apart(b, open) || l.see <= 0.0 { continue; }
                    let covered = p.items[at + 1..].iter().any(|i| match i { Item::Shape(s) if s.fill != Paint::No => { let c = frame(&s.segs); let (o, _) = cut(&t, &s.clip, c, whole); !apart(meet(c, o), b) && s.see[0] > 0.0 } _ => false });
                    if level && !covered { texts.push(l); continue; }
                    // Turned words, and those with something over them, stay in the drawing.
                    let piece = Piece { face: l.face, size: l.size, fill: l.fill.clone(), see: l.see, chars: l.chars.clone(), end: l.end };
                    let class = book.class(look(&t, &piece));
                    let mut s = String::new();
                    if level { for (x, w) in stretches(f, &piece, l.m[4]) { let _ = write!(s, "<text class=\"{class}\" x=\"{}\" y=\"{}\">{}</text>", n(x), n(l.m[5]), esc(&w)); } }
                    else { let _ = write!(s, "<g transform=\"matrix({} {} {} {} {} {})\">", n4(l.m[0]), n4(l.m[1]), n4(l.m[2]), n4(l.m[3]), n(l.m[4]), n(l.m[5])); for (x, w) in stretches(f, &piece, 0.0) { let _ = write!(s, "<text class=\"{class}\" x=\"{}\">{}</text>", n(x), esc(&w)); } s += "</g>"; }
                    layers.last_mut().unwrap().push(Drawn { s, look: String::new(), d: vec![], boxes: vec![], clip: vec![], flat: false });
                }
            }
        }
        for l in layers.iter().flatten() { for d in split_same(&l.d) { if d.len() > 5 { let f = first(&d); let k = path(&d, f); if k.len() > 40 { book.shapes.entry(k).or_default().0 += 1; } } } }
        slots.extend(paragraphs(&t, pn, &texts));
        pages.push(layers); photos.push(shots);
    }
    // Shades and what cuts, once for all pages.
    for (i, b) in t.blends.iter().enumerate() {
        let stops: String = b.stops.iter().map(|s| format!("<stop offset=\"{}\" stop-color=\"{}\"/>", n4(s.0.clamp(0.0, 1.0)), hex(s.1))).collect();
        let _ = if b.round { write!(book.defs, "<radialGradient id=\"g{i}\" gradientUnits=\"userSpaceOnUse\" cx=\"{}\" cy=\"{}\" r=\"{}\" fx=\"{}\" fy=\"{}\">{stops}</radialGradient>", n(b.from.0), n(b.from.1), n(b.r), n(b.to.0), n(b.to.1)) } else { write!(book.defs, "<linearGradient id=\"g{i}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">{stops}</linearGradient>", n(b.from.0), n(b.from.1), n(b.to.0), n(b.to.1)) };
    }
    let mut cuts = HashMap::new();
    let mut out = vec![];
    for (layers, shots) in pages.into_iter().zip(photos) {
        let mut all = vec![];
        let mut shots = shots.into_iter();
        for l in layers {
            let mut o = String::new();
            for d in l {
                if !d.s.is_empty() { o += &d.s; continue; }
                let class = book.class(d.look.clone());
                let mut own = String::new();
                let mut rest = vec![];
                // Curved shapes that come again are used, not said again.
                for part in split_same(&d.d) {
                    let f = first(&part); let k = path(&part, f);
                    if book.shapes.get(&k).is_some_and(|c| c.0 > 1) {
                        let next = book.shapes.values().filter(|v| v.1 > 0).count() + 1;
                        let e = book.shapes.get_mut(&k).unwrap();
                        if e.1 == 0 { e.1 = next; let _ = write!(book.defs, "<path id=\"p{next}\" d=\"{k}\"/>"); }
                        let _ = write!(own, "<use href=\"#p{}\" class=\"{class}\" x=\"{}\" y=\"{}\"/>", e.1, n(f.0), n(f.1));
                    } else { rest.extend(part); }
                }
                if !rest.is_empty() {
                    let one = boxed(&rest).filter(|_| d.boxes.len() == 1);
                    if let Some(b) = one { let _ = write!(own, "<rect class=\"{class}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>", n(b[0]), n(b[1]), n(b[2] - b[0]), n(b[3] - b[1])); } else { let _ = write!(own, "<path class=\"{class}\" d=\"{}\"/>", path(&rest, (0.0, 0.0))); }
                }
                for c in &d.clip {
                    let id = *cuts.entry(*c).or_insert_with(|| { let (s, e) = &t.clips[*c]; let _ = write!(book.defs, "<clipPath id=\"c{c}\"><path d=\"{}\"/></clipPath>", path(&if *e { wound(s) } else { s.clone() }, (0.0, 0.0))); *c });
                    own = format!("<g clip-path=\"url(#c{id})\">{own}</g>");
                }
                o += &own;
            }
            // Neighbours that are cut by the same.
            all.push(Layer::Svg(o.replace("</g><g clip-path=", "</g>\u{1}<g clip-path=").split('\u{1}').fold(String::new(), |mut a, g| { if let (Some(h), true) = (g.split_once('>').map(|h| h.0), a.ends_with("</g>")) { if let Some(i) = a.rfind(h) { if a[i..].starts_with(&format!("{h}>")) && !a[i..a.len() - 4].contains("</g>") && !a[i + h.len()..].contains("<g ") && !g[h.len()..].trim_end_matches("</g>").contains("<g ") { a.truncate(a.len() - 4); a += &g[h.len() + 1..]; return a; } } } a + g })));
            if let Some(s) = shots.next() { all.push(s); }
        }
        all.retain(|l| !matches!(l, Layer::Svg(s) if s.is_empty()));
        out.push(all);
    }
    kinds(&t, &mut slots);
    let css = book.looks.iter().enumerate().map(|(i, l)| format!(".{}{{{l}}}", short(i))).collect();
    Shell { css, defs: book.defs, layers: out, slots, t }
}
fn n4(v: f64) -> String { let s = format!("{v:.4}"); let s = s.trim_end_matches('0').trim_end_matches('.'); if s == "-0" { "0".into() } else { s.into() } }
fn first(s: &[Seg]) -> P2 { match s.first() { Some(Seg::M(p) | Seg::L(p)) => *p, _ => (0.0, 0.0) } }
/// Rings with holes stay together: only shapes that lie apart are taken one by one.
fn split_same(s: &[Seg]) -> Vec<Vec<Seg>> {
    let parts = split(s);
    let mut o: Vec<(Vec<Seg>, [f64; 4])> = vec![];
    for p in parts { let b = frame(&p); if let Some((l, c)) = o.last_mut() { if !apart(*c, b) { l.extend(p); *c = [c[0].min(b[0]), c[1].min(b[1]), c[2].max(b[2]), c[3].max(b[3])]; continue; } } o.push((p, b)); }
    o.into_iter().map(|p| p.0).collect()
}
/// How words look, as a style sheet says it.
pub fn look(t: &Traced, p: &Piece) -> String {
    let f = &t.faces[p.face];
    let mut s = format!("font:{}{}{}px {}", if f.italic { "italic " } else { "" }, if f.bold { "bold " } else { "" }, n(p.size), quoted(&f.family));
    let c = match &p.fill { Paint::Flat(c) => *c, Paint::Blend(i) => { let s = &t.blends[*i].stops; s[s.len() / 2].1 } Paint::No => [0; 3] };
    let _ = write!(s, ";fill:{}", hex(c)); if p.see < 1.0 { let _ = write!(s, ";fill-opacity:{}", n(p.see)); }
    s
}
pub fn quoted(f: &str) -> String { match f { "sans" => "sans-serif".into(), "serif" => "serif".into(), "mono" => "monospace".into(), f if f.contains(' ') => format!("'{f}'"), f => f.into() } }
/// Words from where a font alone would no longer put them right.
pub fn stretches(f: &super::typeface::Typeface, p: &Piece, x: f64) -> Vec<(f64, String)> {
    let mut o: Vec<(f64, String)> = vec![]; let (mut want, mut last): (f64, Option<char>) = (0.0, None);
    let plain = f.letters.is_empty();
    for (c, at) in &p.chars {
        if let Some(l) = last { want += f.between(l, *c) as f64 / 1000.0 * p.size; }
        let far = (want - at).abs() > 0.12;
        if last.is_none() || !plain && far || last == Some(' ') && *c == ' ' || plain && last == Some(' ') { if *c == ' ' { want = at + f.advance(' ') * p.size; last = None; continue; } o.push((x + at, String::new())); want = *at; }
        if let Some(l) = o.last_mut() { l.1.push(*c); }
        want += f.advance(*c) * p.size; last = Some(*c);
    }
    for l in &mut o { l.1.truncate(l.1.trim_end().len()); }
    o.retain(|l| !l.1.is_empty()); o
}
fn letters(s: &str) -> usize { s.chars().filter(|c| c.is_alphabetic()).count() }

/// The plain look of a paragraph: the lightest of its fonts. The others are marked in it.
pub fn basis(t: &Traced, l: &[Line]) -> usize { let mut by: HashMap<usize, usize> = HashMap::new(); for p in l.iter().flat_map(|l| &l.pieces) { *by.entry(p.face).or_default() += p.chars.len(); } by.into_iter().min_by_key(|(f, n)| { let f = &t.faces[*f]; (if f.bold { 700 } else { f.weight.max(100) }, f.italic, usize::MAX - n) }).map_or(0, |b| b.0) }
fn paragraphs(t: &Traced, page: usize, all: &[&Letters]) -> Vec<Slot> {
    // Stretches on one height that go on from each other are a line.
    let mut lines: Vec<Line> = vec![];
    for l in all {
        let (x, y) = (l.m[4], l.m[5]);
        let p = Piece { face: l.face, size: l.size, fill: l.fill.clone(), see: l.see, chars: l.chars.clone(), end: l.end };
        if let Some(a) = lines.last_mut() { let q = a.pieces.last().unwrap(); if (a.y - y).abs() < 0.05 * l.size.max(q.size) && x - a.end > -0.3 * l.size && x - a.end < 0.75 * l.size { let dx = x - a.x; let mut p = p; p.chars.iter_mut().for_each(|c| c.1 += dx); p.end += dx; a.end = a.x + p.end; a.pieces.push(p); continue; } }
        lines.push(Line { x, y, end: x + l.end, pieces: vec![p] });
    }
    let mut o: Vec<Slot> = vec![];
    for l in lines {
        let size = l.pieces[0].size;
        if let Some(s) = o.last_mut() {
            let a = s.lines.last().unwrap(); let step = l.y - a.y; let q = &a.pieces[0];
            let kin = |a: &Line, b: &Line| a.pieces.iter().any(|p| b.pieces.iter().any(|q| p.face == q.face && p.fill == q.fill));
            if (a.x - l.x).abs() < 0.7 && (q.size - size).abs() < 0.02 && step > 0.85 * size && step < 1.75 * size && kin(a, &l) && (s.lines.len() < 2 || (step - s.lead).abs() < 0.09 * size) {
                s.lead = (l.y - s.lines[0].y) / s.lines.len() as f64; s.lines.push(l); continue;
            }
        }
        o.push(Slot { page, lead: size * 1.2, lines: vec![l], words: String::new(), wide: 0.0, room: [0.0, f64::MAX], kind: "", section: String::new(), id: String::new(), name: String::new() });
    }
    // A single line in several colors is a text for each color.
    let mut o: Vec<Slot> = o.into_iter().flat_map(|s| {
        if s.lines.len() > 1 || s.lines[0].pieces.windows(2).all(|p| p[0].fill == p[1].fill) { return vec![s]; }
        let l = &s.lines[0]; let mut out: Vec<Slot> = vec![];
        for p in &l.pieces {
            if let Some(q) = out.last_mut() { let m = &mut q.lines[0]; if m.pieces.last().unwrap().fill == p.fill { let mut p = p.clone(); let dx = m.x - l.x; p.chars.iter_mut().for_each(|c| c.1 -= dx); p.end -= dx; m.end = m.x + p.end; m.pieces.push(p); continue; } }
            let Some(at) = p.chars.iter().find(|c| c.0 != ' ').map(|c| c.1) else { continue };
            let mut p = p.clone(); p.chars.retain(|c| c.1 >= at - 1e-9); p.chars.iter_mut().for_each(|c| c.1 -= at); p.end -= at; let mut q = s.clone(); q.lines = vec![Line { x: l.x + at, y: l.y, end: l.x + at + p.end, pieces: vec![p] }]; out.push(q);
        }
        out
    }).collect();
    // Does a line end where the next word would have had room? Then somebody ended it.
    for s in &mut o {
        let full = s.lines.iter().map(|l| l.end - l.x).fold(0.0, f64::max);
        s.wide = full;
        let base = basis(t, &s.lines);
        let mut w = String::new(); let mut hint = f64::MAX;
        for (i, l) in s.lines.iter().enumerate() {
            if i > 0 {
                let a = &s.lines[i - 1]; let q = &l.pieces[0];
                let word = q.chars.iter().position(|c| c.0 == ' ').map_or(q.end, |k| q.chars[k].1);
                let gap = t.faces[q.face].advance(' '); let need = a.end - a.x + word + if gap > 0.0 { gap } else { 0.26 } * q.size;
                hint = hint.min(need);
                if need < full - 0.02 { w.push('\n'); } else if !w.ends_with('-') || !l.pieces[0].chars[0].0.is_lowercase() { w.push(' '); } else { w.push(' '); }
            }
            for p in &l.pieces {
                let f = &t.faces[p.face]; let txt: String = p.chars.iter().map(|c| c.0).collect(); let b = &t.faces[base];
                // The same font drawn thicker comes as a second one of the same name.
                let sister = f.family != b.family && f.family.strip_prefix(&*b.family).is_some_and(|r| r.chars().all(|c| c.is_ascii_digit() || c == ' '));
                let mark = if sister { "**" } else if f.family == b.family || f.weight >= 500 { match (f.bold && !b.bold || f.weight > b.weight + 50 && !b.bold, f.italic && !b.italic) { (true, true) => "***", (true, _) => "**", (_, true) => "*", _ => "" } } else { "" };
                if !w.is_empty() && !w.ends_with([' ', '\n']) && p.chars[0].1 > 0.0 { let gap = l.pieces.iter().take_while(|q| !std::ptr::eq(*q, p)).last().map_or(0.0, |q| p.chars[0].1 - q.end); if gap > 0.13 * p.size { w.push(' '); } }
                let body = txt.trim(); if mark.is_empty() { w += &txt.replace('*', "\\*"); } else { if txt.starts_with(' ') && !w.ends_with(' ') && !w.is_empty() { w.push(' '); } w += mark; w += &body.replace('*', "\\*"); w += mark; if txt.ends_with(' ') { w.push(' '); } }
            }
        }
        // Room up to where the next word would have fitted: half of it is a good guess.
        if hint < f64::MAX && hint > full { s.wide = (full + hint) / 2.0; }
        s.room = [full, if hint > full { hint } else { f64::MAX }];
        s.words = w.trim_end().to_string();
    }
    o
}
/// What each text is for: found from its size, its place and its neighbours, as a reader would.
fn kinds(t: &Traced, slots: &mut [Slot]) {
    let bare = plain_words;
    // The size in which most is written.
    let mut much: HashMap<i64, usize> = HashMap::new();
    for s in slots.iter() { *much.entry((s.lines[0].pieces[0].size * 10.0).round() as i64).or_default() += letters(&s.words); }
    let body = much.iter().max_by_key(|m| m.1).map_or(10.0, |m| *m.0 as f64 / 10.0);
    let count = t.pages.len();
    // The same place on several pages.
    let mask = |s: &str| s.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).collect::<String>().replace("##", "#");
    let mut again: HashMap<(String, i64, i64), Vec<usize>> = HashMap::new();
    for s in slots.iter() { again.entry((mask(&s.words), s.lines[0].x.round() as i64, (s.lines[0].y / 4.0).round() as i64)).or_default().push(s.page); }
    let mut section = String::new(); let mut last = usize::MAX;
    for i in 0..slots.len() {
        let s = &slots[i]; let p = &s.lines[0].pieces[0]; let f = &t.faces[p.face]; let words = bare(&s.words); let many = words.split_whitespace().count();
        let strong = f.bold || f.weight >= 600;
        let near = |d: i64| again.get(&(mask(&s.words), s.lines[0].x.round() as i64, (s.lines[0].y / 4.0).round() as i64 + d)).map_or(0, |v| { let mut v = v.clone(); v.dedup(); v.len() });
        let repeated = near(0) + near(1) + near(-1);
        let kind = if count > 2 && repeated > 1.max(count / 3) && (s.lines[0].y < t.pages[s.page].h * 0.12 || s.lines[0].y > t.pages[s.page].h * 0.88) { "repeated" }
            else if letters(&words) * 3 < words.chars().filter(|c| !c.is_whitespace()).count() || letters(&words) == 0 { "value" }
            else if many <= 14 && !words.ends_with(['.', ',', ';']) && (p.size > body * 1.12 || strong && s.lines[0].pieces.len() == 1) { "heading" }
            else if many < 6 && !words.ends_with(['.', '!', '?']) { "label" } else { "narrative" };
        if s.page != last { last = s.page; }
        // Only what is larger than the words below it begins a section.
        if kind == "heading" && p.size > body * 1.12 && many < 14 { section = words.clone(); }
        let s = &mut slots[i];
        s.kind = kind; s.section = section.clone(); s.id = format!("p{}-{}", s.page + 1, i);
    }
    // Numbered page by page, from the top.
    let mut k = HashMap::new(); for s in slots.iter_mut() { let c = k.entry(s.page).or_insert(0); *c += 1; s.id = format!("p{}_{}", s.page + 1, c); }
    // "Name   Ada Sample": the word on the left says what stands on the right. The same words elsewhere are the same field.
    const ASKS: [(&str, &str); 12] = [("name", "name"), ("candidate", "name"), ("candidate name", "name"), ("participant", "name"), ("date", "date"), ("test date", "date"), ("created on", "date"), ("completed", "date"), ("e-mail", "email"), ("email", "email"), ("job", "job"), ("project name", "project")];
    let mut found: Vec<(String, String)> = vec![];
    for i in 0..slots.len() {
        let l = bare(&slots[i].words).trim_end_matches(':').trim().to_lowercase();
        let Some((_, name)) = ASKS.iter().find(|a| a.0 == l) else { continue };
        let a = &slots[i].lines[0]; let (y, x, page) = (a.y, a.end, slots[i].page);
        let right = (0..slots.len()).filter(|k| { let b = &slots[*k]; *k != i && b.page == page && (b.lines[0].y - y).abs() < 2.0 && b.lines[0].x > x - 1.0 }).min_by(|a, b| slots[*a].lines[0].x.total_cmp(&slots[*b].lines[0].x));
        if let Some(k) = right { let v = bare(&slots[k].words); if v.len() > 1 && v.len() < 60 { slots[k].name = name.to_string(); slots[k].kind = "field"; if !found.iter().any(|f| f.1 == v) { found.push((name.to_string(), v)); } } }
    }
    for s in slots.iter_mut() { for (n, v) in &found { if v.chars().count() < 3 { continue; } if bare(&s.words) == *v { s.kind = "field"; s.name = n.clone(); } else if s.words.contains(v.as_str()) { s.name = n.clone(); } } }
}

impl Shell {
    /// The words of a line as SVG, each with its look.
    pub fn line(&self, l: &Line) -> String {
        let mut o = String::new();
        for p in &l.pieces { for (x, w) in stretches(&self.t.faces[p.face], p, l.x) { let _ = write!(o, "<text style=\"{}\" x=\"{}\" y=\"{}\">{}</text>", look(&self.t, p).replace('"', "'"), n(x), n(l.y), esc(&w)); } }
        o
    }
    /// One page as a drawing that needs nothing beside it: fonts and pictures are inside.
    pub fn svg(&self, page: usize) -> String {
        let p = &self.t.pages[page];
        let mut o = String::new();
        for l in &self.layers[page] { match l { Layer::Svg(s) => o += s, Layer::Photo { data, x, y, w, h, see } => { let (b, k) = &self.t.pictures[*data]; let _ = write!(o, "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\"{} href=\"data:image/{k};base64,{}\"/>", n(*x), n(*y), n(*w), n(*h), if *see < 1.0 { format!(" opacity=\"{}\"", n(*see)) } else { String::new() }, to_base64(b)); } } }
        let mut looks: Vec<String> = vec![]; let mut texts = String::new();
        for s in self.slots.iter().filter(|s| s.page == page) { for l in &s.lines { for p in &l.pieces { let k = look(&self.t, p); let i = looks.iter().position(|x| *x == k).unwrap_or_else(|| { looks.push(k); looks.len() - 1 }); for (x, w) in stretches(&self.t.faces[p.face], p, l.x) { let _ = write!(texts, "<text class=\"t{i}\" x=\"{}\" y=\"{}\">{}</text>", n(x), n(l.y), esc(&w)); } } } }
        o += &texts;
        // Only what this page uses.
        let used = |id: &str| o.contains(&format!("#{id}\"")) || o.contains(&format!("(#{id})"));
        let defs: String = pieces(&self.defs).into_iter().filter(|d| d.split("id=\"").nth(1).and_then(|r| r.split('"').next()).is_some_and(|id| used(id) || self.css.contains(&format!("(#{id})")) && self.css.split('}').any(|r| r.contains(&format!("(#{id})")) && r.trim_start_matches('.').split('{').next().is_some_and(|c| o.contains(&format!("class=\"{c}\"")))))).collect();
        let css: String = self.css.split_inclusive('}').filter(|r| r[1..].split('{').next().is_some_and(|c| o.contains(&format!("class=\"{c}\"")))).collect::<String>() + &looks.iter().enumerate().map(|(i, l)| format!(".t{i}{{{l}}}")).collect::<String>();
        let faces: String = self.t.faces.iter().filter(|f| !f.letters.is_empty() && css.contains(&format!("px {}", quoted(&f.family)))).map(|f| format!("@font-face{{font-family:{};font-weight:{};font-style:{};src:url(data:font/ttf;base64,{})}}", quoted(&f.family), if f.bold { "bold" } else { "normal" }, if f.italic { "italic" } else { "normal" }, to_base64(&f.file()))).collect();
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}pt\" height=\"{}pt\"><style>{faces}text{{white-space:pre;font-kerning:normal;font-variant-ligatures:none}}{css}</style><defs>{defs}</defs>{o}</svg>", n(p.w), n(p.h), n(p.w), n(p.h))
    }
}
/// The parts of the definitions, one by one.
pub fn pieces(d: &str) -> Vec<&str> {
    let (mut o, mut rest) = (vec![], d);
    while !rest.is_empty() { let end = if rest.starts_with("<path") { rest.find("/>").map(|i| i + 2) } else { ["</linearGradient>", "</radialGradient>", "</clipPath>"].iter().filter_map(|t| rest.find(t).map(|i| i + t.len())).min() }; let Some(e) = end else { break }; o.push(&rest[..e]); rest = &rest[e..]; }
    o
}

/// Words without the marks for bold and leaning.
pub fn plain_words(s: &str) -> String { s.replace("\\*", "\u{1}").replace('*', "").replace('\u{1}', "*").replace('\n', " ") }
impl Shell {
    /// The definitions and looks that a drawing uses, and nothing else.
    pub fn needs(&self, o: &str) -> (String, String) {
        let css: String = self.css.split_inclusive('}').filter(|r| r[1..].split('{').next().is_some_and(|c| o.contains(&format!("class=\"{c}\"")))).collect();
        let defs = pieces(&self.defs).into_iter().filter(|d| d.split("id=\"").nth(1).and_then(|r| r.split('"').next()).is_some_and(|id| o.contains(&format!("#{id}\"")) || o.contains(&format!("(#{id})")) || css.contains(&format!("(#{id})")))).collect();
        (css, defs)
    }
}
