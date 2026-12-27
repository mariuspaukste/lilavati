//! What helps while a script is written.
use lilavati_core::json::Json;
use lilavati_script::Desk;

fn desk(src: &str) -> Desk { let mut d = Desk::default(); d.resume(src); d }
/// Level, line, words, and the script once the tip is taken.
fn tips(src: &str) -> Vec<(u8, u32, String, String)> {
    desk(src).tips().into_iter().map(|t| (t.level, t.line, t.what, t.fix.map_or(String::new(), |f| format!("{}{}{}", &src[..f.at as usize], f.put, &src[f.to as usize..])))).collect()
}
#[track_caller]
fn one(src: &str, level: u8, line: u32, what: &str, mended: &str) {
    assert_eq!(tips(src), [(level, line, what.to_string(), mended.to_string())], "{src}");
    if !mended.is_empty() { assert_eq!(tips(mended), [], "{mended}"); }
}
// spec: help.slips
#[test]
fn slips_are_told_with_what_was_meant() {
    one("headng(\"Hi\")", 2, 1, "there is no word headng. Did you mean heading?", "heading(\"Hi\")");
    one("local total = 4\ntext(\"Sum \" .. total .. totl)", 2, 2, "there is no value totl. Did you mean total?", "local total = 4\ntext(\"Sum \" .. total .. total)");
    one("heading(\"Hi\", { sise = 40 })", 1, 1, "heading has no option sise. Did you mean size?", "heading(\"Hi\", { size = 40 })");
    one("text{ \"Hi\", colr = \"#ff0000\" }", 1, 1, "text has no option colr. Did you mean color?", "text{ \"Hi\", color = \"#ff0000\" }");
    one("sample{ name = \"Asha\", at = { city = \"Pune\" } }\ntext(\"Hi \" .. payload.nme)\ntext(payload.at.city)", 1, 2, "the payload has no nme here. Did you mean name?", "sample{ name = \"Asha\", at = { city = \"Pune\" } }\ntext(\"Hi \" .. payload.name)\ntext(payload.at.city)");
    one("sample{ name = \"Asha\", at = { city = \"Pune\" } }\ntext(\"In {{ payload.at.cty }}\")", 1, 2, "the payload has no cty here. Did you mean city?", "sample{ name = \"Asha\", at = { city = \"Pune\" } }\ntext(\"In {{ payload.at.city }}\")");
    one("local n = null\ntext(`{n}`)", 1, 1, "there is no value null. Did you mean nil?", "local n = nil\ntext(`{n}`)");
    one("local a = 1\ntext(\"x\")", 0, 1, "a isn't used", "");
}
// spec: help.quiet
#[test]
fn examples_have_no_slips() {
    // All that we wrote ourselves is right, so whatever is told about it is wrong.
    let mut n = 0;
    for e in lilavati_script::guide::entries() {
        for x in e.examples() {
            let src = lilavati_script::guide::staged(x, 460.0);
            let t: Vec<_> = desk(&src).tips().into_iter().filter(|t| t.level > 0).map(|t| (t.line, t.what)).collect();
            assert!(t.is_empty(), "{}: {t:?}\n{src}", e.id);
            n += 1;
        }
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/examples");
    for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "lua")) {
        let src = std::fs::read_to_string(&f).unwrap();
        let t: Vec<_> = desk(&src).tips().into_iter().filter(|t| t.level > 0 && !t.what.contains("isn't here yet")).map(|t| (t.line, t.what)).collect();
        assert!(t.is_empty(), "{}: {t:?}", f.display());
        // Tidied, they make the same document.
        let tidy = lilavati_script::tidy(&src).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        assert_eq!(lilavati_script::tidy(&tidy).unwrap(), tidy, "{}", f.display());
        n += 1;
    }
    assert!(n > 60, "{n}");
}
fn value(src: &str, name: &str, line: u32, col: u32, path: &[&str]) -> String {
    desk(src).value(&Json::obj().with("name", name).with("line", line).with("col", col).with("path", path.iter().map(|p| Json::from(*p)).collect::<Vec<_>>())).to_string()
}
// spec: help.holds
#[test]
fn a_name_tells_what_it_holds() {
    let src = "sample{ name = \"Asha\", at = { city = \"Pune\" } }\nlocal sales = data(\"sales\", [[\nmonth,units\nJan,3\nFeb,5\n]])\nlocal total = 0\nfor i, r in ipairs(rows(sales)) do\n  total += r.units\nend\nlocal function twice(n) return n * 2 end\ntext(`{total} {twice(total)}`)\n";
    assert_eq!(value(src, "r", 8, 11, &["units"]), r#"{"count":2,"values":[{"text":"3"},{"text":"5"}]}"#);
    let r = value(src, "r", 8, 11, &[]);
    assert!(r.contains(r#"["month","\"Jan\""]"#), "{r}");
    assert_eq!(value(src, "total", 6, 6, &[]), r#"{"count":1,"values":[{"text":"0"}]}"#);
    // Where it is used, it holds what came of it.
    assert_eq!(value(src, "total", 11, 7, &[]), r#"{"count":1,"values":[{"text":"8"}]}"#);
    assert_eq!(value(src, "total", 8, 2, &[]), r#"{"count":2,"values":[{"text":"3"},{"text":"8"}]}"#);
    assert_eq!(value(src, "n", 10, 24, &[]), r#"{"count":1,"values":[{"text":"8"}]}"#);
    let p = value(src, "payload", 11, 0, &["at"]);
    assert!(p.contains(r#"["city","\"Pune\""]"#), "{p}");
    println!("{}", value(src, "sales", 7, 24, &[]));
}
// spec: help.places
#[test]
fn places_are_counted_as_an_editor_does() {
    let j = desk("local a = \"ąčę😀\" local b = a\ntext(b)").names().to_string();
    assert!(j.contains(r#"{"name":"b","kind":"local","at":[0,24]"#), "{j}");
}
// spec: help.half
#[test]
fn half_written_scripts_never_stop_the_editor() {
    // A crash here would take the whole page along while somebody types.
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    let mut dice = |n: usize| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s % n.max(1) as u64) as usize };
    let bits = ["end", "\"", "`", "{", "}", "(", ")", "]]", "[[", "{{", "}}", "{%", "%}", "\\", "\n", "ą", "😀", " do ", " then ", " if ", "function", "=", "..", "else if ", "&&", "--", "'", "local ", "!", ","];
    let rounds = std::env::var("ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(12);
    for e in lilavati_script::guide::entries() {
        for x in e.examples() {
            let c: Vec<char> = x.chars().collect();
            for r in 0..rounds {
                let mut c = c.clone();
                match r % 3 {
                    0 => c.truncate(dice(c.len())),
                    1 => for _ in 0..1 + dice(4) { let i = dice(c.len() + 1); let b: Vec<char> = bits[dice(bits.len())].chars().collect(); c.splice(i..i, b); },
                    _ => { let i = dice(c.len()); let z = (i + dice(30)).min(c.len()); c.drain(i..z); }
                }
                let src: String = c.into_iter().collect();
                let mut d = Desk::default();
                d.ed.set_today(20_000);
                d.resume(&src);
                let _ = d.names();
                for t in d.tips() { if let Some(f) = t.fix { assert!(src.is_char_boundary(f.at as usize) && src.is_char_boundary(f.to as usize) && f.at <= f.to, "{src}"); } }
                let _ = lilavati_script::tidy(&src);
                let _ = d.value(&Json::obj().with("name", "r").with("line", dice(12) as u32).with("col", dice(30) as u32));
            }
        }
    }
}
