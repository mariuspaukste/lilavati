//! Scripts whose letters join. How they look is compared with Chrome in
//! tests/shape.mjs; here are the parts that need no browser.
use lilavati_core::font::{wrap, Face};
use lilavati_core::{fonts, shape};

fn hindi() -> Face { Face { font: fonts::number(fonts::DEVANAGARI).unwrap(), ..Default::default() } }

// spec: letters.join
#[test]
fn letters_join_and_stand_where_they_should() {
    let f = hindi().font();
    let run = |s: &str| shape::run(s, f).unwrap();
    // The short i is spoken after the letter and written before it.
    let (ki, k) = (run("कि"), f.glyph('क'));
    assert_eq!(ki.glyphs.len(), 2);
    assert_eq!(ki.glyphs[1].glyph, k);
    // Three letters and two signs that join become one shape.
    assert_eq!(run("क्ष").glyphs.len(), 1);
    // A ra before another letter is a hook at the end, and takes no room.
    assert!((run("र्क").width - f.advance('क')).abs() < 0.01);
    assert!(shape::run("plain", f).is_none());
}
// spec: letters.whole
#[test]
fn syllables_stay_whole() {
    assert_eq!(shape::parts("नमस्ते हिन्दी").collect::<Vec<_>>(), ["न", "म", "स्ते", " ", "हि", "न्दी"]);
    assert_eq!(shape::parts("abc").count(), 3);
    assert_eq!(shape::parts("เที่ยว").collect::<Vec<_>>(), ["เที่", "ย", "ว"]);
    let long = "कार्यक्षमतानेतृत्वव्यक्तित्व";
    for width in [20.0, 45.0, 90.0] {
        let lines = wrap(long, hindi(), 20.0, width, "hi");
        assert_eq!(lines.concat(), long);
        for l in &lines { assert!(shape::parts(long).any(|p| l.starts_with(p)), "{l}"); assert!(hindi().width(l, 20.0) <= width + 0.1 || shape::parts(l).count() == 1, "{l}"); }
    }
}
// spec: letters.any
#[test]
fn whatever_is_written_it_does_not_break() {
    let mut n = 7u64;
    let mut dice = |k: u64| { n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (n >> 33) % k };
    for font in ["/usr/share/fonts/truetype/freefont/FreeSerif.ttf", ""] {
        let f = match std::fs::read(font) { Ok(b) => { fonts::add(&b, Some("Free")).unwrap(); Face { font: fonts::number("Free").unwrap(), ..Default::default() } } Err(_) => hindi() };
        for _ in 0..30_000 {
            let block = 0x900 + 0x80 * dice(10) as u32;
            let s: String = (0..1 + dice(9)).filter_map(|_| match dice(9) { 0 => Some('\u{200d}'), 1 => Some('\u{200c}'), 2 | 3 => char::from_u32(block + if block < 0xD80 { 0x4D } else { 0x3A }), 4 => char::from_u32(block + 0x30), _ => char::from_u32(block + dice(0x80) as u32) }).collect();
            let w = f.width(&s, 1.0);
            assert!(w.is_finite(), "{s:?}");
            assert_eq!(shape::parts(&s).collect::<String>(), s);
        }
    }
}
