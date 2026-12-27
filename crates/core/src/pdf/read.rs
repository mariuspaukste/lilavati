//! Reads PDFs of any maker, as far as comparing them needs it: every word with
//! its place, size, weight and color, and the lines, fills and pictures around
//! them. Nothing is drawn here.
//!
//! The table of contents of a file is often damaged, so it isn't used: all
//! objects are looked for from the beginning, and later ones replace earlier.
use crate::image::{inflate, unfilter};
use std::collections::HashMap;
use std::rc::Rc;
pub mod trace;
mod glyphs;
pub mod sketch;
pub mod typeface;

#[derive(Clone, Debug, PartialEq)]
enum Obj { Null, Bool(bool), Num(f64), Str(Vec<u8>), Name(String), Arr(Vec<Obj>), Dict(Rc<Dict>), Ref(u32), Stream(Rc<Dict>, usize, usize, [u32; 2]), Op(String) }
type Dict = HashMap<String, Obj>;
type M = [f64; 6];

/// A word as it stands on a page, in points from the top left. `foot` is the line that it stands on.
#[derive(Clone, Debug)]
pub struct Word { pub page: usize, pub x0: f64, pub x1: f64, pub top: f64, pub foot: f64, pub text: String, pub size: f64, pub bold: bool, pub color: Option<[u8; 3]> }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Is { Line, Fill, Picture }
/// Something that isn't text.
#[derive(Clone, Debug)]
pub struct Thing { pub page: usize, pub is: Is, pub x: f64, pub y: f64, pub w: f64, pub h: f64, pub color: Option<[u8; 3]> }
#[derive(Default, Debug)]
pub struct Read { pub pages: Vec<[f64; 2]>, pub words: Vec<Word>, pub things: Vec<Thing>, pub fonts: Vec<String>, pub maker: String, pub title: String }

struct Lex<'a> { b: &'a [u8], i: usize }
fn white(c: u8) -> bool { matches!(c, 0 | 9 | 10 | 12 | 13 | 32) }
fn ends(c: u8) -> bool { white(c) || matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%') }
fn hex(c: u8) -> Option<u8> { (c as char).to_digit(16).map(|d| d as u8) }
impl Lex<'_> {
    fn skip(&mut self) {
        while let Some(&c) = self.b.get(self.i) {
            if c == b'%' { while self.b.get(self.i).is_some_and(|c| !matches!(c, 10 | 13)) { self.i += 1; } } else if white(c) { self.i += 1 } else { break }
        }
    }
    fn word(&mut self) -> &str {
        let a = self.i;
        while self.b.get(self.i).is_some_and(|c| !ends(*c)) { self.i += 1; }
        std::str::from_utf8(&self.b[a..self.i]).unwrap_or("")
    }
    /// The next thing. In a page's instructions there are no references.
    fn next(&mut self, refs: bool, deep: u32) -> Option<Obj> {
        self.skip();
        let c = *self.b.get(self.i)?;
        if deep > 60 { return None; }
        Some(match c {
            b'/' => {
                self.i += 1;
                let a = self.i;
                while self.b.get(self.i).is_some_and(|c| !ends(*c)) { self.i += 1; }
                let raw = &self.b[a..self.i];
                let (mut s, mut k) = (vec![], 0);
                while k < raw.len() {
                    if let (b'#', Some(h), Some(l)) = (raw[k], raw.get(k + 1).and_then(|c| hex(*c)), raw.get(k + 2).and_then(|c| hex(*c))) { s.push(h << 4 | l); k += 3; } else { s.push(raw[k]); k += 1; }
                }
                Obj::Name(String::from_utf8_lossy(&s).into())
            }
            b'(' => {
                self.i += 1;
                let (mut s, mut open) = (vec![], 1);
                while let Some(&c) = self.b.get(self.i) {
                    self.i += 1;
                    match c {
                        b'(' => { open += 1; s.push(c); }
                        b')' => { open -= 1; if open == 0 { break; } s.push(c); }
                        b'\\' => {
                            let c = *self.b.get(self.i)?;
                            self.i += 1;
                            match c {
                                b'n' => s.push(10), b'r' => s.push(13), b't' => s.push(9), b'b' => s.push(8), b'f' => s.push(12),
                                b'0'..=b'7' => {
                                    let mut v = (c - b'0') as u32;
                                    for _ in 0..2 { if let Some(d @ b'0'..=b'7') = self.b.get(self.i) { v = v * 8 + (d - b'0') as u32; self.i += 1; } else { break; } }
                                    s.push(v as u8);
                                }
                                13 => if self.b.get(self.i) == Some(&10) { self.i += 1 },
                                10 => {}
                                _ => s.push(c),
                            }
                        }
                        _ => s.push(c),
                    }
                }
                Obj::Str(s)
            }
            b'<' if self.b.get(self.i + 1) == Some(&b'<') => {
                self.i += 2;
                let mut d = Dict::new();
                loop {
                    self.skip();
                    if self.b.get(self.i..self.i + 2) == Some(b">>") { self.i += 2; break; }
                    match self.next(refs, deep + 1)? { Obj::Name(k) => { let v = self.next(refs, deep + 1)?; if v == Obj::Op(">".into()) { break; } d.insert(k, v); } _ => continue }
                }
                Obj::Dict(Rc::new(d))
            }
            b'<' => {
                self.i += 1;
                let mut h = vec![];
                while let Some(&c) = self.b.get(self.i) { self.i += 1; if c == b'>' { break; } h.extend(hex(c)); }
                if h.len() % 2 == 1 { h.push(0); }
                Obj::Str(h.chunks(2).map(|p| p[0] << 4 | p[1]).collect())
            }
            b'[' => {
                self.i += 1;
                let mut a = vec![];
                loop {
                    self.skip();
                    if *self.b.get(self.i)? == b']' { self.i += 1; break; }
                    a.push(self.next(refs, deep + 1)?);
                }
                Obj::Arr(a)
            }
            b')' | b'>' | b']' | b'{' | b'}' => { self.i += 1; Obj::Op((c as char).into()) }
            _ => {
                let w = self.word().to_string();
                if c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.') {
                    let n = w.parse::<f64>().ok().filter(|n| n.is_finite()).unwrap_or_else(|| w.trim_start_matches('-').split('-').next().and_then(|s| s.parse().ok()).unwrap_or(0.0));
                    if refs && c.is_ascii_digit() && n.fract() == 0.0 {
                        let at = self.i;
                        self.skip();
                        let g = self.word().to_string();
                        self.skip();
                        if !g.is_empty() && g.bytes().all(|c| c.is_ascii_digit()) && self.b.get(self.i) == Some(&b'R') && self.b.get(self.i + 1).is_none_or(|c| ends(*c)) { self.i += 1; return Some(Obj::Ref(n as u32)); }
                        self.i = at;
                    }
                    return Some(Obj::Num(n));
                }
                match &*w { "" => { self.i += 1; Obj::Null } "true" => Obj::Bool(true), "false" => Obj::Bool(false), "null" => Obj::Null, _ => Obj::Op(w) }
            }
        })
    }
}

