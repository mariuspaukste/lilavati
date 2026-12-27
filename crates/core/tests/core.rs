use lilavati_core::data::*;
use lilavati_core::commands::*;
use lilavati_core::editor::*;
use lilavati_core::font::*;
use lilavati_core::json::Json;
use lilavati_core::lang::built_in;

#[test]
fn wrapping() {
    let f = Face::default();
    let w = |s, px: f32| wrap(s, f, 10.0, px, "en");
    let one = f.width("world", 10.0);
    assert_eq!(w("hello world", one + 0.1), ["hello", "world"]);
    assert_eq!(w("a\n\nb", 50.0), ["a", "", "b"]);
    assert_eq!(w("", 50.0), [""]);
    assert_eq!(w("hello   ", 500.0), ["hello"]);
    assert_eq!(w("abc", 0.0), ["a", "b", "c"]);
    let t = "the quick brown fox jumps over an extraordinarily-long-unbroken-word and stops";
    for px in [20.0, 60.0, 140.0] {
        let l = w(t, px);
        assert_eq!(l.concat().replace(' ', ""), t.replace(' ', ""));
        assert!(l.iter().all(|l| f.width(l, 10.0) <= px + 0.1), "{l:?}");
    }
    assert!("ąčęėįšųūžĄČĘĖĮŠŲŪŽ€„“–".chars().all(|c| f.font().glyph(c) != 0));
}
// spec: data.csv
#[test]
fn csv_as_people_have_it() {
    let get = |src: &str| {
        let (t, notes) = lilavati_core::csv::read("t", src).unwrap();
        let all: Vec<String> = t.columns.iter().map(|c| (0..t.len).map(|i| match c.get(i) { Cell::Num(n) => format!("{n}"), Cell::Str(s) => format!("'{s}'"), c => c.to_string() }).collect::<Vec<_>>().join(" ")).collect();
        (t.cols.join("|"), all, notes.join("; "))
    };
    // Europe, with a semicolon, a decimal comma and the day first.
    let (_, c, n) = get("a;b;c;d\r\n1\u{a0}234,50;24.12.2026;12,5 %;1.234.567,8 €\r\n-99,9;01.01.2027 10:30;-;(5 €)\r\n");
    assert_eq!(c, ["1234.5 -99.9", "'2026-12-24' '2027-01-01 10:30'", "12.5 ''", "1234567.8 -5"], "{n}");
    assert!(n.contains("a: read with a decimal comma") && n.contains("b: dates read as day.month.year"));
    // The United States.
    let (_, c, n) = get("a,b\n\"$1,234.50\",12/24/2026\n($500),1/2/2027\n\"$1,000\",\n");
    assert_eq!(c, ["1234.5 -500 1000", "'2026-12-24' '2027-01-02' ''"]);
    assert!(n.contains("month/day/year"));
    // What could mean two things, or mixes two, stays as it is.
    for s in ["04/05/2026\n06/07/2026", "5 €\n5 $", "+370 612 34567\n8 612 34567", "007\n1,5", "13/01/2026\n01/13/2026", "1.2.3\n1.2.4", "31.02.2026", "24.12.2026\n31.02.2026", "10-12", "12:30", "1 23 456"] {
        let (_, c, _) = get(&format!("a\tb\n{}", s.replace('\n', "\tx\n") + "\tx"));
        assert_eq!(c[0], s.split('\n').map(|x| format!("'{x}'")).collect::<Vec<_>>().join(" "));
    }
    // One comma: decimals where cells are parted by something else, else thousands.
    assert_eq!(get("a;b\n1,234;x\n").1[0], "1.234");
    assert_eq!(get("a,b\n\"1,234\",x\n").1[0], "1234");
    // Headings, line ends, separators.
    assert_eq!(get("a,a,,b\r1,2,3,4\r5,6,7,8").0, "a|a 2|column 3|b");
    assert_eq!(get("sep=|\na|b;c\n1|2\n").0, "a|b;c");
    assert_eq!(get("\"a,b,c\";d\n1;2\n").0, "a,b,c|d");
    assert!(get("a,b\n1,2,3\n").2.contains("1 row has more cells"));
}
// spec: data.csv
#[test]
fn csv() {
    let t = Table::from_csv("t", "\u{feff}a;b;c\r\n1;\"x;\"\"y\"\"\";007\r\n-2.5;;1e3\r\n\r\n").unwrap();
    assert_eq!(t.cols, ["a", "b", "c"]);
    assert_eq!(t.len, 2);
    assert_eq!(t.cell(0, 1), Cell::Str("x;\"y\"".into()));
    assert_eq!(t.cell(0, 2), Cell::Str("007".into()));
    assert_eq!(t.cell(1, 2), Cell::Num(1000.0));
    assert!(Table::from_csv("t", "  \n").is_err());
    assert_eq!(built_in()[0].number(1234567.891), "1\u{a0}234\u{a0}567.89");
    assert_eq!(built_in()[0].number(-0.001), "0");
    assert_eq!(built_in()[0].number(2026.0), "2026");
}
// spec: data.json
#[test]
fn json() {
    let s = r#"{"a":[1,-2.5,1e3,"x\n\"\u00e9\ud83d\ude00"],"b":null,"c":true}"#;
    let j = Json::parse(s).unwrap();
    assert_eq!(Json::parse(&j.to_string()).unwrap(), j);
    for bad in ["", "{", "[1,]", "{\"a\"}", "nul", "1 2", "\"\\x\"", "\"\\u12\""] {
        assert!(Json::parse(bad).is_err(), "{bad}");
    }
    assert!(Json::parse(&"[".repeat(9999)).is_err());
}
// spec: output.commands
#[test]
fn schemas_and_errors() {
    assert_eq!(tools().len(), COMMANDS.len());
    let mut e = Editor::default();
    for (c, a) in [("add", r#"{"kind":"rect","fil":"x"}"#), ("add", r#"{"kind":"rect","fill":"red"}"#), ("set", r#"{"id":9,"x":1}"#), ("nope", "{}"), ("add", r#"{"kind":"rect","x":1e99}"#), ("add", r#"{"kind":"image","src":"https://x.test/a.png"}"#), ("add", r##"{"kind":"rect","fill":"#é1"}"##), ("order", r#"{"to":"front"}"#)] {
        let r = e.exec(c, &Json::parse(a).unwrap());
        assert!(r.is_err() || c == "order", "{c} {a}");
        assert!(e.doc.nodes().is_empty());
    }
}
#[test]
fn order_and_pointer() {
    let mut e = Editor::default();
    e.resize_view(800.0, 800.0, 1.0);
    let ids: Vec<u32> = (0..4).map(|i| e.exec("add", &Json::obj().with("kind", "rect").with("x", i * 5u32)).unwrap().num().unwrap() as u32).collect();
    let mut go = |to: &str, w: &[usize]| {
        e.exec("order", &Json::obj().with("ids", w.iter().map(|i| Json::from(ids[*i])).collect::<Vec<_>>()).with("to", to)).unwrap();
        e.doc.nodes().iter().map(|n| ids.iter().position(|i| *i == n.id).unwrap()).collect::<Vec<_>>()
    };
    assert_eq!(go("front", &[0, 1]), [2, 3, 0, 1]);
    assert_eq!(go("back", &[0, 1]), [0, 1, 2, 3]);
    assert_eq!(go("up", &[0, 1]), [2, 0, 1, 3]);
    assert_eq!(go("down", &[0, 1]), [0, 1, 2, 3]);
    // Resize from the bottom right corner keeps the top left still, rotated or not.
    for rot in [0u32, 30, 90, 200] {
        let mut e = Editor::default();
        e.resize_view(800.0, 800.0, 1.0);
        let id = e.exec("add", &Json::obj().with("kind", "rect").with("x", 200u32).with("y", 200u32).with("rot", rot)).unwrap().num().unwrap() as u32;
        e.exec("select", &Json::obj().with("id", id)).unwrap();
        let n = e.doc.node(id).unwrap().clone();
        let c = n.to_world([n.w, n.h]);
        e.pointer_down(c, 0);
        e.pointer_move([c[0] + 40.0, c[1] + 25.0], 0);
        e.pointer_up([c[0] + 40.0, c[1] + 25.0], 0);
        let m = e.doc.node(id).unwrap();
        let (a, b) = (n.to_world([0.0, 0.0]), m.to_world([0.0, 0.0]));
        assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 0.01, "{rot}: {a:?} {b:?}");
        assert!(m.w != n.w || m.h != n.h);
    }
}

