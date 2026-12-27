//! Everything that is painted on the pages of a PDF, in order: outlines,
//! words in their fonts, and pictures. Nothing is made into dots.
use super::glyphs::{Cff, Glyf, One, Outline, Pen, Source};
use super::typeface::{told, Typeface};
use super::*;

pub type P2 = (f64, f64);
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg { M(P2), L(P2), C(P2, P2, P2), Z }
#[derive(Clone, Debug, PartialEq)]
pub enum Paint { No, Flat([u8; 3]), Blend(usize) }
/// A run of colors along a line or around a point.
#[derive(Clone, Debug, PartialEq)]
pub struct Blend { pub round: bool, pub from: P2, pub to: P2, pub r: f64, pub stops: Vec<(f64, [u8; 3])> }
#[derive(Clone, Debug)]
pub struct Shape { pub segs: Vec<Seg>, pub fill: Paint, pub line: Paint, pub thick: f64, pub dash: Vec<f64>, pub cap: u8, pub join: u8, pub even: bool, pub see: [f64; 2], pub clip: Vec<usize> }
#[derive(Clone, Debug)]
pub struct Letters { pub face: usize, pub size: f64, pub m: M, pub chars: Vec<(char, f64)>, pub end: f64, pub fill: Paint, pub see: f64, pub clip: Vec<usize>, pub thick: f64 }
#[derive(Clone, Debug)]
pub struct Photo { pub data: usize, pub m: M, pub see: f64, pub clip: Vec<usize> }
#[derive(Clone, Debug)]
pub enum Item { Shape(Shape), Text(Letters), Photo(Photo) }
#[derive(Default)]
pub struct Sheet { pub w: f64, pub h: f64, pub items: Vec<Item> }
#[derive(Default)]
pub struct Traced { pub pages: Vec<Sheet>, pub faces: Vec<Typeface>, pub pictures: Vec<(Vec<u8>, &'static str)>, pub blends: Vec<Blend>, pub clips: Vec<(Vec<Seg>, bool)>, pub notes: Vec<String>, pub title: String }

/// A font of the PDF: what its codes mean, and where its shapes are.
struct Own { f: Font, src: Option<Source>, three: Option<(Rc<Dict>, Rc<Dict>, M)>, gids: Option<Vec<u8>>, names: HashMap<u32, String>, face: usize, met: HashMap<u32, (usize, char)>, plain: bool, tall: bool }
#[derive(Clone)]
struct St { m: M, fill: Paint, line: Paint, space: [Obj; 2], thick: f64, dash: Vec<f64>, cap: u8, join: u8, see: [f64; 2], clip: Vec<usize>, font: Option<usize>, size: f64, gap: f64, word: f64, wide: f64, lead: f64, up: f64, how: i32 }

struct Run<'f, 'a> { f: &'f File<'a>, out: Traced, fonts: Vec<Own>, known: HashMap<usize, usize>, pics: HashMap<usize, Option<usize>>, items: Vec<Item>, steps: usize, size: [f64; 2] }

fn scale(m: M) -> f64 { (m[0] * m[3] - m[1] * m[2]).abs().sqrt() }
pub fn frame(s: &[Seg]) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut add = |p: &P2| b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)];
    for s in s { match s { Seg::M(p) | Seg::L(p) => add(p), Seg::C(a, c, p) => { add(a); add(c); add(p) } Seg::Z => {} } }
    b
}
/// The box, if these lines are nothing but a box along the axes.
pub fn boxed(s: &[Seg]) -> Option<[f64; 4]> {
    let mut p: Vec<P2> = vec![];
    for (i, s) in s.iter().enumerate() { match s { Seg::M(q) if i == 0 => p.push(*q), Seg::L(q) => p.push(*q), Seg::Z => {} _ => return None } }
    if p.len() == 5 && (p[0].0 - p[4].0).abs() + (p[0].1 - p[4].1).abs() < 1e-3 { p.pop(); }
    if p.len() != 4 { return None; }
    let e = 2e-3;
    let ok = |a: P2, b: P2, c: P2, d: P2| (a.1 - b.1).abs() < e && (b.0 - c.0).abs() < e && (c.1 - d.1).abs() < e && (d.0 - a.0).abs() < e;
    (ok(p[0], p[1], p[2], p[3]) || ok(p[1], p[2], p[3], p[0])).then(|| frame(s))
}

