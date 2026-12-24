//! Damages documents at random and sees whether anything breaks. Needs
//! CARGO_PROFILE_RELEASE_PANIC=unwind to go on after a failure.
//! `cargo run --release -p lilavati-script --example fuzz -- SEED COUNT FILE...`
use lilavati_core::json::Json;
struct R(u64);
impl R { fn n(&mut self, m: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % m.max(1) as u64) as usize } }
const BITS: &[&str] = &["<", ">", "</div>", "<div style='", "display:flex;", "width:-5px;", "width:1e9px;", "<table>", "<tr>", "<td colspan=99999>", "<td colspan=0>", "<li>", "</", "&#0;", "&#1114111;", "&amp", "\"", "'", "<svg viewBox='0 0 0 0'>", "<path d='M0 0a0 0 0 1 1 1 1'/>", "<path d='m1e30 1zzh-9e99'/>", "transform='scale(0)'", "transform='rotate(1e30)'", "<b><i><u>", "{{ x }}", "{% for i=1,3 do %}", "{% end %}", "margin:-900px;", "font-size:0;", "font-size:99999px;", "line-height:0;", "\u{202e}", "e\u{301}", "👩‍👩‍👧", "\0", "NaN", "-", "9999999999999999999", "<ul><ul><ul>", "padding:50%;", "<br>", "<!--", "-->", "<style>", "}", "{", "*{", "w=0", "w=-3", "h=1e30"];
fn hurt(s: &str, r: &mut R) -> String {
    let mut c: Vec<char> = s.chars().collect();
    for _ in 0..1 + r.n(6) {
        let i = r.n(c.len() + 1);
        match r.n(4) {
            0 => { let j = (i + r.n(30)).min(c.len()); c.drain(i..j); }
            1 => { let j = (i + r.n(60)).min(c.len()); let p: Vec<char> = c[i..j].to_vec(); let k = r.n(c.len() + 1); c.splice(k..k, p); }
            _ => { c.splice(i..i, BITS[r.n(BITS.len())].chars()); }
        }
    }
    c.into_iter().collect()
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (from, count): (u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let docs: Vec<String> = a[3..].iter().map(|f| std::fs::read_to_string(f).unwrap()).filter(|s| lilavati_script::uses(s).is_empty()).collect();
    let mut e = lilavati_script::editor();
    let (mut slow, mut loaded) = (0, 0);
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        for _ in 0..5 { r.n(2); }
        let src = &docs[r.n(docs.len())];
        let t = std::time::Instant::now();
        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if seed % 3 == 0 {
                // The file itself.
                loaded += lilavati_script::load(&mut e, &hurt(src, &mut r)).is_ok() as u32;
            } else {
                lilavati_script::load(&mut e, src).unwrap();
                let ids: Vec<u32> = e.doc.nodes().iter().map(|n| n.id).collect();
                for _ in 0..3 {
                    let id = ids[r.n(ids.len())];
                    let was = e.exec("get", &Json::obj().with("id", id)).unwrap();
                    for k in ["html", "text", "code", "style", "each"] {
                        if let Some(s) = was.get(k).and_then(Json::str) { let _ = e.exec("set", &Json::obj().with("ids", vec![Json::from(id)]).with(k, hurt(s, &mut r))); }
                    }
                    let k = ["x", "y", "w", "h", "size", "rot", "gap", "columns", "top", "stroke_w", "radius", "shadow", "leading"][r.n(13)];
                    let v = [0.0, -1.0, 1e9, 0.0001, 7.0, -1e30, 3e5][r.n(7)];
                    let _ = e.exec("set", &Json::obj().with("ids", vec![Json::from(id)]).with(k, v));
                }
            }
            if std::env::var("DUMP").is_ok() { std::fs::write("/tmp/w/slow.lua", lilavati_script::save(&e)).unwrap(); eprintln!("loaded {:?}", t.elapsed()); }
            e.check();
            let s = lilavati_script::save(&e);
            let mut f = lilavati_script::editor();
            lilavati_script::load(&mut f, &s).unwrap();
            let s2 = lilavati_script::save(&f);
            if s != s2 { let i = s.bytes().zip(s2.bytes()).take_while(|(a, b)| a == b).count(); let cut = |s: &str| String::from_utf8_lossy(&s.as_bytes()[i.saturating_sub(60)..(i + 60).min(s.len())]).to_string(); println!("seed {seed} DIFFERS {:?} / {:?}", cut(&s), cut(&s2)); }
            e.html();
            e.pdf();
        }));
        let ms = t.elapsed().as_millis();
        if ok.is_err() { println!("seed {seed} FAILED"); e = lilavati_script::editor(); }
        if ms > 3000 { println!("seed {seed} took {ms} ms"); slow += 1; }
    }
    println!("done, {loaded} damaged files still opened, {slow} slow");
}
