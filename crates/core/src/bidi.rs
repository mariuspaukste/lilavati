//! Text that runs from right to left: the order of what stands in a line, and
//! Arabic letters, which change their shape beside others. Marks keep words as
//! they are read. A browser puts them in order by itself, and here `visual`
//! does the same for measuring, for PDFs and for pictures.
//!
//! The order follows UAX #9 without its explicit embeddings: numbers go from
//! left to right inside, and signs go with what is around them.
use crate::font::Font;
use std::borrow::Cow;

/// Around a piece that is read from right to left as a whole, whatever sign it
/// begins or ends with. Browsers know them too.
pub const RTL: char = '\u{2067}';
pub const END: char = '\u{2069}';

fn strong_right(c: char) -> bool { matches!(c, '\u{590}'..='\u{5ff}' | '\u{600}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}' | '\u{200f}') && !digit(c) && !matches!(c, '\u{60c}' | '\u{61b}' | '\u{66a}'..='\u{66c}') }
fn digit(c: char) -> bool { c.is_ascii_digit() || matches!(c, '\u{660}'..='\u{669}' | '\u{6f0}'..='\u{6f9}') }
/// Whether there is anything in it that this module is about. Most texts have nothing.
pub fn any(s: &str) -> bool { s.bytes().any(|b| b >= 0xD6 && b <= 0xEF) && s.chars().any(|c| strong_right(c) || c == RTL) }
/// Whether a paragraph begins on the right: its first letter says so.
pub fn right(chars: impl Iterator<Item = char>) -> bool { chars.into_iter().find_map(|c| if strong_right(c) || c == RTL { Some(true) } else if c.is_alphabetic() { Some(false) } else { None }).unwrap_or(false) }

/// Languages that are written from the right. All paragraphs of such a document
/// begin there, also one whose first word is a Latin name.
pub fn from_right(lang: &str) -> bool { matches!(lang.split(['-', '_']).next().unwrap_or(""), "he" | "iw" | "yi" | "ar" | "fa" | "ur" | "ps" | "sd" | "ug" | "ckb" | "dv") }

/// The level of each sign: odd ones are read from right to left.
pub fn levels(s: &[char], right: bool) -> Vec<u8> {
    #[derive(Clone, Copy, PartialEq)]
    enum Is { L, R, N, O }
    let base = if right { Is::R } else { Is::L };
    let mut k: Vec<Is> = s.iter().map(|c| if digit(*c) { Is::N } else if strong_right(*c) { Is::R } else if c.is_alphabetic() || *c == '\u{fffc}' { Is::L } else { Is::O }).collect();
    // A sign inside a number belongs to it, and so do those that stand at it: 1,000.5 and -20 %.
    for i in 1..s.len().saturating_sub(1) { if k[i] == Is::O && matches!(s[i], ',' | '.' | ':' | '/' | '-' | '\u{a0}' | '\u{202f}') && k[i - 1] == Is::N && digit(s[i + 1]) { k[i] = Is::N; } }
    let near = |c: char| matches!(c, '%' | '+' | '-' | '−' | '$' | '€' | '£' | '#' | '°');
    for i in 1..s.len() { if k[i] == Is::O && near(s[i]) && k[i - 1] == Is::N { k[i] = Is::N; } }
    for i in (0..s.len().saturating_sub(1)).rev() { if k[i] == Is::O && near(s[i]) && k[i + 1] == Is::N { k[i] = Is::N; } }
    // Numbers in words from left to right are part of them.
    let mut last = base;
    for v in &mut k { match v { Is::N if last == Is::L => *v = Is::L, Is::L | Is::R => last = *v, _ => {} } }
    // Signs between two of a kind go with them. A number counts as right to left there.
    let kind = |v: Is| if v == Is::N { Is::R } else { v };
    let mut i = 0;
    while i < k.len() {
        if k[i] != Is::O { i += 1; continue }
        let end = (i..k.len()).find(|j| k[*j] != Is::O).unwrap_or(k.len());
        let (a, b) = (if i > 0 { kind(k[i - 1]) } else { base }, if end < k.len() { kind(k[end]) } else { base });
        k[i..end].fill(if a == b { a } else { base });
        i = end;
    }
    let mut out: Vec<u8> = k.iter().map(|v| match (v, right) { (Is::L, false) => 0, (Is::L, true) | (Is::N, _) => 2, _ => 1 }).collect();
    // Spaces at the end stay there.
    for (v, c) in out.iter_mut().zip(s).rev() { if !c.is_whitespace() { break } *v = right as u8; }
    out
}
/// Pieces with their levels, in the order in which they stand from left to right.
pub fn order(levels: &[u8]) -> Vec<usize> {
    let mut all: Vec<usize> = (0..levels.len()).collect();
    let top = levels.iter().copied().max().unwrap_or(0);
    for at in (1..=top).rev() {
        let mut i = 0;
        while i < all.len() {
            let n = all[i..].iter().take_while(|k| levels[**k] >= at).count();
            all[i..i + n].reverse();
            i += n.max(1);
        }
    }
    all
}
/// The signs of a text from left to right, each in the shape that it has there.
pub fn visual<'a>(s: &'a str, f: &Font) -> Cow<'a, str> {
    if !any(s) { return s.into(); }
    let right = s.starts_with(RTL);
    let chars: Vec<char> = s.chars().filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{2066}'..='\u{2069}')).collect();
    let l = levels(&chars, right);
    let shaped = shape(&chars, f);
    order(&l).into_iter().filter_map(|i| shaped[i].map(|c| if l[i] & 1 == 1 { mirror(c) } else { c })).collect::<String>().into()
}
fn mirror(c: char) -> char {
    const TWO: &str = "()[]{}<>«»‹›≤≥";
    let i = TWO.chars().position(|t| t == c);
    i.and_then(|i| TWO.chars().nth(i ^ 1)).unwrap_or(c)
}