/// So much of one stream is unpacked at most, and of all together.
const MOST: usize = 60_000_000;
struct File<'a> { b: &'a [u8], objs: HashMap<u32, Obj>, tops: Vec<Rc<Dict>>, key: Option<crate::crypt::Opener> }
impl<'a> File<'a> {
    fn new(b: &'a [u8]) -> Result<File<'a>, String> {
        let mut f = File { b, objs: HashMap::new(), tops: vec![], key: None };
        // Where each object stands, and those that hold several, which can only be opened once it is known how.
        let (mut at_, mut many): (HashMap<u32, usize>, Vec<(Rc<Dict>, usize, usize, [u32; 2])>) = (HashMap::new(), vec![]);
        let mut i = 0;
        while let Some(at) = b[i..].windows(3).position(|w| w == b"obj" || w == b"tra").map(|p| p + i) {
            i = at + 3;
            if b[at..].starts_with(b"trailer") {
                if let Some(Obj::Dict(d)) = (Lex { b, i: at + 7 }).next(true, 0) { f.tops.push(d); }
                continue;
            }
            // "12 0 obj": two numbers before it.
            let back = |mut k: usize, what: fn(u8) -> bool| { while k > 0 && what(b[k - 1]) { k -= 1; } k };
            let g1 = back(at, white);
            let g0 = back(g1, |c| c.is_ascii_digit());
            let n1 = back(g0, white);
            let n0 = back(n1, |c| c.is_ascii_digit());
            if &b[at..i] != b"obj" || g0 == g1 || n0 == n1 || n1 == g0 || n1 - n0 > 9 { continue; }
            let n: u32 = std::str::from_utf8(&b[n0..n1]).ok().and_then(|s| s.parse().ok()).unwrap_or(0);
            let mut l = Lex { b, i };
            let id = [n, std::str::from_utf8(&b[g0..g1]).ok().and_then(|s| s.parse().ok()).unwrap_or(0)];
            let Some(mut o) = l.next(true, 0) else { continue };
            i = l.i;
            l.skip();
            if let (Obj::Dict(d), true) = (&o, b[l.i..].starts_with(b"stream")) {
                let mut a = l.i + 6;
                if b.get(a) == Some(&13) { a += 1; }
                if b.get(a) == Some(&10) { a += 1; }
                let good = |z: usize| z <= b.len() && z >= a && { let mut k = z; while k < b.len() && white(b[k]) { k += 1; } b[k..].starts_with(b"endstream") };
                let len = match d.get("Length") { Some(Obj::Num(n)) => Some(*n as usize), Some(Obj::Ref(r)) => match f.objs.get(r) { Some(Obj::Num(n)) => Some(*n as usize), _ => None }, _ => None };
                let z = len.map(|n| a.saturating_add(n)).filter(|z| good(*z)).unwrap_or_else(|| b[a..].windows(9).position(|w| w == b"endstream").map_or(b.len(), |p| a + p));
                let d = d.clone();
                i = z;
                match d.get("Type") {
                    Some(Obj::Name(t)) if t == "ObjStm" => { many.push((d, a, z, id)); continue; }
                    Some(Obj::Name(t)) if t == "XRef" => f.tops.push(d.clone()),
                    _ => {}
                }
                o = Obj::Stream(d, a, z, id);
            }
            f.objs.insert(n, o);
            at_.insert(n, at);
        }
        if let Some(e) = f.tops.iter().rev().find_map(|t| t.get("Encrypt")).cloned() { f.key = Some(f.unlock(&e).ok_or("this PDF asks for a password, so it can't be read. Save it without one first")?); }
        for (d, a, z, id) in many { f.many(&d, a, z, id, &mut at_); }
        Ok(f)
    }
    /// How to open a file that is shut but asks for no password.
    fn unlock(&self, e: &Obj) -> Option<crate::crypt::Opener> {
        use crate::crypt::How;
        let d = self.dict(Some(e));
        let (v, r) = (self.num(d.get("V")).unwrap_or(0.0) as u32, self.num(d.get("R"))? as u32);
        let s = |k: &str| if let Obj::Str(s) = self.get(d.get(k)) { s } else { vec![] };
        let cf = self.dict(self.dict(d.get("CF")).get(&self.name(d.get("StmF"))));
        let how = if v < 4 { How::Rc4 } else { match &*self.name(cf.get("CFM")) { "AESV2" => How::Aes, "AESV3" => How::Aes256, "V2" => How::Rc4, _ => How::Plain } };
        let id = self.tops.iter().rev().find_map(|t| if let Some(Obj::Str(s)) = self.list(t.get("ID")).first() { Some(s.clone()) } else { None }).unwrap_or_default();
        let bits = self.num(d.get("Length")).unwrap_or(if v >= 4 { 128.0 } else { 40.0 }) as usize;
        crate::crypt::Opener::new(how, r, if v >= 4 { 16 } else { bits / 8 }, &s("O"), &s("U"), &s("UE"), self.num(d.get("P"))? as i64 as i32, &id, self.get(d.get("EncryptMetadata")) != Obj::Bool(false))
    }
    fn raw(&self, a: usize, z: usize, id: [u32; 2]) -> std::borrow::Cow<'a, [u8]> { match &self.key { Some(k) => k.open(&self.b[a..z], id[0], id[1]).into(), None => self.b[a..z].into() } }
    /// Objects that are packed together.
    fn many(&mut self, d: &Rc<Dict>, a: usize, z: usize, id: [u32; 2], at_: &mut HashMap<u32, usize>) {
        let Some(s) = self.unpack(d, &self.raw(a, z, id)) else { return };
        let of = |k: &str| match self.get(d.get(k)) { Obj::Num(n) => n as usize, _ => 0 };
        let (n, first) = (of("N").min(100_000), of("First"));
        let mut l = Lex { b: &s, i: 0 };
        let mut list = vec![];
        for _ in 0..n { if let (Some(Obj::Num(id)), Some(Obj::Num(at))) = (l.next(false, 0), l.next(false, 0)) { list.push((id as u32, first + at as usize)); } }
        for (id, at) in list { if at < s.len() && at_.get(&id).is_none_or(|p| *p < a) { at_.insert(id, a); if let Some(o) = (Lex { b: &s, i: at }).next(true, 0) { self.objs.insert(id, o); } } }
    }
    /// What is meant, wherever it stands.
    fn get(&self, o: Option<&Obj>) -> Obj {
        let mut o = o.cloned().unwrap_or(Obj::Null);
        for _ in 0..20 { let Obj::Ref(r) = o else { break }; o = self.objs.get(&r).cloned().unwrap_or(Obj::Null); }
        o
    }
    fn dict(&self, o: Option<&Obj>) -> Rc<Dict> { match self.get(o) { Obj::Dict(d) | Obj::Stream(d, ..) => d, _ => Rc::default() } }
    fn num(&self, o: Option<&Obj>) -> Option<f64> { if let Obj::Num(n) = self.get(o) { Some(n) } else { None } }
    fn name(&self, o: Option<&Obj>) -> String { if let Obj::Name(n) = self.get(o) { n } else { String::new() } }
    fn list(&self, o: Option<&Obj>) -> Vec<Obj> { if let Obj::Arr(a) = self.get(o) { a } else { vec![] } }
    fn nums(&self, o: Option<&Obj>) -> Vec<f64> { self.list(o).iter().filter_map(|o| self.num(Some(o))).collect() }
    fn bytes(&self, o: Option<&Obj>) -> Option<Vec<u8>> { if let Obj::Stream(d, a, z, id) = self.get(o) { self.unpack(&d, &self.raw(a, z, id)) } else { None } }
    fn unpack(&self, d: &Dict, raw: &[u8]) -> Option<Vec<u8>> {
        let some = |k: &str, short: &str| { let o = self.get(d.get(k).or_else(|| d.get(short))); if let Obj::Arr(a) = o { a } else if o == Obj::Null { vec![] } else { vec![o] } };
        let (how, parms) = (some("Filter", "F"), some("DecodeParms", "DP"));
        let mut s = raw.to_vec();
        for (i, f) in how.iter().enumerate() {
            let p = self.dict(parms.get(i));
            let of = |k: &str, or: usize| self.num(p.get(k)).map_or(or, |n| n.max(0.0) as usize);
            s = match &*self.name(Some(f)) {
                "FlateDecode" | "Fl" => foretold(inflate(s.get(2..)?, MOST)?, of("Predictor", 1), of("Colors", 1) * of("BitsPerComponent", 8), of("Columns", 1))?,
                "LZWDecode" | "LZW" => foretold(lzw(&s, of("EarlyChange", 1)), of("Predictor", 1), of("Colors", 1) * of("BitsPerComponent", 8), of("Columns", 1))?,
                "ASCIIHexDecode" | "AHx" => { let h: Vec<u8> = s.iter().take_while(|c| **c != b'>').filter_map(|c| hex(*c)).collect(); h.chunks(2).map(|p| p[0] << 4 | p.get(1).unwrap_or(&0)).collect() }
                "ASCII85Decode" | "A85" => base85(&s),
                "RunLengthDecode" | "RL" => runs(&s),
                _ => return None,
            };
        }
        Some(s)
    }
}
fn foretold(mut s: Vec<u8>, how: usize, bits: usize, columns: usize) -> Option<Vec<u8>> {
    if how < 10 { return Some(s); }
    let stride = (bits.checked_mul(columns)?).div_ceil(8);
    unfilter(&mut s, stride, bits.div_ceil(8).max(1));
    Some(s.chunks(stride + 1).flat_map(|r| r.get(1..).unwrap_or(&[]).to_vec()).collect())
}
fn lzw(s: &[u8], early: usize) -> Vec<u8> {
    let (mut out, mut words, mut bits, mut last): (Vec<u8>, Vec<Vec<u8>>, usize, Option<Vec<u8>>) = (vec![], vec![], 9, None);
    let (mut acc, mut n) = (0u32, 0);
    for b in s {
        acc = acc << 8 | *b as u32;
        n += 8;
        if n < bits { continue; }
        n -= bits;
        let c = (acc >> n) as usize & ((1 << bits) - 1);
        acc &= (1 << n) - 1;
        if c == 256 { words.clear(); bits = 9; last = None; continue; }
        if c == 257 || out.len() > MOST { break; }
        let w = if c < 256 { vec![c as u8] } else if let Some(w) = words.get(c - 258) { w.clone() } else if let Some(l) = &last { let mut w = l.clone(); w.push(l[0]); w } else { break };
        out.extend(&w);
        if let Some(mut l) = last.take() { if words.len() < 4096 - 258 { l.push(w[0]); words.push(l); } }
        last = Some(w);
        bits = match words.len() + 258 + early { 0..=511 => 9, 512..=1023 => 10, 1024..=2047 => 11, _ => 12 };
    }
    out
}
fn base85(s: &[u8]) -> Vec<u8> {
    let (mut out, mut five) = (vec![], vec![]);
    for c in s {
        match c { b'~' => break, b'z' if five.is_empty() => out.extend([0; 4]), b'!'..=b'u' => five.push(c - b'!'), _ => {} }
        if five.len() == 5 { out.extend(five.iter().fold(0u32, |a, d| a.wrapping_mul(85).wrapping_add(*d as u32)).to_be_bytes()); five.clear(); }
    }
    if five.len() > 1 { let n = five.len() - 1; five.resize(5, 84); out.extend(&five.iter().fold(0u32, |a, d| a.wrapping_mul(85).wrapping_add(*d as u32)).to_be_bytes()[..n]); }
    out
}
fn runs(s: &[u8]) -> Vec<u8> {
    let (mut out, mut i) = (vec![], 0);
    while let Some(&n) = s.get(i) {
        match n { 128 => break, 0..=127 => { out.extend(s.get(i + 1..(i + 2 + n as usize).min(s.len())).unwrap_or(&[])); i += n as usize + 2; } _ => { out.extend((0..257 - n as usize).filter_map(|_| s.get(i + 1))); i += 2; } }
    }
    out
}

fn mul(a: M, b: M) -> M { [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3], a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5]] }
fn on(m: M, x: f64, y: f64) -> (f64, f64) { (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]) }
const ONE: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

