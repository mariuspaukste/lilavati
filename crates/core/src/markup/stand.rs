//! Stand-ins for what doesn't run on a page: videos, pictures from elsewhere.
use crate::art::{label, Ink, Mark, Prim, Tip};
use crate::font::{wrap, Face};
use crate::image::{base64, size};
use crate::lang::Lang;
use crate::model::*;
use std::rc::Rc;

/// A gray box with words in the middle, leading to `link`.
pub(crate) fn note(s: &str, x: f32, y: f32, w: f32, h: f32, link: &str, out: &mut Vec<Mark>) {
    let ink = Ink { fill: Color(0xf1f2_f5ff), stroke: Color(0xc9cd_d6ff), width: 1.0, dash: 0.0 };
    let mut m: Mark = Prim::Rect { x, y, w, h, r: 4.0, ink }.into();
    if link.starts_with("https://") {
        m.tip = Some(Rc::new(Tip { text: "".into(), pick: None, link: link.into(), area: Rect { x0: x, y0: y, x1: x + w, y1: y + h } }));
    }
    out.push(m);
    let lines = wrap(s, Face::default(), 13.0, (w - 20.0).max(10.0), "en");
    let top = y + (h - lines.len() as f32 * 17.0) / 2.0 + 13.0;
    for (i, l) in lines.iter().enumerate().take((h / 17.0) as usize) {
        out.push(label(x + w / 2.0, top + i as f32 * 17.0, *l, 13.0, Face::default(), 0x59606c_ff, 1));
    }
}

/// QR modules as marks: each row's dark runs as one bar.
pub fn qr(s: &str, x: f32, y: f32, w: f32, ink: Color) -> Option<Vec<Mark>> {
    let (n, dark) = crate::qr::encode(s)?;
    let u = w / n as f32;
    let mut out = vec![];
    for (r, row) in dark.chunks(n).enumerate() {
        let mut c = 0;
        while c < n {
            let len = row[c..].iter().take_while(|d| **d).count();
            if len > 0 {
                // A hair taller, so rows touch at any zoom.
                out.push(Prim::Rect { x: x + c as f32 * u, y: y + r as f32 * u, w: len as f32 * u, h: u * 1.06, r: 0.0, ink: Ink::fill(ink.0) }.into());
            }
            c += len.max(1);
        }
    }
    Some(out)
}

/// A video, sound or web page that isn't running. On screen it invites a tap.
/// On paper it carries a code to scan.
pub(crate) fn film(src: &str, title: &str, poster: Option<u32>, w: f32, h: f32, paper: Option<Rc<Lang>>, assets: &[Rc<str>]) -> Vec<Mark> {
    const WHITE: u32 = 0xffff_ffff;
    let mut m: Vec<Mark> = vec![Prim::Rect { x: 0.0, y: 0.0, w, h, r: 0.0, ink: Ink::fill(0x1b20_2cff) }.into()];
    let web = src.starts_with("https://") || src.starts_with("http://");
    if web {
        m[0].tip = Some(Rc::new(Tip { text: "".into(), pick: None, link: src.into(), area: Rect { x0: 0.0, y0: 0.0, x1: w, y1: h } }));
    }
    let picture = poster.and_then(|p| assets.get(p as usize).and_then(|s| s.split_once("base64,")).and_then(|d| size(&base64(d.1))).map(|s| (p, s)));
    if let Some((asset, (iw, ih))) = picture {
        let k = (w / iw as f32).min(h / ih as f32);
        let (pw, ph) = (iw as f32 * k, ih as f32 * k);
        m.push(Prim::Image { x: (w - pw) / 2.0, y: (h - ph) / 2.0, w: pw, h: ph, asset }.into());
    }
    let code = (h * 0.55).clamp(56.0, 120.0);
    let scan = paper.filter(|_| web && w > code * 1.6 && h > code + 8.0);
    if !(scan.is_some() && picture.is_none()) {
        let r = (w.min(h) * 0.13).clamp(12.0, 44.0);
        let (cx, cy) = (w / 2.0, h / 2.0);
        m.push(Prim::Ellipse { x: cx - r, y: cy - r, w: 2.0 * r, h: 2.0 * r, ink: Ink::fill(0xffff_ffe0) }.into());
        let pts = [[cx - r * 0.3, cy - r * 0.45], [cx - r * 0.3, cy + r * 0.45], [cx + r * 0.5, cy]].into();
        m.push(Prim::Path { pts, closed: true, ink: Ink::fill(0x1b20_2cff) }.into());
    }
    let mut room = w - 24.0;
    if scan.is_some() {
        let (x, y) = (w - code - 8.0, h - code - 8.0);
        if let Some(q) = qr(src, x + code * 0.09, y + code * 0.09, code * 0.82, Color(0xff)) {
            m.push(Prim::Rect { x, y, w: code, h: code, r: 3.0, ink: Ink::fill(WHITE) }.into());
            m.extend(q);
            room -= code + 8.0;
        }
    }
    let host = src.split("//").nth(1).and_then(|s| s.split('/').next()).unwrap_or("").trim_start_matches("www.");
    let words = match (title, scan) {
        ("", Some(l)) => format!("{}: {host}", l.words.scan),
        (t, Some(l)) => format!("{t}. {}: {host}", l.words.scan),
        (t, None) => t.into(),
    };
    let lines = wrap(&words, Face { bold: true, ..Face::default() }, 14.0, room.max(20.0), "en");
    let n = lines.len().min((h / 19.0) as usize);
    if picture.is_some() && n > 0 && !words.is_empty() {
        m.insert(2, Prim::Rect { x: 0.0, y: h - n as f32 * 19.0 - 14.0, w, h: n as f32 * 19.0 + 14.0, r: 0.0, ink: Ink::fill(0x1b20_2cb0) }.into());
    }
    for (i, l) in lines.iter().take(n).enumerate() {
        m.push(label(12.0, h - 12.0 - (n - 1 - i) as f32 * 19.0, *l, 14.0, Face { bold: true, ..Face::default() }, WHITE, 0));
    }
    m
}
