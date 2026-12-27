//! The shapes of letters in fonts that are inside a PDF: TrueType, PostScript
//! (CFF, Type 1) and letters that are little drawings (Type 3). All come out the same: outlines
//! of straight lines and simple curves, in sizes of the letter, y upwards.
use std::collections::HashMap;

/// A point, and whether the line goes through it.
pub type Dot = (f64, f64, bool);
pub type Outline = Vec<Vec<Dot>>;

fn u8_(b: &[u8], o: usize) -> Option<usize> { b.get(o).map(|b| *b as usize) }
fn u16_(b: &[u8], o: usize) -> Option<usize> { Some((u8_(b, o)?) << 8 | u8_(b, o + 1)?) }
fn i16_(b: &[u8], o: usize) -> Option<f64> { Some(u16_(b, o)? as u16 as i16 as f64) }
fn u32_(b: &[u8], o: usize) -> Option<usize> { Some(u16_(b, o)? << 16 | u16_(b, o + 2)?) }

/// Cubic curves as simple ones, so near that nobody can see it.
#[derive(Default)]
pub struct Pen { pub out: Outline, at: (f64, f64), k: f64 }
impl Pen {
    /// `k` is how large one step of the numbers is.
    pub fn new(k: f64) -> Pen { Pen { out: vec![], at: (0.0, 0.0), k } }
    pub fn m(&mut self, x: f64, y: f64) { self.at = (x, y); self.out.push(vec![(x * self.k, y * self.k, true)]); }
    fn put(&mut self, x: f64, y: f64, on: bool) { let k = self.k; if self.out.is_empty() { self.out.push(vec![(self.at.0 * k, self.at.1 * k, true)]); } if let Some(l) = self.out.last_mut() { l.push((x * k, y * k, on)); } }
    pub fn l(&mut self, x: f64, y: f64) { if (x, y) != self.at { self.put(x, y, true); self.at = (x, y); } }
    pub fn c(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) {
        let (x0, y0) = self.at;
        let off = ((x3 - 3.0 * x2 + 3.0 * x1 - x0).hypot(y3 - 3.0 * y2 + 3.0 * y1 - y0) * self.k).abs() * 0.0481;
        let n = (off / 0.0004).cbrt().ceil().clamp(1.0, 12.0) as usize;
        let on = |t: f64| { let u = 1.0 - t; let f = |a, b, c, d| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d; (f(x0, x1, x2, x3), f(y0, y1, y2, y3)) };
        let way = |t: f64| { let u = 1.0 - t; let f = |a, b, c, d| 3.0 * (u * u * (b - a) + 2.0 * u * t * (c - b) + t * t * (d - c)); (f(x0, x1, x2, x3), f(y0, y1, y2, y3)) };
        for i in 0..n {
            let (a, b) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
            let (p, q, v, w) = (on(a), on(b), way(a), way(b));
            // The middle of the two points to which the ends lead.
            let h = (b - a) / 2.0;
            let mid = ((p.0 + v.0 * h + q.0 - w.0 * h) / 2.0, (p.1 + v.1 * h + q.1 - w.1 * h) / 2.0);
            self.put(mid.0, mid.1, false);
            self.put(q.0, q.1, true);
        }
        self.at = (x3, y3);
    }
}

pub enum Source { Glyf(Glyf), Cff(Cff), One(One) }

