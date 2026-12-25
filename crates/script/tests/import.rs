//! Documents of other tools, from tests/import, become scripts that run.
use lilavati_script::{port::port, said, Desk};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/import/");

fn read(name: &str) -> String {
    std::fs::read_to_string(format!("{DIR}{name}")).unwrap()
}
fn beside(name: &str) -> Option<Vec<u8>> {
    let try_ = |n: String| std::fs::read(n).ok();
    try_(format!("{DIR}{name}")).or_else(|| try_(format!("{DIR}{name}.png")))
}
/// The script, and the document it makes without a mistake.
fn made(name: &str) -> (String, Desk) {
    let s = port(name, &read(name), &beside).unwrap();
    let mut d = Desk::default();
    d.write(&s);
    assert!(d.mistake.is_none(), "{name}: {:?}\n{s}", d.mistake.as_ref().map(said));
    let wrong: Vec<_> = d.ed.check().iter().map(|p| format!("{}: {}", p.what, p.text)).collect();
    assert!(wrong.is_empty(), "{name}: {wrong:?}");
    (s, d)
}
fn has(name: &str, parts: &[&str]) {
    let (s, _) = made(name);
    for p in parts {
        assert!(s.contains(p), "{name} lacks {p}\n{s}");
    }
}

#[test]
fn markdown() {
    has("notes.md", &["heading(\"Harbour notes\")", "Rasa Upytė", "^[At the foot.]", "1. one\n  - a\n  - b\n    1. deep\n2. two", "- another list", "Gulbė,4", "return x", "Bring a rope.", "$a^2$", "formula("]);
}
#[test]
fn notebooks() {
    has("model.ipynb", &["Tides", "import math\nmath.pi", "3.141592653589793", "high", "ZeroDivisionError"]);
    has("old.ipynb", &["Old one", "First line", "def f(x):\n    return x + 1"]);
}
#[test]
fn latex() {
    has("paper.tex", &["columns = 2", "Upytė", "cite(\"knuth81\", \"upyte\")", "ref(\"fig:walk\")", "id = \"eq:step\"", "{\\mathbb{R}}", "Shrinking,310,0.9", "data:image/png;base64,", "**Theorem 1 (Rest).** ", "sources{", "for k in range(n):\n    x -="]);
}
#[test]
fn pages_and_sheets() {
    let (s, d) = made("page.html");
    assert!(s.contains("justify-content") && s.contains("data:image/png") && s.contains(".b{color:#a33}"));
    assert_eq!(&*d.ed.doc.title, "Bakery Rye");
    let (_, d) = made("sales.csv");
    assert_eq!(d.ed.doc.data.tables[0].len, 2);
}
/// A file that ends anywhere gives a script that runs, or says what is wrong.
#[test]
fn cut_short() {
    for name in ["notes.md", "model.ipynb", "paper.tex", "page.html", "sales.csv"] {
        let all = read(name);
        for n in (0..all.len()).step_by(37).filter(|n| all.is_char_boundary(*n)) {
            if let Ok(s) = port(name, &all[..n], &|_| None) {
                let mut d = Desk::default();
                d.write(&s);
                assert!(d.mistake.is_none(), "{name} cut at {n}: {:?}\n{s}", d.mistake.as_ref().map(said));
            }
        }
    }
}
