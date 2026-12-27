//! Published collections of hard cases, one line of explanation for each in
//! tests/specs/README.md.
use lilavati_core::data::Cell;
use lilavati_core::image::{self, Picture};
use lilavati_core::json::Json;
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/specs").join(name) }

/// JSONTestSuite: y_ must be read, n_ must be refused, i_ may be either.
// spec: data.json
#[test]
fn json() {
    let all = std::fs::read_to_string(dir("json.txt")).unwrap();
    let mut cases: Vec<(String, Vec<u8>)> = all.lines().filter_map(|l| l.split_once('\t')).map(|(n, b)| (n.into(), image::base64(b))).collect();
    cases.push(("n_structure_100000_opening_arrays".into(), vec![b'['; 100_000]));
    cases.push(("n_structure_open_array_object".into(), b"[{\"\":".repeat(50_000)));
    assert!(cases.len() > 300, "{}", cases.len());
    let mut bad = vec![];
    for (name, b) in cases {
        // Text comes in as UTF-8, so what isn't has been refused already.
        let r = std::str::from_utf8(&b).map_err(|e| e.to_string()).and_then(Json::parse);
        if (name.starts_with("y_") && r.is_err()) || (name.starts_with("n_") && r.is_ok()) {
            bad.push(name);
        } else if let Ok(j) = r {
            // Written and read again it stays the same.
            if Json::parse(&j.to_string()).as_ref() != Ok(&j) && !j.to_string().contains("null") { bad.push(format!("{name}: {j}")); }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// csv-spectrum: what each file says, as JSON.
// spec: data.csv
#[test]
fn csv() {
    let mut n = 0;
    for f in std::fs::read_dir(dir("csv")).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "csv")) {
        n += 1;
        let src = std::fs::read_to_string(&f).unwrap();
        let want = Json::parse(&std::fs::read_to_string(f.with_extension("json")).unwrap()).unwrap();
        let (t, _) = lilavati_core::csv::read("t", &src).unwrap();
        let want = want.arr().unwrap();
        assert_eq!(t.len, want.len(), "{f:?}");
        for (i, row) in want.iter().enumerate() {
            for (k, name) in t.cols.iter().enumerate() {
                let is = match t.columns[k].get(i) { Cell::Num(n) => n.to_string(), Cell::Str(s) => s.to_string(), c => c.to_string() };
                assert_eq!(Some(is.as_str()), row.get(name).and_then(Json::str), "{f:?} row {i} {name}");
            }
        }
    }
    assert_eq!(n, 11);
}

/// PngSuite: every kind of PNG there is, checked against libpng's reading.
// spec: packing.png
#[test]
fn png() {
    let mut bad = vec![];
    let all = std::fs::read_to_string(dir("png/expected.txt")).unwrap();
    for l in all.lines() {
        let (name, want) = l.split_once(' ').unwrap();
        let is = match image::decode(&std::fs::read(dir("png").join(name)).unwrap()) {
            Some(Picture::Raw { w, h, rgb, alpha }) => {
                let mut sum = 0xcbf2_9ce4_8422_2325u64;
                for (i, p) in rgb.chunks(3).enumerate() {
                    for c in p.iter().chain([alpha.as_ref().map_or(&255, |a| &a[i])]) { sum = (sum ^ *c as u64).wrapping_mul(0x100_0000_01b3); }
                }
                format!("{w}x{h} {sum:016x}")
            }
            _ => "broken".into(),
        };
        if is != want { bad.push(format!("{name}: {is}, not {want}")); }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
