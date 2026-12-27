//! Fonts that are brought in beside the built-in ones: read and checked here,
//! and known by name everywhere from then on.
use crate::font::{u16be, u32be, Font};
use std::sync::{LazyLock, RwLock};

/// Built-in files come first.
const OWN: usize = 7;
/// Families have numbers from here on: after sans, serif, mono and that of formulas.
const FIRST: u8 = 4;

/// A family with its files: upright, bold, italic, bold italic. A name that
/// somebody asked for is there without any, so that it isn't forgotten.
struct Family { name: &'static str, files: [Option<u16>; 4] }
struct Known { files: Vec<(&'static Font, u64)>, families: Vec<Family>, rev: u32 }
/// Hindi and the other languages in its script work without bringing anything:
/// these letters of Poppins are there from the start.
pub const DEVANAGARI: &str = "Devanagari";
static KNOWN: LazyLock<RwLock<Known>> = LazyLock::new(|| {
    let files = [&include_bytes!("../fonts/devanagari-regular.ttf")[..], include_bytes!("../fonts/devanagari-bold.ttf")].map(|d| (&*Box::leak(Box::new(Font::parse(d))), 0));
    RwLock::new(Known { files: files.into(), families: vec![Family { name: DEVANAGARI, files: [Some(0), Some(1), None, None] }], rev: 0 })
});

fn known<T>(f: impl FnOnce(&Known) -> T) -> T { f(&KNOWN.read().unwrap_or_else(|e| e.into_inner())) }

thread_local!(static BASE: std::cell::Cell<u8> = const { std::cell::Cell::new(0) });
/// The font of the open document, which stands wherever none is named: in
/// tables, charts and numbers too.
pub fn base() -> u8 { BASE.get() }
pub fn set_base(font: u8) { BASE.set(font); }
thread_local!(static CLOSE: std::cell::Cell<bool> = const { std::cell::Cell::new(true) });
/// Whether pairs such as To stand closer. Some old systems don't do it, and
/// then their lines end elsewhere.
pub fn kerning() -> bool { CLOSE.get() }
/// The font and the habits of the page that is laid out now.
pub fn begin(font: u8, close: bool, like: u8) { BASE.set(font); CLOSE.set(close); LIKE.set(like); }
/// Whose lines and page ends it should have: its own, or those of a browser or
/// an office program, for reports that are moved over from one.
pub const LIKES: [&str; 3] = ["own", "browser", "office"];
thread_local!(static LIKE: std::cell::Cell<u8> = const { std::cell::Cell::new(0) });
pub fn like() -> u8 { LIKE.get() }
pub fn set_like(n: u8) { LIKE.set(n); }
pub fn set_kerning(on: bool) { CLOSE.set(on); }

/// Counts what was brought in. What was laid out before isn't right any more.
pub fn rev() -> u32 { known(|k| k.rev) << 11 | (like() as u32) << 9 | (kerning() as u32) << 8 | base() as u32 }

/// The number of a family by its name. One that isn't here gets a number too, and
/// looks like the sans font until its files come.
pub fn number(name: &str) -> Result<u8, String> {
    let name = name.trim();
    if let Some(i) = crate::font::FONTS.iter().position(|f| f.eq_ignore_ascii_case(name)) { return Ok(i as u8); }
    if let Some(i) = known(|k| k.families.iter().position(|f| f.name.eq_ignore_ascii_case(name))) { return Ok(FIRST + i as u8); }
    if name.is_empty() || name.len() > 60 || !name.chars().all(|c| c.is_alphanumeric() || " -_.".contains(c)) { return Err(format!("\"{name}\" can't be the name of a font")); }
    let mut k = KNOWN.write().unwrap_or_else(|e| e.into_inner());
    let new = Family { name: Box::leak(name.to_string().into_boxed_str()), files: [None; 4] };
    if k.families.len() < 200 {
        k.families.push(new);
        return Ok(FIRST + k.families.len() as u8 - 1);
    }
    // While a name is typed, each beginning of it was one. Those make room again.
    let i = k.families.iter().position(|f| f.files.iter().all(Option::is_none)).ok_or("too many fonts")?;
    k.families[i] = new;
    k.rev += 1;
    Ok(FIRST + i as u8)
}
/// Of the names in CSS the first that has files here, or None if a general one will do.
pub fn among(names: &str) -> Option<u8> {
    for n in names.split(',') {
        let n = n.trim().trim_matches(['"', '\'']).trim();
        if let Some(i) = known(|k| k.families.iter().position(|f| f.name.eq_ignore_ascii_case(n) && f.files.iter().any(Option::is_some))) { return Some(FIRST + i as u8); }
        if matches!(n.to_ascii_lowercase().as_str(), "sans-serif" | "serif" | "monospace" | "arial" | "helvetica" | "times" | "times new roman" | "georgia" | "courier" | "courier new" | "system-ui") { return None; }
    }
    None
}
pub fn name(font: u8) -> &'static str {
    match font { 0..=2 => crate::font::FONTS[font as usize], 3 => "serif", f => known(|k| k.families.get((f - FIRST) as usize).map_or("sans", |f| f.name)) }
}
/// The file for a face of a family, and whether it leans by itself.
pub fn file(font: u8, bold: bool, italic: bool) -> (usize, bool) {
    known(|k| {
        let files = k.families.get((font.max(FIRST) - FIRST) as usize).map(|f| f.files).unwrap_or_default();
        let order: [usize; 4] = match (bold, italic) { (false, false) => [0, 2, 1, 3], (true, false) => [1, 0, 3, 2], (false, true) => [2, 0, 3, 1], (true, true) => [3, 1, 2, 0] };
        order.into_iter().find_map(|i| files[i].map(|f| (OWN + f as usize, i >= 2))).unwrap_or((bold as usize, false))
    })
}
pub fn get(file: usize) -> Option<&'static Font> { known(|k| k.files.get(file.checked_sub(OWN)?).map(|f| f.0)) }
/// A font with no files is drawn with the built-in sans, also where the
/// document has another base font.
const SPARE: &str = "Liberation Sans";
/// The face for a letter that `face` lacks: that of another font which was
/// brought in, or the built-in one. None if nobody has it.
fn stand_in(face: crate::font::Face, c: char) -> Option<crate::font::Face> {
    // What somebody brought comes before the letters that are there anyway.
    let there = known(|k| { let has = |f: &Family| f.files.iter().flatten().any(|i| k.files[*i as usize].0.glyph(c) != 0); k.families.iter().skip(1).position(has).map(|i| i + 1).or_else(|| k.families.first().filter(|f| has(f)).map(|_| 0)) });
    let of = |font: u8| Some(crate::font::Face { font, ..face }).filter(|f| f.font().glyph(c) != 0);
    there.and_then(|i| of(FIRST + i as u8)).or_else(|| if crate::font::of_file(face.bold as usize).glyph(c) == 0 { None } else { number(SPARE).ok().and_then(of) })
}
/// The pieces of a text by the font that has their letters. One piece, as most
/// texts are, gives None. So a Japanese name can stand in an English line.
pub fn split(s: &str, face: crate::font::Face) -> Option<Vec<(String, crate::font::Face)>> {
    let f = face.font();
    let lacks = |c: char| c >= '\u{a0}' && f.glyph(c) == 0 && !c.is_control() && !c.is_whitespace() && !matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{fe00}'..='\u{fe0f}');
    if s.is_ascii() || !s.chars().any(lacks) { return None; }
    // What is read from the right is cut in the order in which it stands.
    if let Some(inner) = s.strip_prefix(crate::bidi::RTL) {
        let inner = inner.trim_end_matches(crate::bidi::END);
        return split(inner, face).map(|p| p.into_iter().rev().map(|(s, f)| (format!("{}{s}{}", crate::bidi::RTL, crate::bidi::END), f)).collect());
    }
    let mut out: Vec<(String, crate::font::Face)> = vec![];
    let mut last = None;
    for c in s.chars() {
        // The same stand-in goes on as long as it can, so that words aren't patched together.
        let to = if !lacks(c) { face } else { last.filter(|l: &crate::font::Face| l.font().glyph(c) != 0).or_else(|| stand_in(face, c)).unwrap_or(face) };
        if to != face { last = Some(to); }
        match out.last_mut() { Some(o) if o.1 == to => o.0.push(c), _ => out.push((c.to_string(), to)) }
    }
    (out.len() > 1 || out[0].1 != face).then_some(out)
}
/// All families: name, and for each file its number and what it is.
pub fn list() -> Vec<(&'static str, Vec<(usize, bool, bool)>)> {
    known(|k| k.families.iter().filter(|f| f.name != SPARE || f.files.iter().any(Option::is_some)).map(|f| (f.name, f.files.iter().enumerate().filter_map(|(i, n)| Some((OWN + (*n)? as usize, i % 2 == 1, i >= 2))).collect())).collect())
}

/// What a font file says about itself.
#[derive(Debug, PartialEq)]
pub struct About { pub family: String, pub bold: bool, pub italic: bool }

/// Bring in a font file: TrueType (.ttf) or the same in a .woff. `name` is the
/// family it will be known by, if not the one it says.
pub fn add(data: &[u8], name: Option<&str>) -> Result<About, String> {
    let data = if data.starts_with(b"wOFF") { unwoff(data).ok_or("this .woff file is damaged")? } else { data.to_vec() };
    let mut about = check(&data)?;
    if let Some(n) = name.filter(|n| !n.trim().is_empty()) { about.family = n.trim().into(); }
    let family = number(&about.family)?;
    if family <= FIRST { return Err(format!("{} is a built-in font. Give this one another name", about.family)); }
    let mark = { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); data.hash(&mut h); h.finish() };
    let mut k = KNOWN.write().unwrap_or_else(|e| e.into_inner());
    let i = match k.files.iter().position(|f| f.1 == mark) {
        Some(i) => i,
        None => {
            if k.files.len() >= 240 { return Err("too many font files".into()); }
            // Fonts stay until the end, so words can point into them from anywhere.
            let f: &'static Font = Box::leak(Box::new(Font::parse(Box::leak(data.into_boxed_slice()))));
            k.files.push((f, mark));
            k.files.len() - 1
        }
    };
    k.families[(family - FIRST) as usize].files[about.bold as usize + 2 * about.italic as usize] = Some(i as u16);
    k.rev += 1;
    Ok(about)
}
/// Take a family away. Its name stays, and words in it look like sans again.
pub fn remove(name: &str) {
    let mut k = KNOWN.write().unwrap_or_else(|e| e.into_inner());
    if let Some(f) = k.families.iter_mut().skip(1).find(|f| f.name.eq_ignore_ascii_case(name)) { f.files = [None; 4]; }
    k.rev += 1;
}

/// WOFF 1: the same tables, each packed by itself.
fn unwoff(b: &[u8]) -> Option<Vec<u8>> {
    let at = |o: usize| Some(u32be(b.get(o..o + 4)?, 0) as usize);
    let n = u16be(b.get(12..14)?, 0) as usize;
    let mut tables = vec![];
    let mut all = 12 + 16 * n;
    for i in 0..n {
        let r = 44 + i * 20;
        let (tag, from, small, long) = (b.get(r..r + 4)?, at(r + 4)?, at(r + 8)?, at(r + 12)?);
        all += long.next_multiple_of(4);
        if all > 20_000_000 { return None; }
        let part = b.get(from..from.checked_add(small)?)?;
        let part = if small < long { crate::image::inflate(part.get(2..)?, long)? } else { part.to_vec() };
        if part.len() != long { return None; }
        tables.push((tag, part));
    }
    let mut out = b.get(4..8)?.to_vec();
    out.extend((n as u16).to_be_bytes());
    out.extend([0; 6]);
    let mut off = 12 + 16 * n;
    for (tag, t) in &tables {
        out.extend_from_slice(tag);
        out.extend([0; 4]);
        out.extend((off as u32).to_be_bytes());
        out.extend((t.len() as u32).to_be_bytes());
        off += t.len().next_multiple_of(4);
    }
    for (_, t) in tables { out.extend(t); out.resize(out.len().next_multiple_of(4), 0); }
    Some(out)
}

/// Whether everything in it is where it says, so that nothing has to be asked
/// again later, and what it is called.
fn check(b: &[u8]) -> Result<About, String> {
    match b.get(..4) {
        Some([0, 1, 0, 0] | b"true") => {}
        Some(b"OTTO") => return Err("this font has PostScript shapes (.otf). Take its .ttf, or make one of it".into()),
        Some(b"wOF2") => return Err("this is a .woff2. Take the .ttf or .woff of this font".into()),
        Some(b"ttcf") => return Err("this file holds several fonts (.ttc). Take a single .ttf".into()),
        _ => return Err("this isn't a font file. Take a .ttf or .woff".into()),
    }
    let bad = |what: &str| format!("this font file is damaged: {what}");
    let n = b.get(4..6).map_or(0, |s| u16be(s, 0) as usize);
    let table = |tag: &[u8; 4]| -> Option<&[u8]> {
        (0..n).find_map(|i| { let r = b.get(12 + i * 16..28 + i * 16)?; if &r[..4] != tag { return None; } let o = u32be(r, 8) as usize; b.get(o..o.checked_add(u32be(r, 12) as usize)?) })
    };
    let need = |tag: &[u8; 4], least: usize| table(tag).filter(|t| t.len() >= least).ok_or_else(|| bad(&String::from_utf8_lossy(tag)));
    let (head, hhea, maxp) = (need(b"head", 54)?, need(b"hhea", 36)?, need(b"maxp", 6)?);
    let (glyphs, wide, units) = (u16be(maxp, 4) as usize, u16be(hhea, 34) as usize, u16be(head, 18));
    if glyphs == 0 || wide == 0 || !(16..=16384).contains(&units) { return Err(bad("sizes")); }
    need(b"hmtx", wide.min(glyphs) * 4)?;
    let long = u16be(head, 50) == 1;
    let (loca, glyf) = (need(b"loca", (glyphs + 1) * if long { 4 } else { 2 })?, need(b"glyf", 1)?);
    let at = |g: usize| if long { u32be(loca, g * 4) as usize } else { u16be(loca, g * 2) as usize * 2 };
    for g in 0..glyphs {
        let Some(s) = glyf.get(at(g)..at(g + 1)) else { return Err(bad("shapes")) };
        if !s.is_empty() && sound(s, glyphs).is_none() { return Err(bad("a shape")); }
    }
    letters(need(b"cmap", 4)?, &mut |_, g| if g as usize >= glyphs { None } else { Some(()) }).ok_or_else(|| bad("letters"))?;
    let os = table(b"OS/2").filter(|t| t.len() >= 64);
    if os.is_some_and(|t| u16be(t, 8) & 0xf == 2) { return Err("the maker of this font doesn't allow it to be put into documents".into()); }
    let mac = u16be(head, 44);
    let style = os.map_or(mac & 1 | (mac & 2), |t| { let s = u16be(t, 62); s >> 5 & 1 | (s & 1) << 1 });
    let family = table(b"name").and_then(|t| called(t, 1)).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "My font".into());
    let family: String = family.chars().map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { ' ' }).take(60).collect();
    Ok(About { family: family.trim().into(), bold: style & 1 == 1, italic: style & 2 == 2 })
}
/// Whether the outline of one glyph can be read to its end.
fn sound(b: &[u8], glyphs: usize) -> Option<()> {
    let u = |o: usize| Some(u16be(b.get(o..o + 2)?, 0));
    let n = u(0)? as i16;
    b.get(..10)?;
    if n < 0 {
        let mut i = 10;
        loop {
            let f = u(i)?;
            if u(i + 2)? as usize >= glyphs { return None; }
            i += 4 + if f & 1 != 0 { 4 } else { 2 } + if f & 8 != 0 { 2 } else if f & 0x40 != 0 { 4 } else if f & 0x80 != 0 { 8 } else { 0 };
            if i > b.len() { return None; }
            if f & 0x20 == 0 { return Some(()); }
        }
    }
    let n = n as usize;
    if n == 0 { return Some(()); }
    let mut last = 0;
    for k in 0..n { let e = u(10 + k * 2)?; if k > 0 && e < last { return None; } last = e; }
    let points = last as usize + 1;
    let mut i = 10 + n * 2;
    i += 2 + u(i)? as usize;
    let (mut have, mut size) = (0, 0);
    while have < points {
        let f = *b.get(i)?;
        i += 1;
        let times = if f & 8 != 0 { i += 1; *b.get(i - 1)? as usize + 1 } else { 1 };
        let one = |short: u8, same: u8| if f & short != 0 { 1 } else if f & same == 0 { 2 } else { 0 };
        size += (one(2, 16) + one(4, 32)) * times;
        have += times;
    }
    // Flags may say more points than there are, and then more is read than belongs to it.
    (have == points && i + size <= b.len()).then_some(())
}
/// Each letter of a font with its glyph. Ends early if `f` gives None.
pub(crate) fn letters(cmap: &[u8], f: &mut dyn FnMut(u32, u16) -> Option<()>) -> Option<()> {
    let u = |b: &[u8], o: usize| Some(u16be(b.get(o..o + 2)?, 0) as usize);
    let l = |b: &[u8], o: usize| Some(u32be(b.get(o..o + 4)?, 0));
    let mut best: Option<(usize, &[u8])> = None;
    for t in 0..u(cmap, 2)? {
        let s = cmap.get(l(cmap, 8 + t * 8)? as usize..)?;
        let kind = (u(cmap, 4 + t * 8)?, u(cmap, 6 + t * 8)?);
        let rank = match (u(s, 0)?, kind) { (12, (3, 10) | (0, _)) => 3, (4, (3, 1) | (0, _)) => 2, (4, _) => 1, _ => 0 };
        if rank > best.map_or(0, |b| b.0) { best = Some((rank, s)); }
    }
    let (rank, s) = best?;
    if rank == 3 {
        for k in 0..l(s, 12)?.min(100_000) as usize {
            let (a, z, g) = (l(s, 16 + k * 12)?, l(s, 20 + k * 12)?, l(s, 24 + k * 12)?);
            if z < a || z > 0x10_FFFF { return None; }
            for c in a..=z { f(c, u16::try_from(g + (c - a)).ok()?)?; }
        }
        return Some(());
    }
    let segs = u(s, 6)? / 2;
    for k in 0..segs {
        let (end, start, delta) = (u(s, 14 + k * 2)? as u32, u(s, 16 + (segs + k) * 2)? as u32, u(s, 16 + (2 * segs + k) * 2)? as u16);
        let ro = 16 + (3 * segs + k) * 2;
        let range = u(s, ro)?;
        for c in start..=end.min(0xFFFE) {
            let mut g = c as u16;
            if range != 0 {
                g = u(s, ro + range + (c - start) as usize * 2)? as u16;
                if g == 0 { continue; }
            }
            f(c, g.wrapping_add(delta))?;
        }
    }
    Some(())
}
/// One of the names in a font, in English if there are several.
fn called(t: &[u8], id: usize) -> Option<String> {
    let u = |o: usize| Some(u16be(t.get(o..o + 2)?, 0) as usize);
    let from = u(4)?;
    let mut best: Option<(u8, String)> = None;
    for i in 0..u(2)? {
        let r = 6 + i * 12;
        if u(r + 6)? != id { continue; }
        let s = t.get(from + u(r + 10)?..)?.get(..u(r + 8)?)?;
        let (rank, s) = match (u(r)?, u(r + 4)?) {
            (3, l) => (if l == 0x409 { 3 } else { 1 }, String::from_utf16_lossy(&s.chunks_exact(2).map(|c| u16be(c, 0)).collect::<Vec<_>>())),
            (1, 0) => (2, s.iter().map(|c| *c as char).collect()),
            _ => continue,
        };
        if best.as_ref().is_none_or(|b| b.0 < rank) { best = Some((rank, s)); }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::{Face, FILES};

    // spec: letters.brought
    #[test]
    fn brought_in_and_known() {
        let about = add(FILES[2], Some("Garden Serif")).unwrap();
        assert!(!about.bold && !about.italic);
        add(FILES[3], Some("Garden Serif")).unwrap();
        let f = Face { font: number("garden serif").unwrap(), bold: false, italic: false };
        assert_eq!(f.width("Hello, ąžuolas", 10.0), Face { font: 1, ..f }.width("Hello, ąžuolas", 10.0));
        assert_eq!(Face { bold: true, ..f }.width("Hello", 10.0), Face { font: 1, bold: true, italic: false }.width("Hello", 10.0));
        assert_eq!(name(f.font), "Garden Serif");
        assert_eq!(among("'Nowhere', \"Garden Serif\", serif"), Some(f.font));
        assert_eq!(among("Arial, 'Garden Serif'"), None);
        // One that nobody brought keeps its name and looks like sans.
        let g = Face { font: number("Not Here").unwrap(), bold: true, italic: false };
        assert_eq!((name(g.font), g.file()), ("Not Here", 1));
        assert!(add(b"nothing at all", None).is_err() && add(b"OTTO....", None).unwrap_err().contains(".ttf") && number("a{b}").is_err());
    }
    /// Whatever is broken in a file, it is refused or can be used without harm.
    /// A letter that a font lacks comes from one that has it.
    // spec: letters.missing
    #[test]
    fn letters_from_another_font() {
        use crate::font::Face;
        add(FILES[6], Some("Signs")).unwrap();
        let sans = Face::default();
        assert!(split("Plain words, šventė, Ελλάδα", sans).is_none());
        let p = split("from \u{2197} to \u{2198}\u{2197} here", sans).unwrap();
        assert_eq!(p.iter().map(|p| &*p.0).collect::<Vec<_>>(), ["from ", "\u{2197}", " to ", "\u{2198}\u{2197}", " here"]);
        assert!(p[1].1.font().glyph('\u{2197}') != 0 && p[0].1 == sans);
        // And the built-in font helps out one that was brought in.
        let signs = Face { font: number("Signs").unwrap(), ..sans };
        assert!(split("Ж", signs).unwrap()[0].1.font().glyph('Ж') != 0);
        assert!(split("\u{1f600}", sans).is_none(), "nobody has it");
        remove("Signs");
    }
    // spec: letters.brought
    #[test]
    fn damaged_files() {
        let mut seed = 9u64;
        let mut dice = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n as u64) as usize };
        for round in 0..400 {
            let mut b = FILES[round % 6].to_vec();
            if round % 5 == 0 { b.truncate(dice(b.len())); }
            for _ in 0..=dice(6) { if b.is_empty() { break; } let n = b.len(); let at = if dice(2) == 0 { dice(n) } else { dice(n.min(400)) }; b[at] = dice(256) as u8; }
            if check(&b).is_ok() { let f = Font::parse(Box::leak(b.into_boxed_slice())); for c in "aąW".chars() { f.advance(c); f.bounds(c); } }
        }
    }
}