impl Run<'_, '_> {
    fn note(&mut self, s: &str) { if !self.out.notes.iter().any(|n| n == s) { self.out.notes.push(s.into()); } }
    /// Numbers of a color as red, green and blue.
    fn rgb(&mut self, space: &Obj, v: &[f64], res: &Dict, deep: u32) -> Option<[u8; 3]> {
        if deep > 6 { return None; }
        let s = match space { Obj::Name(n) if !matches!(&**n, "DeviceGray" | "DeviceRGB" | "DeviceCMYK" | "G" | "RGB" | "CMYK" | "Pattern") => { let o = self.f.get(self.f.dict(res.get("ColorSpace")).get(n)); if o == Obj::Null { space.clone() } else { o } } o => self.f.get(Some(o)) };
        let Obj::Arr(a) = &s else { return color(v, 0) };
        match &*self.f.name(a.first()) {
            "Separation" | "DeviceN" => { let t = self.sum(a.get(3)?, v)?; self.rgb(a.get(2)?, &t, res, deep + 1) }
            "Indexed" | "I" => {
                let base = a.get(1)?.clone();
                let n = self.parts(&base, res);
                let t = match self.f.get(a.get(3)) { Obj::Str(b) => b, _ => self.f.bytes(a.get(3))? };
                let i = v.first()?.max(0.0) as usize * n;
                let c: Vec<f64> = t.get(i..i + n)?.iter().map(|b| *b as f64 / 255.0).collect();
                self.rgb(&base, &c, res, deep + 1)
            }
            "Lab" => {
                let d = self.f.dict(a.get(1)); let w = self.f.nums(d.get("WhitePoint"));
                let y = (v.first()? + 16.0) / 116.0; let g = |t: f64| if t > 6.0 / 29.0 { t * t * t } else { 3.0 * 36.0 / 841.0 * (t - 4.0 / 29.0) };
                let (x, y, z) = (w.first()? * g(y + v.get(1)? / 500.0), g(y), w.get(2)? * g(y - v.get(2)? / 200.0));
                let e = |c: f64| (if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }).clamp(0.0, 1.0);
                color(&[e(3.1339 * x - 1.6169 * y - 0.4906 * z), e(-0.9788 * x + 1.9161 * y + 0.0335 * z), e(0.0719 * x - 0.2290 * y + 1.4052 * z)], 3)
            }
            _ => color(v, 0),
        }
    }
    fn parts(&self, space: &Obj, res: &Dict) -> usize {
        let s = match space { Obj::Name(n) => { let o = self.f.get(self.f.dict(res.get("ColorSpace")).get(n)); if o == Obj::Null { space.clone() } else { o } } o => self.f.get(Some(o)) };
        match &s { Obj::Name(n) => match &**n { "DeviceRGB" | "RGB" => 3, "DeviceCMYK" | "CMYK" => 4, _ => 1 }, Obj::Arr(a) => match &*self.f.name(a.first()) { "ICCBased" => self.f.num(self.f.dict(a.get(1)).get("N")).unwrap_or(3.0) as usize, "CalRGB" | "Lab" => 3, "DeviceN" => self.f.list(a.get(1)).len(), _ => 1 }, _ => 1 }
    }
    /// A function of a PDF (ISO 32000-2, 7.10), without the kind that is a program.
    fn sum(&mut self, o: &Obj, v: &[f64]) -> Option<Vec<f64>> {
        if let Obj::Arr(a) = self.f.get(Some(o)) { let mut r = vec![]; for f in a { r.extend(self.sum(&f, v)?); } return Some(r); }
        let d = self.f.dict(Some(o));
        let (dom, range) = (self.f.nums(d.get("Domain")), self.f.nums(d.get("Range")));
        let x = v.first()?.clamp(*dom.first()?, *dom.get(1)?);
        match self.f.num(d.get("FunctionType"))? as i32 {
            2 => { let (a, b) = (self.f.nums(d.get("C0")), self.f.nums(d.get("C1"))); let (a, b) = (if a.is_empty() { vec![0.0] } else { a }, if b.is_empty() { vec![1.0] } else { b }); let t = x.powf(self.f.num(d.get("N")).unwrap_or(1.0)); Some(a.iter().zip(&b).map(|(a, b)| a + t * (b - a)).collect()) }
            3 => { let (fs, at, en) = (self.f.list(d.get("Functions")), self.f.nums(d.get("Bounds")), self.f.nums(d.get("Encode"))); let k = at.iter().take_while(|b| x >= **b).count().min(fs.len().checked_sub(1)?); let a = if k == 0 { dom[0] } else { at[k - 1] }; let b = at.get(k).copied().unwrap_or(dom[1]); let (e0, e1) = (*en.get(2 * k)?, *en.get(2 * k + 1)?); self.sum(&fs[k], &[if b > a { e0 + (x - a) / (b - a) * (e1 - e0) } else { e0 }]) }
            0 => {
                let (size, bits, n) = (self.f.nums(d.get("Size")), self.f.num(d.get("BitsPerSample"))? as usize, range.len() / 2);
                if size.len() != 1 || bits != 8 { return None; }
                let b = self.f.bytes(Some(o))?; let last = size[0] - 1.0;
                let t = (x - dom[0]) / (dom[1] - dom[0]) * last; let (i, k) = (t.floor(), t.fract());
                (0..n).map(|c| { let g = |i: f64| b.get(i.min(last) as usize * n + c).map(|v| *v as f64 / 255.0); let v = g(i)? * (1.0 - k) + g(i + 1.0)? * k; Some(range[2 * c] + v * (range[2 * c + 1] - range[2 * c])) }).collect()
            }
            _ => { self.note("a color that is worked out by a program inside the PDF: a gray near it was taken"); Some(vec![1.0 - x]) }
        }
    }
    fn blend(&mut self, o: &Obj, m: M, res: &Dict) -> Option<Paint> {
        let d = self.f.dict(Some(o));
        let kind = self.f.num(d.get("ShadingType"))? as i32;
        let c = self.f.nums(d.get("Coords"));
        if !matches!(kind, 2 | 3) || c.len() < if kind == 2 { 4 } else { 6 } { self.note("a shade of a kind that SVG doesn't have"); return None; }
        let dom = { let v = self.f.nums(d.get("Domain")); if v.len() == 2 { v } else { vec![0.0, 1.0] } };
        let space = d.get("ColorSpace").or_else(|| d.get("CS")).cloned().unwrap_or(Obj::Null);
        let f = d.get("Function")?.clone();
        // Where the colors turn is found by looking at many places and leaving out those between.
        let mut all = vec![];
        for i in 0..=64 { let t = i as f64 / 64.0; let v = self.sum(&f, &[dom[0] + t * (dom[1] - dom[0])])?; all.push((t, self.rgb(&space, &v, res, 0)?)); }
        let mut stops = vec![all[0]]; let mut a = 0;
        while a < 64 { let mut z = 64; while z > a + 1 { if (a + 1..z).all(|k| { let t = (k - a) as f64 / (z - a) as f64; (0..3).all(|c| (all[a].1[c] as f64 * (1.0 - t) + all[z].1[c] as f64 * t - all[k].1[c] as f64).abs() < 1.6) }) { break; } z -= 1; } stops.push(all[z]); a = z; }
        let b = if kind == 2 { Blend { round: false, from: on(m, c[0], c[1]), to: on(m, c[2], c[3]), r: 0.0, stops } } else {
            let (inner, outer) = if c[5] >= c[2] { ((c[0], c[1], c[2]), (c[3], c[4], c[5])) } else { stops.reverse(); stops.iter_mut().for_each(|s| s.0 = 1.0 - s.0); ((c[3], c[4], c[5]), (c[0], c[1], c[2])) };
            if inner.2 > 0.0 { let k = inner.2 / outer.2; stops.iter_mut().for_each(|s| s.0 = k + s.0 * (1.0 - k)); }
            Blend { round: true, from: on(m, outer.0, outer.1), to: on(m, inner.0, inner.1), r: outer.2 * scale(m), stops }
        };
        let i = self.out.blends.iter().position(|x| *x == b).unwrap_or_else(|| { self.out.blends.push(b); self.out.blends.len() - 1 });
        Some(Paint::Blend(i))
    }
    fn paint(&mut self, a: &[Obj], v: &[f64], space: &Obj, base: M, res: &Dict) -> Paint {
        if let Some(Obj::Name(n)) = a.last() {
            let o = self.f.dict(res.get("Pattern")).get(n).cloned().unwrap_or(Obj::Null);
            let d = self.f.dict(Some(&o));
            if self.f.num(d.get("PatternType")) == Some(2.0) { let p = self.f.nums(d.get("Matrix")); let m = if p.len() == 6 { mul([p[0], p[1], p[2], p[3], p[4], p[5]], base) } else { base }; let s = d.get("Shading").cloned().unwrap_or(Obj::Null); return self.blend(&s, m, res).unwrap_or(Paint::Flat([128; 3])); }
            self.note("a pattern of tiles: a gray was taken"); return Paint::Flat([200; 3]);
        }
        self.rgb(space, v, res, 0).map_or(Paint::Flat([0; 3]), Paint::Flat)
    }
    fn font(&mut self, res: &Dict, n: &str) -> Option<usize> {
        let d = self.f.dict(self.f.dict(res.get("Font")).get(n));
        if d.is_empty() { return None; }
        let key = Rc::as_ptr(&d) as *const u8 as usize;
        if let Some(i) = self.known.get(&key) { return Some(*i); }
        let (f, name) = Font::new(self.f, &d);
        let kid = if f.wide { self.f.dict(self.f.list(d.get("DescendantFonts")).first()) } else { d.clone() };
        let about = self.f.dict(kid.get("FontDescriptor"));
        let file = |k: &str| self.f.bytes(about.get(k));
        let kind = self.f.name(d.get("Subtype"));
        let src = file("FontFile2").and_then(Glyf::new).map(Source::Glyf).or_else(|| file("FontFile3").and_then(|b| if b.starts_with(&[0, 1, 0, 0]) { Glyf::new(b).map(Source::Glyf) } else { Cff::new(b).map(Source::Cff) })).or_else(|| file("FontFile").and_then(One::new).map(Source::One));
        let three = (kind == "Type3").then(|| { let m = self.f.nums(d.get("FontMatrix")); (self.f.dict(d.get("CharProcs")), self.f.dict(d.get("Resources")), if m.len() == 6 { [m[0], m[1], m[2], m[3], m[4], m[5]] } else { [0.001, 0.0, 0.0, 0.001, 0.0, 0.0] }) });
        let mut names = HashMap::new();
        if let Obj::Dict(e) = self.f.get(d.get("Encoding")) { let mut at = 0; for x in self.f.list(e.get("Differences")) { match self.f.get(Some(&x)) { Obj::Num(n) => at = n as u32, Obj::Name(n) => { names.insert(at, n); at += 1; } _ => {} } } }
        let full = if name.is_empty() { self.f.name(about.get("FontName")) } else { name.clone() };
        let (family, mut weight, lean) = told(&full);
        let style = self.f.num(about.get("Flags")).unwrap_or(0.0) as u32;
        if weight == 400 && f.bold { weight = 700; }
        let italic = lean || style & 64 != 0 && src.is_some();
        let plain = src.is_none() && three.is_none();
        let family = if plain { let l = family.to_lowercase(); if l.contains("courier") || l.contains("mono") { "mono".into() } else if l.contains("times") || l.contains("serif") && !l.contains("sans") || l.contains("roman") { "serif".into() } else { if !l.contains("helvetica") && !l.contains("arial") { self.note(&format!("the font {family} isn't inside this PDF: sans was taken")); } "sans".into() } } else { family };
        let bold = weight >= 600 && !family.contains(' ') || weight == 700;
        let face = self.out.faces.iter().position(|t| t.family == family && t.bold == bold && t.italic == italic).unwrap_or_else(|| { let g = |k: &str| self.f.num(about.get(k)).unwrap_or(0.0) / 1000.0; self.out.faces.push(Typeface { family, bold, italic, weight, up: g("Ascent"), down: g("Descent"), ..Typeface::default() }); self.out.faces.len() - 1 });
        let gids = self.f.bytes(kid.get("CIDToGIDMap"));
        let tall = self.f.name(d.get("Encoding")).ends_with("-V");
        if f.wide && !self.f.name(d.get("Encoding")).starts_with("Identity") { self.note("a font with a table of codes of its own: some letters may be wrong"); }
        self.fonts.push(Own { f, src, three, gids, names, face, met: HashMap::new(), plain, tall });
        self.known.insert(key, self.fonts.len() - 1);
        Some(self.fonts.len() - 1)
    }
    /// The outline of a letter that is a drawing.
    fn drawn(&mut self, code: u32, i: usize) -> Outline {
        let Some((procs, _, m)) = self.fonts[i].three.clone() else { return vec![] };
        let Some(b) = self.fonts[i].names.get(&code).and_then(|n| self.f.bytes(procs.get(n))) else { return vec![] };
        let (mut l, mut a, mut pen, mut m, mut st, mut done, mut cur) = (Lex { b: &b, i: 0 }, vec![], Pen::new(1.0), m, vec![], vec![], (0.0, 0.0));
        while let Some(o) = l.next(false, 0) {
            let Obj::Op(op) = &o else { if let Obj::Num(n) = o { a.push(n); } continue };
            let p = |k: usize, m: M| on(m, a.get(k).copied().unwrap_or(0.0), a.get(k + 1).copied().unwrap_or(0.0));
            match &**op {
                "cm" if a.len() == 6 => m = mul([a[0], a[1], a[2], a[3], a[4], a[5]], m), "q" => st.push(m), "Q" => m = st.pop().unwrap_or(m),
                "m" => { let q = p(0, m); pen.m(q.0, q.1); cur = q; } "l" => { let q = p(0, m); pen.l(q.0, q.1); cur = q; }
                "c" => { let (x, y, z) = (p(0, m), p(2, m), p(4, m)); pen.c(x.0, x.1, y.0, y.1, z.0, z.1); cur = z; } "v" => { let (y, z) = (p(0, m), p(2, m)); pen.c(cur.0, cur.1, y.0, y.1, z.0, z.1); cur = z; } "y" => { let (x, z) = (p(0, m), p(2, m)); pen.c(x.0, x.1, z.0, z.1, z.0, z.1); cur = z; }
                "re" if a.len() >= 4 => { let q = [(a[0], a[1]), (a[0] + a[2], a[1]), (a[0] + a[2], a[1] + a[3]), (a[0], a[1] + a[3])].map(|p| on(m, p.0, p.1)); pen.m(q[0].0, q[0].1); for q in &q[1..] { pen.l(q.0, q.1); } }
                "f" | "F" | "f*" | "B" | "b" => done.append(&mut pen.out), "n" => pen.out.clear(),
                "BI" | "Do" => { self.note("letters that are pictures were left out"); break }
                "S" | "s" => { self.note("letters drawn with lines were left out"); pen.out.clear(); }
                _ => {}
            }
            a.clear();
        }
        done
    }
    /// The letter that a code stands for, with its shape kept in the font.
    fn letter(&mut self, i: usize, code: u32) -> (usize, char) {
        if let Some(c) = self.fonts[i].met.get(&code) { return *c; }
        let o = &self.fonts[i];
        let said = o.f.says(code);
        let mut cs = said.chars();
        let one = match (cs.next(), cs.next()) { (Some('\u{a0}' | '\u{2002}'..='\u{200a}' | '\t' | '\n' | '\r' | '\u{3}'), None) => Some(' '), (Some('\u{ad}'), None) => Some('-'), (Some(c), None) if c != '\u{fffd}' && !c.is_control() => Some(c), (Some(_), Some(_)) => match &*said { "fi" => Some('ﬁ'), "fl" => Some('ﬂ'), "ff" => Some('ﬀ'), "ffi" => Some('ﬃ'), "ffl" => Some('ﬄ'), _ => None }, _ => None };
        let many = if said.chars().count() > 1 && !said.contains('\u{fffd}') { Some(said.clone()) } else { None };
        let wide = o.f.width(code);
        if o.plain { let c = (o.face, one.unwrap_or(' ')); self.fonts[i].met.insert(code, c); return c; }
        let shape = match &o.src {
            Some(Source::Glyf(g)) => if o.f.wide { g.outline(match &o.gids { Some(m) => (*m.get(2 * code as usize).unwrap_or(&0) as usize) << 8 | *m.get(2 * code as usize + 1).unwrap_or(&0) as usize, None => code as usize }) } else { g.outline(g.of_code(code, o.f.letters.get(code as usize).copied().filter(|c| *c != '\u{fffd}'), o.names.get(&code).map(|s| &**s))) },
            Some(Source::Cff(c)) => if o.f.wide { c.outline(match &c.cids { Some(m) => m.get(&code).copied().unwrap_or(0), None => code as usize }) } else { let g = o.names.get(&code).and_then(|n| c.names.get(n)).copied().or_else(|| c.codes.get(&code).copied()).or_else(|| { let l = *o.f.letters.get(code as usize)?; c.names.iter().find(|(n, _)| named(n) == Some(l)).map(|n| *n.1) }).unwrap_or(0); c.outline(g) },
            Some(Source::One(f)) => { let n = o.names.get(&code).cloned().or_else(|| f.codes.get(&code).cloned()).filter(|n| f.has(n)).unwrap_or_default(); f.outline(&n) }
            None => self.drawn(code, i),
        };
        // A shape without a name still is a shape. What shows nothing is a space.
        let one = if one.is_none() && shape.is_empty() { Some(' ') } else { one };
        // Fonts from TeX give the names of their letters, which says more than the number.
        let one = if matches!(self.fonts[i].src, Some(Source::One(_))) && !self.fonts[i].f.says.contains_key(&code) { let o = &self.fonts[i]; let n = o.names.get(&code).cloned().or_else(|| if let Some(Source::One(f)) = &o.src { f.codes.get(&code).cloned() } else { None }); n.and_then(|n| match &*n { "fi" => Some('ﬁ'), "fl" => Some('ﬂ'), "ff" => Some('ﬀ'), "ffi" => Some('ﬃ'), "ffl" => Some('ﬄ'), n => named(n) }).or(one) } else { one };
        let mut face = self.fonts[i].face;
        let c = match one {
            Some(' ') if shape.is_empty() => { self.out.faces[face].letters.entry(32).or_insert((vec![], wide)); ' ' }
            None => self.out.faces[face].nameless(shape, wide),
            // The same letter with two shapes: the other one goes into a sister of the font, so that words stay words.
            Some(c) => { let first = self.out.faces[face].family.clone(); let mut k = 1; loop {
                if self.out.faces[face].takes(c, &shape, wide) || k > 9 { break c; }
                k += 1; let name = format!("{first} {k}"); let (b, l) = (self.out.faces[face].bold, self.out.faces[face].italic);
                face = match self.out.faces.iter().position(|f| f.family == name && f.bold == b && f.italic == l) { Some(p) => p, None => { let f = &self.out.faces[face]; let n = Typeface { family: name, bold: b, italic: l, weight: f.weight, up: f.up, down: f.down, ..Typeface::default() }; self.out.faces.push(n); self.out.faces.len() - 1 } };
            } }
        };
        let own = many.or_else(|| [('ﬁ', "fi"), ('ﬂ', "fl"), ('ﬀ', "ff"), ('ﬃ', "ffi"), ('ﬄ', "ffl")].iter().find(|x| x.0 == c).map(|x| x.1.to_string()));
        if let Some(s) = own { self.out.faces[face].joined.insert(c, s); }
        self.fonts[i].met.insert(code, (face, c));
        (face, c)
    }
    fn text(&mut self, b: &[u8], s: &St, tm: &mut M) {
        let Some(i) = s.font else { return };
        let (wide, tall) = (self.fonts[i].f.wide, self.fonts[i].tall);
        if tall { self.note("text that runs from top to bottom"); }
        for c in b.chunks(if wide { 2 } else { 1 }) {
            let code = c.iter().fold(0u32, |a, b| a << 8 | *b as u32);
            let (face, l) = self.letter(i, code);
            let w = self.fonts[i].f.width(code) * s.size;
            // One step along the line, one upwards, and where the letter stands.
            let m = mul([s.wide, 0.0, 0.0, 1.0, 0.0, s.up], mul(*tm, s.m));
            let on_x = (w + s.gap + if c == [32] { s.word } else { 0.0 }) * s.wide;
            *tm = mul([1.0, 0.0, 0.0, 1.0, on_x, 0.0], *tm);
            if s.how == 3 || s.how == 7 { continue; }
            let k = m[2].hypot(m[3]);
            if k == 0.0 || s.size == 0.0 { continue; }
            // Along the line in points of the page; the matrix holds direction and form only.
            let dir = (m[0] / k, m[1] / k); let len = dir.0.hypot(dir.1);
            let unit = [m[0] / k, m[1] / k, -m[2] / k, -m[3] / k, 0.0, 0.0];
            let (x, y) = (m[4], m[5]);
            let (fill, thick) = if s.how == 1 { (s.line.clone(), s.thick * scale(s.m)) } else { (s.fill.clone(), if s.how == 2 { s.thick * scale(s.m) } else { 0.0 }) };
            let size = (s.size.abs() * k * 1000.0).round() / 1000.0;
            if let Some(Item::Text(p)) = self.items.last_mut() {
                let same = p.face == face && (p.size - size).abs() < 0.01 && p.fill == fill && p.see == s.see[0] && p.clip == s.clip && (0..4).all(|i| (p.m[i] - unit[i]).abs() < 1e-3);
                if same {
                    let (dx, dy) = (x - p.m[4], y - p.m[5]);
                    let (along, off) = ((dx * dir.0 + dy * dir.1) / len / len, (-dx * dir.1 + dy * dir.0) / len);
                    if off.abs() < 0.02 * size && along - p.end > -0.4 * size && along - p.end < 0.9 * size { p.chars.push((l, along)); p.end = along + w * k; continue; }
                }
            }
            if l == ' ' { continue; }
            self.items.push(Item::Text(Letters { face, size, m: [unit[0], unit[1], unit[2], unit[3], x, y], chars: vec![(l, 0.0)], end: w * k, fill, see: s.see[0], clip: s.clip.clone(), thick }));
        }
    }
    fn dots(&mut self, d: &Rc<Dict>, raw: &[u8], res: &Dict, fill: &Paint) -> Option<(Vec<u8>, &'static str)> {
        let g = |k: &str, s: &str| d.get(k).or_else(|| d.get(s));
        let (w, h) = (self.f.num(g("Width", "W"))? as usize, self.f.num(g("Height", "H"))? as usize);
        if w == 0 || h == 0 || w * h > 60_000_000 { return None; }
        let how: Vec<String> = match self.f.get(g("Filter", "F")) { Obj::Arr(a) => a.iter().map(|o| self.f.name(Some(o))).collect(), Obj::Name(n) => vec![n], _ => vec![] };
        let last = how.last().map_or("", |s| &**s).to_string();
        let mask = self.f.get(g("ImageMask", "IM")) == Obj::Bool(true);
        let turned = self.f.nums(g("Decode", "D"));
        let veil = if let Obj::Stream(md, a, z, id) = self.f.get(d.get("SMask")) { let (mw, mh) = (self.f.num(md.get("Width"))? as usize, self.f.num(md.get("Height"))? as usize); let bits = self.f.num(md.get("BitsPerComponent")).unwrap_or(8.0) as usize; self.f.unpack(&md, &self.f.raw(a, z, id)).and_then(|b| spread(&b, mw, mh, 1, bits)).map(|b| (b, mw, mh)) } else if let Obj::Stream(md, a, z, id) = self.f.get(d.get("Mask")) { let (mw, mh) = (self.f.num(md.get("Width"))? as usize, self.f.num(md.get("Height"))? as usize); let no = self.f.nums(md.get("Decode")).first() == Some(&1.0); self.f.unpack(&md, &self.f.raw(a, z, id)).and_then(|b| spread(&b, mw, mh, 1, 1)).map(|b| (b.iter().map(|v| if (*v > 0) == no { 255 } else { 0 }).collect(), mw, mh)) } else { None };
        if last == "DCTDecode" || last == "DCT" {
            // What was packed before it comes off, the picture itself stays as it is.
            let mut b = raw.to_vec();
            if how.len() > 1 { let mut only = Dict::new(); only.insert("Filter".into(), Obj::Arr(how[..how.len() - 1].iter().map(|n| Obj::Name(n.clone())).collect())); b = self.f.unpack(&only, raw)?; }
            if veil.is_some() { self.note("a photo with see-through parts is shown without them"); }
            if self.parts(g("ColorSpace", "CS").unwrap_or(&Obj::Null), res) == 4 { self.note("a photo in printing colors (CMYK): its colors may differ"); }
            return Some((b, "jpeg"));
        }
        if matches!(&*last, "JPXDecode" | "CCITTFaxDecode" | "CCF" | "JBIG2Decode") { self.note(&format!("a picture packed as {last} was left out")); return None; }
        let b = self.f.unpack(d, raw)?;
        let bits = if mask { 1 } else { self.f.num(g("BitsPerComponent", "BPC")).unwrap_or(8.0) as usize };
        if mask {
            let v = spread(&b, w, h, 1, 1)?; let c = if let Paint::Flat(c) = fill { *c } else { [0; 3] }; let no = turned.first() == Some(&1.0);
            return Some((crate::deflate::png_see_through(w, h, &v.iter().flat_map(|v| [c[0], c[1], c[2], if (*v > 0) == no { 255 } else { 0 }]).collect::<Vec<_>>()), "png"));
        }
        let space = g("ColorSpace", "CS").cloned().unwrap_or(Obj::Name("DeviceGray".into()));
        let named = match &space { Obj::Name(n) => { let o = self.f.get(self.f.dict(res.get("ColorSpace")).get(n)); if o == Obj::Null { space.clone() } else { o } } o => self.f.get(Some(o)) };
        let n = self.parts(&named, res);
        let v = if let Obj::Arr(a) = &named { if matches!(&*self.f.name(a.first()), "Indexed" | "I") { spread_raw(&b, w, h, 1, bits)? } else { spread(&b, w, h, n, bits)? } } else { spread(&b, w, h, n, bits)? };
        let index = matches!(&named, Obj::Arr(a) if matches!(&*self.f.name(a.first()), "Indexed" | "I"));
        let mut met: HashMap<[u8; 4], [u8; 3]> = HashMap::new();
        let mut rgb = Vec::with_capacity(w * h * 3);
        let flip = turned.first() == Some(&1.0) && !index;
        let simple = n == 3 && matches!(&named, Obj::Name(_)) || matches!(&named, Obj::Arr(a) if n == 3 && self.f.name(a.first()) == "ICCBased");
        for p in v.chunks_exact(if index { 1 } else { n }) {
            if simple && !flip { rgb.extend_from_slice(p); continue; }
            let mut k = [0; 4]; for (a, b) in k.iter_mut().zip(p) { *a = if flip { 255 - *b } else { *b }; }
            let c = match met.get(&k) { Some(c) => *c, None => { let x: Vec<f64> = k[..p.len().min(4)].iter().map(|v| if index { *v as f64 } else { *v as f64 / 255.0 }).collect(); let c = self.rgb(&named, &x, res, 0).unwrap_or([128; 3]); met.insert(k, c); c } };
            rgb.extend(c);
        }
        Some((match veil {
            Some((a, mw, mh)) => { let mut o = Vec::with_capacity(w * h * 4); let (w2, h2) = if mw * mh > w * h { (mw, mh) } else { (w, h) }; for y in 0..h2 { for x in 0..w2 { let i = (y * h / h2 * w + x * w / w2) * 3; o.extend_from_slice(rgb.get(i..i + 3)?); o.push(*a.get(y * mh / h2 * mw + x * mw / w2)?); } } crate::deflate::png_see_through(w2, h2, &o) }
            None => crate::deflate::png(w, h, &rgb),
        }, "png"))
    }
    fn go(&mut self, code: &[u8], res: &Rc<Dict>, start: St, deep: u32, base: M) {
        let (mut s, mut saved, mut tm, mut lm) = (start, vec![], ONE, ONE);
        let mut l = Lex { b: code, i: 0 };
        let (mut a, mut path, mut cur, mut cut): (Vec<Obj>, Vec<Seg>, P2, Option<bool>) = (vec![], vec![], (0.0, 0.0), None);
        while let Some(o) = l.next(false, 0) {
            let Obj::Op(op) = &o else { a.push(o); if a.len() > 100_000 { a.clear(); } continue };
            self.steps += 1;
            if self.steps > 5_000_000 { return; }
            let v: Vec<f64> = a.iter().filter_map(|o| if let Obj::Num(n) = o { Some(*n) } else { None }).collect();
            let n = |i: usize| v.get(i).copied().unwrap_or(0.0);
            let p = |i: usize| on(s.m, n(i), n(i + 1));
            match &**op {
                "q" => if saved.len() < 500 { saved.push(s.clone()) }, "Q" => if let Some(o) = saved.pop() { s = o },
                "cm" if v.len() == 6 => s.m = mul([v[0], v[1], v[2], v[3], v[4], v[5]], s.m),
                "w" => s.thick = n(0), "J" => s.cap = n(0) as u8, "j" => s.join = n(0) as u8,
                "d" => s.dash = if let Some(Obj::Arr(d)) = a.first() { d.iter().filter_map(|o| if let Obj::Num(n) = o { Some(*n) } else { None }).collect() } else { vec![] },
                "gs" => if let Some(Obj::Name(g)) = a.first() {
                    let d = self.f.dict(self.f.dict(res.get("ExtGState")).get(g));
                    let num = |k: &str| self.f.num(d.get(k));
                    if let Some(x) = num("ca") { s.see[0] = x; } if let Some(x) = num("CA") { s.see[1] = x; } if let Some(x) = num("LW") { s.thick = x; } if let Some(x) = num("LC") { s.cap = x as u8; } if let Some(x) = num("LJ") { s.join = x as u8; }
                    if let Obj::Arr(f) = self.f.get(d.get("D")) { s.dash = self.f.nums(f.first()); }
                    if let Obj::Arr(f) = self.f.get(d.get("Font")) { if let Some(x) = self.f.num(f.get(1)) { s.size = x; } }
                    if matches!(self.f.get(d.get("SMask")), Obj::Dict(_)) { self.note("something that fades out by a mask is shown without it"); }
                    if !matches!(&*self.f.name(d.get("BM")), "" | "Normal" | "Compatible") { self.note("colors that mix with what is below them are laid over it"); }
                },
                "g" | "rg" | "k" | "G" | "RG" | "K" => { let i = op.chars().next().is_some_and(char::is_uppercase) as usize; s.space[i] = Obj::Name(["", "DeviceGray", "", "DeviceRGB", "DeviceCMYK"].get(v.len()).unwrap_or(&"").to_string()); let c = color(&v, 0).map_or(Paint::Flat([0; 3]), Paint::Flat); if i == 0 { s.fill = c } else { s.line = c } }
                "cs" | "CS" => { let i = (op == "CS") as usize; s.space[i] = a.first().cloned().unwrap_or(Obj::Null); let c = Paint::Flat([0; 3]); if i == 0 { s.fill = c } else { s.line = c } }
                "sc" | "scn" => { let sp = s.space[0].clone(); s.fill = self.paint(&a, &v, &sp, base, res) } "SC" | "SCN" => { let sp = s.space[1].clone(); s.line = self.paint(&a, &v, &sp, base, res) }
                "BT" => { tm = ONE; lm = ONE; }
                "Tf" => { s.size = v.last().copied().unwrap_or(0.0); if let Some(Obj::Name(n)) = a.first() { s.font = self.font(res, n); } }
                "Tc" => s.gap = n(0), "Tw" => s.word = n(0), "Tz" => s.wide = n(0) / 100.0, "TL" => s.lead = n(0), "Ts" => s.up = n(0), "Tr" => s.how = n(0) as i32,
                "Td" | "TD" => { if op == "TD" { s.lead = -n(1); } lm = mul([1.0, 0.0, 0.0, 1.0, n(0), n(1)], lm); tm = lm; }
                "Tm" if v.len() == 6 => { lm = [v[0], v[1], v[2], v[3], v[4], v[5]]; tm = lm; }
                "T*" => { lm = mul([1.0, 0.0, 0.0, 1.0, 0.0, -s.lead], lm); tm = lm; }
                "Tj" | "'" | "\"" => { if op == "\"" { s.word = n(0); s.gap = n(1); } if op != "Tj" { lm = mul([1.0, 0.0, 0.0, 1.0, 0.0, -s.lead], lm); tm = lm; } if let Some(Obj::Str(b)) = a.last() { let b = b.clone(); self.text(&b, &s, &mut tm); } }
                "TJ" => if let Some(Obj::Arr(l)) = a.first() { for o in l.clone() { match o { Obj::Str(b) => self.text(&b, &s, &mut tm), Obj::Num(n) => tm = mul([1.0, 0.0, 0.0, 1.0, -n / 1000.0 * s.size * s.wide, 0.0], tm), _ => {} } } },
                "re" if v.len() >= 4 => { let q = |x: f64, y: f64| on(s.m, x, y); path.extend([Seg::M(q(v[0], v[1])), Seg::L(q(v[0] + v[2], v[1])), Seg::L(q(v[0] + v[2], v[1] + v[3])), Seg::L(q(v[0], v[1] + v[3])), Seg::Z]); cur = q(v[0], v[1]); }
                "m" => { cur = p(0); path.push(Seg::M(cur)); } "l" => { cur = p(0); path.push(Seg::L(cur)); }
                "c" => { path.push(Seg::C(p(0), p(2), p(4))); cur = p(4); } "v" => { path.push(Seg::C(cur, p(0), p(2))); cur = p(2); } "y" => { path.push(Seg::C(p(0), p(2), p(2))); cur = p(2); }
                "h" => path.push(Seg::Z), "W" => cut = Some(false), "W*" => cut = Some(true),
                "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "S" | "s" | "n" => {
                    if matches!(&**op, "b" | "b*" | "s") { path.push(Seg::Z); }
                    if op != "n" && !path.is_empty() {
                        let k = scale(s.m);
                        let fill = if op.eq_ignore_ascii_case("s") { Paint::No } else { s.fill.clone() };
                        let line = if matches!(op.chars().next(), Some('B' | 'b' | 'S' | 's')) { s.line.clone() } else { Paint::No };
                        self.items.push(Item::Shape(Shape { segs: path.clone(), fill, line, thick: (s.thick * k).max(0.1), dash: s.dash.iter().map(|d| d * k).collect(), cap: s.cap, join: s.join, even: op.ends_with('*'), see: s.see, clip: s.clip.clone() }));
                    }
                    if let Some(e) = cut.take() { let c = (std::mem::take(&mut path), e); let i = self.out.clips.iter().rposition(|x| *x == c).unwrap_or_else(|| { self.out.clips.push(c); self.out.clips.len() - 1 }); if !s.clip.contains(&i) { s.clip.push(i); } }
                    path.clear();
                }
                "sh" => if let Some(Obj::Name(n)) = a.first() { let o = self.f.dict(res.get("Shading")).get(n).cloned().unwrap_or(Obj::Null); if let Some(f) = self.blend(&o, s.m, res) {
                    let segs = s.clip.last().map(|c| self.out.clips[*c].0.clone()).unwrap_or_else(|| { let [w, h] = self.size; vec![Seg::M((0.0, 0.0)), Seg::L((w, 0.0)), Seg::L((w, h)), Seg::L((0.0, h)), Seg::Z] });
                    self.items.push(Item::Shape(Shape { segs, fill: f, line: Paint::No, thick: 0.0, dash: vec![], cap: 0, join: 0, even: false, see: s.see, clip: s.clip.clone() })); } },
                "Do" => if let Some(Obj::Name(n)) = a.first() {
                    let o = self.f.dict(res.get("XObject")).get(n).cloned(); let got = self.f.get(o.as_ref()); let d = self.f.dict(o.as_ref());
                    match &*self.f.name(d.get("Subtype")) {
                        "Form" if deep < 14 => if let Some(b) = self.f.bytes(o.as_ref()) {
                            let m = self.f.nums(d.get("Matrix")); let mut inner = s.clone();
                            if m.len() == 6 { inner.m = mul([m[0], m[1], m[2], m[3], m[4], m[5]], s.m); }
                            let bb = self.f.nums(d.get("BBox"));
                            if bb.len() == 4 { let q = |x: f64, y: f64| on(inner.m, x, y); let c = (vec![Seg::M(q(bb[0], bb[1])), Seg::L(q(bb[2], bb[1])), Seg::L(q(bb[2], bb[3])), Seg::L(q(bb[0], bb[3])), Seg::Z], false); let i = self.out.clips.iter().rposition(|x| *x == c).unwrap_or_else(|| { self.out.clips.push(c); self.out.clips.len() - 1 }); if !inner.clip.contains(&i) { inner.clip.push(i); } }
                            let r = if d.contains_key("Resources") { self.f.dict(d.get("Resources")) } else { res.clone() }; let m = inner.m;
                            self.go(&b, &r, inner, deep + 1, m);
                        },
                        "Image" => if let Obj::Stream(d, x, z, id) = got {
                            let i = match self.pics.get(&x) { Some(i) => *i, None => { let raw = self.f.raw(x, z, id).to_vec(); let i = self.dots(&d, &raw, res, &s.fill).map(|p| self.kept(p)); self.pics.insert(x, i); i } };
                            if let Some(i) = i { self.items.push(Item::Photo(Photo { data: i, m: s.m, see: s.see[0], clip: s.clip.clone() })); }
                        },
                        _ => {}
                    }
                },
                "BI" => {
                    let mut d = Dict::new();
                    while let Some(k) = l.next(false, 0) { match k { Obj::Name(k) => { if let Some(v) = l.next(false, 0) { d.insert(k, v); } } _ => break } }
                    let from = l.i + 1;
                    if let Some(q) = code.get(from..).and_then(|c| c.windows(4).position(|w| white(w[0]) && &w[1..3] == b"EI" && ends(w[3])).or_else(|| c.ends_with(b"EI").then(|| c.len() - 3))) { l.i = from + q + 3; let raw = code[from..from + q].to_vec(); let d = Rc::new(d); if let Some(p) = self.dots(&d, &raw, res, &s.fill) { let i = self.kept(p); self.items.push(Item::Photo(Photo { data: i, m: s.m, see: s.see[0], clip: s.clip.clone() })); } }
                }
                _ => {}
            }
            a.clear();
        }
    }
    fn kept(&mut self, p: (Vec<u8>, &'static str)) -> usize { self.out.pictures.iter().position(|x| x.0 == p.0).unwrap_or_else(|| { self.out.pictures.push(p); self.out.pictures.len() - 1 }) }
}
/// Samples of any depth as they are.
fn spread_raw(b: &[u8], w: usize, h: usize, n: usize, bits: usize) -> Option<Vec<u8>> {
    let row = (w * n * bits).div_ceil(8);
    if bits == 8 { return b.get(..row * h).map(<[u8]>::to_vec); }
    if bits == 16 { return Some(b.get(..row * h)?.chunks_exact(2).map(|p| p[0]).collect()); }
    let mut o = Vec::with_capacity(w * h * n);
    for y in 0..h { let r = b.get(y * row..(y + 1) * row)?; for x in 0..w * n { o.push(r[x * bits / 8] >> (8 - bits - x * bits % 8) & ((1u16 << bits) - 1) as u8); } }
    Some(o)
}
/// The same, stretched to a byte.
fn spread(b: &[u8], w: usize, h: usize, n: usize, bits: usize) -> Option<Vec<u8>> { let mut v = spread_raw(b, w, h, n, bits)?; if bits < 8 { let k = 255 / ((1u16 << bits) - 1); v.iter_mut().for_each(|x| *x = (*x as u16 * k) as u8); } Some(v) }

pub fn trace(b: &[u8]) -> Result<Traced, String> {
    let f = File::new(b)?;
    let mut r = Run { f: &f, out: Traced::default(), fonts: vec![], known: HashMap::new(), pics: HashMap::new(), items: vec![], steps: 0, size: [0.0; 2] };
    sheets(&f, &mut |code, res, m, size| {
        r.size = size; r.steps = 0;
        let s = St { m, fill: Paint::Flat([0; 3]), line: Paint::Flat([0; 3]), space: [Obj::Name("DeviceGray".into()), Obj::Name("DeviceGray".into())], thick: 1.0, dash: vec![], cap: 0, join: 0, see: [1.0; 2], clip: vec![], font: None, size: 0.0, gap: 0.0, word: 0.0, wide: 1.0, lead: 0.0, up: 0.0, how: 0 };
        r.go(code, &res, s, 0, m);
        let items = std::mem::take(&mut r.items);
        r.out.pages.push(Sheet { w: size[0], h: size[1], items });
    })?;
    if let (None, Some(i)) = (&f.key, f.tops.iter().rev().map(|t| f.dict(t.get("Info"))).find(|d| !d.is_empty())) { if let Obj::Str(s) = f.get(i.get("Title")) { r.out.title = words_of(&s).trim().to_string(); } }
    let mut out = r.out;
    // Programs put a space behind words, so every font has one.
    let own: Vec<bool> = out.faces.iter().map(|f| f.letters.contains_key(&32)).collect();
    // Old programs often leave spaces out and just go on further to the right.
    for p in &mut out.pages { for i in &mut p.items { if let Item::Text(t) = i {
        let f = &mut out.faces[t.face]; let plain = f.letters.is_empty();
        let mut o: Vec<(char, f64)> = Vec::with_capacity(t.chars.len() + 8);
        for (c, x) in std::mem::take(&mut t.chars) {
            if let Some((b, y)) = o.last().copied() { if !plain && b != ' ' && c != ' ' { let end = y + f.advance(b) * t.size; let gap = (x - end) / t.size; if gap > 0.13 { f.letters.entry(32).or_insert((vec![], gap)); o.push((' ', end)); } } }
            // Joined letters are said one by one, as wide as they were together.
            if let Some(s) = f.joined.get(&c).filter(|s| s.chars().all(|c| f.letters.contains_key(&(c as u32)))) {
                let all: f64 = s.chars().map(|c| f.advance(c)).sum(); let k = if all > 0.0 { f.advance(c) / all } else { 1.0 }; let mut at = x;
                for c in s.chars() { o.push((c, at)); at += f.advance(c) * k * t.size; }
                continue;
            }
            o.push((c, x));
        }
        while o.last().is_some_and(|c| c.0 == ' ') { t.end = o.pop().map_or(t.end, |c| c.1); }
        t.chars = o;
    } } }
    for (f, own) in out.faces.iter_mut().zip(own) { if !own && !f.letters.is_empty() { f.letters.entry(32).or_insert((vec![], 0.25)); } }
    // How letters stand to each other: said by the font, if the old program always did the same.
    for p in &out.pages { for i in &p.items { if let Item::Text(t) = i {
        let f = &mut out.faces[t.face];
        for w in t.chars.windows(2) { let d = (w[1].1 - w[0].1) / t.size - f.advance(w[0].0); if f.letters.contains_key(&(w[0].0 as u32)) && d.abs() < 0.25 { *f.pairs.entry((w[0].0 as u32, w[1].0 as u32)).or_default().entry((d * 1000.0).round() as i32).or_default() += 1; } }
    } } }
    Ok(out)
}