/// Letters that join: the letter, its first shape in Unicode, and how many there
/// are. Alone, at the end, and with four of them at the beginning and inside.
const JOIN: [(u32, u32, u8); 49] = [
    (0x621, 0xFE80, 1), (0x622, 0xFE81, 2), (0x623, 0xFE83, 2), (0x624, 0xFE85, 2), (0x625, 0xFE87, 2), (0x626, 0xFE89, 4), (0x627, 0xFE8D, 2), (0x628, 0xFE8F, 4), (0x629, 0xFE93, 2), (0x62A, 0xFE95, 4), (0x62B, 0xFE99, 4), (0x62C, 0xFE9D, 4), (0x62D, 0xFEA1, 4), (0x62E, 0xFEA5, 4), (0x62F, 0xFEA9, 2), (0x630, 0xFEAB, 2), (0x631, 0xFEAD, 2), (0x632, 0xFEAF, 2), (0x633, 0xFEB1, 4), (0x634, 0xFEB5, 4), (0x635, 0xFEB9, 4), (0x636, 0xFEBD, 4), (0x637, 0xFEC1, 4), (0x638, 0xFEC5, 4), (0x639, 0xFEC9, 4), (0x63A, 0xFECD, 4), (0x641, 0xFED1, 4), (0x642, 0xFED5, 4), (0x643, 0xFED9, 4), (0x644, 0xFEDD, 4), (0x645, 0xFEE1, 4), (0x646, 0xFEE5, 4), (0x647, 0xFEE9, 4), (0x648, 0xFEED, 2), (0x649, 0xFEEF, 2), (0x64A, 0xFEF1, 4),
    (0x679, 0xFB66, 4), (0x67E, 0xFB56, 4), (0x686, 0xFB7A, 4), (0x688, 0xFB88, 2), (0x691, 0xFB8C, 2), (0x698, 0xFB8A, 2), (0x6A9, 0xFB8E, 4), (0x6AF, 0xFB92, 4), (0x6BA, 0xFB9E, 2), (0x6BE, 0xFBAA, 4), (0x6C1, 0xFBA6, 4), (0x6CC, 0xFBFC, 4), (0x6D2, 0xFBAE, 2),
];
/// Lam and an alef are written as one: the alef, and the shape alone. At the end of others it is the next one.
const LAM: [(u32, u32); 4] = [(0x622, 0xFEF5), (0x623, 0xFEF7), (0x625, 0xFEF9), (0x627, 0xFEFB)];
const SHAPES: [&[u8; 4]; 4] = [b"isol", b"fina", b"init", b"medi"];
fn mark(c: char) -> bool { matches!(c, '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{6d6}'..='\u{6dc}' | '\u{6df}'..='\u{6e4}') }
/// None for what became part of the letter before it.
fn shape(s: &[char], f: &Font) -> Vec<Option<char>> {
    let of = |c: char| JOIN.iter().find(|j| j.0 == c as u32);
    let mut out: Vec<Option<char>> = s.iter().copied().map(Some).collect();
    if !s.iter().any(|c| of(*c).is_some()) { return out; }
    let on = |c: char| c == '\u{640}' || of(c).is_some_and(|j| j.2 == 4);
    let next = |i: usize| (i + 1..s.len()).find(|j| !mark(s[*j]));
    let has = |v: u32| char::from_u32(v).filter(|c| f.glyph(*c) != 0);
    let mut before = false;
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if mark(c) { i += 1; continue }
        let Some(j) = of(c) else { before = c == '\u{640}'; i += 1; continue };
        let then = next(i);
        if c == '\u{644}' {
            if let Some((k, form)) = then.and_then(|k| LAM.iter().find(|l| l.0 == s[k] as u32).and_then(|l| has(l.1 + before as u32)).map(|f| (k, f))) {
                (out[i], out[k], before) = (Some(form), None, false);
                i = k + 1;
                continue;
            }
        }
        let after = j.2 == 4 && then.is_some_and(|k| s[k] == '\u{640}' || of(s[k]).is_some_and(|j| j.2 > 1));
        let joined = before && j.2 > 1;
        if let Some(form) = has(j.1 + match (joined, after) { (false, false) => 0, (true, false) => 1, (false, true) => 2, (true, true) => 3 }) { out[i] = Some(form); }
        before = on(c);
        i += 1;
    }
    out
}
/// The letters that a shape stands for, for those who search or copy.
pub fn meant(c: char) -> Option<String> {
    let v = c as u32;
    if let Some(l) = LAM.iter().find(|l| v == l.1 || v == l.1 + 1) { return Some(['\u{644}', char::from_u32(l.0)?].iter().collect()); }
    JOIN.iter().find(|j| (j.1..j.1 + j.2 as u32).contains(&v)).and_then(|j| char::from_u32(j.0)).map(String::from)
}
/// Newer fonts have these shapes only behind a table of what takes whose place
/// (GSUB). Gives them the places that Unicode has for them.
pub(crate) fn shapes(gsub: &[u8], glyph: &dyn Fn(u32) -> u16) -> Vec<(u32, u16)> {
    let d = crate::kern::Data(gsub);
    let mut out = vec![];
    let form = |n: usize| -> Option<std::collections::HashMap<u16, u16>> {
        let mut map = std::collections::HashMap::new();
        d.each(SHAPES[n], 1, &mut |t| {
            let cover = t.at(t.u(2)?)?.coverage()?;
            for (i, g) in cover.into_iter().enumerate() { map.entry(g).or_insert(if t.u(0)? == 1 { g.wrapping_add(t.u(4)? as u16) } else { t.u(6 + 2 * i)? as u16 }); }
            Some(())
        })?;
        Some(map)
    };
    let forms: Vec<_> = (0..4).map(|n| form(n).unwrap_or_default()).collect();
    let made = |c: u32, n: usize| { let g = glyph(c); if g == 0 { 0 } else { forms[n].get(&g).copied().unwrap_or(if n == 0 { g } else { 0 }) } };
    if forms.iter().all(|f| f.is_empty()) { return out; }
    for (c, first, n) in JOIN { for k in 0..n as usize { let g = made(c, k); if g != 0 { out.push((first + k as u32, g)); } } }
    // Two glyphs that become one.
    let mut two = std::collections::HashMap::new();
    for tag in [b"rlig", b"liga"] {
        let _ = d.each(tag, 4, &mut |t| {
            for (i, g) in t.at(t.u(2)?)?.coverage()?.into_iter().enumerate() {
                let set = t.at(t.u(6 + 2 * i)?)?;
                for k in 0..set.u(0)? { let l = set.at(set.u(2 + 2 * k)?)?; if l.u(2)? == 2 { two.entry((g, l.u(4)? as u16)).or_insert(l.u(0)? as u16); } }
            }
            Some(())
        });
    }
    for (alef, first) in LAM { for (k, lam) in [2, 3].into_iter().enumerate() { if let Some(g) = two.get(&(made(0x644, lam), made(alef, 1))) { out.push((first + k as u32, *g)); } } }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn seen(s: &str, right: bool) -> String { let c: Vec<char> = s.chars().collect(); let l = levels(&c, right); order(&l).into_iter().map(|i| if l[i] & 1 == 1 { mirror(c[i]) } else { c[i] }).collect() }
    /// Hebrew letters stand for any that run to the left. Checked against the rules of UAX #9.
    // spec: letters.order
    #[test]
    fn the_order_of_a_line() {
        for (logical, right, visual) in [
            ("abc", false, "abc"), ("אבג", true, "גבא"), ("abc אבג def", false, "abc גבא def"), ("אבג abc דהו", true, "והד abc גבא"),
            ("אבג 123 דהו", true, "והד 123 גבא"), ("אבג 1,250.5", true, "1,250.5 גבא"), ("אבג!", true, "!גבא"), ("אבג!", false, "גבא!"),
            ("(אבג)", true, "(גבא)"), ("a (אבג דה) b", false, "a (הד גבא) b"), ("אב 20% גד", true, "דג 20% בא"), ("page 5 of אבג", false, "page 5 of גבא"), ("אבג abc 5", true, "abc 5 גבא"),
        ] { assert_eq!(seen(logical, right), visual, "{logical}"); }
        assert!(right("«אב»".chars()) && !right("12 a אב".chars()) && !any("šventė Ελλάδα 日本") && any("a ב"));
    }
    // spec: letters.join
    #[test]
    fn letters_that_join() {
        assert_eq!(meant('\u{fefc}').unwrap(), "\u{644}\u{627}");
        assert_eq!(meant('\u{fe92}').unwrap(), "\u{628}");
        assert!(meant('a').is_none());
    }
}