const MAC: &str = "ÄÅÇÉÑÖÜáàâäãåçéèêëíìîïñóòôöõúùûü†°¢£§•¶ß®©™´¨≠ÆØ∞±≤≥¥µ∂∑∏π∫ªºΩæø¿¡¬√ƒ≈∆«»…\u{a0}ÀÃÕŒœ–—“”‘’÷◊ÿŸ⁄€‹›ﬁﬂ‡·‚„‰ÂÊÁËÈÍÎÏÌÓÔ\u{f8ff}ÒÚÛÙıˆ˜¯˘˙˚¸˝˛ˇ";
const WIN: &str = "€•‚ƒ„…†‡ˆ‰Š‹Œ•Ž••‘’“”•–—˜™š›œ•žŸ";
const STANDARD: &str = "¡¢£⁄¥ƒ§¤'“«‹›ﬁﬂ\u{fffd}–†‡·\u{fffd}¶•‚„”»…‰\u{fffd}¿\u{fffd}`´ˆ˜¯˘˙¨\u{fffd}˚¸\u{fffd}˝˛ˇ—\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}Æ\u{fffd}ª\u{fffd}\u{fffd}\u{fffd}\u{fffd}ŁØŒº\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}æ\u{fffd}\u{fffd}\u{fffd}ı\u{fffd}\u{fffd}łøœß";
fn named(n: &str) -> Option<char> {
    thread_local!(static ALL: HashMap<&'static str, char> = include_str!("names.txt").lines().skip(1).filter_map(|l| { let (n, u) = l.split_once(' ')?; Some((n, char::from_u32(u32::from_str_radix(u, 16).ok()?)?)) }).collect());
    let n = n.split('.').next().filter(|n| !n.is_empty())?;
    let mut c = n.chars();
    if let (Some(c), None) = (c.next(), c.next()) { return Some(c); }
    ALL.with(|a| a.get(n).copied()).or_else(|| n.strip_prefix("uni").or_else(|| n.strip_prefix('u')).and_then(|h| char::from_u32(u32::from_str_radix(h.get(..4.max(h.len().min(6)))?, 16).ok()?)))
}
/// How the bytes of a text become letters and how wide they are.
struct Font { wide: bool, says: HashMap<u32, String>, letters: Vec<char>, widths: HashMap<u32, f64>, other: f64, own: Option<&'static crate::font::Font>, bold: bool, scale: f64 }
impl Font {
    fn new(f: &File, d: &Dict) -> (Font, String) {
        let kind = f.name(d.get("Subtype"));
        let full = f.name(d.get("BaseFont"));
        let name = match full.split_once('+') { Some((p, n)) if p.len() == 6 => n.to_string(), _ => full };
        let low = name.to_lowercase();
        let has = |all: &[&str]| all.iter().any(|w| low.contains(w));
        let bold = has(&["bold", "black", "heavy", "semi", "demi"]);
        let mut o = Font { wide: kind == "Type0", says: HashMap::new(), letters: vec![], widths: HashMap::new(), other: 0.0, own: None, bold, scale: 0.001 };
        if let Some(m) = f.bytes(d.get("ToUnicode")) { o.meanings(&m); }
        if o.wide {
            let kid = f.dict(f.list(d.get("DescendantFonts")).first());
            o.other = f.num(kid.get("DW")).unwrap_or(1000.0);
            let w = f.list(kid.get("W"));
            let mut i = 0;
            while i + 1 < w.len() {
                let a = f.num(w.get(i)).unwrap_or(0.0) as u32;
                if let Obj::Arr(l) = f.get(w.get(i + 1)) { for (k, x) in l.iter().enumerate() { o.widths.insert(a + k as u32, f.num(Some(x)).unwrap_or(0.0)); } i += 2; }
                else { let z = f.num(w.get(i + 1)).unwrap_or(0.0) as u32; let x = f.num(w.get(i + 2)).unwrap_or(0.0); for c in a..=z.min(a.saturating_add(65535)) { o.widths.insert(c, x); } i += 3; }
            }
            return (o, name);
        }
        let first = f.num(d.get("FirstChar")).unwrap_or(0.0) as u32;
        for (k, w) in f.list(d.get("Widths")).iter().enumerate() { o.widths.insert(first + k as u32, f.num(Some(w)).unwrap_or(0.0)); }
        o.other = f.num(f.dict(d.get("FontDescriptor")).get("MissingWidth")).unwrap_or(0.0);
        if kind == "Type3" { o.scale = f.nums(d.get("FontMatrix")).first().map_or(0.001, |v| v.abs()); }
        if o.widths.is_empty() { o.own = Some(crate::font::of_file(if has(&["courier", "mono"]) { 4 } else if has(&["times", "serif", "roman"]) { 2 } else { 0 } + bold as usize)); }
        let e = f.get(d.get("Encoding"));
        let (base, diff) = match &e { Obj::Name(n) => (n.clone(), vec![]), Obj::Dict(d) => (f.name(d.get("BaseEncoding")), f.list(d.get("Differences"))), _ => (String::new(), vec![]) };
        o.letters = (0..256u32).map(|c| match (c, &*base) {
            (0..=0x7F, _) => c as u8 as char,
            (_, "MacRomanEncoding") => MAC.chars().nth(c as usize - 128).unwrap_or('\u{fffd}'),
            (0x80..=0x9F, "WinAnsiEncoding") => WIN.chars().nth(c as usize - 128).unwrap_or('•'),
            (_, "WinAnsiEncoding") => c as u8 as char,
            (_, "") if kind == "TrueType" => if c < 0xA0 { WIN.chars().nth(c as usize - 128).unwrap_or('•') } else { c as u8 as char },
            _ => (c as usize).checked_sub(0xA1).and_then(|i| STANDARD.chars().nth(i)).unwrap_or('\u{fffd}'),
        }).collect();
        let mut at = 0;
        for x in diff { match f.get(Some(&x)) { Obj::Num(n) => at = n as usize, Obj::Name(n) => { if let Some(l) = o.letters.get_mut(at) { *l = named(&n).unwrap_or('\u{fffd}'); } at += 1; } _ => {} } }
        (o, name)
    }
    /// The table that says what the numbers of letters mean.
    fn meanings(&mut self, m: &[u8]) {
        let mut l = Lex { b: m, i: 0 };
        let mut stack: Vec<Obj> = vec![];
        let n = |b: &[u8]| b.iter().fold(0u32, |a, b| a << 8 | *b as u32);
        let s = |b: &[u8]| String::from_utf16_lossy(&b.chunks(2).map(|c| if c.len() == 2 { (c[0] as u16) << 8 | c[1] as u16 } else { c[0] as u16 }).collect::<Vec<_>>());
        while let Some(o) = l.next(false, 0) {
            let Obj::Op(op) = &o else { stack.push(o); continue };
            match &**op {
                "endbfchar" => for p in stack.chunks(2) { if let [Obj::Str(a), Obj::Str(b)] = p { self.says.insert(n(a), s(b)); } },
                "endbfrange" => for p in stack.chunks(3) {
                    let [Obj::Str(a), Obj::Str(z), to] = p else { continue };
                    let (a, z) = (n(a), n(z));
                    for (i, c) in (a..=z.min(a.saturating_add(65535))).enumerate() {
                        match to {
                            Obj::Arr(l) => if let Some(Obj::Str(b)) = l.get(i) { self.says.insert(c, s(b)); },
                            Obj::Str(b) => { let mut u: Vec<u16> = b.chunks(2).map(|c| if c.len() == 2 { (c[0] as u16) << 8 | c[1] as u16 } else { c[0] as u16 }).collect(); if let Some(l) = u.last_mut() { *l = l.wrapping_add(i as u16); } self.says.insert(c, String::from_utf16_lossy(&u)); }
                            _ => {}
                        }
                    }
                },
                _ => {}
            }
            stack.clear();
        }
    }
    fn says(&self, c: u32) -> String { self.says.get(&c).cloned().unwrap_or_else(|| if self.wide { '\u{fffd}' } else { self.letters.get(c as usize).copied().unwrap_or('\u{fffd}') }.to_string()) }
    fn width(&self, c: u32) -> f64 { if let Some(f) = self.own { return f.advance(self.letters.get(c as usize).copied().unwrap_or(' ')) as f64; } self.widths.get(&c).copied().unwrap_or(self.other) * self.scale }
}

#[derive(Clone)]
struct State { m: M, fill: Option<[u8; 3]>, line: Option<[u8; 3]>, spaces: [usize; 2], thick: f64, font: Option<Rc<Font>>, size: f64, gap: f64, word: f64, wide: f64, lead: f64, up: f64, how: i32 }
struct Letter { x0: f64, x1: f64, foot: f64, size: f64, text: String, bold: bool, color: Option<[u8; 3]> }

fn color(v: &[f64], n: usize) -> Option<[u8; 3]> {
    let b = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    match (v.len(), n) { (1, 0 | 1) => Some([b(v[0]); 3]), (3, 0 | 3) => Some([b(v[0]), b(v[1]), b(v[2])]), (4, 0 | 4) => Some([0, 1, 2].map(|i| b((1.0 - v[i]) * (1.0 - v[3])))), _ => None }
}

struct Page<'f, 'a> { f: &'f File<'a>, fonts: &'f mut HashMap<usize, Rc<Font>>, names: &'f mut Vec<String>, letters: Vec<Letter>, things: Vec<(Is, [f64; 4], Option<[u8; 3]>)>, n: usize, said: Option<(String, usize)>, steps: usize }
impl Page<'_, '_> {
    /// How many numbers a color of this kind has: 0 unknown. 9 is one that can't be told.
    fn space(&self, o: &Obj, res: &Dict) -> usize {
        let o = match o { Obj::Name(n) if !matches!(&**n, "DeviceGray" | "DeviceRGB" | "DeviceCMYK" | "G" | "RGB" | "CMYK" | "Pattern") => self.f.get(self.f.dict(res.get("ColorSpace")).get(n)), o => self.f.get(Some(o)) };
        match o {
            Obj::Name(n) => match &*n { "DeviceGray" | "G" | "CalGray" => 1, "DeviceRGB" | "RGB" | "CalRGB" => 3, "DeviceCMYK" | "CMYK" => 4, _ => 9 },
            Obj::Arr(a) => match &*self.f.name(a.first()) { "ICCBased" => self.f.num(self.f.dict(a.get(1)).get("N")).unwrap_or(0.0) as usize, "CalRGB" => 3, "CalGray" => 1, _ => 9 },
            _ => 0,
        }
    }
    fn run(&mut self, code: &[u8], res: &Rc<Dict>, start: State, deep: u32) {
        let (mut s, mut saved, mut tm, mut lm) = (start, vec![], ONE, ONE);
        let mut l = Lex { b: code, i: 0 };
        let mut a: Vec<Obj> = vec![];
        let mut marks: Vec<bool> = vec![];
        // The path as boxes, one for each part, with whether it is a plain one.
        let (mut path, mut part): (Vec<[f64; 4]>, Vec<(f64, f64)>) = (vec![], vec![]);
        fn close(part: &mut Vec<(f64, f64)>, path: &mut Vec<[f64; 4]>) {
            if part.len() > 1 { let f = |g: fn(f64, f64) -> f64, y: bool| part.iter().map(|p| if y { p.1 } else { p.0 }).reduce(g).unwrap_or(0.0); path.push([f(f64::min, false), f(f64::min, true), f(f64::max, false), f(f64::max, true)]); }
            part.clear();
        }
        while let Some(o) = l.next(false, 0) {
            let Obj::Op(op) = &o else { a.push(o); if a.len() > 2000 { a.clear(); } continue };
            self.steps += 1;
            if self.steps > 3_000_000 { return; }
            let v: Vec<f64> = a.iter().filter_map(|o| if let Obj::Num(n) = o { Some(*n) } else { None }).collect();
            let n = |i: usize| v.get(i).copied().unwrap_or(0.0);
            match &**op {
                "q" => if saved.len() < 500 { saved.push(s.clone()) },
                "Q" => if let Some(o) = saved.pop() { s = o },
                "cm" if v.len() == 6 => s.m = mul([v[0], v[1], v[2], v[3], v[4], v[5]], s.m),
                "w" => s.thick = n(0),
                "g" | "rg" | "k" => { s.fill = color(&v, 0); s.spaces[0] = v.len(); }
                "G" | "RG" | "K" => { s.line = color(&v, 0); s.spaces[1] = v.len(); }
                "cs" | "CS" => { let i = (op == "CS") as usize; s.spaces[i] = a.first().map_or(0, |o| self.space(o, res)); let c = if s.spaces[i] == 9 { None } else { Some([0; 3]) }; if i == 0 { s.fill = c } else { s.line = c } }
                "sc" | "scn" => s.fill = color(&v, s.spaces[0]),
                "SC" | "SCN" => s.line = color(&v, s.spaces[1]),
                "BT" => { tm = ONE; lm = ONE; }
                "Tf" => { s.size = v.last().copied().unwrap_or(0.0); if let Some(Obj::Name(n)) = a.first() { s.font = self.font(res, n); } }
                "Tc" => s.gap = n(0), "Tw" => s.word = n(0), "Tz" => s.wide = n(0) / 100.0, "TL" => s.lead = n(0), "Ts" => s.up = n(0), "Tr" => s.how = n(0) as i32,
                "Td" | "TD" => { if op == "TD" { s.lead = -n(1); } lm = mul([1.0, 0.0, 0.0, 1.0, n(0), n(1)], lm); tm = lm; }
                "Tm" if v.len() == 6 => { lm = [v[0], v[1], v[2], v[3], v[4], v[5]]; tm = lm; }
                "T*" => { lm = mul([1.0, 0.0, 0.0, 1.0, 0.0, -s.lead], lm); tm = lm; }
                "Tj" | "'" | "\"" => {
                    if op == "\"" { s.word = n(0); s.gap = n(1); }
                    if op != "Tj" { lm = mul([1.0, 0.0, 0.0, 1.0, 0.0, -s.lead], lm); tm = lm; }
                    if let Some(Obj::Str(b)) = a.last() { self.text(b, &s, &mut tm); }
                }
                "TJ" => if let Some(Obj::Arr(l)) = a.first() { for o in l { match o { Obj::Str(b) => self.text(b, &s, &mut tm), Obj::Num(n) => tm = mul([1.0, 0.0, 0.0, 1.0, -n / 1000.0 * s.size * s.wide, 0.0], tm), _ => {} } } },
                "BDC" | "BMC" => {
                    let d = match a.get(1) { Some(Obj::Dict(d)) => d.clone(), Some(Obj::Name(n)) => self.f.dict(self.f.dict(res.get("Properties")).get(n)), _ => Rc::default() };
                    let t = if let Obj::Str(t) = self.f.get(d.get("ActualText")) { Some(words_of(&t)) } else { None };
                    let first = t.is_some() && self.said.is_none();
                    if first { self.said = t.map(|t| (t, self.letters.len())); }
                    marks.push(first);
                }
                "EMC" => if marks.pop() == Some(true) { if let Some((t, from)) = self.said.take() { self.meant(t, from); } },
                "re" if v.len() >= 4 => { close(&mut part, &mut path); part.extend([(v[0], v[1]), (v[0] + v[2], v[1]), (v[0], v[1] + v[3]), (v[0] + v[2], v[1] + v[3])].map(|p| on(s.m, p.0, p.1))); close(&mut part, &mut path); }
                "m" => { close(&mut part, &mut path); part.push(on(s.m, n(0), n(1))); }
                "l" | "c" | "v" | "y" => part.extend(v.chunks_exact(2).map(|p| on(s.m, p[0], p[1]))),
                "n" => { part.clear(); path.clear(); }
                "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "S" | "s" => {
                    close(&mut part, &mut path);
                    let half = s.thick * (s.m[0] * s.m[3] - s.m[1] * s.m[2]).abs().sqrt() / 2.0;
                    let fills = !op.eq_ignore_ascii_case("s");
                    for b in path.drain(..) {
                        if self.things.len() > 20_000 { break; }
                        if fills { self.things.push((Is::Fill, b, s.fill)); }
                        if !op.eq_ignore_ascii_case("f") && op != "f*" {
                            let thin = b[2] - b[0] < 0.1 || b[3] - b[1] < 0.1;
                            if thin { self.things.push((Is::Line, [b[0] - if b[2] - b[0] < 0.1 { half } else { 0.0 }, b[1] - if b[3] - b[1] < 0.1 { half } else { 0.0 }, b[2] + if b[2] - b[0] < 0.1 { half } else { 0.0 }, b[3] + if b[3] - b[1] < 0.1 { half } else { 0.0 }], s.line)); }
                            // A frame is four lines, however it was drawn.
                            else { for e in [[b[0], b[1] - half, b[2], b[1] + half], [b[0], b[3] - half, b[2], b[3] + half], [b[0] - half, b[1], b[0] + half, b[3]], [b[2] - half, b[1], b[2] + half, b[3]]] { self.things.push((Is::Line, e, s.line)); } }
                        }
                    }
                }
                "Do" => if let Some(Obj::Name(n)) = a.first() {
                    let o = self.f.dict(res.get("XObject")).get(n).cloned();
                    let d = self.f.dict(o.as_ref());
                    match &*self.f.name(d.get("Subtype")) {
                        "Form" if deep < 12 => if let Some(b) = self.f.bytes(o.as_ref()) {
                            let m = self.f.nums(d.get("Matrix"));
                            let mut inner = s.clone();
                            if m.len() == 6 { inner.m = mul([m[0], m[1], m[2], m[3], m[4], m[5]], s.m); }
                            let r = if d.contains_key("Resources") { self.f.dict(d.get("Resources")) } else { res.clone() };
                            self.run(&b, &r, inner, deep + 1);
                        },
                        "Image" => self.picture(s.m),
                        _ => {}
                    }
                },
                "BI" => {
                    // A picture in the middle of the instructions: go on behind it.
                    let from = l.i;
                    if let Some(p) = code[from..].windows(4).position(|w| white(w[0]) && &w[1..3] == b"EI" && ends(w[3])) { l.i = from + p + 3; }
                    self.picture(s.m);
                }
                _ => {}
            }
            a.clear();
        }
    }
    fn picture(&mut self, m: M) {
        let p = [on(m, 0.0, 0.0), on(m, 1.0, 1.0), on(m, 0.0, 1.0), on(m, 1.0, 0.0)];
        let f = |g: fn(f64, f64) -> f64, y: bool| p.iter().map(|p| if y { p.1 } else { p.0 }).reduce(g).unwrap_or(0.0);
        self.things.push((Is::Picture, [f(f64::min, false), f(f64::min, true), f(f64::max, false), f(f64::max, true)], None));
    }
    fn font(&mut self, res: &Dict, n: &str) -> Option<Rc<Font>> {
        let d = self.f.dict(self.f.dict(res.get("Font")).get(n));
        if d.is_empty() { return None; }
        let key = Rc::as_ptr(&d) as *const u8 as usize;
        if let Some(f) = self.fonts.get(&key) { return Some(f.clone()); }
        let (f, name) = Font::new(self.f, &d);
        if !name.is_empty() && !self.names.contains(&name) { self.names.push(name); }
        let f = Rc::new(f);
        self.fonts.insert(key, f.clone());
        Some(f)
    }
    fn text(&mut self, b: &[u8], s: &State, tm: &mut M) {
        let Some(f) = &s.font else { return };
        for c in b.chunks(if f.wide { 2 } else { 1 }) {
            if self.letters.len() > 400_000 { return; }
            let code = c.iter().fold(0u32, |a, b| a << 8 | *b as u32);
            let m = mul(*tm, s.m);
            let w = f.width(code) * s.size;
            let on_x = (w + s.gap + if c == [32] { s.word } else { 0.0 }) * s.wide;
            let (a, z) = (on(m, 0.0, 0.0), on(m, w * s.wide, 0.0));
            // Letters that stand on their side are measured along the way that they go.
            let flat = m[1].abs() <= m[0].abs();
            self.letters.push(Letter { x0: if flat { a.0 } else { a.1 }, x1: if flat { z.0 } else { z.1 }, foot: if flat { a.1 } else { -a.0 - 1e5 }, size: s.size.abs() * m[2].hypot(m[3]), text: f.says(code), bold: f.bold || s.how == 2, color: if s.how == 1 { s.line } else { s.fill } });
            *tm = mul([1.0, 0.0, 0.0, 1.0, on_x, 0.0], *tm);
        }
    }
    /// The words that a run of shapes stands for, such as one in Hindi, one after the other.
    fn meant(&mut self, t: String, from: usize) {
        if from >= self.letters.len() { return; }
        let own: Vec<Letter> = self.letters.drain(from..).collect();
        let mut groups: Vec<Vec<Letter>> = vec![vec![]];
        for l in own { if l.text.trim().is_empty() { if groups.last().is_some_and(|g| !g.is_empty()) { groups.push(vec![]); } } else if let Some(g) = groups.last_mut() { g.push(l); } }
        groups.retain(|g| !g.is_empty());
        let words: Vec<&str> = t.split_whitespace().collect();
        if words.len() != groups.len() { groups = vec![groups.into_iter().flatten().collect()]; }
        let one = groups.len() != words.len();
        for (i, g) in groups.into_iter().enumerate() {
            let (Some(a), Some(z)) = (g.iter().map(|l| l.x0).reduce(f64::min), g.iter().map(|l| l.x1).reduce(f64::max)) else { continue };
            let Some(l) = g.into_iter().next() else { continue };
            let (foot, size) = (l.foot, l.size);
            self.letters.push(Letter { x0: a, x1: z, text: if one { words.join("") } else { words[i].into() }, ..l });
            self.letters.push(Letter { x0: z, x1: z, foot, size, text: " ".into(), bold: false, color: None });
        }
    }
}
/// A text as PDFs write it outside of pages.
fn words_of(b: &[u8]) -> String {
    if let Some(b) = b.strip_prefix(&[0xFE, 0xFF]) { return String::from_utf16_lossy(&b.chunks_exact(2).map(|c| (c[0] as u16) << 8 | c[1] as u16).collect::<Vec<_>>()); }
    if let Some(b) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) { return String::from_utf8_lossy(b).into(); }
    b.iter().map(|c| *c as char).collect()
}
/// Letters that look alike count as the same.
fn plain(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() { match c { '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' | '\u{2066}'..='\u{2069}' | '\0' => {} 'ﬀ' => o += "ff", 'ﬁ' => o += "fi", 'ﬂ' => o += "fl", 'ﬃ' => o += "ffi", 'ﬄ' => o += "ffl", '\u{f0b7}' => o.push('•'), '\u{2010}' | '\u{2011}' => o.push('-'), '\u{a0}' | '\u{202f}' | '\u{2009}' => o.push(' '), 'µ' => o.push('μ'), _ => o.push(c) } }
    o
}

