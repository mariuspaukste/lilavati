//! Photoshop files (.psd, .psb) as templates: words stay words, plain areas
//! become boxes, and everything else is a picture at its place. A field in a
//! text layer, such as {name}, is filled from the payload, and so is a picture
//! whose layer is called {photo}.
use super::{lua, plain};
use lilavati_core::deflate::png_see_through;
use lilavati_core::image::{inflate, to_base64};

struct Read<'a> { b: &'a [u8], i: usize }
impl<'a> Read<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> { let s = self.b.get(self.i..self.i.checked_add(n)?)?; self.i += n; Some(s) }
    fn one(&mut self) -> Option<u8> { Some(self.take(1)?[0]) }
    fn two(&mut self) -> Option<u16> { Some(u16::from_be_bytes(self.take(2)?.try_into().ok()?)) }
    fn four(&mut self) -> Option<u32> { Some(u32::from_be_bytes(self.take(4)?.try_into().ok()?)) }
    fn long(&mut self, big: bool) -> Option<usize> { if big { Some(u64::from_be_bytes(self.take(8)?.try_into().ok()?) as usize) } else { Some(self.four()? as usize) } }
    fn part(&mut self, big: bool) -> Option<Read<'a>> { let n = self.long(big)?; Some(Read { b: self.take(n)?, i: 0 }) }
}

