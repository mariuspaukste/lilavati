//! Scripts whose letters change with what stands beside them: those of India,
//! where signs move in front of a letter and letters grow together, and Thai,
//! whose marks are stacked. The font says how, in its tables GSUB (what takes
//! whose place) and GPOS (what stands where). A browser does this by itself.
//! Here it is done for measuring, for PDFs and for pictures.
//!
//! The order of the steps is that of OpenType's description of the Indic
//! scripts, as HarfBuzz reads it: syllable, base letter, signs sorted around
//! it, forms one after the other, reph and the sign before the base moved to
//! where they belong, and then the remaining forms.
use crate::font::Font;
use crate::kern::Data;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// A glyph in its place, in letter sizes from where the text begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed { pub glyph: u16, pub x: f32, pub y: f32, pub from: char }
/// A text as it stands: its glyphs, and how wide it is.
#[derive(Debug)]
pub struct Run { pub glyphs: Vec<Placed>, pub width: f32 }

pub fn special(c: char) -> bool { matches!(c, '\u{900}'..='\u{d7f}' | '\u{e00}'..='\u{e7f}' | '\u{eb0}'..='\u{ecd}') }
/// Whether there is anything in it that this module is about. Most texts have nothing.
pub fn any(s: &str) -> bool { s.bytes().any(|b| b == 0xE0) && s.chars().any(special) }

/// Whether two letters of these scripts are drawn as one, so that nothing may
/// come between them: no end of a line and no wider space.
pub fn joined(a: char, b: char) -> bool {
    matches!(kind(b), Is::Matra | Is::Sign | Is::Nukta | Is::Halant) || matches!(b, '\u{200c}' | '\u{200d}') || special(a) && kind(a) == Is::Halant && kind(b) == Is::Letter || a == '\u{200d}' && special(b)
        || matches!(b, '\u{e31}' | '\u{e33}'..='\u{e3a}' | '\u{e47}'..='\u{e4e}' | '\u{eb1}' | '\u{eb3}'..='\u{ebc}' | '\u{ec8}'..='\u{ece}') || matches!(a, '\u{e40}'..='\u{e44}' | '\u{ec0}'..='\u{ec4}') && special(b)
}
/// A text in the smallest parts that can stand alone.
pub fn parts(s: &str) -> impl Iterator<Item = &str> {
    let mut rest = s;
    std::iter::from_fn(move || {
        let mut last = rest.chars().next()?;
        let end = rest.char_indices().skip(1).find(|(_, c)| !joined(std::mem::replace(&mut last, *c), *c)).map_or(rest.len(), |x| x.0);
        let (a, b) = rest.split_at(end);
        rest = b;
        Some(a)
    })
}

thread_local!(static KNOWN: RefCell<HashMap<(usize, String), Option<Rc<Run>>>> = RefCell::new(HashMap::new()));
/// The text by the rules of the font, or None if there is nothing special in it
/// or the font lacks a letter.
pub fn run(s: &str, f: &'static Font) -> Option<Rc<Run>> {
    if !any(s) { return None; }
    let key = (f as *const Font as usize, s.to_string());
    KNOWN.with_borrow_mut(|k| {
        if let Some(r) = k.get(&key) { return r.clone(); }
        if k.len() > 4000 { k.clear(); }
        let r = shape(s, f).map(Rc::new);
        k.insert(key, r.clone());
        r
    })
}

/// Where in its syllable something stands, in the order of the finished word.
mod at { pub const PRE_M: u8 = 1; pub const PRE_C: u8 = 2; pub const BASE: u8 = 3; pub const MAIN: u8 = 4; pub const BEFORE_SUB: u8 = 6; pub const BELOW: u8 = 7; pub const AFTER_SUB: u8 = 8; pub const BEFORE_POST: u8 = 9; pub const POST: u8 = 10; pub const AFTER_POST: u8 = 11; pub const SIGN: u8 = 12; }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Is { Letter, Vowel, Nukta, Halant, Matra, Sign, Join, Other }
#[derive(Clone, Debug)]
struct Item { g: u16, c: char, is: Is, pos: u8, may: u32, made: bool }