/// Lines and fills that touch and go on are one. Makers cut them differently.
fn joined(mut all: Vec<Thing>) -> Vec<Thing> {
    for way in 0..2 {
        let key = |t: &Thing| if way == 0 { ((t.y * 4.0).round() as i64, (t.h * 4.0).round() as i64, t.x) } else { ((t.x * 4.0).round() as i64, (t.w * 4.0).round() as i64, t.y) };
        all.sort_by(|a, b| { let (x, y) = (key(a), key(b)); (a.is as u8, a.color, x.0, x.1).cmp(&(b.is as u8, b.color, y.0, y.1)).then(x.2.total_cmp(&y.2)) });
        let mut out: Vec<Thing> = vec![];
        for t in all {
            if let Some(l) = out.last_mut() {
                let (a, b) = (key(l), key(&t));
                if l.is == t.is && l.is != Is::Picture && l.color == t.color && a.0 == b.0 && a.1 == b.1 {
                    if way == 0 && t.x <= l.x + l.w + 1.5 { l.w = l.w.max(t.x + t.w - l.x); continue; }
                    if way == 1 && t.y <= l.y + l.h + 1.5 { l.h = l.h.max(t.y + t.h - l.y); continue; }
                }
            }
            out.push(t);
        }
        all = out;
    }
    all
}

