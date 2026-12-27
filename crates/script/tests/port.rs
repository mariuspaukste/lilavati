//! Old reports of a few people, their payloads and the narratives become a template, and everybody comes out the same.
use lilavati_script::Desk;
fn files(at: &str) -> Vec<(String, Vec<u8>)> {
    let root = format!("{}/../../tests/migrate/{at}", env!("CARGO_MANIFEST_DIR")); let mut o = vec![];
    for d in ["old", "people"] { let mut l: Vec<_> = std::fs::read_dir(format!("{root}/{d}")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "pdf" || e == "json")).collect(); l.sort(); for p in l { o.push((p.file_name().unwrap().to_string_lossy().to_string(), std::fs::read(&p).unwrap())); } }
    o
}
// spec: porting.learns
#[test]
fn learns_a_report_and_compares_everyone() {
    let mut f = files("feedback"); let root = format!("{}/../../tests/migrate/feedback", env!("CARGO_MANIFEST_DIR"));
    f.push(("narratives.csv".into(), std::fs::read(format!("{root}/narratives.csv")).unwrap()));
    let rules = lilavati_core::json::Json::parse(&std::fs::read_to_string(format!("{root}/rules.json")).unwrap()).unwrap();
    let mut d = Desk::default(); let told = d.move_over(&f, Some(&rules), "Feedback", false).unwrap();
    println!("{told}"); assert!(told.starts_with("Round 1:"), "{told}");
    let n: usize = told["Round 1: ".len()..].split(' ').next().unwrap().parse().unwrap(); assert!(n >= 3, "{told}");
    assert!(d.text().contains("texts(\"library\"") && d.text().contains("at,note,en,lt"));
}