#[derive(Default)]
struct Layer {
    name: String,
    /// Top, left, bottom, right.
    at: [i32; 4],
    channels: Vec<(i16, usize)>,
    opacity: f32,
    hidden: bool,
    clipped: bool,
    /// 1 or 2 closes a group and has its name, 3 opens it.
    group: u32,
    text: Option<Words>,
    fill: Option<[u8; 3]>,
    /// Angle, round, and the colors with their places.
    blend: Option<(f32, bool, Vec<(f32, [u8; 3])>)>,
    /// A drawing, in dots.
    path: Option<String>,
    line: Option<(f32, [u8; 3])>,
    empty: bool,
    /// What can't be told here.
    lost: Vec<&'static str>,
    mask: Option<([i32; 4], u8)>,
    /// Changes what is below it, and shows nothing itself.
    adjusts: bool,
    dots: Vec<u8>,
}
struct Words { text: String, size: f32, color: String, align: &'static str, bold: bool, italic: bool, font: String, base: [f32; 2], leading: f32, room: Option<[f32; 2]> }

/// The next number after a word, in the notes Photoshop keeps about type.
fn after(s: &str, key: &str) -> Option<f32> {
    s.split_once(key)?.1.trim_start().split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).next()?.parse().ok()
}
fn words(b: &[u8]) -> Option<Words> {
    let mut r = Read { b, i: 2 };
    let mut m = [0.0f64; 6];
    for v in &mut m { *v = f64::from_be_bytes(r.take(8)?.try_into().ok()?); }
    let find = |k: &[u8]| b.windows(k.len()).position(|w| w == k).map(|i| i + k.len());
    let mut t = Read { b, i: find(b"Txt TEXT")? };
    let n = t.four()? as usize;
    let u: Vec<u16> = t.take(n.checked_mul(2)?)?.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    let text = String::from_utf16_lossy(&u).trim_end_matches('\0').replace(['\r', '\u{3}'], "\n");
    let mut e = Read { b, i: find(b"EngineDatatdta").unwrap_or(b.len()) };
    let notes = e.four().and_then(|n| e.take(n as usize)).unwrap_or(&[]);
    let s: String = notes.iter().map(|c| *c as char).collect();
    let run = s.split_once("/StyleRun").map_or(&*s, |s| s.1);
    let scale = (m[2].hypot(m[3])) as f32;
    let size = after(run, "/FontSize").unwrap_or(12.0) * scale;
    let color = run.split_once("/FillColor").and_then(|c| c.1.split_once("/Values")).and_then(|c| c.1.split_once('[')).and_then(|c| c.1.split_once(']')).map(|c| c.0.split_whitespace().filter_map(|v| v.parse::<f32>().ok()).collect::<Vec<_>>()).filter(|c| c.len() >= 4).map_or("#000000".into(), |c| format!("#{:02x}{:02x}{:02x}", (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8, (c[3] * 255.0).round() as u8));
    let align = match after(s.split_once("/ParagraphRun").map_or(&*s, |s| s.1), "/Justification").unwrap_or(0.0) as i32 { 1 => "right", 2 => "center", 3..=6 => "justify", _ => "left" };
    // Fonts are listed with their names, and a run says which one it uses.
    let fonts: Vec<String> = s.split("/FontSet").nth(1).map(|f| f.split("/Name (").skip(1).filter_map(|n| n.split(')').next()).map(|n| n.chars().filter(|c| c.is_ascii_graphic()).collect()).collect()).unwrap_or_default();
    let font = fonts.get(after(run, "/Font ").unwrap_or(0.0) as usize).cloned().unwrap_or_default();
    let text = if after(run, "/FontCaps") == Some(2.0) { let mut deep = 0; text.chars().map(|c| { match c { '{' => deep += 1, '}' => deep -= 1, _ => {} } if deep > 0 { c.to_string() } else { c.to_uppercase().collect() } }).collect() } else { text };
    let room = s.split_once("/BoxBounds").filter(|_| s.contains("/ShapeType 1")).and_then(|b| b.1.split_once('[')).and_then(|b| b.1.split_once(']')).map(|b| b.0.split_whitespace().filter_map(|v| v.parse::<f32>().ok()).collect::<Vec<_>>()).filter(|b| b.len() == 4).map(|b| [(b[2] - b[0]) * m[0].hypot(m[1]) as f32, (b[3] - b[1]) * scale]);
    let fake = |k: &str| run.split_once(k).is_some_and(|r| r.1.trim_start().starts_with("true"));
    let leading = after(run, "/Leading").filter(|_| run.split_once("/AutoLeading").is_none_or(|r| r.1.trim_start().starts_with("false"))).map_or(1.2, |l| l * scale / size.max(1.0));
    Some(Words { text, size, color, align, bold: font.contains("Bold") || font.contains("Black") || font.contains("Heavy") || fake("/FauxBold"), italic: font.contains("Italic") || font.contains("Oblique") || fake("/FauxItalic"), font, base: [m[4] as f32, m[5] as f32], leading: leading.clamp(0.8, 3.0), room })
}

fn doubles(d: &[u8], key: &[u8]) -> Vec<f64> {
    d.windows(key.len()).enumerate().filter(|w| w.1 == key).filter_map(|(i, _)| Some(f64::from_be_bytes(d.get(i + key.len()..i + key.len() + 8)?.try_into().ok()?))).collect()
}
fn longs(d: &[u8], key: &[u8]) -> Vec<i32> {
    d.windows(key.len()).enumerate().filter(|w| w.1 == key).filter_map(|(i, _)| Some(i32::from_be_bytes(d.get(i + key.len()..i + key.len() + 4)?.try_into().ok()?))).collect()
}
fn colors(d: &[u8]) -> Vec<[u8; 3]> {
    let (r, g, b) = (doubles(d, b"Rd  doub"), doubles(d, b"Grn doub"), doubles(d, b"Bl  doub"));
    r.iter().zip(g).zip(b).map(|((r, g), b)| [r.round() as u8, g.round() as u8, b.round() as u8]).collect()
}
fn hex(c: [u8; 3]) -> String { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }
/// A drawing as SVG says it. Points are parts of the page.
fn drawing(d: &[u8], w: f32, h: f32) -> Option<String> {
    let mut r = Read { b: d, i: 4 };
    if r.four()? & 4 != 0 { return None; }
    let mut out = String::new();
    let mut knots: Vec<[[f32; 2]; 3]> = vec![];
    let mut closed = true;
    let mut end = |k: &mut Vec<[[f32; 2]; 3]>, closed: bool| {
        let p = |p: [f32; 2]| format!("{:.2} {:.2}", p[0], p[1]);
        if let Some(a) = k.first() {
            out += &format!("M{}", p(a[1]));
            let n = if closed { k.len() + 1 } else { k.len() };
            for i in 1..n {
                let (a, b) = (k[i - 1], k[i % k.len()]);
                if a[1] == a[2] && b[0] == b[1] { out += &format!("L{}", p(b[1])); } else { out += &format!("C{} {} {}", p(a[2]), p(b[0]), p(b[1])); }
            }
            if closed { out += "Z"; }
        }
        k.clear();
    };
    while r.i + 26 <= d.len() {
        let mut c = Read { b: r.take(26)?, i: 0 };
        match c.two()? {
            k @ (0 | 3) => { end(&mut knots, closed); closed = k == 0; }
            1 | 2 | 4 | 5 => { let mut q = [[0.0; 2]; 3]; for q in &mut q { let y = c.four()? as i32 as f32 / 16_777_216.0 * h; *q = [c.four()? as i32 as f32 / 16_777_216.0 * w, y]; } knots.push(q); }
            _ => {}
        }
    }
    end(&mut knots, closed);
    Some(out).filter(|o| !o.is_empty())
}

fn unpack(r: &mut Read, w: usize, h: usize, deep: usize, big: bool) -> Option<Vec<u8>> {
    let row = w * deep;
    let how = r.two()?;
    let raw = match how {
        0 => r.take(row * h)?.to_vec(),
        1 => {
            let mut out = Vec::with_capacity(row * h);
            let long: Vec<usize> = (0..h).map(|_| if big { r.four().map(|n| n as usize) } else { r.two().map(|n| n as usize) }).collect::<Option<_>>()?;
            for n in long {
                let line = r.take(n)?;
                let from = out.len();
                let mut i = 0;
                while i < line.len() && out.len() - from < row {
                    let c = line[i] as i8;
                    i += 1;
                    if c >= 0 { let n = c as usize + 1; out.extend_from_slice(line.get(i..i + n)?); i += n; } else if c != -128 { let v = *line.get(i)?; out.resize(out.len() + (1 - c as isize) as usize, v); i += 1; }
                }
                out.resize(from + row, 0);
            }
            out
        }
        _ => {
            let mut out = inflate(r.b.get(r.i + 2..)?, row * h)?;
            out.resize(row * h, 0);
            if how == 3 {
                // Each dot is told as its difference from the one before.
                for l in out.chunks_exact_mut(row.max(1)) {
                    if deep == 1 { for i in 1..l.len() { l[i] = l[i].wrapping_add(l[i - 1]); } } else { for i in (2..l.len()).step_by(2) { let v = u16::from_be_bytes([l[i], l[i + 1]]).wrapping_add(u16::from_be_bytes([l[i - 2], l[i - 1]])).to_be_bytes(); l[i..i + 2].copy_from_slice(&v); } }
                }
            }
            out
        }
    };
    Some(if deep == 1 { raw } else { raw.chunks_exact(deep).map(|c| c[0]).collect() })
}
/// The channels of a picture as red, green, blue and cover.
fn mixed(mode: u16, all: &[(i16, Vec<u8>)], n: usize) -> Vec<u8> {
    let get = |k: i16| all.iter().find(|c| c.0 == k).map(|c| &c.1);
    let v = |c: Option<&Vec<u8>>, i: usize, or: u8| c.map_or(or, |c| c[i]);
    let (a, b, c, k, cover) = (get(0), get(1), get(2), get(3), get(-1));
    (0..n).flat_map(|i| {
        let [r, g, bl] = match mode {
            1 | 8 => [v(a, i, 0); 3],
            // Inks are kept the other way round.
            4 => { let k = v(k, i, 255) as u32; [a, b, c].map(|x| (v(x, i, 255) as u32 * k / 255) as u8) }
            _ => [v(a, i, 0), v(b, i, 0), v(c, i, 0)],
        };
        [r, g, bl, v(cover, i, 255)]
    }).collect()
}

pub fn photoshop(stem: &str, bytes: &[u8]) -> Result<String, String> {
    read(stem, bytes).ok_or("this Photoshop file is damaged, or ends too soon".to_string())?
}
fn read(stem: &str, bytes: &[u8]) -> Option<Result<String, String>> {
    let mut r = Read { b: bytes, i: 0 };
    if r.take(4)? != b"8BPS" { return Some(Err("this isn't a Photoshop file".into())); }
    let big = r.two()? == 2;
    r.take(6)?;
    let count = r.two()? as usize;
    let (h, w) = (r.four()? as usize, r.four()? as usize);
    let (bits, mode) = (r.two()?, r.two()?);
    if !matches!(mode, 1 | 3 | 4 | 8) || !matches!(bits, 8 | 16) { return Some(Err(format!("a Photoshop file in RGB, gray or CMYK with 8 or 16 bits can be read, but not this one ({bits} bits). Choose Image, Mode, RGB and 8 bits"))); }
    if w == 0 || h == 0 || w > 30_000 || h > 30_000 || w * h > 120_000_000 { return Some(Err("this picture is too large to be a page".into())); }
    let deep = bits as usize / 8;
    r.part(false)?;
    // How many dots make an inch.
    let mut res = r.part(false)?;
    let mut dpi = 72.0;
    while res.i + 12 <= res.b.len() {
        if res.take(4)? != b"8BIM" { break; }
        let id = res.two()?;
        let n = res.one()? as usize;
        res.take(n + (n + 1) % 2)?;
        let mut d = res.part(false)?;
        if d.b.len() % 2 == 1 { res.i += 1; }
        if id == 1005 { dpi = d.four()? as f32 / 65536.0; }
    }
    let k = if dpi > 120.0 { 96.0 / dpi } else { 1.0 };
    let mut section = r.part(big)?;
    let mut layers: Vec<Layer> = vec![];
    if section.b.len() > 8 {
        let mut info = section.part(big)?;
        // 16 bit files keep their layers in a block of their own.
        if info.b.is_empty() {
            let _ = section.part(false);
            while section.i + 12 < section.b.len() {
                section.take(4)?;
                let key = section.take(4)?;
                let wide = big && [b"LMsk", b"Lr16", b"Lr32", b"Layr", b"Mt16", b"Mt32", b"Mtrn", b"Alph", b"FMsk", b"lnk2", b"FEid", b"FXid", b"PxSD"].iter().any(|k| *k == key);
                let n = section.long(wide)?;
                let d = section.take(n)?;
                section.i += (4 - n % 4) % 4;
                if key == b"Lr16" || key == b"Layr" { info = Read { b: d, i: 0 }; break; }
            }
        }
        let n = if info.b.len() > 2 { (info.two()? as i16).unsigned_abs() } else { 0 };
        for _ in 0..n {
            let mut l = Layer::default();
            for v in &mut l.at { *v = info.four()? as i32; }
            for _ in 0..info.two()? { let id = info.two()? as i16; l.channels.push((id, info.long(big)?)); }
            info.take(8)?;
            // How it mixes with what is below.
            if ![&b"norm"[..], b"pass"].contains(&&info.b[info.i - 4..info.i]) { l.lost.push("how it mixes with what is below"); }
            l.opacity = info.one()? as f32 / 255.0;
            l.clipped = info.one()? == 1;
            l.hidden = info.one()? & 2 != 0;
            info.one()?;
            let mut x = info.part(false)?;
            let mut m = x.part(false)?;
            if m.b.len() >= 18 {
                let at = [m.four()? as i32, m.four()? as i32, m.four()? as i32, m.four()? as i32];
                let or = m.one()?;
                if m.one()? & 2 == 0 { l.mask = Some((at, or)); }
            }
            x.part(false)?;
            let n = x.one()? as usize;
            l.name = String::from_utf8_lossy(x.take(n)?).into_owned();
            x.i += (4 - (n + 1) % 4) % 4;
            while x.i + 12 <= x.b.len() {
                x.take(4)?;
                let key = x.take(4)?;
                let wide = big && [b"LMsk", b"Lr16", b"Layr", b"Mt16", b"Mtrn", b"Alph", b"FMsk", b"lnk2", b"FEid", b"FXid", b"PxSD"].iter().any(|k| *k == key);
                let n = x.long(wide)?;
                let Some(d) = x.take(n) else { break };
                x.i += n % 2;
                match key {
                    b"luni" => { let mut d = Read { b: d, i: 0 }; let n = d.four()? as usize; if let Some(u) = d.take(n * 2) { l.name = String::from_utf16_lossy(&u.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()).trim_end_matches('\0').into(); } }
                    b"lsct" | b"lsdk" => l.group = Read { b: d, i: 0 }.four()?,
                    b"TySh" => l.text = words(d),
                    b"iOpa" => l.opacity *= *d.first()? as f32 / 255.0,
                    b"vmsk" | b"vsms" => l.path = drawing(d, w as f32, h as f32),
                    b"lfx2" | b"lmfx" => if d.windows(8).enumerate().any(|(i, k)| k == b"enabbool" && d.get(i + 8) == Some(&1)) { l.lost.push("shadow, glow, outline or other effects"); },
                    b"vstk" => { let on = |k: &[u8]| d.windows(k.len()).position(|x| x == k).and_then(|i| d.get(i + k.len())) == Some(&1); if !on(b"fillEnabledbool") && d.windows(11).any(|x| x == b"fillEnabled") { l.empty = true; } if on(b"strokeEnabledbool") { if let (Some(n), Some(c)) = (doubles(d, b"strokeStyleLineWidthUntF#Pxl").first(), colors(d).first()) { l.line = Some((*n as f32, *c)); } } }
                    b"GdFl" => { let (c, at) = (colors(d), longs(d, b"Lctnlong")); if c.len() > 1 && at.len() >= c.len() { let mut s: Vec<(f32, [u8; 3])> = c.iter().zip(at).map(|(c, a)| (a as f32 / 4096.0, *c)).collect(); if d.windows(9).any(|x| x == b"Rvrsbool\x01") { for s in &mut s { s.0 = 1.0 - s.0; } s.reverse(); } l.blend = Some((doubles(d, b"UntF#Ang").first().map_or(90.0, |a| *a as f32), d.windows(4).any(|x| x == b"Rdl "), s)); } }
                    b"SoCo" => { if let Some(c) = colors(d).first() { l.fill = Some(*c); } }
                    b"levl" | b"curv" | b"hue2" | b"brit" | b"blnc" | b"expA" | b"vibA" | b"phfl" | b"mixr" | b"selc" | b"grdm" | b"nvrt" | b"post" | b"thrs" | b"blwh" | b"clrL" => l.adjusts = true,
                    _ => {}
                }
            }
            layers.push(l);
        }
        for l in &mut layers {
            let (lw, lh) = ((l.at[3] - l.at[1]).max(0) as usize, (l.at[2] - l.at[0]).max(0) as usize);
            let mut all = vec![];
            let mut mask = None;
            for (id, n) in l.channels.clone() {
                let b = info.take(n)?;
                let mut c = Read { b, i: 0 };
                // The mask has a size of its own.
                if id == -2 { if let Some((m, or)) = l.mask { let (mw, mh) = ((m[3] - m[1]).max(0) as usize, (m[2] - m[0]).max(0) as usize); if mw * mh > 0 && mw * mh < 120_000_000 { mask = unpack(&mut c, mw, mh, deep, big).map(|d| (m, or, mw, d)); } else { mask = Some((m, or, 0, vec![])); } } continue; }
                if id < -1 || lw * lh == 0 || lw * lh > 120_000_000 { continue; }
                if let Some(d) = unpack(&mut c, lw, lh, deep, big) { all.push((id, d)); }
            }
            if l.group != 0 || l.adjusts || lw * lh == 0 || all.is_empty() { continue; }
            l.dots = mixed(mode, &all, lw * lh);
            if let Some((m, or, mw, d)) = mask {
                for y in 0..lh { for x in 0..lw {
                    let (px, py) = (x as i32 + l.at[1], y as i32 + l.at[0]);
                    let v = if px >= m[1] && px < m[3] && py >= m[0] && py < m[2] { d[(py - m[0]) as usize * mw + (px - m[1]) as usize] } else { or };
                    let a = &mut l.dots[(y * lw + x) * 4 + 3];
                    *a = (*a as u32 * v as u32 / 255) as u8;
                } }
            }
        }
    }

    // From the bottom up. A hidden group hides all that is in it.
    let mut hidden = vec![false; layers.len()];
    let mut open: Vec<usize> = vec![];
    for i in 0..layers.len() {
        match layers[i].group {
            3 => open.push(i),
            1 | 2 => { let from = open.pop().unwrap_or(0); if layers[i].hidden { hidden[from..i].fill(true); } let o = layers[i].opacity; for l in &mut layers[from..i] { l.opacity *= o; } }
            _ => {}
        }
    }
    let mut fields: Vec<(String, String)> = vec![];
    let mut body = String::new();
    let mut lost: Vec<String> = vec![];
    let mut base: Option<usize> = None;
    let r1 = |v: f32| { let s = format!("{:.1}", v * k); s.strip_suffix(".0").map(String::from).unwrap_or(s) };
    for i in 0..layers.len() {
        let l = &layers[i];
        if !l.hidden && !hidden[i] {
            if l.adjusts { lost.push(format!("{}: a change of the colors below", l.name)); }
            lost.extend(l.lost.iter().map(|w| format!("{}: {w}", l.name)));
        }
        if l.group != 0 || l.adjusts { continue; }
        if !l.clipped { base = Some(i); }
        if l.hidden || hidden[i] || l.opacity < 0.01 || l.clipped && base.is_some_and(|b| layers[b].hidden) { continue; }
        let more = if l.opacity < 0.995 { format!(", opacity = {:.2}", l.opacity) } else { String::new() };
        let called = l.name.replace('\n', " ");
        if let Some(t) = &l.text {
            if t.text.trim().is_empty() { continue; }
            let (x, w) = (l.at[1] as f32, (l.at[3] - l.at[1]).max(1) as f32);
            // Words here are a little wider or narrower than in the font of the design.
            let room = w * 1.12 + t.size;
            let x = match t.align { "center" => x + w / 2.0 - room / 2.0, "right" => x + w - room, _ => x };
            let s = filled(&t.text, &mut fields);
            // Words in a frame begin at its top, others stand on their line.
            let (x, room, y) = match t.room { Some(r) => (t.base[0], r[0], t.base[1]), None => (x, room, t.base[1] - t.size * (t.leading / 2.0 + 0.3465)) };
            body += &format!("text({}, {{ x = {}, y = {}, w = {}, size = {}, color = \"{}\"{}{}{}{}, leading = {:.2}{more} }}) -- {called}\n", lua(&s), r1(x), r1(y), r1(room), r1(t.size), t.color, if t.align == "left" { String::new() } else { format!(", align = \"{}\"", t.align) }, if t.bold { ", bold = true" } else { "" }, if t.italic { ", italic = true" } else { "" }, if ["Times", "Georgia", "Garamond", "Serif", "Minion", "Playfair", "Baskerville", "Didot", "Bodoni"].iter().any(|f| t.font.contains(f)) && !t.font.contains("Sans") { ", font = \"serif\"" } else { "" }, t.leading);
            continue;
        }
        // A shape stays a drawing, sharp at any size.
        if l.path.is_some() && (l.fill.is_some() || l.blend.is_some()) || l.dots.is_empty() && l.blend.is_some() {
            let all = format!("M0 0L{w} 0L{w} {h}L0 {h}Z");
            let d = l.path.as_ref().unwrap_or(&all);
            // How far it reaches.
            let n: Vec<f32> = d.split(|c: char| c.is_ascii_alphabetic() || c == ' ').filter_map(|v| v.parse().ok()).collect();
            let far = |k: usize| n.iter().skip(k).step_by(2).fold((f32::MAX, f32::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
            let pad = l.line.map_or(0.0, |l| l.0 / 2.0);
            let ((x0, x1), (y0, y1)) = (far(0), far(1));
            let (x0, x1, y0, y1) = ((x0 - pad).max(0.0), (x1 + pad).min(w as f32), (y0 - pad).max(0.0), (y1 + pad).min(h as f32));
            if x1 <= x0 || y1 <= y0 { continue; }
            let color = l.fill.map_or("none".into(), hex);
            let line = l.line.map_or(String::new(), |(n, c)| format!(" stroke=\"{}\" stroke-width=\"{n}\"", hex(c)));
            let place = format!("x = {}, y = {}, w = {}, h = {}", r1(x0), r1(y0), r1(x1 - x0), r1(y1 - y0));
            let square = d.matches('L').count() == 4 && !d.contains('C') && d.matches('M').count() == 1 && n.chunks(2).all(|p| [x0 + pad, x1 - pad].iter().any(|x| (x - p[0]).abs() < 0.6) && [y0 + pad, y1 - pad].iter().any(|y| (y - p[1]).abs() < 0.6));
            if square && l.blend.is_none() && l.line.is_none() && !l.empty {
                body += &format!("box{{ {place}, color = \"{color}\"{more} }} -- {called}\n");
                continue;
            }
            let (defs, color) = match &l.blend {
                _ if l.empty => (String::new(), "none".into()),
                Some((a, round, s)) => {
                    let stops: String = s.iter().map(|(at, c)| format!("<stop offset=\"{at:.3}\" stop-color=\"{}\"/>", hex(*c))).collect();
                    let (s, c) = a.to_radians().sin_cos();
                    (if *round { format!("<defs><radialGradient id=\"g\">{stops}</radialGradient></defs>") } else { format!("<defs><linearGradient id=\"g\" x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\">{stops}</linearGradient></defs>", 0.5 - c / 2.0, 0.5 + s / 2.0, 0.5 + c / 2.0, 0.5 - s / 2.0) }, "url(#g)".to_string())
                }
                None => (String::new(), color),
            };
            body += &format!("svg([[<svg viewBox=\"{x0:.2} {y0:.2} {:.2} {:.2}\">{defs}<path d=\"{d}\" fill=\"{color}\" fill-rule=\"evenodd\"{line}/></svg>]], {{ {place}{more} }}) -- {called}\n", x1 - x0, y1 - y0);
            continue;
        }
        let at = if l.dots.is_empty() { if l.fill.is_none() { continue } [0, 0, h as i32, w as i32] } else { l.at };
        let (lw, lh) = ((at[3] - at[1]) as usize, (at[2] - at[0]) as usize);
        let place = |t: i32, l: i32, b: i32, r: i32| format!("x = {}, y = {}, w = {}, h = {}", r1(l as f32), r1(t as f32), r1((r - l) as f32), r1((b - t) as f32));
        if l.dots.is_empty() {
            let c = l.fill.unwrap_or_default();
            body += &format!("box{{ {}, color = \"#{:02x}{:02x}{:02x}\"{more} }} -- {called}\n", place(at[0], at[1], at[2], at[3]), c[0], c[1], c[2]);
            continue;
        }
        let mut dots = l.dots.clone();
        if l.clipped {
            if let Some(b) = base.map(|b| &layers[b]).filter(|b| !b.dots.is_empty()) {
                let bw = (b.at[3] - b.at[1]) as usize;
                for y in 0..lh { for x in 0..lw {
                    let (px, py) = (x as i32 + at[1], y as i32 + at[0]);
                    let v = if px >= b.at[1] && px < b.at[3] && py >= b.at[0] && py < b.at[2] { b.dots[((py - b.at[0]) as usize * bw + (px - b.at[1]) as usize) * 4 + 3] } else { 0 };
                    let a = &mut dots[(y * lw + x) * 4 + 3];
                    *a = (*a as u32 * v as u32 / 255) as u8;
                } }
            }
        }
        // Only what is on the page and can be seen.
        let (mut t, mut le, mut b, mut ri) = (lh, lw, 0, 0);
        for y in 0..lh { let py = y as i32 + at[0]; if py < 0 || py >= h as i32 { continue; } for x in 0..lw { let px = x as i32 + at[1]; if px >= 0 && px < w as i32 && dots[(y * lw + x) * 4 + 3] > 2 { t = t.min(y); b = b.max(y + 1); le = le.min(x); ri = ri.max(x + 1); } } }
        if b <= t || ri <= le { continue; }
        let (cw, ch) = (ri - le, b - t);
        let part: Vec<u8> = (t..b).flat_map(|y| dots[(y * lw + le) * 4..(y * lw + ri) * 4].to_vec()).collect();
        let spot = place(t as i32 + at[0], le as i32 + at[1], b as i32 + at[0], ri as i32 + at[1]);
        if part.chunks_exact(4).all(|p| p == &part[..4]) && part[3] > 250 {
            body += &format!("box{{ {spot}, color = \"#{:02x}{:02x}{:02x}\"{more} }} -- {called}\n", part[0], part[1], part[2]);
            continue;
        }
        // No sharper than twice what a screen shows.
        let s = ((cw.max(ch)) as f32 / (2.0 * cw.max(ch) as f32 * k).clamp(1.0, 2400.0)).max(1.0);
        let (pw, ph) = (((cw as f32 / s).round() as usize).max(1), ((ch as f32 / s).round() as usize).max(1));
        let small = if s > 1.05 { shrink(&part, cw, ch, pw, ph) } else { part };
        let (pw, ph) = if s > 1.05 { (pw, ph) } else { (cw, ch) };
        let src = lua(&format!("data:image/png;base64,{}", to_base64(&png_see_through(pw, ph, &small))));
        let own = called.trim().strip_prefix('{').and_then(|c| c.strip_suffix('}')).map(|c| c.trim_matches(['{', '}', ' ']).to_string()).filter(|c| !c.is_empty());
        let src = own.map_or(src.clone(), |f| { let f = field(&f); if !fields.iter().any(|x| x.0 == f) { fields.push((f.clone(), String::new())); } format!("payload.{f} ~= \"\" and payload.{f} or {src}") });
        body += &format!("image({src}, {{ {spot}{more} }}) -- {called}\n");
    }
    if body.is_empty() {
        lost.clear();
        // Without layers there is the finished picture.
        let deep_ = deep;
        let how = r.two()?;
        let mut all = vec![];
        if how == 0 { for c in 0..count { all.push((c as i16, r.take(w * h * deep_)?.chunks_exact(deep_).map(|c| c[0]).collect::<Vec<u8>>())); } } else if how == 1 {
            // All lengths come first, then all lines.
            let long: Vec<usize> = (0..count * h).map(|_| if big { r.four().map(|n| n as usize) } else { r.two().map(|n| n as usize) }).collect::<Option<_>>()?;
            for c in 0..count {
                let part = &long[c * h..(c + 1) * h];
                let mut one = 1u16.to_be_bytes().to_vec();
                for n in part { if big { one.extend((*n as u32).to_be_bytes()); } else { one.extend((*n as u16).to_be_bytes()); } }
                one.extend_from_slice(r.take(part.iter().sum())?);
                all.push((c as i16, unpack(&mut Read { b: &one, i: 0 }, w, h, deep_, big)?));
            }
        }
        let colors = match mode { 1 | 8 => 1, 4 => 4, _ => 3 };
        all.truncate(colors);
        let dots = mixed(mode, &all, w * h);
        body = format!("image({}, {{ x = 0, y = 0, w = {}, h = {} }})\n", lua(&format!("data:image/png;base64,{}", to_base64(&png_see_through(w, h, &dots)))), r1(w as f32), r1(h as f32));
    }
    let mut out = format!("page{{ w = {}, h = {}, margin = 0, flow = \"off\", title = {} }}\n", r1(w as f32), r1(h as f32), lua(stem));
    if !lost.is_empty() {
        out += &format!("-- Not brought over. Make one picture of these layers in Photoshop to keep their look:\n{}", lost.iter().map(|l| format!("--   {}\n", l.replace('\n', " "))).collect::<String>());
    }
    out += &super::example(&fields);
    Some(Ok(out + "\n" + &body))
}
use super::word::name as field;
pub(super) fn filled(s: &str, fields: &mut Vec<(String, String)>) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(i) = rest.find('{') {
        let open = if rest[i..].starts_with("{{") { 2 } else { 1 };
        let Some(n) = rest[i + open..].find('}') else { break };
        let inner = rest[i + open..i + open + n].trim();
        out += &plain(&rest[..i]);
        if !inner.is_empty() && inner.chars().all(|c| c.is_alphanumeric() || " _-.".contains(c)) {
            let f = field(inner);
            if !fields.iter().any(|x| x.0 == f) { fields.push((f.clone(), inner.replace(['_', '.'], " "))); }
            out += &format!("{{{{ payload.{f} }}}}");
        } else if open == 2 { out += &format!("{{{{ {inner} }}}}"); } else { out += &format!("{{{}}}", &rest[i + 1..i + 1 + n]); }
        rest = &rest[i + open + n + 1..];
        if open == 2 { rest = rest.strip_prefix('}').unwrap_or(rest); }
    }
    out + &plain(rest)
}
/// Each dot is the mean of those it stands for.
fn shrink(p: &[u8], w: usize, h: usize, tw: usize, th: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(tw * th * 4);
    for y in 0..th { for x in 0..tw {
        let (x0, x1) = (x * w / tw, ((x + 1) * w / tw).max(x * w / tw + 1)); let (y0, y1) = (y * h / th, ((y + 1) * h / th).max(y * h / th + 1));
        let (mut s, mut n) = ([0u64; 4], 0u64);
        for yy in y0..y1.min(h) { for xx in x0..x1.min(w) { let d = &p[(yy * w + xx) * 4..][..4]; let a = d[3] as u64; for i in 0..3 { s[i] += d[i] as u64 * a; } s[3] += a; n += 1; } }
        let a = s[3].max(1);
        out.extend([(s[0] / a) as u8, (s[1] / a) as u8, (s[2] / a) as u8, (s[3] / n.max(1)) as u8]);
    } }
    out
}