/// TrueType.
pub struct Glyf { b: Vec<u8>, loca: usize, glyf: usize, long: bool, pub count: usize, units: f64, cmaps: Vec<(usize, usize, HashMap<u32, usize>)>, names: HashMap<String, usize> }
fn table(b: &[u8], tag: &[u8]) -> Option<(usize, usize)> { (0..u16_(b, 4)?).find_map(|i| { let r = 12 + 16 * i; (b.get(r..r + 4)? == tag).then(|| Some((u32_(b, r + 8)?, u32_(b, r + 12)?)))? }) }
impl Glyf {
    pub fn new(b: Vec<u8>) -> Option<Glyf> {
        let (head, _) = table(&b, b"head")?;
        let (loca, size) = table(&b, b"loca")?;
        let long = u16_(&b, head + 50)? == 1;
        let count = table(&b, b"maxp").and_then(|m| u16_(&b, m.0 + 4)).unwrap_or(0).min(size / if long { 4 } else { 2 });
        let mut g = Glyf { loca, glyf: table(&b, b"glyf")?.0, long, count, units: u16_(&b, head + 18)?.max(1) as f64, cmaps: vec![], names: HashMap::new(), b };
        g.maps();
        g.post();
        Some(g)
    }
    fn maps(&mut self) -> Option<()> {
        let b = &self.b;
        let (c, _) = table(b, b"cmap")?;
        for i in 0..u16_(b, c + 2)? {
            let r = c + 4 + 8 * i;
            let (Some(p), Some(e), Some(s)) = (u16_(b, r), u16_(b, r + 2), u32_(b, r + 4)) else { break };
            let s = c + s;
            let mut all = HashMap::new();
            let mut read = || -> Option<()> {
                match u16_(b, s)? {
                    0 => for k in 0..256 { all.insert(k as u32, u8_(b, s + 6 + k)?); },
                    6 => { let f = u16_(b, s + 6)?; for k in 0..u16_(b, s + 8)? { all.insert((f + k) as u32, u16_(b, s + 10 + 2 * k)?); } }
                    4 => {
                        let n = u16_(b, s + 6)? / 2;
                        for k in 0..n {
                            let (end, start, delta, ro) = (u16_(b, s + 14 + 2 * k)?, u16_(b, s + 16 + 2 * (n + k))?, u16_(b, s + 16 + 2 * (2 * n + k))?, s + 16 + 2 * (3 * n + k));
                            let range = u16_(b, ro)?;
                            for c in start..=end.min(0xFFFE) { let g = if range == 0 { c } else { match u16_(b, ro + range + 2 * (c - start)) { Some(0) | None => continue, Some(g) => g } }; all.insert(c as u32, (g + delta) & 0xFFFF); }
                        }
                    }
                    12 => for k in 0..u32_(b, s + 12)?.min(70_000) { let (a, z, g) = (u32_(b, s + 16 + 12 * k)?, u32_(b, s + 20 + 12 * k)?, u32_(b, s + 24 + 12 * k)?); for c in a..=z.min(a + 70_000) { all.insert(c as u32, g + c - a); } },
                    _ => {}
                }
                Some(())
            };
            read();
            self.cmaps.push((p, e, all));
        }
        Some(())
    }
    fn post(&mut self) -> Option<()> {
        let (p, len) = table(&self.b, b"post")?;
        if u32_(&self.b, p)? != 0x20000 { return None; }
        let n = u16_(&self.b, p + 32)?;
        let mut names = vec![];
        let mut i = p + 34 + 2 * n;
        while i < p + len { let l = u8_(&self.b, i)?; names.push(String::from_utf8_lossy(self.b.get(i + 1..i + 1 + l)?).to_string()); i += 1 + l; }
        for g in 0..n { if let Some(s) = u16_(&self.b, p + 34 + 2 * g)?.checked_sub(258).and_then(|k| names.get(k)) { self.names.insert(s.clone(), g); } }
        Some(())
    }
    /// The shape for a byte of a simple font.
    pub fn of_code(&self, code: u32, letter: Option<char>, name: Option<&str>) -> usize {
        let map = |p: usize, e: usize| self.cmaps.iter().find(|m| m.0 == p && m.1 == e).map(|m| &m.2);
        let ok = |g: Option<&usize>| g.copied().filter(|g| *g != 0);
        ok(letter.and_then(|l| map(3, 1).or_else(|| map(0, 3))?.get(&(l as u32))))
            .or_else(|| map(3, 0).and_then(|m| ok(m.get(&code)).or_else(|| ok(m.get(&(0xF000 + code))))))
            .or_else(|| map(1, 0).and_then(|m| ok(m.get(&code))))
            .or_else(|| ok(name.and_then(|n| self.names.get(n))))
            .or_else(|| self.cmaps.iter().find_map(|m| ok(m.2.get(&code)))).unwrap_or(0)
    }
    pub fn outline(&self, g: usize) -> Outline { let mut o = vec![]; self.add(g, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 0, &mut o); let k = 1.0 / self.units; for p in o.iter_mut().flatten() { p.0 *= k; p.1 *= k; } o }
    fn add(&self, g: usize, m: [f64; 6], deep: u32, out: &mut Outline) -> Option<()> {
        let b = &self.b;
        let at = |g: usize| if self.long { u32_(b, self.loca + 4 * g) } else { Some(u16_(b, self.loca + 2 * g)? * 2) };
        if g >= self.count || deep > 8 { return None; }
        let (a, z) = (at(g)?, at(g + 1)?);
        if z <= a { return None; }
        let mut i = self.glyf + a;
        let n = i16_(b, i)? as i32;
        i += 10;
        if n < 0 {
            loop {
                let (f, g) = (u16_(b, i)?, u16_(b, i + 2)?);
                i += 4;
                let (x, y) = if f & 1 != 0 { i += 4; (i16_(b, i - 4)?, i16_(b, i - 2)?) } else { i += 2; (u8_(b, i - 2)? as u8 as i8 as f64, u8_(b, i - 1)? as u8 as i8 as f64) };
                let q = |o: usize| Some(i16_(b, o)? / 16384.0);
                let mut k = [1.0, 0.0, 0.0, 1.0];
                if f & 8 != 0 { k[0] = q(i)?; k[3] = k[0]; i += 2; } else if f & 0x40 != 0 { k[0] = q(i)?; k[3] = q(i + 2)?; i += 4; } else if f & 0x80 != 0 { k = [q(i)?, q(i + 2)?, q(i + 4)?, q(i + 6)?]; i += 8; }
                let (x, y) = if f & 2 != 0 { (x, y) } else { (0.0, 0.0) };
                let part = [k[0], k[1], k[2], k[3], x, y];
                self.add(g, [part[0] * m[0] + part[1] * m[2], part[0] * m[1] + part[1] * m[3], part[2] * m[0] + part[3] * m[2], part[2] * m[1] + part[3] * m[3], part[4] * m[0] + part[5] * m[2] + m[4], part[4] * m[1] + part[5] * m[3] + m[5]], deep + 1, out);
                if f & 0x20 == 0 { return Some(()); }
            }
        }
        let ends: Vec<usize> = (0..n as usize).map(|k| u16_(b, i + 2 * k)).collect::<Option<_>>()?;
        i += 2 * n as usize;
        i += 2 + u16_(b, i)?;
        let count = ends.last()? + 1;
        let mut flags = Vec::with_capacity(count);
        while flags.len() < count { let f = u8_(b, i)?; i += 1; flags.push(f); if f & 8 != 0 { for _ in 0..u8_(b, i)? { flags.push(f); } i += 1; } }
        let mut axis = |short: usize, same: usize| -> Option<Vec<f64>> { let mut v = 0.0; flags.iter().take(count).map(|f| { if f & short != 0 { v += u8_(b, i)? as f64 * if f & same != 0 { 1.0 } else { -1.0 }; i += 1; } else if f & same == 0 { v += i16_(b, i)?; i += 2; } Some(v) }).collect() };
        let (x, y) = (axis(2, 16)?, axis(4, 32)?);
        let mut from = 0;
        for e in ends { if e >= from && e < count { out.push((from..=e).map(|k| (m[0] * x[k] + m[2] * y[k] + m[4], m[1] * x[k] + m[3] * y[k] + m[5], flags[k] & 1 != 0)).collect()); } from = e + 1; }
        Some(())
    }
}

