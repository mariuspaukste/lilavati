//! The built-in fonts. The same files are used to measure text, draw it on the
//! page and embed it in PDFs, so line breaks agree everywhere.
use std::collections::HashMap;
use std::sync::OnceLock;

pub const LINE_HEIGHT: f32 = 1.3;
pub const FONTS: [&str; 3] = ["sans", "serif", "mono"];
/// Slant used for italics, which are made by shearing the upright fonts.
pub const SLANT: f32 = 0.25;

/// Two for each font, and one for formulas, which `math.rs` alone uses.
pub static FILES: [&[u8]; 7] = [
    include_bytes!("../fonts/sans-regular.ttf"),
    include_bytes!("../fonts/sans-bold.ttf"),
    include_bytes!("../fonts/serif-regular.ttf"),
    include_bytes!("../fonts/serif-bold.ttf"),
    include_bytes!("../fonts/mono-regular.ttf"),
    include_bytes!("../fonts/mono-bold.ttf"),
    include_bytes!("../fonts/math.ttf"),
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Face {
    pub font: u8,
    pub bold: bool,
    pub italic: bool,
}

impl Face {
    /// With the font of the document where none is named.
    pub fn named(self) -> Face {
        if self.font == 0 { Face { font: crate::fonts::base(), ..self } } else { self }
    }
    pub fn file(self) -> usize {
        let face = self.named();
        match face.font { 0..=2 => face.font as usize * 2 + self.bold as usize, 3 => 6, f => crate::fonts::file(f, self.bold, self.italic).0 }
    }
    /// How much letters are leaned, if they don't lean by themselves.
    pub fn slant(self) -> f32 {
        let font = self.named().font;
        if self.italic && !(font > 3 && crate::fonts::file(font, self.bold, true).1) { SLANT } else { 0.0 }
    }
    pub fn font(self) -> &'static Font {
        of_file(self.file())
    }
    pub fn width(self, s: &str, size: f32) -> f32 {
        let f = self.font();
        if let Some(r) = crate::shape::run(s, f) { return r.width * size; }
        let s = &*crate::bidi::visual(s, f);
        let mut w = s.chars().map(|c| f.advance(c)).sum::<f32>();
        if f.has_pairs() && crate::fonts::kerning() {
            let mut last = '\n';
            for c in s.chars() { w += f.between(last, c); last = c }
        }
        w * size
    }
    /// How much closer the second of two letters stands. Less than nothing if it is closer.
    pub fn between(self, a: char, b: char) -> f32 {
        if crate::fonts::kerning() { self.font().between(a, b) } else { 0.0 }
    }
    /// Distance from the top of a line to its baseline.
    pub fn baseline(self, size: f32) -> f32 {
        self.baseline_in(size, LINE_HEIGHT)
    }
    pub fn baseline_in(self, size: f32, leading: f32) -> f32 {
        let f = self.font();
        size * ((leading - (f.ascent - f.descent)) / 2.0 + f.ascent)
    }
}

/// A font by the number of its file, built in or brought in.
pub fn of_file(i: usize) -> &'static Font {
    static F: [OnceLock<Font>; 7] = [const { OnceLock::new() }; 7];
    match F.get(i) { Some(f) => f.get_or_init(|| Font::parse(FILES[i])), None => crate::fonts::get(i).unwrap_or_else(|| of_file(0)) }
}

pub struct Font {
    pub data: &'static [u8],
    pub units: f32,
    pub ascent: f32,
    /// Negative.
    pub descent: f32,
    pub bbox: [f32; 4],
    low: Vec<u16>,
    high: HashMap<u32, u16>,
    adv: Vec<f32>,
    kern: crate::kern::Kern,
}

