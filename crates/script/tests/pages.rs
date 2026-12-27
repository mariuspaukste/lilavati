//! Where lines and pages end, for texts that the scores choose: the same
//! report for hundreds of people, in two languages and on pages of many sizes.
//! The rules are those of CSS Fragmentation (chapters 4.3 and 4.4) and of
//! word processors.
use lilavati_core::json::Json;
use lilavati_core::model::{Kind, Node};
use lilavati_core::art::Prim;

const SCALES: [&str; 6] = ["listen", "speak", "decide", "calm", "plan", "learn"];

/// One line of a page: height of its foot, size, words, element, bold.
#[derive(Debug, Clone)]
struct Line { page: u32, y: f32, size: f32, s: String, of: u32, bold: bool, x: f32 }

fn lines(nodes: &[Node], page: &lilavati_core::model::Page) -> Vec<Line> {
    let mut out: Vec<Line> = vec![];
    for n in nodes.iter().filter(|n| n.shown && !n.every && n.on != 1) {
        for m in n.art.iter() {
            let Prim::Text { x, y, s, size, face, .. } = &m.prim else { continue };
            let at = n.y + y;
            let p = page.at(at);
            let y = at - page.rect(p).y0;
            match out.last_mut() {
                Some(l) if l.of == n.id && l.page == p && (l.y - y).abs() < 1.0 => { l.s += " "; l.s += s; l.bold &= face.bold; }
                _ => out.push(Line { page: p, y, size: *size, s: s.to_string(), of: n.id, bold: face.bold, x: *x }),
            }
        }
    }
    out
}
struct Dice(u64);
impl Dice {
    fn to(&mut self, n: u64) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 % n }
}

