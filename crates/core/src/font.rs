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
    pub fn file(self) -> usize {
        if self.font == 3 { 6 } else { self.font.min(2) as usize * 2 + self.bold as usize }
    }
    pub fn font(self) -> &'static Font {
        static F: [OnceLock<Font>; 7] = [const { OnceLock::new() }; 7];
        let i = self.file();
        F[i].get_or_init(|| Font::parse(FILES[i]))
    }
    pub fn width(self, s: &str, size: f32) -> f32 {
        let f = self.font();
        s.chars().map(|c| f.advance(c)).sum::<f32>() * size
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
    /// Byte range of a table. Only ever called on the bundled files.
    pub fn table(&self, tag: &[u8; 4]) -> &'static [u8] {
        table(self.data, tag)
    }

    fn parse(data: &'static [u8]) -> Font {
        let (head, hhea, hmtx, cmap) =
            (table(data, b"head"), table(data, b"hhea"), table(data, b"hmtx"), table(data, b"cmap"));
        let units = u16be(head, 18) as f32;
        let n = u16be(table(data, b"maxp"), 4) as usize;
        let nh = u16be(hhea, 34) as usize;
        let adv = (0..n).map(|g| u16be(hmtx, g.min(nh - 1) * 4) as f32 / units).collect();
        let mut low = vec![0; LOW];
        let mut high = HashMap::new();
        for t in 0..u16be(cmap, 2) as usize {
            let s = &cmap[u32be(cmap, 8 + t * 8) as usize..];
            if u16be(s, 0) != 4 {
                continue;
            }
            let segs = u16be(s, 6) as usize / 2;
            for k in 0..segs {
                let end = u16be(s, 14 + k * 2) as u32;
                let start = u16be(s, 16 + (segs + k) * 2) as u32;
                let delta = u16be(s, 16 + (2 * segs + k) * 2);
                let ro = 16 + (3 * segs + k) * 2;
                let range = u16be(s, ro) as usize;
                for c in start..=end.min(0xFFFE) {
                    let mut g = c as u16;
                    if range != 0 {
                        g = u16be(s, ro + range + (c - start) as usize * 2);
                        if g == 0 {
                            continue;
                        }
                    }
                    let g = g.wrapping_add(delta);
                    match low.get_mut(c as usize) {
                        Some(slot) => *slot = g,
                        None => {
                            high.insert(c, g);
                        }
                    }
                }
            }
            break;
        }
        // Spaces of other widths look like the one there is.
        for c in (0x2000..=0x200A).chain([0x202F]) {
            high.entry(c).or_insert(low[32]);
        }
        let bbox = [36, 38, 40, 42].map(|o| i16be(head, o) / units);
        Font { data, units, ascent: i16be(hhea, 4) / units, descent: i16be(hhea, 6) / units, bbox, low, high, adv }
    }

    /// Glyph index, or 0 when the font lacks the character.
    #[inline]
    pub fn glyph(&self, c: char) -> u16 {
        match self.low.get(c as usize) {
            Some(g) => *g,
            None => self.high.get(&(c as u32)).copied().unwrap_or(0),
        }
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
        if &data[r..r + 4] == tag {
            let o = u32be(data, r + 8) as usize;
            return &data[o..o + u32be(data, r + 12) as usize];
        }
    }
    &[]
}

/// Where a word may go on in the next line, after Unicode's rules (UAX #14):
/// after hyphens, dashes and slashes, and around the signs of East Asia.
/// `before` is what stands in front of `a`.
pub fn may_break(before: Option<char>, a: char, b: char) -> bool {
    let east = |c: char| matches!(c as u32, 0x2E80..=0x3000 | 0x3041..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0x1F300..=0x1FAFF | 0x20000..=0x3FFFF);
    let inside = before.is_some_and(|c| c.is_alphanumeric() || c == ')');
    match a {
        '\u{200b}' | '\u{ad}' => true,
        // Nothing goes to the next line alone that closes or ends something.
        _ if b.is_ascii_punctuation() && !matches!(b, '(' | '[' | '{' | '<' | '$' | '#' | '@') || "”’»›…–—“„".contains(b) || b == '\u{ad}' || b == '\u{200b}' => false,
        '-' => inside && b.is_alphabetic(),
        '/' => inside && b.is_alphabetic() && before.is_some_and(char::is_alphabetic),
        '–' | '—' | '|' => true,
        _ => east(a) && b.is_alphanumeric() && a.is_alphanumeric() || east(b) && b.is_alphanumeric() && a.is_alphanumeric(),
    }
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

/// Greedy line breaking at spaces, and inside words too long for a line.
pub fn wrap(text: &str, face: Face, size: f32, width: f32) -> Vec<&str> {
    let f = face.font();
    let max = (width / size).max(0.0) + 1e-3;
    let mut out = Vec::new();
    for para in text.split('\n') {
        let (mut start, mut w) = (0, 0.0);
        // Where the line could break: end of the kept part, start of the next, width up to there.
        let mut brk: Option<(usize, usize, f32)> = None;
        let mut space = false;
        let mut last = (None, None);
        for (i, c) in para.char_indices() {
            let a = if matches!(c, '\u{ad}' | '\u{200b}') { 0.0 } else { f.advance(c) };
            if let (before, Some(p)) = last {
                if !space && c != ' ' && i > start && may_break(before, p, c) && (p != '\u{ad}' || w + f.advance('-') <= max) {
                    brk = Some((i, i, w));
                }
            }
            last = (last.1, Some(c));
            if c == ' ' {
                if !space {
                    brk = Some((i, i + 1, w + a));
                } else if let Some(b) = &mut brk {
                    b.1 = i + 1;
                    b.2 = w + a;
                }
                space = true;
                w += a;
                continue;
            }
            space = false;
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
    let f = face.font();
    let mut w = f.advance('…') * size;
    let mut out = String::new();
    for c in s.chars() {
        w += f.advance(c) * size;
        if w > width {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}