pub(crate) fn u16be(b: &[u8], o: usize) -> u16 {
    u16::from_be_bytes([b[o], b[o + 1]])
}
pub(crate) fn u32be(b: &[u8], o: usize) -> u32 {
    u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn i16be(b: &[u8], o: usize) -> f32 {
    u16be(b, o) as i16 as f32
}

const LOW: usize = 0x500;

impl Font {
    /// Byte range of a table. Files that are brought in were checked before.
    pub fn table(&self, tag: &[u8; 4]) -> &'static [u8] {
        table(self.data, tag)
    }

    pub fn parse(data: &'static [u8]) -> Font {
        let (head, hhea, hmtx, cmap) =
            (table(data, b"head"), table(data, b"hhea"), table(data, b"hmtx"), table(data, b"cmap"));
        let units = u16be(head, 18) as f32;
        let n = u16be(table(data, b"maxp"), 4) as usize;
        let nh = u16be(hhea, 34) as usize;
        let adv = (0..n).map(|g| u16be(hmtx, g.min(nh - 1) * 4) as f32 / units).collect();
        let mut low = vec![0; LOW];
        let mut high = HashMap::new();
        crate::fonts::letters(cmap, &mut |c, g| {
            match low.get_mut(c as usize) { Some(slot) => *slot = g, None => { high.insert(c, g); } }
            Some(())
        });
        // Spaces of other widths look like the one there is.
        for c in (0x2000..=0x200A).chain([0x202F]) {
            high.entry(c).or_insert(low[32]);
        }
        // Shapes of Arabic letters that this font keeps in another way.
        if high.contains_key(&0x628) && !high.contains_key(&0xFE91) {
            for (c, g) in crate::bidi::shapes(table(data, b"GSUB"), &|c| high.get(&c).copied().unwrap_or(0)) { if (g as usize) < n { high.entry(c).or_insert(g); } }
        }
        let bbox = [36, 38, 40, 42].map(|o| i16be(head, o) / units);
        Font { data, units, ascent: i16be(hhea, 4) / units, descent: i16be(hhea, 6) / units, bbox, low, high, adv, kern: crate::kern::Kern::read(table(data, b"kern"), table(data, b"GPOS"), n) }
    }

    /// Glyph index, or 0 when the font lacks the character.
    #[inline]
    pub fn glyph(&self, c: char) -> u16 {
        match self.low.get(c as usize) {
            Some(g) => *g,
            None => self.high.get(&(c as u32)).copied().unwrap_or(0),
        }
    }
    /// How many shapes it has.
    pub fn count(&self) -> usize { self.adv.len() }
    pub fn has_pairs(&self) -> bool { !self.kern.is_empty() }
    #[inline]
    pub fn between(&self, a: char, b: char) -> f32 {
        match self.kern.between(self.glyph(a), self.glyph(b)) { 0 => 0.0, v => v as f32 / self.units }
    }
    /// The box around the shape of a letter, in letter sizes: left, bottom, right, top.
    pub fn bounds(&self, c: char) -> [f32; 4] {
        let g = self.glyph(c) as usize;
        let (loca, glyf) = (self.table(b"loca"), self.table(b"glyf"));
        let at = |g: usize| if u16be(self.table(b"head"), 50) == 1 { u32be(loca, g * 4) as usize } else { u16be(loca, g * 2) as usize * 2 };
        let b = &glyf[at(g)..at(g + 1)];
        if b.len() < 10 { [0.0; 4] } else { [2, 4, 6, 8].map(|o| i16be(b, o) / self.units) }
    }
    pub fn glyph_width(&self, g: u16) -> f32 {
        self.adv[g as usize]
    }
    #[inline]
    pub fn advance(&self, c: char) -> f32 {
        match self.glyph(c) {
            // The browser will use some other font here. Guess: wide for CJK and emoji.
            0 if (c as u32) >= 0x2E80 => 1.0,
            0 => 0.6,
            g => self.adv[g as usize],
        }
    }
}