// spec: packing.saved
#[test]
fn packed_files() {
    let mut e = Editor::default();
    let mut csv = "name,qty,price,note,mixed\n".to_string();
    for i in 0..5000 {
        csv += &format!("Ž{},{},{}.{:02},{},{}\n", i % 7, i * 3 - 100, i % 90, i % 100, if i % 5 == 0 { "" } else { "same" }, if i % 2 == 0 { "7" } else { "x" });
    }
    csv += "last,,1.5,,\n";
    e.exec("data", &Json::obj().with("name", "t").with("csv", &*csv)).unwrap();
    e.exec("add", &Json::obj().with("kind", "text").with("text", "ąč 🙂").with("x", 10.5f32)).unwrap();
    e.exec("add", &Json::obj().with("kind", "image").with("src", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")).unwrap();
    e.exec("add", &Json::parse(r#"{"kind":"path","points":[[0,0],[0.123456789,1],[1e-7,0.3]]}"#).unwrap()).unwrap();
    let b = e.pack();
    assert!(b.len() * 3 < csv.len(), "{} of {}", b.len(), csv.len());
    let mut f = Editor::default();
    f.unpack(&b).unwrap();
    assert_eq!(e.save().to_string(), f.save().to_string());
    assert_eq!(f.pack(), b);
    // Damage anywhere is noticed, and never panics even with a matching checksum.
    let mut r = 99u32;
    for _ in 0..3000 {
        r = r.wrapping_mul(1664525).wrapping_add(1013904223);
        let mut c = b.clone();
        let i = r as usize % c.len();
        c[i] ^= 1 << (r >> 29);
        assert!(Editor::default().unpack(&c).is_err());
        let n = c.len() - 4;
        let sum = {
            let mut x = !0u32;
            for y in &c[..n.min(600)] {
                x ^= *y as u32;
                for _ in 0..8 {
                    x = x >> 1 ^ (0xEDB8_8320 & (x & 1).wrapping_neg());
                }
            }
            !x
        };
        let mut c = c[..n.min(600)].to_vec();
        c.extend(sum.to_le_bytes());
        let _ = lilavati_core::pack::unpack(&c);
    }
    assert!(e.unpack(b"LILA").is_err());
}
// spec: data.dates
#[test]
fn dates() {
    use lilavati_core::date::*;
    for d in (-800_000..800_000).step_by(37) {
        let (y, m, day) = from_days(d);
        assert_eq!(to_days(y, m, day), d);
    }
    assert_eq!(parse("1970-01-01"), Some(0));
    assert_eq!(built_in()[0].date(parse("2026-12-24T10:00").unwrap(), "dddd D MMMM YYYY"), "Thursday 24 December 2026");
    assert_eq!(built_in()[0].date(parse("2026-03-05").unwrap(), "DD.MM.YY ddd MMM – ž"), "05.03.26 Thu Mar – ž");
    assert_eq!(iso(add_months(parse("2027-10-31").unwrap(), 4)), "2028-02-29");
    for bad in ["", "24-12-2026", "2026-13-01", "2026-02-29", "2026-1", "12/24/2026", "2026-01-01-01", "x"] {
        assert_eq!(parse(bad), if bad == "2026-1" { parse("2026-01-01") } else { None }, "{bad}");
    }
}

/// What is compressed comes out the same, whatever it is.
// spec: packing.deflate
#[test]
fn compression() {
    use lilavati_core::deflate::zlib;
    let mut seed = 7u64;
    let mut dice = |n: u64| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed % n };
    let mut all: Vec<Vec<u8>> = vec![vec![], vec![1], b"abc".to_vec(), b"aaaaaaaaaaaaaaaaaaaaaaaa".to_vec(), vec![0; 100_000], (0..=255).collect()];
    for n in [10, 400, 5000, 70_000, 200_000] {
        all.push((0..n).map(|_| dice(256) as u8).collect());
        all.push((0..n).map(|_| b"the cat sat "[dice(12) as usize]).collect());
        // Pieces from before, near and far.
        let mut v: Vec<u8> = (0..50).map(|_| dice(256) as u8).collect();
        while v.len() < n {
            let from = dice(v.len() as u64) as usize;
            let k = (1 + dice(400) as usize).min(v.len() - from);
            v.extend_from_within(from..from + k);
            v.push(dice(256) as u8);
        }
        all.push(v);
    }
    // Counts like these ask for very long codes.
    all.push((0..24).flat_map(|i| vec![i as u8; 1 << (i * 2 / 3)]).collect());
    for v in all {
        let z = zlib(&v);
        assert!(lilavati_core::image::inflate(&z[2..], v.len() + 10).as_deref() == Some(&v[..]), "{} bytes", v.len());
        assert!(z.len() < v.len() + v.len() / 50 + 80);
    }
}