// spec: document.pages
#[test]
fn every_permutation_keeps_the_rules() {
    let src = std::fs::read_to_string(format!("{}/../../web/examples/narrative.lua", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let mut wrong: Vec<String> = vec![];
    let (mut ends, mut most, mut cuts, mut few) = (std::collections::HashSet::new(), 0, 0, 0);
    let some = std::env::var("SOME").ok().and_then(|s| s.parse().ok()).unwrap_or(120);
    for round in 0..some {
        let size = ["size = \"A4\"", "size = \"Letter\"", "w = 560, h = 794", "w = 420, h = 595", "size = \"A4 landscape\", columns = 2", "w = 794, h = 500"][round % 6];
        let margin = [64, 40, 48][dice.to(3) as usize];
        let src = src.replace("size = \"A4\", margin = 64", &format!("{size}, margin = {margin}"));
        let scores: Vec<u64> = SCALES.iter().map(|_| dice.to(10) + 1).collect();
        let mut d = lilavati_script::Desk::default();
        d.open(&src).unwrap();
        let list = SCALES.iter().zip(&scores).fold(Json::obj(), |j, (k, v)| j.with(k, *v as f64));
        d.send(Json::obj().with("name", ["Rasa", "Konstantinas-Viltautas"][round % 2]).with("role", "baker").with("scores", list)).unwrap();
        let lt = round / 6 % 2 == 1;
        d.choose("input", &Json::obj().with("name", "language").with("value", if lt { "Lietuvių" } else { "English" })).unwrap();
        d.follow();
        assert!(d.mistake.is_none(), "{:?}", d.mistake.as_ref().map(|m| &m.what));
        let doc = d.ed.sheet.as_deref().expect("a layout for paper");
        let page = doc.page;
        let who = format!("{size}, margin {margin}, {}, {scores:?}", if lt { "lt" } else { "en" });
        let all = lines(doc.nodes(), &page);
        let words: String = all.iter().map(|l| l.s.as_str()).collect::<Vec<_>>().join(" ");
        if lt != words.contains("Ši ataskaita") { wrong.push(format!("{who}: the wrong language")); }
        let mut say = |p: u32, what: String| wrong.push(format!("{who}: page {}: {what}", p + 1));
        most = most.max(page.count);
        let cols = if size.contains("columns") { 2.0 } else { 1.0 };
        let wide = (page.w - 2.0 * margin as f32 - (cols - 1.0) * 24.0) / cols;
        for n in doc.nodes().iter().filter(|n| n.shown && !n.every && n.on != 1) {
            let (a, b) = (page.at(n.y + 0.5), page.at(n.y + n.h - 0.5));
            let low = n.y + n.h - page.rect(a).y0;
            if a != b || low > page.h - margin as f32 + 1.0 { say(a, format!("an element reaches to {low} of {}", page.h)); }
        }
        let last = all.iter().filter(|l| l.page == page.count - 1).map(|l| l.y).fold(0.0, f32::max);
        if page.count > 1 && last < page.h * 0.2 { few += 1; }
        // What stands on each page, column by column.
        for w in all.windows(2) {
            if w[0].of == w[1].of && w[0].page == w[1].page && w[1].y - w[0].y < w[1].size * 0.9 { say(w[0].page, format!("lines on top of each other: {}", w[1].s)); }
        }
        for (i, l) in all.iter().enumerate() {
            let next = all.get(i + 1);
            let gone = |n: &Line| n.page != l.page || n.y < l.y - 1.0;
            if let Some(n) = next.filter(|n| gone(n)) {
                ends.insert((round % 6, l.s.clone()));
                if l.bold && n.of != l.of { say(l.page, format!("a heading is last: {}", l.s)); }
            }
        }
        // Parts of one paragraph: at least two lines on each side.
        for (i, n) in doc.nodes().iter().enumerate() {
            let Kind::Text(t) = &n.kind else { continue };
            if t.cut == [0.0; 2] { continue }
            cuts += 1;
            let own: Vec<&Line> = all.iter().filter(|l| l.of == n.id).collect();
            let blank = |a: &Line, b: &Line| b.y - a.y > b.size * 2.2;
            let first = 1 + own.windows(2).take_while(|w| !blank(w[0], w[1])).count();
            let last = 1 + own.windows(2).rev().take_while(|w| !blank(w[0], w[1])).count();
            let whole = |s: &str| s.trim_end().ends_with(['.', '“', '”', '?', '!']);
            if own.is_empty() { say(page.at(n.y), "an empty part".into()); continue }
            // It goes on in the next part, in the middle of a paragraph.
            if t.cut[1] > 0.0 && !whole(&own[own.len() - 1].s) && last < 2 { say(own[0].page, format!("one line is left behind: {}", own[own.len() - 1].s)); }
            let before = doc.nodes()[..i].iter().rev().find(|b| matches!(&b.kind, Kind::Text(p) if p.text == t.text && p.cut[1] == t.cut[0]));
            if let (true, Some(b)) = (t.cut[0] > 0.0, before) {
                let end = all.iter().filter(|l| l.of == b.id).next_back();
                if end.is_some_and(|e| !whole(&e.s)) && first < 2 { say(own[0].page, format!("one line goes over: {}", own[0].s)); }
            }
        }
        // No line but the last of a paragraph is far too short, and none too long.
        for l in &all {
            let Some(n) = doc.nodes().iter().find(|n| n.id == l.of) else { continue };
            if l.x < 14.0 && (lilavati_core::font::Face { bold: l.bold, ..Default::default() }).width(&l.s, l.size) > n.w * 1.02 + 1.0 && n.w > wide * 0.5 { say(l.page, format!("too long: {}", l.s)); }
        }
        // Nothing got lost: all of what was chosen is there, in order.
        let bare = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        let have = bare(&words);
        {
            let mut at = 0;
            for n in d.ed.doc.nodes().iter().filter(|n| n.on != 1 && !n.every) {
                let Kind::Text(t) = &n.kind else { continue };
                if t.cut[0] > 0.0 || t.text.contains(['*', '[', '{', '\u{e000}']) { continue }
                let s = bare(&t.text);
                match have[at..].find(&s) { Some(i) => at += i + s.len(), None => say(0, format!("lost or out of order: {}", t.text)) }
            }
        }
    }
    println!("{} different ends of pages or columns, {cuts} parts of divided texts, up to {most} pages, {few} of {some} last pages nearly empty", ends.len());
    assert!(ends.len() > some.min(300) as usize, "the scores should move where pages end, only {} do", ends.len());
    wrong.dedup();
    assert!(wrong.is_empty(), "{} faults\n{}", wrong.len(), wrong.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}

fn open(src: &str) -> lilavati_script::Desk {
    let mut d = lilavati_script::Desk::default();
    d.open(src).unwrap();
    d
}
fn words(d: &lilavati_script::Desk) -> Vec<String> {
    lines(d.ed.doc.nodes(), &d.ed.doc.page).into_iter().map(|l| l.s).collect()
}

/// The last line isn't one short word, and no line is added for that.
// spec: document.pages
#[test]
fn last_lines() {
    let body = "The quick brown fox jumps over the lazy dog and then it goes on to sleep in the warm afternoon sun";
    let mut alone = [0, 0];
    for w in 200..700 {
        let of = |how: &str| words(&open(&format!("page{{ w = 900, h = 900, margin = 20 }}\nbox{{ w = {w}, h = 1 }}\ncard{{ w = {w}, pad = 0, text(\"{body}\", {{ wrap = \"{how}\" }}) }}")));
        let (plain, pretty, even) = (of("plain"), of("pretty"), of("balance"));
        assert_eq!((plain.len(), plain.len()), (pretty.len(), even.len()), "{w}");
        for all in [&plain, &pretty, &even] { assert_eq!(all.join(" "), body, "{w}"); }
        if plain.len() > 1 {
            alone[0] += (!plain[plain.len() - 1].contains(' ')) as usize;
            alone[1] += (!pretty[pretty.len() - 1].contains(' ')) as usize;
        }
        let (a, b) = (plain.iter().map(String::len).min().unwrap(), even.iter().map(String::len).min().unwrap());
        assert!(b + 3 >= a, "{w}: {even:?}");
    }
    assert!(alone[0] > 20 && alone[1] * 4 < alone[0], "{alone:?}");
}

/// A word that is too long is divided at a syllable, in texts and in tables.
#[test]
fn long_words() {
    let d = open("page{ w = 500, h = 900, margin = 20, lang = \"lt\" }\ncard{ w = 95, pad = 0, text(\"Nebeprisikiškiakopūsteliaudavome dažnai\") }");
    let all = words(&d);
    assert!(all.len() > 2 && all[..all.len() - 2].iter().all(|l| l.ends_with('-')), "{all:?}");
    assert_eq!(all.concat().replace(['-', ' '], "").replace("dažnai", ""), "Nebeprisikiškiakopūsteliaudavome");
    let d = open("page{ w = 300, h = 900, margin = 20 }\ndata(\"t\", { { a = \"Internationalization responsibilities\", b = \"Interdepartmental communication\", c = \"Incomprehensibilities\", d = \"Characteristically\" } })\ntable{ \"t\" }");
    let all = words(&d).join(" ");
    assert!(all.contains("- ") , "{all}");
}

/// What is only for the screen takes no room on paper, and the other way round.
#[test]
fn only_there() {
    let d = open("page{ size = \"A4\", margin = 50, gap = 10 }\nbox{ h = 100, on = \"screen\" }\nbox{ h = 60, on = \"paper\" }\nbox{ h = 900 }\nbox{ h = 60 }");
    let at = |n: &[Node]| n.iter().map(|n| n.y).collect::<Vec<_>>();
    assert_eq!(at(d.ed.doc.nodes()), [50.0, 150.0, 160.0, 1163.0 + 50.0]);
    assert_eq!(at(d.ed.sheet.as_deref().unwrap().nodes()), [50.0, 50.0, 120.0, 1163.0 + 50.0]);
    let mut d = open("page{ size = \"A4\", margin = 50, gap = 10 }\nbox{ h = 100, on = \"screen\" }\nbox{ h = 900 }\nbox{ h = 60 }");
    assert_eq!((d.ed.doc.page.count, d.ed.pdf().pages, d.ed.doc.page.count), (2, 1, 2));
}

/// Paragraphs within one text keep the rules too, and a line that leads to a list isn't last.
#[test]
fn inside_a_text() {
    let body = "First words of it.\\n\\nThese are the reasons:\\n- one\\n- two\\n- three\\n\\n**A title**\\nAnd after the title there is a longer paragraph that takes several lines on this narrow page, so that it can be divided in the middle of it.";
    for h in 200..420 {
        let d = open(&format!("page{{ w = 300, h = 500, margin = 30, gap = 10 }}\nbox{{ h = {h} }}\ntext(\"{body}\")"));
        let all = lines(d.ed.doc.nodes(), &d.ed.doc.page);
        for w in all.windows(2).filter(|w| w[0].page != w[1].page) {
            assert!(!w[0].s.ends_with(':') && !w[0].bold, "{h}: {:?}", w[0]);
        }
    }
}

/// Tables by chance: cells over columns and rows, tables in cells, rows taller
/// than a page, narrow columns. Nothing gets lost, nothing leaves the page, and
/// no words lie on each other.
// spec: document.complete
#[test]
fn tables_by_chance() {
    let mut dice = Dice(77);
    let mut wrong = vec![];
    let some = std::env::var("SOME").ok().and_then(|s| s.parse().ok()).unwrap_or(150);
    for round in 0..some {
        let mut nr = 0;
        fn cell(dice: &mut Dice, nr: &mut usize, deep: usize) -> String {
            let mut words = |dice: &mut Dice, n: u64| (0..=dice.to(n)).map(|_| { *nr += 1; format!("w{nr}{}", ["", "x", "yzab", "mnopqrst"][dice.to(4) as usize]) }).collect::<Vec<_>>().join(" ");
            match dice.to(if deep > 0 { 12 } else { 9 }) {
                0 => words(dice, 150),
                1 => format!("<p>{}</p><p>{}</p>", words(dice, 20), words(dice, 20)),
                2 => format!("<ul><li>{}</li><li>{}</li></ul>", words(dice, 6), words(dice, 6)),
                3..=8 => words(dice, 8),
                _ => table(dice, nr, deep - 1),
            }
        }
        fn table(dice: &mut Dice, nr: &mut usize, deep: usize) -> String {
            let (cols, rows) = (1 + dice.to(if deep > 1 { 4 } else { 2 }), 1 + dice.to(if deep > 1 { 14 } else { 4 }));
            let look = ["", " border=\"1\"", " style=\"width:100%\"", " style=\"border-spacing:6px\"", " style=\"width:100%\"", " style=\"border-collapse:collapse;border:2px solid #333\""][dice.to(6) as usize];
            let mut s = format!("<table{look}>");
            if dice.to(4) == 0 { s += &format!("<thead><tr>{}</tr></thead>", (0..cols).map(|_| { *nr += 1; format!("<th>w{nr}</th>") }).collect::<String>()); }
            for _ in 0..rows {
                s += "<tr>";
                let mut c = 0;
                while c < cols {
                    let wide = if dice.to(5) == 0 { 1 + dice.to(cols - c) } else { 1 };
                    let down = if dice.to(7) == 0 { 2 } else { 1 };
                    s += &format!("<td colspan=\"{wide}\" rowspan=\"{down}\" style=\"padding:4px;vertical-align:{}\">{}</td>", ["top", "middle", "bottom", "baseline"][dice.to(4) as usize], cell(dice, nr, deep));
                    c += wide;
                }
                s += "</tr>";
            }
            s + "</table>"
        }
        let html = table(&mut dice, &mut nr, 2);
        let (w, h) = [(794, 1123), (420, 595), (1123, 500)][dice.to(3) as usize];
        let d = open(&format!("page{{ w = {w}, h = {h}, margin = 40 }}\nbox{{ h = {} }}\nhtml([==[{html}]==])", 10 + dice.to(300)));
        let page = d.ed.doc.page;
        let mut at: Vec<(u32, f32, f32, f32, f32, String)> = vec![];
        for n in d.ed.doc.nodes().iter().skip(1) {
            for m in n.art.iter() {
                let Prim::Text { x, y, s, size, face, .. } = &m.prim else { continue };
                let p = page.at(n.y + y - 2.0);
                at.push((p, n.x + x, n.y + y - page.rect(p).y0, face.width(s, *size), *size, s.to_string()));
            }
        }
        let all: String = at.iter().map(|a| a.5.replace(['-', '•', '–', ' '], "")).collect();
        for k in 1..=nr {
            let w = format!("w{k}");
            // The next letter isn't a digit.
            if !all.match_indices(&w).any(|(i, _)| !all[i + w.len()..].starts_with(|c: char| c.is_ascii_digit())) { wrong.push(format!("{round}: {w} is lost")); break; }
        }
        if at.iter().any(|a| a.1 + a.3 > w as f32 - 40.0 + 2.0) { let a = at.iter().find(|a| a.1 + a.3 > w as f32 - 38.0).unwrap(); wrong.push(format!("{round}: sticks out at the right: {a:?}")); }
        if let Some(a) = at.iter().find(|a| a.2 > h as f32 - 36.0 || a.2 < 38.0) { wrong.push(format!("{round}: outside of the page: {a:?} of {h}")); }
        'over: for (i, a) in at.iter().enumerate() {
            for b in &at[i + 1..] {
                if a.0 == b.0 && (a.2 - b.2).abs() < a.4.min(b.4) * 0.6 && a.1 + 0.5 < b.1 + b.3 && b.1 + 0.5 < a.1 + a.3 { wrong.push(format!("{round}: one on the other: {a:?} {b:?}")); break 'over; }
            }
        }
    }
    assert!(wrong.is_empty(), "{} faults\n{}", wrong.len(), wrong.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

/// A row taller than a page goes on, on the next one, with all of its words.
// spec: document.complete
#[test]
fn a_tall_row_goes_on() {
    for (many, h) in [(120, 400), (30, 300), (700, 500), (13, 260)] {
        for above in [0, 60, 150] {
            let d = open(&format!("page{{ w = 500, h = {h}, margin = 40 }}\nbox{{ h = {} }}\ndata(\"t\", {{ {{ a = \"zero\", b = \"few\", c = 1 }}, {{ a = \"first\", b = (\"Some words of a long story. \"):rep({many}), c = 5 }}, {{ a = \"second\", b = \"short\", c = 6 }} }})\ntable{{ \"t\", total = true }}", above + 1));
            let all = lines(d.ed.doc.nodes(), &d.ed.doc.page);
            let words: String = all.iter().map(|l| l.s.as_str()).collect::<Vec<_>>().join(" ");
            assert_eq!(words.matches("story").count(), many, "{many} {h} {above}");
            assert!(words.contains("second") && all.iter().all(|l| l.y < h as f32 - 38.0), "{many} {h} {above}");
        }
    }
}

/// A password, files inside, and what the file says about itself.
// spec: pdf.shut
#[test]
fn shut_files() {
    let of = |more: &str| {
        let mut b = lilavati_script::build(&format!("sample{{ code = 'oak-tree', n = 3 }}\npdf{{ author = 'Ann (A)', {more} }}\nwatermark('DRAFT')\ntext('Secret words')"), &Default::default()).ok().unwrap();
        b.ed.pdf().bytes
    };
    let has = |b: &[u8], s: &str| b.windows(s.len()).any(|w| w == s.as_bytes());
    let open = of("attach = { ['a.json'] = payload }");
    assert!(has(&open, "/EmbeddedFile/Subtype/application#2Fjson") && has(&open, "<pdfaid:part>3") && has(&open, "Ann (A)"));
    let shut = of("password = payload.code, copy = false");
    assert!(has(&shut, "/Encrypt") && has(&shut, "/AESV3") && !has(&shut, "Ann (A)") && !has(&shut, "pdfaid") && !has(&shut, "Secret"));
    assert_eq!(shut, of("password = payload.code, copy = false"), "the same content gives the same file");
}
