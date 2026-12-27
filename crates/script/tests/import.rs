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

// spec: port.kinds
#[test]
fn markdown() {
    has("notes.md", &["heading(\"Harbour notes\")", "Rasa Upytė", "^[At the foot.]", "1. one\n  - a\n  - b\n    1. deep\n2. two", "- another list", "Gulbė,4", "return x", "Bring a rope.", "$a^2$", "formula("]);
}
// spec: port.kinds
#[test]
fn notebooks() {
    has("model.ipynb", &["Tides", "import math\nmath.pi", "3.141592653589793", "high", "ZeroDivisionError"]);
    has("old.ipynb", &["Old one", "First line", "def f(x):\n    return x + 1"]);
}
// spec: port.kinds
#[test]
fn latex() {
    has("paper.tex", &["columns = 2", "Upytė", "cite(\"knuth81\", \"upyte\")", "ref(\"fig:walk\")", "id = \"eq:step\"", "{\\mathbb{R}}", "Shrinking,310,0.9", "data:image/png;base64,", "**Theorem 1 (Rest).** ", "sources{", "for k in range(n):\n    x -="]);
}
// spec: port.kinds
#[test]
fn pages_and_sheets() {
    let (s, d) = made("page.html");
    assert!(s.contains("justify-content") && s.contains("data:image/png") && s.contains(".b{color:#a33}"));
    assert_eq!(&*d.ed.doc.title, "Bakery Rye");
    let (_, d) = made("sales.csv");
    assert_eq!(d.ed.doc.data.tables[0].len, 2);
}
/// A file that ends anywhere gives a script that runs, or says what is wrong.
// spec: port.cut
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

/// Files that aren't text, with what lies beside them.
fn design(name: &str) -> (String, Desk) {
    let b = std::fs::read(format!("{DIR}{name}")).unwrap();
    let s = lilavati_script::port::port_bytes(name, &b, &|n| if n == "\u{0}" { Some(b"feedback.texts.xlsx".to_vec()) } else { beside(n) }).unwrap();
    let mut d = Desk::default();
    d.write(&s);
    assert!(d.mistake.is_none(), "{name}: {:?}\n{s}", d.mistake.as_ref().map(said));
    (s, d)
}
// spec: port.kinds
#[test]
fn word_with_a_library() {
    let (s, mut d) = design("feedback.docx");
    for p in ["texts(\"library\"", "Planning,0-4,", "name = \"Planning\"", "for _, item in ipairs(each(payload.scores)) do", "Page {page} of {pages}", "\\*one\\*", "say(\"library\", with(item"] {
        assert!(s.contains(p), "no {p}\n{s}");
    }
    assert!(!s.contains("{#scores") && !s.contains("scores = { { name = \"Planning\", score = 9, scores"), "{s}");
    let v = lilavati_core::json::Json::parse(r#"{"person":{"name":"Ona"},"ready":false,"scores":[{"name":"Listening","score":2}]}"#).unwrap();
    d.ed.exec("payload", &lilavati_core::json::Json::obj().with("value", v)).ok();
}
// spec: port.kinds
#[test]
fn photoshop_and_drawings() {
    let (s, _) = design("card.psd");
    for p in ["w = 300, h = 180", "color = \"#0f5c5c\"", "payload.photo ~= \"\" and payload.photo or", "M20.00 150.00L120.00 150.00L70.00 110.00", "#c8283c", "opacity = 0.50", "Hello, {{ payload.guest.name }}", "bold = true", "guest = { name = \"guest name\" }"] {
        assert!(s.contains(p), "no {p}\n{s}");
    }
    assert!(!s.contains("never seen"));
    let (s, _) = design("badge.svg");
    assert!(s.contains("{{ payload.person.name }}") && s.contains("{{ payload.role }}") && s.contains(".a{fill:#0f5c5c}"), "{s}");
    let (s, _) = design("feedback.texts.xlsx");
    assert!(s.contains("texts(\"library\""));
}
/// Damaged files say so, and never stop the program.
// spec: port.cut
#[test]
fn designs_cut_short() {
    for name in ["feedback.docx", "card.psd", "feedback.texts.xlsx"] {
        let all = std::fs::read(format!("{DIR}{name}")).unwrap();
        let step = all.len() / 60 + 1;
        for n in (0..all.len()).step_by(step) {
            let _ = lilavati_script::port::port_bytes(name, &all[..n], &|_| None);
            let mut b = all.clone();
            for k in 0..8 { let at = (n + k * 7919) % b.len(); b[at] ^= 0x5a; }
            let _ = lilavati_script::port::port_bytes(name, &b, &|_| None);
        }
    }
}

/// A script of our own is taken as it is, to the last sign.
// spec: port.kinds
#[test]
fn own_scripts() {
    let s = "page{ size = \"A4\" }\ntext(\"Hello\")  -- a note\n";
    assert_eq!(lilavati_script::port::port("x.lua", s, &|_| None).unwrap(), s);
}
