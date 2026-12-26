//! Pairs of letters that stand closer or wider than others, such as `To` and
//! `AV`: from the table `kern`, or from `GPOS` (OpenType, pair adjustment,
//! feature `kern`). Nothing in a damaged table can lead outside of it.
use std::collections::HashMap;

#[derive(Default)]
pub struct Kern {
    pairs: HashMap<u32, i16>,
    /// Whether a glyph is the first of any pair.
    first: Vec<bool>,
    classes: Vec<Classes>,
}
/// Glyphs in groups, and a value for each two groups.
struct Classes { covers: HashMap<u16, u16>, second: HashMap<u16, u16>, n: usize, values: Vec<i16> }

pub(crate) struct Data<'a>(pub &'a [u8]);
impl<'a> Data<'a> {
    pub fn u(&self, o: usize) -> Option<usize> { Some(u16::from_be_bytes(self.0.get(o..o + 2)?.try_into().ok()?) as usize) }
    pub fn i(&self, o: usize) -> Option<i16> { Some(self.u(o)? as u16 as i16) }
    pub fn at(&self, o: usize) -> Option<Data<'a>> { self.0.get(o..).map(Data) }
    /// Glyphs of a coverage table, with their number in it.
    pub fn coverage(&self) -> Option<Vec<u16>> {
        let n = self.u(2)?;
        let mut out = vec![];
        if self.u(0)? == 1 { for i in 0..n { out.push(self.u(4 + 2 * i)? as u16) } return Some(out) }
        for i in 0..n { let (a, b) = (self.u(4 + 6 * i)?, self.u(6 + 6 * i)?); if out.len() > 70_000 { return None } out.extend((a..=b).map(|g| g as u16)) }
        Some(out)
    }
    /// Every subtable of one kind that a feature of GSUB uses.
    pub fn each(&self, feature: &[u8; 4], kind: usize, f: &mut dyn FnMut(&Data) -> Option<()>) -> Option<()> {
        let (features, lookups) = (self.at(self.u(6)?)?, self.at(self.u(8)?)?);
        let mut met = vec![];
        for i in 0..features.u(0)? {
            if features.0.get(2 + i * 6..6 + i * 6)? != feature { continue; }
            let one = features.at(features.u(6 + i * 6)?)?;
            for k in 0..one.u(2)? {
                let n = one.u(4 + k * 2)?;
                if met.contains(&n) { continue; }
                met.push(n);
                let l = lookups.at(lookups.u(2 + n * 2)?)?;
                for s in 0..l.u(4)? {
                    let t = l.at(l.u(6 + s * 2)?)?;
                    // 7 says where a table of another kind is.
                    if l.u(0)? == 7 && t.u(2)? == kind { f(&t.at(t.u(4)? << 16 | t.u(6)?)?); } else if l.u(0)? == kind { f(&t); }
                }
            }
        }
        Some(())
    }
    fn classes(&self) -> Option<HashMap<u16, u16>> {
        let mut out = HashMap::new();
        if self.u(0)? == 1 { let from = self.u(2)?; for i in 0..self.u(4)? { out.insert((from + i) as u16, self.u(6 + 2 * i)? as u16); } return Some(out) }
        for i in 0..self.u(2)? { let (a, b, c) = (self.u(4 + 6 * i)?, self.u(6 + 6 * i)?, self.u(8 + 6 * i)?); if out.len() > 70_000 { return None } for g in a..=b { out.insert(g as u16, c as u16); } }
        Some(out)
    }
}

