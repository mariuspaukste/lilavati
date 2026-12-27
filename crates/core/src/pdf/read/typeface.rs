//! Font files made of the letters that a PDF holds: only those, but with the
//! distances that the old program kept between them. So words stay words, and
//! any browser or program can take the font (OpenType 1.9, TrueType outlines).
use super::glyphs::Outline;
use std::collections::{BTreeMap, HashMap};

#[derive(Default, Clone)]
pub struct Typeface { pub family: String, pub bold: bool, pub italic: bool, pub weight: u16, pub letters: BTreeMap<u32, (Outline, f64)>, pub pairs: HashMap<(u32, u32), HashMap<i32, u32>>, pub up: f64, pub down: f64, pub next: u32, pub joined: HashMap<char, String> }
const EM: f64 = 2048.0;

fn near(a: &Outline, b: &Outline) -> bool { a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() < 0.002 && (a.1 - b.1).abs() < 0.002)) }
impl Typeface {
    /// Takes a letter in, unless the same letter looks another way here already.
    pub fn takes(&mut self, c: char, o: &Outline, wide: f64) -> bool {
        match self.letters.get(&(c as u32)) { None => { self.letters.insert(c as u32, (o.clone(), wide)); true } Some((p, w)) => near(p, o) && (w - wide).abs() < 0.002 }
    }
    /// A shape that nobody named gets a place of its own.
    pub fn nameless(&mut self, o: Outline, wide: f64) -> char {
        if let Some((k, _)) = self.letters.range(0xE800..0xF900).find(|(_, (p, w))| near(p, &o) && (w - wide).abs() < 0.002) { return char::from_u32(*k).unwrap_or(' '); }
        let k = 0xE800 + self.next; self.next += 1;
        self.letters.insert(k, (o, wide));
        char::from_u32(k).unwrap_or(' ')
    }
    /// Takes the letters that are missing here from a whole font file, if it is the same font: what both have is equally wide.
    pub fn complete(&mut self, file: &[u8]) -> bool {
        let Some(g) = super::glyphs::Glyf::new(file.to_vec()) else { return false };
        let f = crate::font::Font::parse(Box::leak(file.to_vec().into_boxed_slice()));
        let both: Vec<bool> = self.letters.iter().filter(|(k, _)| **k < 0xE000 && **k > 32).filter_map(|(k, l)| { let c = char::from_u32(*k)?; (f.glyph(c) > 0).then(|| (f.advance(c) as f64 - l.1).abs() < 2e-3) }).collect();
        if both.len() < 4 || both.iter().filter(|b| **b).count() * 10 < both.len() * 9 { return false; }
        let old: Vec<u32> = self.letters.keys().copied().collect();
        // Whether the PDF moved letters together where the file says so. Uneven gaps alone, as from rounding, are no sign of it.
        let kerned = { let (mut yes, mut no) = (0, 0); for (a, b) in self.pairs.keys() { let (Some(x), Some(y)) = (char::from_u32(*a), char::from_u32(*b)) else { continue }; let v = f.between(x, y) as f64 * 1000.0; if v.abs() < 6.0 { continue; } if (self.between(x, y) as f64 - v).abs() < v.abs() / 2.0 { yes += 1; } else { no += 1; } } yes > no };
        for k in (33..0x250).chain(0x370..0x530).chain(0x2010..0x2040).chain([0x20AC, 0x2122]) { let Some(c) = char::from_u32(k) else { continue }; if self.letters.contains_key(&k) || f.glyph(c) == 0 { continue; } self.letters.insert(k, (g.outline(f.glyph(c) as usize), f.advance(c) as f64)); }
        if kerned { let all: Vec<u32> = self.letters.keys().copied().filter(|k| *k < 0xE000).collect(); for a in &all { for b in &all { if old.contains(a) && old.contains(b) && self.pairs.contains_key(&(*a, *b)) { continue; } let (Some(x), Some(y)) = (char::from_u32(*a), char::from_u32(*b)) else { continue }; let v = (f.between(x, y) as f64 * 1000.0).round() as i32; if v != 0 { self.pairs.entry((*a, *b)).or_default().insert(v, 1); } } } }
        true
    }
    /// How much closer or wider the second letter of a pair usually stands, in thousandths.
    pub fn between(&self, a: char, b: char) -> i32 { self.pairs.get(&(a as u32, b as u32)).and_then(|v| v.iter().max_by_key(|(k, n)| (**n, -k.abs()))).map_or(0, |v| *v.0) }
    pub fn advance(&self, c: char) -> f64 { self.letters.get(&(c as u32)).map_or(0.0, |l| l.1) }
    /// The whole file.
    pub fn file(&self) -> Vec<u8> {
        fn w16(o: &mut Vec<u8>, v: i32) { o.extend((v as i16).to_be_bytes()); }
        fn w32(o: &mut Vec<u8>, v: u32) { o.extend(v.to_be_bytes()); }
        let q = |v: f64| (v * EM).round().clamp(-32000.0, 32000.0) as i32;
        let n = self.letters.len() + 1;
        let (mut glyf, mut loca, mut hmtx) = (vec![], vec![0u32, 0], vec![]);
        w16(&mut hmtx, EM as i32 / 2); w16(&mut hmtx, 0);
        let mut all = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        let (mut most, mut parts, mut widest) = (0, 0, 0);
        for (o, wide) in self.letters.values() {
            let o: Vec<Vec<(i32, i32, bool)>> = o.iter().map(|l| { let mut l: Vec<_> = l.iter().map(|p| (q(p.0), q(p.1), p.2)).collect(); while l.len() > 1 && l[0] == l[l.len() - 1] { l.pop(); } l }).filter(|l| l.len() > 2).collect();
            let pts: Vec<_> = o.iter().flatten().copied().collect();
            let mut left = 0;
            if !pts.is_empty() && pts.len() < 60_000 {
                let b = pts.iter().fold([i32::MAX, i32::MAX, i32::MIN, i32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
                all = [all[0].min(b[0]), all[1].min(b[1]), all[2].max(b[2]), all[3].max(b[3])];
                left = b[0]; most = most.max(pts.len()); parts = parts.max(o.len());
                w16(&mut glyf, o.len() as i32);
                for v in b { w16(&mut glyf, v); }
                let mut e = 0; for l in &o { e += l.len(); w16(&mut glyf, e as i32 - 1); }
                w16(&mut glyf, 0);
                let (mut fl, mut xs, mut ys, mut at) = (vec![], vec![], vec![], (0, 0));
                for p in &pts {
                    let mut f = p.2 as u8;
                    for (v, was, o, short, same) in [(p.0, at.0, &mut xs, 2u8, 16u8), (p.1, at.1, &mut ys, 4, 32)] { let d = v - was; if d == 0 { f |= same } else if d.abs() < 256 { f |= short | if d > 0 { same } else { 0 }; o.push(d.unsigned_abs() as u8) } else { w16(o, d) } }
                    at = (p.0, p.1); fl.push(f);
                }
                // The same flag again and again is said once.
                let mut i = 0; while i < fl.len() { let mut k = 1; while i + k < fl.len() && fl[i + k] == fl[i] && k < 256 { k += 1; } if k > 2 { glyf.push(fl[i] | 8); glyf.push(k as u8 - 1); } else { for _ in 0..k { glyf.push(fl[i]); } } i += k; }
                glyf.extend(xs); glyf.extend(ys);
                while glyf.len() % 4 != 0 { glyf.push(0); }
            }
            widest = widest.max(q(*wide)); w16(&mut hmtx, q(*wide)); w16(&mut hmtx, left); loca.push(glyf.len() as u32);
        }
        if glyf.is_empty() { glyf.extend([0; 4]); }
        if all[0] > all[2] { all = [0; 4]; }
        let codes: Vec<u32> = self.letters.keys().copied().collect();
        let gid: HashMap<u32, usize> = codes.iter().enumerate().map(|(i, c)| (*c, i + 1)).collect();
        // The space that doesn't break is the same space.
        let more = gid.get(&32).filter(|_| !gid.contains_key(&160)).copied();
        // Letters in stretches that go on.
        let mut runs: Vec<(u32, u32, u32)> = vec![];
        for (i, c) in codes.iter().enumerate() { match runs.last_mut() { Some(r) if r.1 + 1 == *c => r.1 = *c, _ => runs.push((*c, *c, i as u32 + 1)) } }
        if let Some(g) = more { let at = runs.iter().position(|r| r.0 > 160).unwrap_or(runs.len()); runs.insert(at, (160, 160, g as u32)); }
        let low: Vec<_> = runs.iter().filter(|r| r.1 < 0xFFFF).copied().chain([(0xFFFF, 0xFFFF, 0)]).collect();
        let mut four = vec![]; let s = low.len();
        let p = s.next_power_of_two() / if s.is_power_of_two() { 1 } else { 2 };
        for v in [4, 16 + 8 * s, 0, 2 * s, 2 * p, p.trailing_zeros() as usize, 2 * (s - p)] { w16(&mut four, v as i32); }
        for r in &low { w16(&mut four, r.1 as i32); } w16(&mut four, 0);
        for r in &low { w16(&mut four, r.0 as i32); }
        for r in &low { w16(&mut four, if r.0 == 0xFFFF { 1 } else { r.2 as i32 - r.0 as i32 }); }
        for _ in &low { w16(&mut four, 0); }
        let mut twelve = vec![]; w16(&mut twelve, 12); w16(&mut twelve, 0); w32(&mut twelve, 16 + 12 * runs.len() as u32); w32(&mut twelve, 0); w32(&mut twelve, runs.len() as u32);
        for r in &runs { w32(&mut twelve, r.0); w32(&mut twelve, r.1); w32(&mut twelve, r.2); }
        let mut cmap = vec![]; w16(&mut cmap, 0); w16(&mut cmap, 2); for (e, o) in [(1, 20), (10, 20 + four.len())] { w16(&mut cmap, 3); w16(&mut cmap, e); w32(&mut cmap, o as u32); } cmap.extend(four); cmap.extend(twelve);
        let (up, down) = (q(if self.up > 0.0 { self.up } else { 0.9 }), q(if self.down < 0.0 { self.down } else { -0.25 }));
        let mut head = vec![]; w32(&mut head, 0x10000); w32(&mut head, 0x10000); w32(&mut head, 0); w32(&mut head, 0x5F0F3CF5); w16(&mut head, 3); w16(&mut head, EM as i32); head.extend([0; 16]);
        for v in all { w16(&mut head, v); } for v in [self.bold as i32 | (self.italic as i32) << 1, 6, 2, 1, 0] { w16(&mut head, v); }
        let mut hhea = vec![]; w32(&mut hhea, 0x10000); for v in [up, down, 0, widest, all[0], 0, all[2], 1, 0, 0, 0, 0, 0, 0, 0, n as i32] { w16(&mut hhea, v); }
        let mut maxp = vec![]; w32(&mut maxp, 0x10000); for v in [n, most, parts, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0] { w16(&mut maxp, v as i32); }
        let mut os = vec![]; for v in [4, EM as i32 / 2, self.weight.max(1) as i32, 5, 0, 1331, 1433, 0, 287, 1331, 1433, 0, 983, 102, 530, 0] { w16(&mut os, v); } os.extend([0; 10]); for _ in 0..4 { w32(&mut os, 0); } os.extend(b"LILA");
        for v in [(self.italic as i32) | (self.bold as i32) << 5 | if self.bold || self.italic { 0 } else { 0x40 }, codes.first().map_or(32, |c| (*c).min(0xFFFF)) as i32, codes.last().map_or(32, |c| (*c).min(0xFFFF)) as i32, up, down, 0, up.max(all[3]), (-down).max(-all[1])] { w16(&mut os, v); } w32(&mut os, 1); w32(&mut os, 0); for v in [1024, 1434, 0, 32, 2] { w16(&mut os, v); }
        let style = match (self.bold, self.italic) { (false, false) => "Regular", (true, false) => "Bold", (false, true) => "Italic", _ => "Bold Italic" };
        let ps: String = format!("{}-{}", self.family, style).chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        let (mut name, mut words) = (vec![], vec![]); let says = [(1, self.family.clone()), (2, style.into()), (3, format!("{ps} from a PDF")), (4, format!("{} {style}", self.family)), (5, "Version 1.0".into()), (6, ps)];
        for v in [0, says.len() as i32, 6 + 12 * says.len() as i32] { w16(&mut name, v); }
        for (id, s) in says { let u: Vec<u8> = s.encode_utf16().flat_map(u16::to_be_bytes).collect(); for v in [3, 1, 0x409, id, u.len() as i32, words.len() as i32] { w16(&mut name, v); } words.extend(u); } name.extend(words);
        let mut post = vec![]; w32(&mut post, 0x30000); w32(&mut post, if self.italic { (-12i32 << 16) as u32 } else { 0 }); w16(&mut post, -200); w16(&mut post, 100); post.extend([0; 20]);
        // The table holds 10,000 pairs. When there are more, everyday letters come first, and among them those that move most.
        let mut kern: Vec<(u32, i32, bool)> = self.pairs.keys().filter_map(|k| { let v = self.between(char::from_u32(k.0)?, char::from_u32(k.1)?); (v != 0).then_some(())?; let plain = |c: u32| c < 0x80 || (0x2010..0x2030).contains(&c); Some(((*gid.get(&k.0)? as u32) << 16 | *gid.get(&k.1)? as u32, q(v as f64 / 1000.0), plain(k.0) && plain(k.1))) }).collect();
        if kern.len() > 10_000 { kern.sort_by_key(|k| (!k.2, std::cmp::Reverse(k.1.abs()), k.0)); kern.truncate(10_000); }
        let mut kern: Vec<(u32, i32)> = kern.into_iter().map(|k| (k.0, k.1)).collect(); kern.sort();
        let mut loc = vec![]; for v in loca { w32(&mut loc, v); }
        let mut t: Vec<(&[u8; 4], Vec<u8>)> = vec![(b"OS/2", os), (b"cmap", cmap), (b"glyf", glyf), (b"head", head), (b"hhea", hhea), (b"hmtx", hmtx)];
        if !kern.is_empty() { let s = kern.len(); let p = s.next_power_of_two() / if s.is_power_of_two() { 1 } else { 2 }; let mut k = vec![]; for v in [0, 1, 0, 14 + 6 * s, 1, s, 6 * p, p.trailing_zeros() as usize, 6 * (s - p)] { w16(&mut k, v as i32); } for (p, v) in kern { w32(&mut k, p); w16(&mut k, v); } t.push((b"kern", k)); }
        t.extend([(b"loca", loc), (b"maxp", maxp), (b"name", name), (b"post", post)]);
        let sum = |b: &[u8]| b.chunks(4).fold(0u32, |a, c| { let mut w = [0; 4]; w[..c.len()].copy_from_slice(c); a.wrapping_add(u32::from_be_bytes(w)) });
        let mut out = vec![]; w32(&mut out, 0x10000); let k = t.len(); let p = k.next_power_of_two() / if k.is_power_of_two() { 1 } else { 2 }; for v in [k, 16 * p, p.trailing_zeros() as usize, 16 * (k - p)] { w16(&mut out, v as i32); }
        let mut at = 12 + 16 * k; let mut body = vec![]; let mut sign = 0;
        for (tag, b) in &t { if *tag == b"head" { sign = at + 8; } out.extend_from_slice(*tag); w32(&mut out, sum(b)); w32(&mut out, at as u32); w32(&mut out, b.len() as u32); body.extend_from_slice(b); while body.len() % 4 != 0 { body.push(0); } at = 12 + 16 * k + body.len(); }
        out.extend(body); let s = 0xB1B0AFBAu32.wrapping_sub(sum(&out)); out[sign..sign + 4].copy_from_slice(&s.to_be_bytes());
        out
    }
}
/// What the name of a font in a PDF says: family, weight, whether it leans.
pub fn told(name: &str) -> (String, u16, bool) {
    let name = name.split_once('+').filter(|p| p.0.len() == 6).map_or(name, |p| p.1);
    let (f, s) = name.split_once(['-', ',']).unwrap_or((name, ""));
    let low = s.to_lowercase().replace([' ', '-'], "");
    let lean = low.contains("italic") || low.contains("oblique") || low.ends_with("it");
    let weight = [("thin", 100), ("extralight", 200), ("ultralight", 200), ("light", 300), ("medium", 500), ("semibold", 600), ("demibold", 600), ("demi", 600), ("extrabold", 800), ("ultrabold", 800), ("black", 900), ("heavy", 900), ("bold", 700)].iter().find(|w| low.contains(w.0)).map_or(400, |w| w.1);
    let mut fam = f.trim_end_matches("MT").trim_end_matches("PS").to_string();
    if fam.is_empty() { fam = "Letters".into(); }
    // The usual two weights go together, others are families of their own.
    if !matches!(weight, 400 | 700) { fam += match weight { 100 => " Thin", 200 => " ExtraLight", 300 => " Light", 500 => " Medium", 600 => " SemiBold", 800 => " ExtraBold", _ => " Black" }; }
    (fam, weight, lean)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everyday_pairs_stay_when_there_are_too_many() {
        // More pairs than the table holds: what is rare goes, not what comes late in the alphabet.
        let mut t = Typeface { family: "x".into(), bold: false, italic: false, weight: 400, letters: BTreeMap::new(), pairs: HashMap::new(), up: 0.9, down: 0.2, next: 0, joined: HashMap::new() };
        let square = vec![vec![(0.0, 0.0, true), (0.4, 0.0, true), (0.4, 0.4, true), (0.0, 0.4, true)]];
        let all: Vec<u32> = (33..127).chain(0xC0..0x180).collect();
        for c in &all { t.letters.insert(*c, (square.clone(), 0.5)); }
        for a in &all { for b in &all { t.pairs.entry((*a, *b)).or_default().insert(if *a < 127 && *b < 127 { -20 } else { -50 }, 1); } }
        let f = crate::font::Font::parse(Box::leak(t.file().into_boxed_slice()));
        for (a, b) in [('A', 'V'), ('w', 'o'), ('z', 'z')] { assert!((f.between(a, b) + 0.02).abs() < 0.002, "{a}{b} {}", f.between(a, b)); }
    }
}