/// The scripts of India whose blocks are built alike: where one begins, its
/// newer and older name in fonts, where its reph goes, which signs stand in
/// front, and where the others stand.
struct Script { from: u32, tags: [&'static [u8; 4]; 2], reph: u8, before: &'static [u8], others: &'static [(u8, u8, u8)], split: &'static [(u8, &'static [u8])] }
const SCRIPTS: [Script; 9] = [
    Script { from: 0x900, tags: [b"dev2", b"deva"], reph: at::BEFORE_POST, before: &[0x3F, 0x4E], others: &[(0, 0x7F, at::AFTER_SUB)], split: &[] },
    Script { from: 0x980, tags: [b"bng2", b"beng"], reph: at::AFTER_SUB, before: &[0x3F, 0x47, 0x48], others: &[(0x41, 0x44, at::AFTER_SUB), (0x62, 0x63, at::AFTER_SUB), (0, 0x7F, at::AFTER_POST)], split: &[(0x4B, &[0x47, 0x3E]), (0x4C, &[0x47, 0x57])] },
    Script { from: 0xA00, tags: [b"gur2", b"guru"], reph: at::BEFORE_SUB, before: &[0x3F], others: &[(0, 0x7F, at::AFTER_POST)], split: &[] },
    Script { from: 0xA80, tags: [b"gjr2", b"gujr"], reph: at::AFTER_POST, before: &[0x3F], others: &[(0x45, 0x48, at::AFTER_SUB), (0, 0x7F, at::AFTER_POST)], split: &[] },
    Script { from: 0xB00, tags: [b"ory2", b"orya"], reph: at::MAIN, before: &[0x47], others: &[(0x3F, 0x3F, at::MAIN), (0x56, 0x56, at::MAIN), (0x41, 0x44, at::AFTER_SUB), (0, 0x7F, at::AFTER_POST)], split: &[(0x48, &[0x47, 0x56]), (0x4B, &[0x47, 0x3E]), (0x4C, &[0x47, 0x57])] },
    Script { from: 0xB80, tags: [b"tml2", b"taml"], reph: at::AFTER_POST, before: &[0x46, 0x47, 0x48], others: &[(0x40, 0x40, at::AFTER_SUB), (0, 0x7F, at::AFTER_POST)], split: &[(0x4A, &[0x46, 0x3E]), (0x4B, &[0x47, 0x3E]), (0x4C, &[0x46, 0x57])] },
    Script { from: 0xC00, tags: [b"tel2", b"telu"], reph: at::AFTER_POST, before: &[], others: &[(0x43, 0x44, at::AFTER_SUB), (0x56, 0x56, at::AFTER_SUB), (0, 0x7F, at::BEFORE_SUB)], split: &[(0x48, &[0x46, 0x56])] },
    Script { from: 0xC80, tags: [b"knd2", b"knda"], reph: at::AFTER_POST, before: &[], others: &[(0x43, 0x44, at::AFTER_SUB), (0x55, 0x56, at::AFTER_SUB), (0, 0x7F, at::BEFORE_SUB)], split: &[(0x40, &[0x3F, 0x55]), (0x47, &[0x46, 0x55]), (0x48, &[0x46, 0x56]), (0x4A, &[0x46, 0x42]), (0x4B, &[0x46, 0x42, 0x55])] },
    Script { from: 0xD00, tags: [b"mlm2", b"mlym"], reph: at::MAIN, before: &[0x46, 0x47, 0x48], others: &[(0, 0x7F, at::AFTER_POST)], split: &[(0x4A, &[0x46, 0x3E]), (0x4B, &[0x47, 0x3E]), (0x4C, &[0x46, 0x57])] },
];
fn kind(c: char) -> Is {
    match c { '\u{200c}' | '\u{200d}' => return Is::Join, '\u{25cc}' => return Is::Letter, '\u{964}' | '\u{965}' => return Is::Other, _ => {} }
    if !matches!(c, '\u{900}'..='\u{d7f}') { return Is::Other; }
    let (block, o) = (c as u32 & !0x7F, c as u32 & 0x7F);
    match o {
        0x00..=0x03 => Is::Sign, 0x04..=0x14 | 0x60 | 0x61 => Is::Vowel, 0x15..=0x39 | 0x58..=0x5F => if block == 0xD00 && o == 0x5F { Is::Vowel } else { Is::Letter },
        0x3C => Is::Nukta, 0x4D => Is::Halant, 0x3A | 0x3B if block == 0x900 => Is::Matra, 0x3E..=0x4C | 0x55..=0x57 | 0x62 | 0x63 => Is::Matra, 0x4E if block == 0x900 => Is::Matra, 0x4F if block == 0x900 => Is::Matra,
        0x4E if block == 0x980 => Is::Letter, 0x51..=0x54 if block == 0x900 => Is::Sign, 0x70 | 0x71 if block == 0x980 => Is::Letter, 0x70 | 0x71 if block == 0xA00 => Is::Sign, 0x72 | 0x73 if block == 0xA00 => Is::Vowel,
        0x72..=0x77 if block == 0x900 => Is::Vowel, 0x78..=0x7F if block == 0x900 => Is::Letter, 0x7A..=0x7F if block == 0xD00 => Is::Letter, _ => Is::Other,
    }
}

/// The rules of a font for one script.
struct Rules<'a> { sub: Data<'a>, pos: Data<'a>, def: Data<'a>, features: HashMap<[u8; 4], Vec<usize>>, places: Vec<usize>, new: bool, wide: bool, asks: std::cell::Cell<bool> }
fn features(d: &Data, tags: &[&[u8; 4]]) -> Option<(HashMap<[u8; 4], Vec<usize>>, usize)> {
    let (scripts, list) = (d.at(d.u(4)?)?, d.at(d.u(6)?)?);
    for (which, tag) in tags.iter().enumerate() {
        for i in 0..scripts.u(0)? {
            if scripts.0.get(2 + i * 6..6 + i * 6)? != *tag { continue; }
            let s = scripts.at(scripts.u(6 + i * 6)?)?;
            let l = match s.u(0)? { 0 => s.at(s.u(8)?)?, o => s.at(o)? };
            let mut out: HashMap<[u8; 4], Vec<usize>> = HashMap::new();
            for k in 0..l.u(4)? {
                let n = l.u(6 + k * 2)?;
                let name: [u8; 4] = list.0.get(2 + n * 6..6 + n * 6)?.try_into().ok()?;
                let f = list.at(list.u(6 + n * 6)?)?;
                let to = out.entry(name).or_default();
                for j in 0..f.u(2)? { to.push(f.u(4 + j * 2)?); }
            }
            return Some((out, which));
        }
    }
    None
}
/// The number of a glyph in a coverage table.
fn covered(d: &Data, g: u16) -> Option<usize> {
    let (n, g) = (d.u(2)?, g as usize);
    if d.u(0)? == 1 {
        let (mut a, mut z) = (0, n);
        while a < z { let m = (a + z) / 2; match d.u(4 + 2 * m)? { v if v == g => return Some(m), v if v < g => a = m + 1, _ => z = m } }
        return None;
    }
    (0..n).find_map(|i| { let (a, b) = (d.u(4 + 6 * i)?, d.u(6 + 6 * i)?); if (a..=b).contains(&g) { Some(d.u(8 + 6 * i)? + g - a) } else { None } })
}
fn class(d: &Data, g: u16) -> usize {
    let g = g as usize;
    (|| {
        if d.u(0)? == 1 { let from = d.u(2)?; return if g >= from && g < from + d.u(4)? { d.u(6 + 2 * (g - from)) } else { None }; }
        (0..d.u(2)?).find_map(|i| if (d.u(4 + 6 * i)?..=d.u(6 + 6 * i)?).contains(&g) { d.u(8 + 6 * i) } else { None })
    })().unwrap_or(0)
}
impl<'a> Rules<'a> {
    fn new(f: &Font, tags: &[&[u8; 4]]) -> Rules<'a> {
        let (sub, pos, def) = (Data(f.table(b"GSUB")), Data(f.table(b"GPOS")), Data(f.table(b"GDEF")));
        let (features_, which) = features(&sub, tags).unwrap_or_default();
        let mut places = vec![];
        if let Some((all, _)) = features(&pos, tags) { for t in [b"abvm", b"blwm", b"dist", b"kern", b"mark", b"mkmk"] { places.extend(all.get(t).into_iter().flatten()); } }
        places.sort();
        places.dedup();
        Rules { sub, pos, def, features: features_, places, new: which == 0, wide: tags.contains(&b"mlym"), asks: false.into() }
    }
    fn glyph_class(&self, g: u16) -> usize { (|| Some(class(&self.def.at(self.def.u(4).filter(|o| *o > 0)?)?, g)))().unwrap_or(0) }
    /// Whether a lookup looks past this glyph.
    fn past(&self, g: u16, flag: usize, set: usize) -> bool {
        if flag & 0xFF1E == 0 { return false; }
        let k = self.glyph_class(g);
        if k == 1 && flag & 2 != 0 || k == 2 && flag & 4 != 0 || k == 3 && flag & 8 != 0 { return true; }
        if k != 3 { return false; }
        if flag & 0x10 != 0 { return (|| { let s = self.def.at(self.def.u(12)?)?; Some(covered(&s.at(s.u(4 + 4 * set)? << 16 | s.u(6 + 4 * set)?)?, g).is_none()) })().unwrap_or(false); }
        flag >> 8 != 0 && (|| Some(class(&self.def.at(self.def.u(10).filter(|o| *o > 0)?)?, g)))().unwrap_or(0) != flag >> 8
    }
    /// The subtables of a lookup with their kind, its flag and its set of marks.
    fn lookup(&self, d: &Data<'a>, n: usize, more: usize) -> Option<(Vec<(usize, Data<'a>)>, usize, usize)> {
        let all = d.at(d.u(8)?)?;
        let l = all.at(all.u(2 + n * 2)?)?;
        let count = l.u(4)?;
        let mut out = vec![];
        for s in 0..count { let t = l.at(l.u(6 + s * 2)?)?; out.push(if l.u(0)? == more { (t.u(2)?, t.at(t.u(4)? << 16 | t.u(6)?)?) } else { (l.u(0)?, t) }); }
        Some((out, l.u(2)?, l.u(6 + count * 2).unwrap_or(0)))
    }
    /// Try a lookup at one place. Gives where to go on, if it did something.
    fn put(&self, n: usize, s: &mut Vec<Item>, i: usize, bit: u32, deep: u8) -> Option<usize> {
        let (tables, flag, set) = self.lookup(&self.sub, n, 7)?;
        if deep > 6 || self.past(s.get(i)?.g, flag, set) || s[i].may & bit == 0 { return None; }
        let on = |s: &[Item], from: usize| (from + 1..s.len()).find(|k| !self.past(s[*k].g, flag, set));
        let back = |s: &[Item], from: usize| (0..from).rev().find(|k| !self.past(s[*k].g, flag, set));
        for (kind, t) in &tables {
            if self.asks.get() && *kind < 4 { continue; }
            let g = s[i].g;
            let done = (|| -> Option<usize> { match kind {
                1 => { let c = covered(&t.at(t.u(2)?)?, g)?; s[i].g = if t.u(0)? == 1 { g.wrapping_add(t.u(4)? as u16) } else { t.u(6 + 2 * c)? as u16 }; s[i].made = true; Some(i + 1) }
                2 => {
                    let q = t.at(t.u(6 + 2 * covered(&t.at(t.u(2)?)?, g)?)?)?;
                    let new: Vec<Item> = (0..q.u(0)?).filter_map(|k| Some(Item { g: q.u(2 + 2 * k)? as u16, made: true, ..s[i].clone() })).collect();
                    let k = new.len();
                    s.splice(i..=i, new);
                    Some(i + k)
                }
                4 => {
                    let q = t.at(t.u(6 + 2 * covered(&t.at(t.u(2)?)?, g)?)?)?;
                    'one: for k in 0..q.u(0)? {
                        let l = q.at(q.u(2 + 2 * k)?)?;
                        let mut parts = vec![i];
                        for m in 1..l.u(2)? {
                            let Some(j) = on(s, *parts.last()?) else { continue 'one };
                            if s[j].g as usize != l.u(2 + 2 * m)? || s[j].may & bit == 0 { continue 'one; }
                            parts.push(j);
                        }
                        (s[i].g, s[i].made) = (l.u(0)? as u16, true);
                        // It is a letter again if a letter is in it, and no open halant any more.
                        if s[i].is != Is::Letter && parts.iter().any(|p| s[*p].is == Is::Letter) { s[i].is = Is::Letter; }
                        for p in parts[1..].iter().rev() { s.remove(*p); }
                        return Some(i + 1);
                    }
                    None
                }
                5 | 6 => self.context(*kind == 6, t, s, i, bit, deep, &on, &back),
                _ => None,
            } })();
            if done.is_some() { return done; }
        }
        None
    }
    /// What happens only beside certain others.
    #[allow(clippy::too_many_arguments)]
    fn context(&self, chain: bool, t: &Data, s: &mut Vec<Item>, i: usize, bit: u32, deep: u8, on: &dyn Fn(&[Item], usize) -> Option<usize>, back: &dyn Fn(&[Item], usize) -> Option<usize>) -> Option<usize> {
        type Fits<'f> = &'f dyn Fn(usize, u16) -> bool;
        // Glyphs before (nearest first), from here on, and after.
        let meets = |s: &[Item], b: (usize, Fits), m: (usize, Fits), a: (usize, Fits)| -> Option<Vec<usize>> {
            let mut all = vec![i];
            for k in 1..m.0 { let j = on(s, *all.last()?)?; if !m.1(k, s[j].g) { return None; } all.push(j); }
            // Asked whether it would, only the middle counts. Malayalam alone may name neighbors.
            if self.asks.get() { return (all.len() == s.len() && (self.wide || b.0 + a.0 == 0)).then_some(all); }
            let (mut p, mut q) = (i, *all.last()?);
            for k in 0..b.0 { p = back(s, p)?; if !b.1(k, s[p].g) { return None; } }
            for k in 0..a.0 { q = on(s, q)?; if !a.1(k, s[q].g) { return None; } }
            Some(all)
        };
        let act = |s: &mut Vec<Item>, all: Vec<usize>, r: &Data, from: usize, n: usize| -> Option<usize> {
            if self.asks.get() { return Some(i + 1); }
            let mut all = all;
            for k in 0..n {
                let (at, look) = (r.u(from + 4 * k)?, r.u(from + 2 + 4 * k)?);
                let Some(&j) = all.get(at) else { continue };
                let was = s.len();
                self.put(look, s, j, bit, deep + 1);
                let d = s.len() as isize - was as isize;
                all.iter_mut().filter(|x| **x > j).for_each(|x| *x = (*x as isize + d).max(j as isize) as usize);
            }
            Some(all.last()? + 1)
        };
        let g = s[i].g;
        match t.u(0)? {
            3 => {
                let mut o = 2;
                let list = |o: &mut usize| -> Option<(usize, usize)> { let n = t.u(*o)?; let from = *o + 2; *o = from + 2 * n; Some((n, from)) };
                let (b, m, a, n) = if chain { let b = list(&mut o)?; let m = list(&mut o)?; let a = list(&mut o)?; let n = t.u(o)?; o += 2; (b, m, a, n) } else { let (m, n) = (t.u(2)?, t.u(4)?); o = 6 + 2 * m; ((0, 0), (m, 6), (0, 0), n) };
                let has = |from: usize| move |k: usize, g: u16| t.u(from + 2 * k).and_then(|c| t.at(c)).is_some_and(|c| covered(&c, g).is_some());
                if !has(m.1)(0, g) { return None; }
                let all = meets(s, (b.0, &has(b.1)), (m.0, &has(m.1)), (a.0, &has(a.1)))?;
                act(s, all, t, o, n)
            }
            form @ (1 | 2) => {
                let c = covered(&t.at(t.u(2)?)?, g)?;
                let classes: Vec<Option<Data>> = if form == 2 { (0..if chain { 3 } else { 1 }).map(|k| t.u(4 + 2 * k).filter(|o| *o > 0).and_then(|o| t.at(o))).collect() } else { vec![] };
                let mid = if chain { 1 } else { 0 };
                let of = |which: usize, g: u16| if form == 1 { g as usize } else { classes.get(which).and_then(|c| c.as_ref()).map_or(0, |c| class(c, g)) };
                let first = match (form, chain) { (1, _) => 6, (_, true) => 12, _ => 8 } + 2 * if form == 1 { c } else { of(mid, g) };
                let q = t.at(t.u(first).filter(|o| *o > 0)?)?;
                for k in 0..q.u(0)? {
                    let r = q.at(q.u(2 + 2 * k)?)?;
                    let hit = (|| {
                        let (b, m, a, n, o) = if chain {
                            let nb = r.u(0)?; let om = 2 + 2 * nb; let nm = r.u(om)?; let oa = om + 2 + 2 * nm.checked_sub(1)?; let na = r.u(oa)?; let on = oa + 2 + 2 * na;
                            ((nb, 2), (nm, om), (na, oa + 2), r.u(on)?, on + 2)
                        } else { let nm = r.u(0)?; ((0, 0), (nm, 2), (0, 0), r.u(2)?, 4 + 2 * nm.checked_sub(1)?) };
                        let is = |which: usize, from: usize| { let (r, of) = (&r, &of); move |k: usize, g: u16| r.u(from + 2 * k) == Some(of(which, g)) };
                        Some((meets(s, (b.0, &is(0, b.1)), (m.0, &is(mid, m.1)), (a.0, &is(2, a.1)))?, o, n))
                    })();
                    if let Some((all, o, n)) = hit { return act(s, all, &r, o, n); }
                }
                None
            }
            _ => None,
        }
    }
    /// Some features at once, lookup by lookup in the order of the font. Each
    /// with the bit that says where it may.
    fn all(&self, s: &mut Vec<Item>, which: &[(&[u8; 4], u32)]) {
        let mut looks: Vec<(usize, u32)> = which.iter().flat_map(|(t, bit)| self.features.get(*t).into_iter().flatten().map(|l| (*l, *bit))).collect();
        looks.sort();
        for (n, bit) in looks { let mut i = 0; while i < s.len() { i = self.put(n, s, i, bit, 0).unwrap_or(i + 1); if s.len() > 2000 { return; } } }
    }
    /// Whether these would become something else by a feature.
    fn would(&self, t: &[u8; 4], g: &[u16]) -> bool {
        let one = |g: &u16| Item { g: *g, c: ' ', is: Is::Letter, pos: 0, may: 1, made: false };
        self.asks.set(true);
        let yes = self.features.get(t).into_iter().flatten().any(|n| { let mut s: Vec<Item> = g.iter().map(one).collect(); self.put(*n, &mut s, 0, 1, 0).is_some() && (s.len() == 1 || s.len() == g.len()) });
        self.asks.set(false);
        yes
    }
}

fn shape(s: &str, f: &Font) -> Option<Run> {
    let chars: Vec<char> = s.chars().filter(|c| !matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{ad}')).collect();
    if chars.iter().any(|c| f.glyph(*c) == 0 && !matches!(c, '\u{200c}' | '\u{200d}')) { return None; }
    let mut out = Run { glyphs: vec![], width: 0.0 };
    let mut i = 0;
    let block = |c: char| SCRIPTS.iter().position(|b| kind(c) != Is::Other && (b.from..b.from + 0x80).contains(&(c as u32)));
    while i < chars.len() {
        if let Some(b) = block(chars[i]) {
            let end = (i..chars.len()).find(|k| block(chars[*k]) != Some(b) && kind(chars[*k]) != Is::Join).unwrap_or(chars.len());
            let rules = Rules::new(f, &[SCRIPTS[b].tags[0], SCRIPTS[b].tags[1]]);
            let word = &chars[i..end];
            let mut all: Vec<Item> = vec![];
            let mut k = 0;
            while k < word.len() { let z = syllable(word, k); all.extend(indic(&word[k..z], &SCRIPTS[b], &rules, f, k == 0 || kind(word[k - 1]) == Is::Other)); k = z; }
            all.retain(|x| x.is != Is::Join);
            place(&all, &rules, f, &mut out);
            i = end;
        } else {
            let thai = |c: char| special(c) && block(c).is_none();
            let own = thai(chars[i]);
            let end = (i..chars.len()).find(|k| block(chars[*k]).is_some() || thai(chars[*k]) != own).unwrap_or(chars.len());
            let mut word: Vec<char> = vec![];
            // Sara am is a ring over the letter, below its tone, and a vowel behind it.
            for c in &chars[i..end] { if *c == '\u{e33}' && f.glyph('\u{e4d}') != 0 { let at = word.iter().rposition(|w| !matches!(w, '\u{e48}'..='\u{e4b}')).map_or(0, |p| p + 1); word.insert(at, '\u{e4d}'); word.push('\u{e32}'); } else { word.push(*c); } }
            let rules = Rules::new(f, if own { match chars[i] as u32 { 0xE00..=0xE7F => &[b"thai", b"DFLT"], _ => &[b"lao ", b"DFLT"] } } else { &[b"latn", b"DFLT"] });
            let mut all: Vec<Item> = word.iter().map(|c| Item { g: f.glyph(*c), c: *c, is: Is::Other, pos: 0, may: 1, made: false }).collect();
            if own { rules.all(&mut all, &[(b"ccmp", 1), (b"liga", 1), (b"calt", 1)]); }
            place(&all, &rules, f, &mut out);
            i = end;
        }
    }
    // A damaged font could name letters that it doesn't have.
    out.glyphs.iter().all(|p| (p.glyph as usize) < f.count()).then_some(out)
}
/// Where the syllable that begins at `i` ends.
fn syllable(s: &[char], i: usize) -> usize {
    let k = |j: usize| s.get(j).map(|c| kind(*c));
    let mut j = i;
    match k(i) { Some(Is::Letter) => {} Some(Is::Vowel) => { j += 1; if k(j) == Some(Is::Nukta) { j += 1; } return tail(s, j); } _ => { return tail(s, i + 1).max(i + 1); } }
    loop {
        j += 1;
        if k(j) == Some(Is::Nukta) { j += 1; }
        if k(j) == Some(Is::Join) && k(j + 1) == Some(Is::Halant) { j += 1; }
        if k(j) != Some(Is::Halant) { break; }
        let mut n = j + 1;
        while k(n) == Some(Is::Join) { n += 1; }
        if k(n) != Some(Is::Letter) { j = n; break; }
        j = n;
    }
    tail(s, j)
}
fn tail(s: &[char], mut j: usize) -> usize { while s.get(j).is_some_and(|c| matches!(kind(*c), Is::Matra | Is::Sign | Is::Nukta | Is::Join) ) { j += 1; } j }

const REPH: u32 = 2; const HALF: u32 = 4; const LOW: u32 = 8; const FRONT: u32 = 16; const SUB: u32 = 32; const AHEAD: u32 = 64;
fn indic(s: &[char], script: &Script, r: &Rules, f: &Font, begins: bool) -> Vec<Item> {
    let of = |o: u8| char::from_u32(script.from + o as u32).unwrap_or(' ');
    // Letters with a dot are the letter and the dot, and some signs are two.
    let mut chars: Vec<char> = vec![];
    for c in s {
        let o = (*c as u32).wrapping_sub(script.from);
        const DOTS: [(u32, u32); 10] = [(0x929, 0x928), (0x934, 0x933), (0x958, 0x915), (0x959, 0x916), (0x95A, 0x917), (0x95B, 0x91C), (0x95C, 0x921), (0x95D, 0x922), (0x95E, 0x92B), (0x95F, 0x92F)];
        if let Some(d) = DOTS.iter().find(|d| d.0 == *c as u32) { chars.extend([char::from_u32(d.1).unwrap_or(*c), of(0x3C)]); }
        else if let Some((_, parts)) = script.split.iter().find(|p| p.0 as u32 == o) { chars.extend(parts.iter().map(|p| of(*p))); }
        else if *c == '\u{9bc}' && chars.last() == Some(&'\u{9af}') && f.glyph('\u{9df}') != 0 { chars.pop(); chars.push('\u{9df}'); }
        else { chars.push(*c); }
    }
    let mut v: Vec<Item> = chars.iter().map(|c| Item { g: f.glyph(*c), c: *c, is: kind(*c), pos: at::SIGN, may: 1, made: false }).collect();
    let halant = f.glyph(of(0x4D));
    let ra = |x: &Item| x.c as u32 == script.from + 0x30 || x.c == '\u{9f0}';
    let letter = |x: &Item| matches!(x.is, Is::Letter | Is::Vowel);
    let letters: Vec<usize> = (0..v.len()).filter(|i| letter(&v[*i])).collect();
    let Some(&first) = letters.first() else {
        // Signs without a letter.
        r.all(&mut v, &[(b"pres", 1), (b"abvs", 1), (b"blws", 1), (b"psts", 1)]);
        return v;
    };
    // A ra that begins a syllable becomes a hook at its end.
    let reph = letters.len() > 1 && first == 0 && ra(&v[0]) && v.get(1).is_some_and(|x| x.is == Is::Halant) && v.get(2).is_some_and(|x| x.is == Is::Letter) && r.would(b"rphf", &[v[0].g, halant]);
    // The base is the last letter that isn't written below or behind another.
    let any = |t: &[&[u8; 4]], x: &Item| t.iter().any(|t| r.would(t, &[halant, x.g]) || r.would(t, &[x.g, halant]));
    let low = |x: &Item| any(&[b"blwf", b"vatu"], x);
    let post = |x: &Item| any(&[b"pstf", b"pref"], x);
    let start = if reph { letters[1] } else { first };
    let mut base = *letters.last().unwrap_or(&first);
    for k in letters.iter().rev() { base = *k; if *k <= start || !(low(&v[*k]) || post(&v[*k])) || v[k - 1].is == Is::Join { break; } }
    for i in 0..v.len() {
        v[i].pos = match v[i].is {
            Is::Letter | Is::Vowel => if i < base { at::PRE_C } else if i == base { at::BASE } else if post(&v[i]) && !low(&v[i]) { at::POST } else { at::BELOW },
            Is::Matra => { let o = (v[i].c as u32 - script.from) as u8; if script.before.contains(&o) { at::PRE_M } else { script.others.iter().find(|x| (x.0..=x.1).contains(&o)).map_or(at::AFTER_SUB, |x| x.2) } }
            Is::Sign => at::SIGN,
            // They go with what stands before them.
            _ => if i > 0 { match v[i - 1].pos { at::PRE_M => at::BASE, p => p } } else { at::PRE_C },
        };
    }
    // What joins a letter below to the base goes with that letter.
    for i in base + 1..v.len() { if letter(&v[i]) { let from = (base + 1..i).rev().take_while(|k| !letter(&v[*k])).last().unwrap_or(i); for k in from..i { if matches!(v[k].is, Is::Halant | Is::Join) { v[k].pos = v[i].pos; } } } }
    if reph { v[0].pos = 0; v[1].pos = 0; }
    // In older rules the halant stands behind the letter below.
    if !r.new { for i in base + 1..v.len() { if letter(&v[i]) && v[i - 1].is == Is::Halant { v.swap(i - 1, i); } } }
    v.sort_by_key(|x| x.pos);
    // Which forms are for which part.
    let stop: Vec<bool> = (0..v.len()).map(|i| v[i].is == Is::Halant && v.get(i + 1).is_some_and(|n| n.c == '\u{200c}')).collect();
    for i in 0..v.len() { v[i].may |= match v[i].pos { 0 => REPH, at::PRE_C => HALF | if matches!(script.from, 0xC00 | 0xC80) { 0 } else { SUB }, at::BASE => 0, p if p < at::SIGN => LOW | SUB, _ => 0 }; if stop[i] { v[i].may &= !HALF; } }
    for one in [(b"locl", 1), (b"ccmp", 1), (b"nukt", 1), (b"akhn", 1), (b"rphf", REPH), (b"rkrf", 1), (b"pref", LOW), (b"blwf", SUB), (b"abvf", LOW), (b"half", HALF), (b"pstf", LOW), (b"vatu", 1), (b"cjct", 1)] {
        let was: Vec<u16> = if one.0 == b"pref" { v.iter().map(|x| x.g).collect() } else { vec![] };
        r.all(&mut v, &[one]);
        // A ra that is written before the base: Malayalam has one.
        if was.len() > v.len() { if let Some(i) = v.iter().zip(&was).position(|(x, w)| x.g != *w) { v[i].may |= AHEAD; } }
    }
    if let Some(i) = v.iter().position(|x| x.may & AHEAD != 0) {
        let x = v.remove(i);
        let to = (0..i).rev().find(|k| v[*k].pos == at::PRE_M || v[*k].is == Is::Halant).map_or(0, |k| k + 1);
        v.insert(to, x);
    }
    // The sign in front stands behind a halant that stayed open.
    let base = v.iter().position(|x| x.pos >= at::BASE).unwrap_or(v.len());
    if let Some(open) = (0..base).rev().find(|k| v[*k].is == Is::Halant && !v[*k].made) {
        let signs: Vec<Item> = v.iter().take(open).filter(|x| x.pos == at::PRE_M).cloned().collect();
        let n = signs.len();
        if n > 0 { v.drain(..n); v.splice(open + 1 - n..open + 1 - n, signs); }
    }
    if reph && v.first().is_some_and(|x| x.pos == 0 && x.made) {
        let hook = v.remove(0);
        let to = v.iter().position(|x| x.pos > script.reph).unwrap_or(v.len());
        v.insert(to, hook);
    }
    // The sign that begins a word has a form of its own in Bengali.
    if begins && v.first().is_some_and(|x| x.pos == at::PRE_M) { v[0].may |= FRONT; }
    r.all(&mut v, &[(b"init", FRONT), (b"pres", 1), (b"abvs", 1), (b"blws", 1), (b"psts", 1), (b"haln", 1), (b"calt", 1), (b"clig", 1), (b"liga", 1)]);
    v
}

/// Glyphs one after the other, with marks where the font hangs them.
fn place(s: &[Item], r: &Rules, f: &Font, out: &mut Run) {
    if s.iter().any(|x| x.g as usize >= f.count()) { out.glyphs.push(Placed { glyph: u16::MAX, x: 0.0, y: 0.0, from: ' ' }); return; }
    let u = f.units;
    let mut at: Vec<[f32; 3]> = s.iter().map(|x| [0.0, 0.0, f.glyph_width(x.g)]).collect();
    // Which one a mark hangs on, and how far from there.
    let mut hang: Vec<Option<(usize, f32, f32)>> = vec![None; s.len()];
    for n in &r.places {
        let Some((tables, flag, set)) = r.lookup(&r.pos, *n, 9) else { continue };
        for i in 0..s.len() {
            if r.past(s[i].g, flag, set) { continue; }
            for (kind, t) in &tables {
                let done = (|| -> Option<()> { match kind {
                    1 => {
                        let c = covered(&t.at(t.u(2)?)?, s[i].g)?;
                        let form = t.u(4)?;
                        let mut o = if t.u(0)? == 1 { 6 } else { 8 + c * 2 * form.count_ones() as usize };
                        for k in 0..3 { if form >> k & 1 == 1 { at[i][k] += t.i(o)? as f32 / u; o += 2; } }
                        Some(())
                    }
                    // Two letters beside each other.
                    2 => {
                        let c = covered(&t.at(t.u(2)?)?, s[i].g)?;
                        let j = (i + 1..s.len()).find(|k| !r.past(s[*k].g, flag, set))?;
                        let (one, two) = (t.u(4)?, t.u(6)?);
                        let (n, m) = (2 * one.count_ones() as usize, 2 * two.count_ones() as usize);
                        let (from, o) = if t.u(0)? == 1 {
                            let q = t.at(t.u(10 + 2 * c)?)?;
                            let k = (0..q.u(0)?).find(|k| q.u(2 + k * (2 + n + m)) == Some(s[j].g as usize))?;
                            (q, 4 + k * (2 + n + m))
                        } else { (Data(t.0), 16 + (class(&t.at(t.u(8)?)?, s[i].g) * t.u(14)? + class(&t.at(t.u(10)?)?, s[j].g)) * (n + m)) };
                        let mut o = o;
                        for (which, form) in [(i, one), (j, two)] { for k in 0..8 { if form >> k & 1 == 1 { if k < 3 { at[which][k] += from.i(o)? as f32 / u; } o += 2; } } }
                        Some(())
                    }
                    4..=6 => {
                        let m = covered(&t.at(t.u(2)?)?, s[i].g)?;
                        // Marks hang on the last letter, or on the mark before them.
                        let b = if *kind == 6 { (0..i).rev().find(|k| !r.past(s[*k].g, flag, set))? } else { (0..i).rev().find(|k| r.glyph_class(s[*k].g) != 3)? };
                        let c = covered(&t.at(t.u(4)?)?, s[b].g)?;
                        let (classes, marks, bases) = (t.u(6)?, t.at(t.u(8)?)?, t.at(t.u(10)?)?);
                        let (class, own) = (marks.u(2 + 4 * m)?, marks.at(marks.u(4 + 4 * m)?)?);
                        let to = if *kind == 5 { let l = bases.at(bases.u(2 + 2 * c)?)?; let last = l.u(0)?.checked_sub(1)?; l.at(l.u(2 + 2 * (last * classes + class)).filter(|o| *o > 0)?)? } else { bases.at(bases.u(2 + 2 * (c * classes + class)).filter(|o| *o > 0)?)? };
                        hang[i] = Some((b, (to.i(2)? as f32 - own.i(2)? as f32) / u, (to.i(4)? as f32 - own.i(4)? as f32) / u));
                        Some(())
                    }
                    _ => None,
                } })();
                if done.is_some() { break; }
            }
        }
    }
    let from = out.glyphs.len();
    let mut x = out.width;
    for i in 0..s.len() {
        let p = match hang[i] { Some((b, dx, dy)) => { let on: Placed = out.glyphs[from + b]; [on.x + dx, on.y + dy] } None => [x + at[i][0], at[i][1]] };
        out.glyphs.push(Placed { glyph: s[i].g, x: p[0], y: p[1], from: s[i].c });
        // Marks take no room, but in the scripts of India they do if they have a width.
        if matches!(s[i].c, '\u{900}'..='\u{d7f}') || r.glyph_class(s[i].g) != 3 { x += at[i][2]; }
    }
    out.width = x;
}