/// Each page: its instructions, what they need, how it is turned, and its size.
fn sheets(f: &File, each: &mut dyn FnMut(&[u8], Rc<Dict>, M, [f64; 2])) -> Result<(), String> {
    let root = f.tops.iter().rev().find_map(|t| { let d = f.dict(t.get("Root")); d.contains_key("Pages").then_some(d) }).or_else(|| f.objs.values().find_map(|o| if let Obj::Dict(d) = o { (f.name(d.get("Type")) == "Catalog").then(|| d.clone()) } else { None })).ok_or("no pages can be found in this PDF")?;
    let mut n = 0;
    // The tree of pages. What a branch says holds for all its pages.
    let mut todo = vec![(root.get("Pages").cloned().unwrap_or(Obj::Null), Dict::new(), 0)];
    while let Some((o, mut had, deep)) = todo.pop() {
        let d = f.dict(Some(&o));
        for k in ["Resources", "MediaBox", "CropBox", "Rotate"] { if let Some(v) = d.get(k) { had.insert(k.into(), v.clone()); } }
        if d.contains_key("Kids") { if deep < 50 { for k in f.list(d.get("Kids")).into_iter().rev() { todo.push((k, had.clone(), deep + 1)); } } continue; }
        if d.is_empty() || n >= 5000 { continue; }
        let mut b = f.nums(had.get("CropBox"));
        if b.len() != 4 { b = f.nums(had.get("MediaBox")); }
        if b.len() != 4 { b = vec![0.0, 0.0, 612.0, 792.0]; }
        let (x0, y0, x1, y1) = (b[0].min(b[2]), b[1].min(b[3]), b[0].max(b[2]), b[1].max(b[3]));
        let (w, h) = (x1 - x0, y1 - y0);
        // From the top left, with the page turned as it is shown.
        let (m, size) = match (f.num(had.get("Rotate")).unwrap_or(0.0) as i64).rem_euclid(360) {
            90 => ([0.0, 1.0, 1.0, 0.0, -y0, -x0], [h, w]),
            180 => ([-1.0, 0.0, 0.0, 1.0, x1, -y0], [w, h]),
            270 => ([0.0, -1.0, -1.0, 0.0, y1, x1], [h, w]),
            _ => ([1.0, 0.0, 0.0, -1.0, -x0, y1], [w, h]),
        };
        n += 1;
        let c = f.get(d.get("Contents"));
        let mut code = vec![];
        for s in if let Obj::Arr(a) = c { a } else { vec![c] } { if let Some(b) = f.bytes(Some(&s)) { code.extend(b); code.push(b'\n'); } }
        each(&code, f.dict(had.get("Resources")), m, size);
    }
    if n == 0 { return Err("no pages can be found in this PDF".into()); }
    Ok(())
}