/// PostScript shapes, packed (Adobe Technical Notes 5176 and 5177).
pub struct Cff { b: Vec<u8>, chars: Vec<(usize, usize)>, global: Vec<(usize, usize)>, local: Vec<Vec<(usize, usize)>>, which: Vec<u8>, pub cids: Option<HashMap<u32, usize>>, pub names: HashMap<String, usize>, pub codes: HashMap<u32, usize>, k: Vec<f64> }
fn index(b: &[u8], at: usize) -> Option<(Vec<(usize, usize)>, usize)> {
    let n = u16_(b, at)?;
    if n == 0 { return Some((vec![], at + 2)); }
    let s = u8_(b, at + 2)?;
    let off = |i: usize| (0..s).try_fold(0, |v, k| Some(v << 8 | u8_(b, at + 3 + i * s + k)?));
    let base = at + 2 + (n + 1) * s;
    let v: Vec<_> = (0..n).map(|i| Some((base + off(i)?, base + off(i + 1)?))).collect::<Option<_>>()?;
    let end = v.last()?.1;
    Some((v, end))
}
fn dict(b: &[u8]) -> HashMap<u32, Vec<f64>> {
    let (mut o, mut st, mut i) = (HashMap::new(), vec![], 0);
    while let Some(&c) = b.get(i) {
        i += 1;
        let g = |k: usize| b.get(k).copied().unwrap_or(0) as i32;
        match c {
            0..=21 => { let op = if c == 12 { i += 1; 1200 + g(i - 1) as u32 } else { c as u32 }; o.insert(op, std::mem::take(&mut st)); }
            28 => { st.push((g(i) << 8 | g(i + 1)) as i16 as f64); i += 2; }
            29 => { st.push((g(i) << 24 | g(i + 1) << 16 | g(i + 2) << 8 | g(i + 3)) as f64); i += 4; }
            30 => { let mut s = String::new(); 'n: while let Some(x) = b.get(i) { i += 1; for n in [x >> 4, x & 15] { match n { 0..=9 => s.push((b'0' + n) as char), 10 => s.push('.'), 11 => s.push('E'), 12 => s += "E-", 14 => s.push('-'), _ => break 'n } } } st.push(s.parse().unwrap_or(0.0)); }
            32..=246 => st.push(c as f64 - 139.0),
            247..=250 => { st.push((c as f64 - 247.0) * 256.0 + g(i) as f64 + 108.0); i += 1; }
            251..=254 => { st.push(-(c as f64 - 251.0) * 256.0 - g(i) as f64 - 108.0); i += 1; }
            _ => {}
        }
    }
    o
}
impl Cff {
    pub fn new(mut b: Vec<u8>) -> Option<Cff> {
        if b.starts_with(b"OTTO") { let (o, l) = table(&b, b"CFF ")?; b = b.get(o..o + l)?.to_vec(); }
        let (_, at) = index(&b, u8_(&b, 2)?)?;
        let (tops, at) = index(&b, at)?;
        let (strings, at) = index(&b, at)?;
        let (global, _) = index(&b, at)?;
        let top = dict(b.get(tops.first()?.0..tops.first()?.1)?);
        let one = |d: &HashMap<u32, Vec<f64>>, k: u32| d.get(&k).and_then(|v| v.first()).map(|v| *v as usize);
        let (chars, _) = index(&b, one(&top, 17)?)?;
        let own = |d: &HashMap<u32, Vec<f64>>| -> Vec<(usize, usize)> { (|| { let p = d.get(&18)?; let (len, at) = (*p.first()? as usize, *p.get(1)? as usize); let q = dict(b.get(at..at + len)?); Some(index(&b, at + one(&q, 19)?)?.0) })().unwrap_or_default() };
        let scale = |d: &HashMap<u32, Vec<f64>>| d.get(&1207).and_then(|m| m.first().copied()).filter(|k| *k > 0.0);
        let n = chars.len();
        // Which name or number each shape has.
        let mut ids = vec![0u32];
        match one(&top, 15).unwrap_or(0) {
            0 => ids = (0..n as u32).collect(),
            1 | 2 => ids = (0..n as u32).collect(),
            at => { let how = u8_(&b, at)?; let mut i = at + 1; while ids.len() < n { let f = u16_(&b, i)? as u32; i += 2; if how == 0 { ids.push(f); } else { let left = if how == 1 { i += 1; u8_(&b, i - 1)? } else { i += 2; u16_(&b, i - 2)? }; for k in 0..=left as u32 { if ids.len() < n { ids.push(f + k); } } } } }
        }
        let cid = top.contains_key(&1230);
        let (mut local, mut which, mut k) = (vec![], vec![], vec![]);
        if cid {
            for d in index(&b, one(&top, 1236)?)?.0 { let d = dict(b.get(d.0..d.1)?); local.push(own(&d)); k.push(match (scale(&d), scale(&top)) { (Some(a), Some(b)) => a * b, (Some(a), None) | (None, Some(a)) => a, _ => 0.001 }); }
            let at = one(&top, 1237)?;
            if u8_(&b, at)? == 0 { which = b.get(at + 1..at + 1 + n)?.to_vec(); } else { let r = u16_(&b, at + 1)?; for i in 0..r { let (a, f, z) = (u16_(&b, at + 3 + 3 * i)?, u8_(&b, at + 5 + 3 * i)?, u16_(&b, at + 6 + 3 * i)?); which.resize(a.min(n), 0); which.resize(z.min(n), f as u8); } }
        } else { local.push(own(&top)); k.push(scale(&top).unwrap_or(0.001)); }
        let (mut names, mut codes) = (HashMap::new(), HashMap::new());
        if !cid {
            for (g, s) in ids.iter().enumerate() { let n = match (*s as usize).checked_sub(391) { None => STANDARD.split(' ').nth(*s as usize).unwrap_or("").to_string(), Some(i) => strings.get(i).and_then(|r| b.get(r.0..r.1)).map(|s| String::from_utf8_lossy(s).to_string()).unwrap_or_default() }; names.entry(n).or_insert(g); }
            if let Some(at) = one(&top, 16).filter(|a| *a > 1) { (|| { let how = u8_(&b, at)?; let c = u8_(&b, at + 1)?; let mut g = 1; for i in 0..c { if how & 127 == 0 { codes.insert(u8_(&b, at + 2 + i)? as u32, i + 1); } else { let (f, l) = (u8_(&b, at + 2 + 2 * i)?, u8_(&b, at + 3 + 2 * i)?); for k in 0..=l { codes.insert((f + k) as u32, g); g += 1; } } } Some(()) })(); }
        }
        let cids = cid.then(|| ids.iter().enumerate().map(|(g, c)| (*c, g)).collect());
        Some(Cff { chars, global, local, which, cids, names, codes, k, b })
    }
    pub fn outline(&self, g: usize) -> Outline {
        let f = self.which.get(g).copied().unwrap_or(0) as usize;
        let none = vec![];
        let mut r = Run2 { cff: self, local: self.local.get(f).unwrap_or(&none), pen: Pen::new(self.k.get(f).copied().unwrap_or(0.001)), x: 0.0, y: 0.0, st: vec![], stems: 0, steps: 0, first: true };
        if let Some(c) = self.chars.get(g) { r.run(*c, 0); }
        r.pen.out
    }
}
struct Run2<'a> { cff: &'a Cff, local: &'a [(usize, usize)], pen: Pen, x: f64, y: f64, st: Vec<f64>, stems: usize, steps: usize, first: bool }
impl Run2<'_> {
    fn line(&mut self, x: f64, y: f64) { self.x += x; self.y += y; self.pen.l(self.x, self.y); }
    fn curve(&mut self, v: [f64; 6]) { let (a, b) = (self.x + v[0], self.y + v[1]); let (c, d) = (a + v[2], b + v[3]); self.x = c + v[4]; self.y = d + v[5]; self.pen.c(a, b, c, d, self.x, self.y); }
    /// True when the letter is done.
    fn run(&mut self, r: (usize, usize), deep: u32) -> bool {
        let Some(b) = self.cff.b.get(r.0..r.1) else { return true };
        let mut i = 0;
        while let Some(&c) = b.get(i) {
            i += 1;
            self.steps += 1;
            if self.steps > 200_000 || deep > 10 { return true; }
            let g = |k: usize| b.get(k).copied().unwrap_or(0) as i32;
            match c {
                28 => { self.st.push((g(i) << 8 | g(i + 1)) as i16 as f64); i += 2; }
                32..=246 => self.st.push(c as f64 - 139.0),
                247..=250 => { self.st.push((c as f64 - 247.0) * 256.0 + g(i) as f64 + 108.0); i += 1; }
                251..=254 => { self.st.push(-(c as f64 - 251.0) * 256.0 - g(i) as f64 - 108.0); i += 1; }
                255 => { self.st.push((g(i) << 24 | g(i + 1) << 16 | g(i + 2) << 8 | g(i + 3)) as f64 / 65536.0); i += 4; }
                10 | 29 => { let all = if c == 10 { self.local } else { &self.cff.global }; let bias = if all.len() < 1240 { 107 } else if all.len() < 33900 { 1131 } else { 32768 }; let k = self.st.pop().unwrap_or(0.0) as i64 + bias; let Some(r) = usize::try_from(k).ok().and_then(|k| all.get(k)).copied() else { return true }; if self.run(r, deep + 1) { return true; } }
                11 => return false,
                14 => return true,
                1 | 3 | 18 | 23 => { self.stems += self.st.len() / 2; self.st.clear(); self.first = false; }
                19 | 20 => { self.stems += self.st.len() / 2; self.st.clear(); self.first = false; i += self.stems.div_ceil(8); }
                21 | 22 | 4 => {
                    // One number too many is the width.
                    let want = if c == 21 { 2 } else { 1 };
                    if self.st.len() > want { self.st.drain(..self.st.len() - want); }
                    let v = |k: usize| self.st.get(k).copied().unwrap_or(0.0);
                    let (dx, dy) = match c { 21 => (v(0), v(1)), 22 => (v(0), 0.0), _ => (0.0, v(0)) };
                    self.x += dx; self.y += dy; self.pen.m(self.x, self.y); self.st.clear(); self.first = false;
                }
                5 => { let s = std::mem::take(&mut self.st); for p in s.chunks_exact(2) { self.line(p[0], p[1]); } }
                6 | 7 => { let s = std::mem::take(&mut self.st); for (k, v) in s.iter().enumerate() { if (k % 2 == 0) == (c == 6) { self.line(*v, 0.0) } else { self.line(0.0, *v) } } }
                8 => { let s = std::mem::take(&mut self.st); for p in s.chunks_exact(6) { self.curve([p[0], p[1], p[2], p[3], p[4], p[5]]); } }
                24 => { let s = std::mem::take(&mut self.st); let n = s.len().saturating_sub(2) / 6 * 6; for p in s[..n].chunks_exact(6) { self.curve([p[0], p[1], p[2], p[3], p[4], p[5]]); } if let [x, y, ..] = s[n..] { self.line(x, y); } }
                25 => { let s = std::mem::take(&mut self.st); let n = s.len().saturating_sub(6); for p in s[..n].chunks_exact(2) { self.line(p[0], p[1]); } if let [a, b, c, d, e, f] = s[n..] { self.curve([a, b, c, d, e, f]); } }
                26 | 27 => { let mut s = std::mem::take(&mut self.st); let mut odd = if s.len() % 4 == 1 { s.remove(0) } else { 0.0 }; for p in s.chunks_exact(4) { if c == 26 { self.curve([odd, p[0], p[1], p[2], 0.0, p[3]]) } else { self.curve([p[0], odd, p[1], p[2], p[3], 0.0]) } odd = 0.0; } }
                30 | 31 => {
                    let s = std::mem::take(&mut self.st);
                    let mut flat = c == 31;
                    let n = s.len() / 4;
                    for (k, p) in s.chunks_exact(4).enumerate().take(n) { let last = if k + 1 == n && s.len() % 4 == 1 { s[s.len() - 1] } else { 0.0 }; if flat { self.curve([p[0], 0.0, p[1], p[2], last, p[3]]) } else { self.curve([0.0, p[0], p[1], p[2], p[3], last]) } flat = !flat; }
                }
                12 => {
                    let op = g(i); i += 1;
                    let s = std::mem::take(&mut self.st);
                    let v = |k: usize| s.get(k).copied().unwrap_or(0.0);
                    match op {
                        34 => { self.curve([v(0), 0.0, v(1), v(2), v(3), 0.0]); self.curve([v(4), 0.0, v(5), -v(2), v(6), 0.0]); }
                        35 => { self.curve([v(0), v(1), v(2), v(3), v(4), v(5)]); self.curve([v(6), v(7), v(8), v(9), v(10), v(11)]); }
                        36 => { self.curve([v(0), v(1), v(2), v(3), v(4), 0.0]); self.curve([v(5), 0.0, v(6), v(7), v(8), -(v(1) + v(3) + v(7))]); }
                        37 => { let (dx, dy) = (v(0) + v(2) + v(4) + v(6) + v(8), v(1) + v(3) + v(5) + v(7) + v(9)); self.curve([v(0), v(1), v(2), v(3), v(4), v(5)]); if dx.abs() > dy.abs() { self.curve([v(6), v(7), v(8), v(9), v(10), -dy]) } else { self.curve([v(6), v(7), v(8), v(9), -dx, v(10)]) } }
                        _ => {}
                    }
                }
                _ => self.st.clear(),
            }
        }
        false
    }
}

