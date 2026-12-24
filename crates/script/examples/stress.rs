//! Tries documents with awkward data: long names, huge numbers, no rows, many
//! rows, blanks. `cargo run --release -p lilavati-script --example stress -- FILE...`
use lilavati_core::json::Json;
fn main() {
    for f in std::env::args().skip(1) {
        let src = std::fs::read_to_string(&f).unwrap();
        for how in ["long", "huge", "none", "one", "many", "blank", "letters"] {
            let mut e = lilavati_script::editor();
            lilavati_script::load(&mut e, &src).unwrap();
            let saved = e.save();
            for t in saved.get("data").and_then(Json::arr).unwrap_or(&[]) {
                let Some(rows) = t.get("rows").and_then(Json::arr) else { continue };
                let mut rows = rows.to_vec();
                let cell = |c: &Json| match (how, c) {
                    ("long", Json::Str(s)) if !lilavati_core::date::parse(s).is_some() && s.len() > 3 => Json::Str(format!("{s} and {s}")),
                    ("huge", Json::Num(n)) => Json::Num(-n * 12345.678),
                    ("blank", Json::Str(_)) => Json::Str("".into()),
                    ("blank", Json::Num(_)) => Json::Null,
                    ("letters", Json::Str(s)) if !lilavati_core::date::parse(s).is_some() => Json::Str(format!("{s}<b>&]]\"'\n{{{{x}}}}")),
                    _ => c.clone(),
                };
                match how {
                    "none" => rows.clear(),
                    "one" => rows.truncate(1),
                    "many" => rows = rows.iter().cloned().cycle().take(if rows.is_empty() { 0 } else { 200 }).collect(),
                    _ => rows.iter_mut().for_each(|r| if let Json::Arr(a) = r { *r = a.iter().map(cell).collect::<Vec<_>>().into() }),
                }
                let a = Json::obj().with("name", t.get("name").cloned().unwrap()).with("cols", t.get("cols").cloned().unwrap()).with("rows", rows);
                if let Err(x) = e.exec("data", &a) { println!("{f} {how}: DATA {x}"); }
            }
            let t = std::time::Instant::now();
            let found = e.check();
            let ms = t.elapsed().as_millis();
            let pdf = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| e.pdf().bytes.len()));
            let errs: Vec<String> = e.doc.nodes().iter().flat_map(|n| n.art.iter()).filter_map(|m| if let lilavati_core::art::Prim::Text { s, .. } = &m.prim { ["line ", "attempt", "expected", " nil"].iter().any(|b| s.contains(b)).then(|| s.to_string()) } else { None }).collect();
            println!("== {} {how}: {} found, {ms} ms, pdf {:?}", f.rsplit('/').next().unwrap(), found.len(), pdf.ok());
            for x in errs.iter().take(3) { println!("   ERR {x}"); }
            for p in found.iter().take(4) { println!("   {} {} #{} {}: {}", p.layout, p.page, p.id, p.what, p.text.replace('\n', " ").chars().take(120).collect::<String>()); }
        }
    }
}
