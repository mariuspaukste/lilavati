//! Reading PDFs of other makers, and telling two apart. The files are those of
//! the reports that were moved over: Chrome, Word, LaTeX, ReportLab, wkhtmltopdf.
use lilavati_core::compare::{compare, told, May};
use lilavati_core::pdf::read::read;
use std::path::{Path, PathBuf};

fn moved() -> Vec<PathBuf> {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/migrate");
    let mut all: Vec<PathBuf> = std::fs::read_dir(at).unwrap().filter_map(|d| std::fs::read_dir(d.unwrap().path().join("old")).ok()).flatten().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "pdf")).collect();
    all.sort();
    assert!(all.len() >= 29, "{} old PDFs", all.len());
    all
}
fn is(j: &lilavati_core::json::Json) -> &str { j.get("is").and_then(|v| v.str()).unwrap() }

// spec: compare.itself
#[test]
fn a_pdf_is_the_same_as_itself() {
    for f in moved() {
        let b = std::fs::read(&f).unwrap();
        let r = compare(&b, &b, &May::default()).unwrap();
        assert_eq!(is(&r), "same", "{}: {}", f.display(), told(&r));
        assert!(read(&b).unwrap().words.len() > 50, "{} has words", f.display());
    }
}
// spec: compare.finds
#[test]
fn two_people_are_not_the_same() {
    let all = moved();
    let mut n = 0;
    for w in all.windows(2).filter(|w| w[0].parent() == w[1].parent()) {
        let r = compare(&std::fs::read(&w[0]).unwrap(), &std::fs::read(&w[1]).unwrap(), &May::default()).unwrap();
        assert_ne!(is(&r), "same", "{} and {}", w[0].display(), w[1].display());
        n += 1;
    }
    assert!(n > 15);
}
// spec: compare.any, reading.any
#[test]
fn damaged_files_never_stop_the_program() {
    // xorshift, so that a fault can be found again.
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    let mut dice = |n: usize| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s % n.max(1) as u64) as usize };
    let signs = b"0123456789<>[]()/ \n\\-.";
    let (mut tried, rounds) = (0, std::env::var("ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(60));
    for f in moved().iter().step_by(4) {
        let whole = std::fs::read(f).unwrap();
        for round in 0..rounds {
            let mut b = whole.clone();
            match round % 4 {
                0 => b.truncate(dice(whole.len())),
                1 => for _ in 0..1 + dice(40) { let i = dice(b.len()); b[i] = dice(256) as u8; },
                2 => for _ in 0..1 + dice(200) { let i = dice(b.len()); if b[i].is_ascii_graphic() { b[i] = signs[dice(signs.len())]; } },
                _ => { let (i, n) = (dice(b.len()), dice(3000)); let e = (i + n).min(b.len()); b.drain(i..e); }
            }
            let _ = read(&b);
            tried += 1;
        }
    }
    assert!(tried >= 400);
}
// spec: compare.any, reading.any
#[test]
fn odd_files_get_an_answer() {
    for b in [&b""[..], b"%PDF", b"%PDF-1.7\n", b"hello", b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 1 0 R/Kids[1 0 R]>>endobj\ntrailer<</Root 1 0 R>>", b"%PDF-1.4\n1 0 obj 1 0 R endobj 2 0 obj<</Length 2 0 R>>stream\nx\nendstream endobj trailer<</Root 1 0 R>>"] { let _ = read(b); }
    // Nested far too deep.
    for (open, shut) in [("[", "]"), ("<</A ", ">>")] { let _ = read(format!("%PDF-1.4\n1 0 obj<</Type/Catalog/Pages {}{}>>endobj\ntrailer<</Root 1 0 R>>", open.repeat(300_000), shut.repeat(300_000)).as_bytes()); }
    assert!(read(b"PK\x03\x04").is_err());
    let e = compare(b"no", b"no", &May::default()).unwrap_err();
    assert!(e.starts_with("The original"), "{e}");
}