/// The older PostScript fonts (Adobe Type 1 Font Format).
pub struct One { subs: HashMap<usize, Vec<u8>>, chars: HashMap<String, Vec<u8>>, pub codes: HashMap<u32, String>, k: f64 }
fn decoded(b: &[u8], mut r: u16, skip: usize) -> Vec<u8> { let v: Vec<u8> = b.iter().map(|c| { let p = c ^ (r >> 8) as u8; r = (*c as u16).wrapping_add(r).wrapping_mul(52845).wrapping_add(22719); p }).collect(); v.get(skip..).unwrap_or(&[]).to_vec() }
fn find(b: &[u8], w: &[u8], from: usize) -> Option<usize> { b.get(from..)?.windows(w.len()).position(|x| x == w).map(|p| p + from) }
impl One {
    pub fn new(mut b: Vec<u8>) -> Option<One> {
        // Files for Windows are cut in parts, each with a head of six bytes.
        if b.first() == Some(&0x80) { let (mut o, mut i) = (vec![], 0); while b.get(i) == Some(&0x80) && b.get(i + 1).is_some_and(|k| *k < 3) { let n = u32::from_le_bytes(b.get(i + 2..i + 6)?.try_into().ok()?) as usize; o.extend_from_slice(b.get(i + 6..i + 6 + n)?); i += 6 + n; } b = o; }
        let e = find(&b, b"eexec", 0)? + 5;
        let head = &b[..e];
        let mut s = e;
        while b.get(s).is_some_and(|c| matches!(c, 32 | 9 | 10 | 13)) { s += 1; }
        let body = if b.get(s..s + 4)?.iter().all(u8::is_ascii_hexdigit) { let h: Vec<u8> = b[s..].iter().filter_map(|c| (*c as char).to_digit(16).map(|d| d as u8)).collect(); h.chunks_exact(2).map(|p| p[0] << 4 | p[1]).collect() } else { b[s..].to_vec() };
        let p = decoded(&body, 55665, 4);
        let text = String::from_utf8_lossy(head).to_string();
        let mut codes = HashMap::new();
        let w: Vec<&str> = text.split_whitespace().collect();
        for x in w.windows(4) { if x[0] == "dup" && x[3] == "put" { if let (Ok(c), Some(n)) = (x[1].parse(), x[2].strip_prefix('/')) { codes.insert(c, n.to_string()); } } }
        let k = text.find("/FontMatrix").and_then(|i| text[i..].split(['[', '{']).nth(1)?.split_whitespace().next()?.parse::<f64>().ok()).unwrap_or(0.001);
        let after = |tag: &[u8]| -> Option<usize> { let i = find(&p, tag, 0)? + tag.len(); std::str::from_utf8(p.get(i..i + 8)?).ok()?.split_whitespace().next()?.parse().ok() };
        let iv = after(b"/lenIV").unwrap_or(4);
        let (mut subs, mut chars) = (HashMap::new(), HashMap::new());
        // "dup 5 23 RD " and "/A 120 RD ", each followed by so many bytes.
        let mut i = find(&p, b"/Subrs", 0).or_else(|| find(&p, b"/CharStrings", 0))?;
        let mut toks: Vec<String> = vec![];
        while i < p.len() {
            while p.get(i).is_some_and(u8::is_ascii_whitespace) { i += 1; }
            let a = i;
            if p.get(i) == Some(&b'/') { i += 1; }
            while p.get(i).is_some_and(|c| !c.is_ascii_whitespace() && *c != b'/') { i += 1; }
            let t = String::from_utf8_lossy(&p[a..i]).to_string();
            if (t == "RD" || t == "-|") && toks.len() >= 2 {
                let n: usize = toks[toks.len() - 1].parse().unwrap_or(0);
                let code = decoded(p.get(i + 1..i + 1 + n)?, 4330, iv);
                let name = &toks[toks.len() - 2];
                if let Some(c) = name.strip_prefix('/') { chars.insert(c.to_string(), code); } else if let Ok(k) = name.parse() { subs.insert(k, code); }
                i += 1 + n; toks.clear();
            } else { if t.is_empty() { i += 1; } toks.push(t); }
        }
        Some(One { subs, chars, codes, k })
    }
    pub fn has(&self, n: &str) -> bool { self.chars.contains_key(n) }
    pub fn outline(&self, n: &str) -> Outline { let mut r = Run1 { f: self, pen: Pen::new(self.k), x: 0.0, y: 0.0, st: vec![], ps: vec![], flex: None, steps: 0 }; if let Some(c) = self.chars.get(n) { r.run(c, 0); } r.pen.out }
}
struct Run1<'a> { f: &'a One, pen: Pen, x: f64, y: f64, st: Vec<f64>, ps: Vec<f64>, flex: Option<Vec<(f64, f64)>>, steps: usize }
impl Run1<'_> {
    fn go(&mut self, dx: f64, dy: f64) { self.x += dx; self.y += dy; match &mut self.flex { Some(v) => v.push((self.x, self.y)), None => self.pen.m(self.x, self.y) } }
    fn curve(&mut self, v: [f64; 6]) { let (a, b) = (self.x + v[0], self.y + v[1]); let (c, d) = (a + v[2], b + v[3]); self.x = c + v[4]; self.y = d + v[5]; self.pen.c(a, b, c, d, self.x, self.y); }
    fn run(&mut self, b: &[u8], deep: u32) -> bool {
        let mut i = 0;
        while let Some(&c) = b.get(i) {
            i += 1; self.steps += 1;
            if self.steps > 100_000 || deep > 10 { return true; }
            let g = |k: usize| b.get(k).copied().unwrap_or(0) as i32;
            let v = |s: &Self, k: usize| s.st.get(k).copied().unwrap_or(0.0);
            match c {
                32..=246 => { self.st.push(c as f64 - 139.0); continue }
                247..=250 => { self.st.push((c as f64 - 247.0) * 256.0 + g(i) as f64 + 108.0); i += 1; continue }
                251..=254 => { self.st.push(-(c as f64 - 251.0) * 256.0 - g(i) as f64 - 108.0); i += 1; continue }
                255 => { self.st.push((g(i) << 24 | g(i + 1) << 16 | g(i + 2) << 8 | g(i + 3)) as f64); i += 4; continue }
                10 => { let k = self.st.pop().unwrap_or(-1.0); if let Some(s) = self.f.subs.get(&(k as usize)) { if self.run(s, deep + 1) { return true; } } continue }
                11 => return false,
                14 => return true,
                13 => { self.x = v(self, 0); self.y = 0.0; }
                21 => self.go(v(self, 0), v(self, 1)), 22 => self.go(v(self, 0), 0.0), 4 => self.go(0.0, v(self, 0)),
                5 | 6 | 7 => { let (dx, dy) = match c { 5 => (v(self, 0), v(self, 1)), 6 => (v(self, 0), 0.0), _ => (0.0, v(self, 0)) }; self.x += dx; self.y += dy; self.pen.l(self.x, self.y); }
                8 => self.curve([v(self, 0), v(self, 1), v(self, 2), v(self, 3), v(self, 4), v(self, 5)]),
                30 => self.curve([0.0, v(self, 0), v(self, 1), v(self, 2), v(self, 3), 0.0]),
                31 => self.curve([v(self, 0), 0.0, v(self, 1), v(self, 2), 0.0, v(self, 3)]),
                12 => {
                    let op = g(i); i += 1;
                    match op {
                        12 => { let b = self.st.pop().unwrap_or(1.0); let a = self.st.pop().unwrap_or(0.0); self.st.push(a / b); continue }
                        16 => {
                            let which = self.st.pop().unwrap_or(0.0) as i32; let n = self.st.pop().unwrap_or(0.0).max(0.0) as usize;
                            let at = self.st.len().saturating_sub(n); let args = self.st.split_off(at);
                            match which {
                                1 => self.flex = Some(vec![]), 2 => {}
                                0 => { if let Some(f) = self.flex.take() { if let [_, a, b, c, d, e, g] = f[..] { self.pen.c(a.0, a.1, b.0, b.1, c.0, c.1); self.pen.c(d.0, d.1, e.0, e.1, g.0, g.1); } } self.ps = vec![self.y, self.x]; }
                                3 => self.ps = vec![3.0], _ => { self.ps = args; self.ps.reverse(); }
                            }
                            continue
                        }
                        17 => { let p = self.ps.pop().unwrap_or(0.0); self.st.push(p); continue }
                        7 => { self.x = v(self, 0); self.y = v(self, 1); }
                        33 => { self.x = v(self, 0); self.y = v(self, 1); }
                        6 => { // an accent over a letter
                            let (dx, dy, b, a) = (v(self, 1) - v(self, 0), v(self, 2), v(self, 3) as usize, v(self, 4) as usize);
                            let of = |c: usize| super::STANDARD.chars().nth(c.wrapping_sub(0xA1)).or(char::from_u32(c as u32).filter(|c| c.is_ascii()));
                            let name = |c: char| STANDARD.split(' ').find(|n| super::named(n) == Some(c)).unwrap_or("").to_string();
                            if let (Some(b), Some(a)) = (of(b), of(a)) { let k = self.pen.k; let mut o = self.f.outline(&name(b)); let mut t = self.f.outline(&name(a)); for p in t.iter_mut().flatten() { p.0 += dx * k; p.1 += dy * k; } o.append(&mut t); self.pen.out = o; }
                            return true
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            self.st.clear();
        }
        false
    }
}

/// Names that every PostScript font knows, by number.
const STANDARD: &str = include_str!("standard.txt");