/// Everything that a PDF says and shows.
pub fn read(b: &[u8]) -> Result<Read, String> {
    if !b[..b.len().min(1024)].windows(4).any(|w| w == b"%PDF") { return Err("this is no PDF".into()); }
    let f = File::new(b)?;
    let mut out = Read::default();
    let root = f.tops.iter().rev().find_map(|t| { let d = f.dict(t.get("Root")); d.contains_key("Pages").then_some(d) }).or_else(|| f.objs.values().find_map(|o| if let Obj::Dict(d) = o { (f.name(d.get("Type")) == "Catalog").then(|| d.clone()) } else { None })).ok_or("no pages can be found in this PDF")?;
    // Its words about itself are shut in another way.
    if let (None, Some(i)) = (&f.key, f.tops.iter().rev().map(|t| f.dict(t.get("Info"))).find(|d| !d.is_empty())) {
        let of = |k: &str| if let Obj::Str(s) = f.get(i.get(k)) { words_of(&s).trim().to_string() } else { String::new() };
        (out.title, out.maker) = (of("Title"), of("Producer"));
    }
    // The tree of pages. What a branch says holds for all its pages.
    let mut todo = vec![(root.get("Pages").cloned().unwrap_or(Obj::Null), Dict::new(), 0)];
    let mut fonts = HashMap::new();
    while let Some((o, mut had, deep)) = todo.pop() {
        let d = f.dict(Some(&o));
        for k in ["Resources", "MediaBox", "CropBox", "Rotate"] { if let Some(v) = d.get(k) { had.insert(k.into(), v.clone()); } }
        if d.contains_key("Kids") { if deep < 50 { for k in f.list(d.get("Kids")).into_iter().rev() { todo.push((k, had.clone(), deep + 1)); } } continue; }
        if d.is_empty() || out.pages.len() >= 5000 { continue; }
        let mut b = f.nums(had.get("CropBox"));
        if b.len() != 4 { b = f.nums(had.get("MediaBox")); }
        if b.len() != 4 { b = vec![0.0, 0.0, 612.0, 792.0]; }
        let (x0, y0, x1, y1) = (b[0].min(b[2]), b[1].min(b[3]), b[0].max(b[2]), b[1].max(b[3]));
        let (w, h) = (x1 - x0, y1 - y0);
        // From the top left, with the page turned as it is shown.
        let (m, size) = match (f.num(had.get("Rotate")).unwrap_or(0.0) as i64).rem_euclid(360) {
            90 => ([0.0, 1.0, 1.0, 0.0, -y0, -x0], [h, w]),
            180 => ([-1.0, 0.0, 0.0, 1.0, x1, -y0], [w, h]),
            270 => ([0.0, -1.0, -1.0, 0.0, y1, x1], [h, w]),
            _ => ([1.0, 0.0, 0.0, -1.0, -x0, y1], [w, h]),
        };
        out.pages.push(size);
        let n = out.pages.len();
        let c = f.get(d.get("Contents"));
        let mut code = vec![];
        for s in if let Obj::Arr(a) = c { a } else { vec![c] } { if let Some(b) = f.bytes(Some(&s)) { code.extend(b); code.push(b'\n'); } }
        let mut p = Page { f: &f, fonts: &mut fonts, names: &mut out.fonts, letters: vec![], things: vec![], n, said: None, steps: 0 };
        p.run(&code, &f.dict(had.get("Resources")), State { m, fill: Some([0; 3]), line: Some([0; 3]), spaces: [1; 2], thick: 1.0, font: None, size: 0.0, gap: 0.0, word: 0.0, wide: 1.0, lead: 0.0, up: 0.0, how: 0 }, 0);
        let (letters, things, n) = (p.letters, p.things, p.n);
        words(&letters, n, &mut out.words);
        let mut own = vec![];
        for (is, b, color) in things {
            let (x, y, z, e) = (b[0].max(0.0), b[1].max(0.0), b[2].min(size[0]), b[3].min(size[1]));
            let (w, h) = (z - x, e - y);
            // White on white paper, and what lies outside, isn't seen.
            if w < 0.05 || h < 0.05 || is == Is::Fill && color == Some([255; 3]) || w.max(h) < 3.0 { continue; }
            own.push(Thing { page: n, is: if is == Is::Fill && w.min(h) <= 2.5 { Is::Line } else { is }, x, y, w, h, color });
        }
        out.things.extend(joined(own));
    }
    if out.pages.is_empty() { return Err("no pages can be found in this PDF".into()); }
    out.fonts.sort();
    Ok(out)
}
/// Letters that stand close to each other are words, whatever order of instructions there was.
fn words(all: &[Letter], page: usize, out: &mut Vec<Word>) {
    let mut now: Vec<&Letter> = vec![];
    let mut done = |now: &mut Vec<&Letter>| {
        if let (Some(a), Some(z)) = (now.first(), now.last()) {
            let text = plain(&now.iter().map(|l| &*l.text).collect::<String>()).trim().to_string();
            if !text.is_empty() { out.push(Word { page, x0: a.x0, x1: z.x1.max(a.x1), top: a.foot - a.size, foot: a.foot, text, size: a.size, bold: a.bold, color: a.color }); }
        }
        now.clear();
    };
    for l in all {
        if l.text.trim().is_empty() { done(&mut now); continue; }
        if let Some(p) = now.last() { let gap = (l.x0 - p.x1) / l.size.max(1.0); if (l.foot - p.foot).abs() > 0.6 || !(-0.4..0.12).contains(&gap) { done(&mut now); } }
        now.push(l);
    }
    done(&mut now);
}