fn table(data: &'static [u8], tag: &[u8; 4]) -> &'static [u8] {
    for i in 0..u16be(data, 4) as usize {
        let r = 12 + i * 16;
        if data.get(r..r + 16).is_some_and(|d| &d[..4] == tag) {
            let o = u32be(data, r + 8) as usize;
            return data.get(o..o.saturating_add(u32be(data, r + 12) as usize)).unwrap_or(&[]);
        }
    }
    &[]
}

/// A text with its possible hyphens left out, all but one it ends with.
pub fn hyphens(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.contains(['\u{ad}', '\u{200b}']) {
        return s.into();
    }
    let mut o = s.replace(['\u{ad}', '\u{200b}'], "");
    if s.ends_with('\u{ad}') {
        o.push('-');
    }
    o.into()
}

/// Greedy line breaking where `breaks` allows it, and inside words too long for a line.
pub fn wrap<'a>(text: &'a str, face: Face, size: f32, width: f32, lang: &str) -> Vec<&'a str> {
    let f = face.font();
    let max = (width / size).max(0.0) + 1e-3;
    let mut out = Vec::new();
    for para in text.split('\n') {
        let chars: Vec<char> = para.chars().collect();
        let may = crate::breaks::habits(&chars, lang, false);
        if crate::shape::any(para) {
            // Here a letter alone has no width of its own, so whole parts are measured.
            let fits = |a: usize, b: usize| face.width(&para[a..b], size) <= width + 1e-3 * size;
            let (mut start, mut end, mut at, mut k) = (0, 0, 0, 0);
            for p in crate::shape::parts(para) {
                if at > start && !p.starts_with(' ') {
                    if may.as_ref().map_or(chars[k - 1] == ' ', |m| m[k]) { end = at; }
                    if !fits(start, at + p.len()) {
                        let to = if end > start { end } else { at };
                        out.push(para[start..to].trim_end_matches(' '));
                        start = to;
                    }
                }
                at += p.len();
                k += p.chars().count();
            }
            out.push(para[start..].trim_end_matches(' '));
            continue;
        }
        let (mut start, mut w) = (0, 0.0);
        // Where the line could break: end of the kept part, start of the next, width up to there.
        let mut brk: Option<(usize, usize, f32)> = None;
        // Where the spaces before this one began, and how wide it was there.
        let mut gap: Option<usize> = None;
        for (k, (i, c)) in para.char_indices().enumerate() {
            let a = if matches!(c, '\u{ad}' | '\u{200b}') { 0.0 } else { f.advance(c) + if i > start && k > 0 { face.between(chars[k - 1], c) } else { 0.0 } };
            if c == ' ' {
                gap.get_or_insert(i);
                w += a;
                continue;
            }
            let p = if k > 0 { chars[k - 1] } else { ' ' };
            if i > start && may.as_ref().map_or(p == ' ', |m| m[k]) && (p != '\u{ad}' || w + f.advance('-') <= max) {
                brk = Some((gap.unwrap_or(i), i, w));
            }
            gap = None;
            if w + a > max && i > start {
                match brk.take() {
                    Some((end, next, before)) if end > start => {
                        out.push(&para[start..end]);
                        start = next;
                        w -= before;
                    }
                    _ => {
                        out.push(&para[start..i]);
                        start = i;
                        w = 0.0;
                    }
                }
                if w + a > max && i > start {
                    out.push(&para[start..i]);
                    start = i;
                    w = 0.0;
                }
            }
            w += a;
        }
        out.push(para[start..].trim_end_matches(' '));
    }
    out
}

/// Shorten to fit, ending in an ellipsis.
pub fn fit(s: &str, face: Face, size: f32, width: f32) -> String {
    if face.width(s, size) <= width {
        return s.into();
    }
    if crate::shape::any(s) {
        let mut end = 0;
        for p in crate::shape::parts(s) { if face.width(&s[..end + p.len()], size) + face.width("…", size) > width { break; } end += p.len(); }
        return format!("{}…", &s[..end]);
    }
    let f = face.font();
    let mut w = f.advance('…') * size;
    let mut out = String::new();
    let mut last = '\n';
    for c in s.chars() {
        w += (f.advance(c) + face.between(last, c)) * size;
        last = c;
        if w > width {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}