impl Kern {
    pub fn read(kern: &[u8], gpos: &[u8], glyphs: usize) -> Kern {
        let mut k = Kern { first: vec![false; glyphs], ..Kern::default() };
        // The newer table counts if it speaks of pairs at all.
        if k.gpos(&Data(gpos)).is_none() || k.pairs.is_empty() && k.classes.is_empty() { k.old(&Data(kern)); }
        k
    }
    fn starts(&mut self, g: u16) { if let Some(f) = self.first.get_mut(g as usize) { *f = true } }
    fn old(&mut self, d: &Data) -> Option<()> {
        let mut at = 4;
        for _ in 0..d.u(2)? {
            let (len, how) = (d.u(at + 2)?, d.u(at + 4)?);
            // Pairs that run across, in the simple form.
            if how & 0xFF07 == 1 {
                for i in 0..d.u(at + 6)? { let o = at + 14 + 6 * i; let (a, b, v) = (d.u(o)?, d.u(o + 2)?, d.i(o + 4)?); self.pairs.insert((a << 16 | b) as u32, v); self.starts(a as u16); }
            }
            at += len.max(6);
        }
        Some(())
    }
    fn gpos(&mut self, d: &Data) -> Option<()> {
        let (features, lookups) = (d.at(d.u(6)?)?, d.at(d.u(8)?)?);
        let mut use_: Vec<usize> = vec![];
        for i in 0..features.u(0)? {
            if features.0.get(2 + 6 * i..6 + 6 * i)? != b"kern" { continue }
            let f = features.at(features.u(6 + 6 * i)?)?;
            for j in 0..f.u(2)? { let l = f.u(4 + 2 * j)?; if !use_.contains(&l) { use_.push(l) } }
        }
        use_.sort();
        for l in use_ {
            let look = lookups.at(lookups.u(2 + 2 * l)?)?;
            let kind = look.u(0)?;
            for s in 0..look.u(4)? {
                let mut t = look.at(look.u(6 + 2 * s)?)?;
                let mut kind = kind;
                if kind == 9 { kind = t.u(2)?; t = t.at(t.u(4)? << 16 | t.u(6)?)? }
                if kind == 2 { self.pair(&t)? }
            }
        }
        Some(())
    }
    fn pair(&mut self, t: &Data) -> Option<()> {
        let (cover, one, two) = (t.at(t.u(2)?)?.coverage()?, t.u(4)?, t.u(6)?);
        // How far to the next letter is the third of the values, if it is there.
        let size = |f: usize| 2 * (f & 0xFF).count_ones() as usize;
        let place = (one & 4 != 0).then(|| 2 * (one & 3).count_ones() as usize);
        let step = size(one) + size(two);
        if t.u(0)? == 1 {
            for (i, g) in cover.iter().enumerate().take(t.u(8)?) {
                let set = t.at(t.u(10 + 2 * i)?)?;
                for j in 0..set.u(0)? {
                    let o = 2 + j * (2 + step);
                    let v = place.map_or(Some(0), |p| set.i(o + 2 + p))?;
                    self.pairs.entry((*g as u32) << 16 | set.u(o)? as u32).or_insert(v);
                }
                self.starts(*g);
            }
        } else {
            let (c1, c2, n1, n2) = (t.at(t.u(8)?)?.classes()?, t.at(t.u(10)?)?.classes()?, t.u(12)?, t.u(14)?);
            if n1 * n2 > 4_000_000 { return None }
            let mut values = Vec::with_capacity(n1 * n2);
            for i in 0..n1 * n2 { values.push(place.map_or(Some(0), |p| t.i(16 + i * step + p))?) }
            for g in &cover { self.starts(*g) }
            self.classes.push(Classes { covers: cover.iter().map(|g| (*g, c1.get(g).copied().unwrap_or(0))).collect(), second: c2, n: n2, values });
        }
        Some(())
    }
    /// How much closer `b` stands behind `a`, in the units of the font.
    #[inline]
    pub fn between(&self, a: u16, b: u16) -> i16 {
        if !self.first.get(a as usize).copied().unwrap_or(false) { return 0 }
        if let Some(v) = self.pairs.get(&((a as u32) << 16 | b as u32)) { return *v }
        // The first table that knows `a` decides.
        self.classes.iter().find_map(|c| c.covers.get(&a).map(|x| c.values.get(*x as usize * c.n + c.second.get(&b).copied().unwrap_or(0) as usize).copied().unwrap_or(0))).unwrap_or(0)
    }
    pub fn is_empty(&self) -> bool { self.pairs.is_empty() && self.classes.is_empty() }
}
