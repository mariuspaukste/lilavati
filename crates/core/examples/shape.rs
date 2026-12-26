//! Prints how words stand in a font, one JSON per line: how wide, and their
//! outline. tests/shape.mjs compares that with what Chrome draws.
//!   shape FONT.ttf words.txt
use lilavati_core::{font::Font, json::Json, picture::outline, shape};
use std::fmt::Write;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let f: &'static Font = Box::leak(Box::new(Font::parse(Box::leak(std::fs::read(&a[0]).expect("a font").into_boxed_slice()))));
    for word in std::fs::read_to_string(&a[1]).expect("a list of words").lines() {
        let Some(r) = shape::run(word, f) else { continue };
        let mut path = String::new();
        for p in &r.glyphs { for l in outline(f, p.glyph, 0) { for (i, q) in l.iter().enumerate() { let _ = write!(path, "{}{:.2} {:.2}", if i == 0 { 'M' } else { 'L' }, (q[0] + p.x) * 100.0, -(q[1] + p.y) * 100.0); } path.push('Z'); } }
        println!("{}", Json::obj().with("word", word).with("width", r.width as f64 * 100.0).with("path", path).with("glyphs", r.glyphs.iter().map(|p| format!("{}@{:.0}", p.glyph, p.x * 1000.0)).collect::<Vec<_>>().join(" ")));
    }
}
