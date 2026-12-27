use lilavati_core::editor::Editor;
use lilavati_core::json::Json;
use lilavati_core::model::Kind;
use lilavati_core::render::List;
use lilavati_script::*;

const SAMPLE: &str = include_str!("../../../web/sample.lua");

fn sample() -> Editor {
    let mut e = editor();
    load(&mut e, SAMPLE).unwrap();
    e
}
/// All text a node paints.
fn words(e: &Editor, id: u32) -> String {
    use lilavati_core::art::Prim;
    let n = e.doc.node(id).unwrap();
    n.art.iter().filter_map(|m| if let Prim::Text { s, .. } = &m.prim { Some(&**s) } else { None }).collect::<Vec<_>>().join("|")
}
fn ex(e: &mut Editor, name: &str, a: &str) -> Json {
    e.exec(name, &Json::parse(a).unwrap()).unwrap()
}

// spec: script.words
#[test]
fn sample_has_no_errors() {
    let e = sample();
    for n in e.doc.nodes() {
        let w = words(&e, n.id);
        assert!(!w.contains("line ") && !w.contains("attempt") && !w.contains("No "), "{w}");
    }
}
// spec: output.same
#[test]
fn files_round_trip() {
    let e = sample();
    let s = save(&e);
    let mut f = editor();
    load(&mut f, &s).unwrap();
    assert_eq!(s, save(&f));
    assert_eq!(e.doc.nodes().len(), f.doc.nodes().len());
    for (a, b) in e.doc.nodes().iter().zip(f.doc.nodes()) {
        assert_eq!(a, b);
    }
}
// spec: output.same
#[test]
fn odd_strings_round_trip() {
    let mut e = editor();
    for t in ["]]", "a\n]]\n]=]", "\\n \"q\" \n", "tab\there", "ąčę – हिन्दी 🙂", "\n\nlead", "ends]\n]", "--[["] {
        let a = Json::obj().with("kind", "text").with("text", t);
        e.exec("add", &a).unwrap();
    }
    ex(&mut e, "data", r#"{"name":"odd]] name","rows":[{"a b":1,"end":"x","ok":true},{"a b":null,"end":"]]","ok":false}]}"#);
    let s = save(&e);
    let mut f = editor();
    load(&mut f, &s).unwrap_or_else(|x| panic!("{x}\n{s}"));
    assert_eq!(e.save().to_string(), f.save().to_string());
}
// spec: output.bad
#[test]
fn bad_files_change_nothing() {
    let mut e = sample();
    let before = save(&e);
    for bad in ["return 5", "return {}", "x = ", "while true do end", "return doc.list()", "local t={} t.nodes=t return t"] {
        assert!(load(&mut e, bad).is_err(), "{bad}");
        assert_eq!(before, save(&e), "{bad}");
    }
}
// spec: document.live
#[test]
fn live_text_filters_and_conditions() {
    let mut e = editor();
    ex(&mut e, "data", r#"{"name":"s","csv":"r,v\nN,10\nS,5\nN,1"}"#);
    let t = ex(&mut e, "add", r#"{"kind":"text","w":500,"text":"{{ sum(s.v) }} of {{ count(s.r) }} {{ s.nope }}"}"#).num().unwrap() as u32;
    let i = ex(&mut e, "add", r#"{"kind":"input","name":"pick","column":"r"}"#).num().unwrap() as u32;
    let c = ex(&mut e, "add", r#"{"kind":"rect","show":"input.pick == 'S'"}"#).num().unwrap() as u32;
    assert_eq!(words(&e, t), "16 of 3");
    assert!(!e.doc.node(c).unwrap().shown);
    ex(&mut e, "input", r#"{"name":"pick","value":"S"}"#);
    assert_eq!(words(&e, t), "5 of 1");
    assert!(e.doc.node(c).unwrap().shown);
    // Clicking a chart filters the same column, and the control follows.
    ex(&mut e, "filter", r#"{"column":"r","value":"N"}"#);
    assert_eq!(words(&e, i), "N");
    ex(&mut e, "filter", r#"{"column":"r"}"#);
    assert_eq!(words(&e, i), "All");
    ex(&mut e, "set", &format!(r#"{{"id":{t},"text":"{{{{ 1 + nil }}}} ok"}}"#));
    assert!(words(&e, t).contains("arithmetic"));
}
// spec: document.step
#[test]
fn scripts_are_one_step() {
    let mut e = editor();
    let out = run(&mut e, "local ids={} for i=1,5 do ids[i]=doc.rect{x=i*10} end doc.set(ids[1],{fill='#f00'}) doc.delete{ids[5]} print(#doc.list().nodes) return doc.get(ids[1]).fill").unwrap();
    assert_eq!(out, "4\n#ff0000\n");
    assert!(e.undo());
    assert_eq!(e.doc.nodes().len(), 0);
    assert!(e.redo());
    assert_eq!(e.doc.nodes().len(), 4);
    let before = save(&e);
    assert!(run(&mut e, "doc.rect{} doc.set(1,{x=500}) error('no')").unwrap_err().contains("no"));
    assert_eq!(before, save(&e));
}
// spec: document.alone
#[test]
fn widgets_are_isolated() {
    let mut e = editor();
    ex(&mut e, "add", r#"{"kind":"custom","code":"leak = 7 rect{w=w,h=h}"}"#);
    let b = ex(&mut e, "add", r#"{"kind":"custom","code":"text{text=tostring(leak)}"}"#).num().unwrap() as u32;
    assert_eq!(words(&e, b), "nil");
    let c = ex(&mut e, "add", r#"{"kind":"custom","code":"while true do end"}"#).num().unwrap() as u32;
    assert!(words(&e, c).contains("too long"));
}
// spec: document.complete
#[test]
fn pdf_continues_long_tables() {
    let mut e = sample();
    let p = e.pdf();
    assert!(p.pages > 1 && p.missing.is_empty());
    assert!(p.bytes.starts_with(b"%PDF-1.7"));
}
// spec: document.repaint
#[test]
fn drag_repaints_a_small_area() {
    let mut e = editor();
    e.resize_view(1000.0, 1000.0, 1.0);
    ex(&mut e, "add", r##"{"kind":"rect","x":100,"y":100,"w":50,"h":50}"##);
    ex(&mut e, "add", r##"{"kind":"rect","x":600,"y":600,"w":50,"h":50}"##);
    let mut l = List::default();
    e.paint(&mut l);
    e.pointer_down([120.0, 120.0], 0);
    e.pointer_move([140.0, 120.0], 0);
    e.paint(&mut l);
    let w = f32::from_bits(l.words[3]);
    assert!(w < 100.0, "repainted {w} px");
    e.pointer_up([140.0, 120.0], 0);
    assert_eq!(e.doc.nodes()[0].x, 120.0);
    assert!(e.undo());
    assert_eq!(e.doc.nodes()[0].x, 100.0);
}
// spec: document.undo
#[test]
fn random_edits_undo_and_redo_exactly() {
    let mut e = sample();
    let mut r = 12345u64;
    let mut rnd = |n: u64| {
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (r >> 33) % n
    };
    // Filters and inputs aren't part of undo, so compare nodes and pages only.
    let shot = |e: &Editor| e.doc.nodes().iter().map(|n| n.to_json(&[]).to_string()).collect::<Vec<_>>().join("\n");
    let mut shots = vec![shot(&e)];
    for _ in 0..150 {
        let n = e.doc.nodes().len() as u64;
        let id = if n > 0 { e.doc.nodes()[rnd(n) as usize].id } else { 0 };
        let id2 = if n > 0 { e.doc.nodes()[rnd(n) as usize].id } else { 0 };
        let (name, a) = match rnd(7) {
            0 => ("add", format!(r#"{{"kind":"text","text":"a b c d","x":{},"w":30}}"#, rnd(500))),
            1 if n > 3 => ("delete", format!(r#"{{"ids":[{id},{id2}]}}"#)),
            2 => ("order", format!(r#"{{"ids":[{id},{id2}],"to":"{}"}}"#, ["front", "back", "up", "down"][rnd(4) as usize])),
            3 => ("duplicate", format!(r#"{{"ids":[{id}]}}"#)),
            4 => ("align", format!(r#"{{"ids":[{id},{id2}],"to":"left"}}"#)),
            _ => ("set", format!(r#"{{"ids":[{id}],"x":{},"rot":{}}}"#, rnd(700), rnd(360))),
        };
        ex(&mut e, name, &a);
        let s = shot(&e);
        if s != *shots.last().unwrap() {
            shots.push(s);
        }
    }
    for s in shots.iter().rev().skip(1) {
        // Steps that changed nothing visible (such as reordering twins) may sit between.
        assert!(e.undo());
        assert_eq!(&shot(&e), s);
    }
    for s in shots.iter().skip(1) {
        assert!(e.redo());
        assert_eq!(&shot(&e), s);
    }
    assert!(!matches!(e.doc.nodes()[0].kind, Kind::Image { .. }));
}

// spec: script.words
#[test]
fn examples_have_no_errors() {
    for f in ["invoice", "finance", "operations", "website", "template", "project", "explorer", "loan", "certificate", "shop", "letters", "inspection", "slides", "branches", "lesson", "assessment", "feedback360", "factsheet", "motivation", "leadership", "workstyle"] {
        let src = std::fs::read_to_string(format!("{}/../../web/examples/{f}.lua", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut e = editor();
        load(&mut e, &src).unwrap_or_else(|x| panic!("{f}: {x}"));
        for t in e.doc.data.tables.iter() {
            assert!(t.error.is_empty(), "{f}: {}: {}", t.name, t.error);
        }
        for n in e.doc.nodes() {
            let w = words(&e, n.id);
            assert!(!["[line ", "attempt", "No table", "has no column"].iter().any(|b| w.contains(b)), "{f}: {w}");
        }
        let s = save(&e);
        let found: Vec<String> = e.check().iter().map(|p| format!("{} {} {}: {}", p.layout, p.page, p.what, p.text)).collect();
        assert!(found.is_empty(), "{f}: {found:?}");
        assert_eq!(s, save(&e), "checking {f} changed it");
        let mut g = editor();
        load(&mut g, &s).unwrap_or_else(|x| panic!("{f}: {x}"));
        assert_eq!(s, save(&g), "{f}");
        // Phone layout and back again leaves the document as it was.
        e.resize_view(390.0, 700.0, 1.0);
        e.set_viewing(true);
        for n in e.doc.nodes() {
            assert!(n.x >= -0.5 && n.x + n.w <= if e.doc.page.fixed { e.doc.page.w } else { 390.0 } + 1.0, "{f}: {} sticks out: {} {}", words(&e, n.id), n.x, n.w);
        }
        e.set_viewing(false);
        assert_eq!(s, save(&e), "{f}");
    }
}
// spec: document.rich
#[test]
fn rich_text_handles_any_letters() {
    let mut e = editor();
    for t in ["ąčę **žąsis** `ū` *ė*", "`", "**", "* a * b", "**a", "`š", "# Ž\n- ų\n\n### ", "a**b**c", "***x***"] {
        let a = Json::obj().with("kind", "text").with("md", true).with("text", t).with("w", 60u32);
        e.exec("add", &a).unwrap();
    }
    assert_eq!(words(&e, 1), "ąčę|žąsis|ū|ė");
}
// spec: document.live
#[test]
fn computed_tables_follow_filters_and_undo() {
    let mut e = editor();
    ex(&mut e, "data", r#"{"name":"s","csv":"r,m,v\nN,1,10\nS,1,5\nN,2,1"}"#);
    ex(&mut e, "data", r#"{"name":"p","lua":"return pivot(s,'r','m','v')"}"#);
    ex(&mut e, "data", r#"{"name":"q","lua":"return {{n=sum(p.total)}}"}"#);
    let t = ex(&mut e, "add", r#"{"kind":"text","text":"{{ q.n[1] }}"}"#).num().unwrap() as u32;
    assert_eq!(words(&e, t), "16");
    ex(&mut e, "filter", r#"{"column":"r","value":"S"}"#);
    assert_eq!(words(&e, t), "5");
    ex(&mut e, "filter", r#"{"column":"r"}"#);
    ex(&mut e, "data", r#"{"name":"s","csv":"r,m,v\nN,1,7"}"#);
    assert_eq!(words(&e, t), "7");
    e.undo();
    assert_eq!(words(&e, t), "16");
    assert!(e.exec("data", &Json::parse(r#"{"name":"bad","lua":"return 5"}"#).unwrap()).is_err());
    assert!(e.doc.data.table("bad").is_none());
    let p = e.pdf_each("r").unwrap();
    assert_eq!(p.pages, 2);
    assert_eq!(words(&e, t), "16");
}

// spec: document.settings
#[test]
fn settings_drive_linked_properties() {
    let mut e = editor();
    ex(&mut e, "setting", r##"{"name":"accent","type":"color","value":"#ff0000","group":"Branding"}"##);
    ex(&mut e, "setting", r#"{"name":"company","value":"Ąžuolas"}"#);
    let r = ex(&mut e, "add", r##"{"kind":"rect","bind":{"fill":"setting.accent","w":"#setting.company * 10"}}"##).num().unwrap() as u32;
    let t = ex(&mut e, "add", r#"{"kind":"text","text":"© {{ setting.company }}"}"#).num().unwrap() as u32;
    assert_eq!(e.doc.node(r).unwrap().fill.css(), "#ff0000");
    ex(&mut e, "setting", r##"{"name":"accent","value":"#00aa00"}"##);
    ex(&mut e, "setting", r#"{"name":"company","value":"Oak"}"#);
    assert_eq!(e.doc.node(r).unwrap().fill.css(), "#00aa00");
    assert_eq!((words(&e, t).as_str(), e.doc.node(r).unwrap().w), ("© Oak", 30.0));
    e.undo();
    e.undo();
    assert_eq!((words(&e, t).as_str(), e.doc.node(r).unwrap().fill.css().as_str()), ("© Ąžuolas", "#ff0000"));
    for bad in [r#"{"name":"accent","value":"red"}"#, r#"{"name":"a b"}"#, r#"{"name":"n","type":"number","value":"x"}"#] {
        assert!(e.exec("setting", &Json::parse(bad).unwrap()).is_err(), "{bad}");
    }
    let s = save(&e);
    let mut f = editor();
    load(&mut f, &s).unwrap();
    assert_eq!(s, save(&f));
}
// spec: document.components
#[test]
fn components_have_their_own_values() {
    let mut e = editor();
    ex(&mut e, "setting", r##"{"name":"accent","type":"color","value":"#112233"}"##);
    ex(&mut e, "setting", r#"{"name":"title","value":"Hello"}"#);
    ex(&mut e, "add", r#"{"kind":"rect","x":100,"y":50,"w":200,"h":80,"bind":{"fill":"setting.accent"},"shadow":10}"#);
    ex(&mut e, "add", r#"{"kind":"text","x":110,"y":60,"w":180,"text":"{{ setting.title }}"}"#);
    let c = ex(&mut e, "component", r#"{"name":"Card","ids":[1,2],"own":["title"]}"#).num().unwrap() as u32;
    assert_eq!(e.doc.nodes().len(), 1);
    assert_eq!(words(&e, c), "Hello");
    let d = ex(&mut e, "add", r#"{"kind":"component","use":"Card","x":0,"y":300,"props":{"title":"Labas"}}"#).num().unwrap() as u32;
    assert_eq!((words(&e, c), words(&e, d)), ("Hello".into(), "Labas".into()));
    // The accent stays shared.
    ex(&mut e, "setting", r##"{"name":"accent","value":"#abcdef"}"##);
    let blue = |e: &Editor, id| format!("{:?}", e.doc.node(id).unwrap().art).contains(&format!("{}", 0xabcdefffu32));
    assert!(blue(&e, c) && blue(&e, d));
    let s = save(&e);
    let mut f = editor();
    load(&mut f, &s).unwrap();
    assert_eq!(s, save(&f));
    assert_eq!(words(&f, d), "Labas");
    let ids = ex(&mut e, "detach", &format!(r#"{{"ids":[{d}]}}"#));
    assert_eq!(ids.arr().unwrap().len(), 2);
    assert_eq!(e.doc.nodes().len(), 3);
    ex(&mut e, "undo", "{}");
    assert_eq!(e.doc.nodes().len(), 2);
    assert_eq!(e.pdf().pages, 1);
    assert!(e.exec("add", &Json::parse(r#"{"kind":"component","use":"Nope"}"#).unwrap()).is_err());
    // A component that contains itself through another one still ends.
    ex(&mut e, "component", r#"{"name":"A","nodes":[{"kind":"component","use":"Card"}]}"#);
    ex(&mut e, "component", r#"{"name":"Card","nodes":[{"kind":"component","use":"A"}]}"#);
}
#[test]
fn groups_and_locks() {
    let mut e = editor();
    e.resize_view(800.0, 800.0, 1.0);
    ex(&mut e, "add", r#"{"kind":"rect","x":0,"y":0,"w":50,"h":50}"#);
    ex(&mut e, "add", r#"{"kind":"rect","x":100,"y":0,"w":50,"h":50}"#);
    ex(&mut e, "add", r#"{"kind":"rect","x":0,"y":100,"w":300,"h":300,"locked":true}"#);
    ex(&mut e, "group", r#"{"ids":[1,2]}"#);
    e.pointer_down([20.0, 20.0], 0);
    e.pointer_up([20.0, 20.0], 0);
    assert_eq!(e.selection(), [1, 2]);
    e.pointer_down([20.0, 20.0], 0);
    e.pointer_move([60.0, 20.0], 1);
    e.pointer_up([60.0, 20.0], 1);
    assert_eq!((e.doc.node(1).unwrap().x, e.doc.node(2).unwrap().x), (40.0, 140.0));
    e.pointer_down([150.0, 250.0], 0);
    e.pointer_up([150.0, 250.0], 0);
    assert!(e.selection().is_empty());
}

// spec: document.components
#[test]
fn components_repeat_for_rows() {
    let mut e = editor();
    let rows: Vec<String> = (0..50).map(|i| format!("Item {i},{}", i % 3)).collect();
    e.exec("data", &Json::obj().with("name", "p").with("csv", format!("name,k\n{}", rows.join("\n")))).unwrap();
    ex(&mut e, "component", r#"{"name":"Row","w":200,"h":90,"nodes":[{"kind":"rect","w":200,"h":90,"link":"input.pick={{ prop.name }}"},{"kind":"text","x":10,"y":10,"w":180,"size":14,"text":"{{ prop.name }}"}]}"#);
    let id = ex(&mut e, "add", r#"{"kind":"component","use":"Row","x":40,"y":40,"w":616,"each":"rows(p)","columns":3,"gap":8}"#).num().unwrap() as u32;
    let n = e.doc.node(id).unwrap();
    assert_eq!(n.h, 17.0 * 98.0 - 8.0);
    assert_eq!(words(&e, id).split('|').count(), 50);
    assert_eq!(e.pdf().pages, 2);
    // Following a link inside a copy.
    e.resize_view(794.0, 1123.0, 1.0);
    e.set_viewing(true);
    let (_, t) = e.tip_at([300.0, 60.0]).unwrap();
    assert_eq!(&*t.link, "input.pick=Item 1");
    e.set_viewing(false);
    ex(&mut e, "filter", r#"{"column":"k","value":0}"#);
    assert_eq!(words(&e, id).split('|').count(), 17);
    ex(&mut e, "set", &format!(r#"{{"id":{id},"each":"where(rows(p), function(r) return false end)"}}"#));
    assert_eq!(e.doc.node(id).unwrap().h, 0.0);
    let h = e.html();
    assert!(h.contains("<main class=\"wide\">") && !h.contains("<script"));
}
// spec: web.safe
#[test]
fn web_pages_escape_everything() {
    let mut e = editor();
    let bad = "<script>alert(1)</script>\"'&";
    e.exec("page", &Json::obj().with("title", bad)).unwrap();
    e.exec("add", &Json::obj().with("kind", "text").with("text", bad).with("w", 900u32).with("link", "https://x.test/?a=\"><script>")).unwrap();
    let h = e.html();
    assert!(!h.contains("<script"), "{h}");
}

// spec: script.payload
#[test]
fn text_templates_loop_and_branch() {
    let mut e = editor();
    e.exec("data", &Json::obj().with("name", "s").with("csv", "city,n\nKaunas,2\n\"Vil\"\"n\\ius\",10000")).unwrap();
    let mut say = |t: &str| {
        let id = e.exec("add", &Json::obj().with("kind", "text").with("w", 2000u32).with("text", t)).unwrap().num().unwrap() as u32;
        words(&e, id)
    };
    assert_eq!(say("A\n{% for i, r in ipairs(rows(s)) do %}\n{{ i }}: {{ r.city }} {% if r.n > 5 then %}many{% else %}few{% end %}\n{% end %}\nZ"), "A|1: Kaunas few|2: Vil\"n\\ius many|Z");
    assert_eq!(say("{% local x = nil %}[{{ x }}{{ 10.0 }} {{ 1/4 }}] \\n \"q\" }}"), "[10 0.25] \\n \"q\" }}");
    assert!(say("{% for %}").contains("line"));
    assert!(say("{% x").contains("no %}"));
    assert!(say("{% while true do end %}").starts_with('['));
}

/// Every word a viewer or a printer would show, in document order.
fn all_words(e: &Editor) -> Vec<String> {
    let mut out = vec![];
    for n in e.doc.nodes().iter().filter(|n| n.shown) {
        for m in n.art.iter() {
            if let lilavati_core::art::Prim::Text { s, .. } = &m.prim {
                out.push(s.to_string());
            }
        }
    }
    out
}
// spec: document.grows
#[test]
fn growing_content_moves_the_rest() {
    let mut e = editor();
    e.resize_view(1000.0, 1200.0, 1.0);
    let csv = |n: usize| format!("k,v\n{}", (0..n).map(|i| format!("row{i},{i}")).collect::<Vec<_>>().join("\n"));
    e.exec("page", &Json::parse(r#"{"flow":"pages"}"#).unwrap()).unwrap();
    e.exec("data", &Json::obj().with("name", "t").with("csv", csv(4))).unwrap();
    ex(&mut e, "add", r#"{"kind":"text","x":40,"y":60,"w":600,"size":16,"text":"Head","repeat":true}"#);
    let long = ex(&mut e, "add", r#"{"kind":"text","x":40,"y":100,"w":600,"size":16,"text":"{% for i, k in ipairs(t.k) do %}\nline{{ i }}\n{% end %}"}"#).num().unwrap() as u32;
    ex(&mut e, "add", r##"{"kind":"rect","x":40,"y":200,"w":600,"h":160,"fill":"#eeeeee"}"##);
    ex(&mut e, "add", r#"{"kind":"table","x":60,"y":220,"w":560,"h":120,"size":12,"data":"t"}"#);
    ex(&mut e, "add", r#"{"kind":"text","x":40,"y":400,"w":600,"size":20,"bold":true,"text":"Title"}"#);
    ex(&mut e, "add", r#"{"kind":"custom","x":40,"y":430,"w":600,"h":300,"code":"text{x=0,y=20,text='drawing'}"}"#);
    ex(&mut e, "add", r#"{"kind":"text","x":40,"y":760,"w":600,"size":16,"text":"Gone","show":"false"}"#);
    ex(&mut e, "add", r#"{"kind":"text","x":40,"y":800,"w":600,"size":16,"text":"The end"}"#);
    let saved = save(&e);
    e.set_viewing(true);
    let at = |e: &Editor, w: &str| {
        let n = e.doc.nodes().iter().find(|n| n.art.iter().any(|m| matches!(&m.prim, lilavati_core::art::Prim::Text { s, .. } if &**s == w))).unwrap_or_else(|| panic!("{w} is missing"));
        (e.doc.page.at(n.y), n.y - e.doc.page.rect(e.doc.page.at(n.y)).y0)
    };
    // It fits as drawn, and the hidden line closes up.
    assert_eq!(e.doc.page.count, 1);
    assert_eq!((at(&e, "Title"), at(&e, "The end")), ((0, 400.0), (0, 760.0)));
    e.set_viewing(false);
    assert_eq!(saved, save(&e));
    for n in [12, 40, 90, 400] {
        e.exec("data", &Json::obj().with("name", "t").with("csv", csv(n))).unwrap();
        let saved = save(&e);
        e.set_viewing(true);
        let all = all_words(&e);
        for i in 0..n {
            assert_eq!(all.iter().filter(|w| **w == format!("row{i}")).count(), 1, "row{i} of {n}");
            assert_eq!(all.iter().filter(|w| **w == format!("line{}", i + 1)).count(), 1, "line{i} of {n}");
        }
        let (title, drawing) = (at(&e, "Title"), at(&e, "drawing"));
        assert_eq!((title.0, title.1 + 30.0), drawing, "{n}: a heading stays with what it introduces");
        assert_eq!(all.iter().filter(|w| *w == "Head").count(), e.doc.page.count as usize);
        // Nothing crosses the edge of a page, and nothing covers anything else.
        let page = e.doc.page;
        let solid: Vec<_> = e.doc.nodes().iter().filter(|n| n.shown && n.kind.name() != "rect").map(|n| n.frame()).collect();
        for (i, a) in solid.iter().enumerate() {
            assert!(a.y1 <= page.rect(page.at(a.y0)).y1 + 0.5, "{n}: {a:?}");
            for b in &solid[i + 1..] {
                assert!(a.y1 <= b.y0 + 0.5 || b.y1 <= a.y0 + 0.5, "{n}: {a:?} {b:?}");
            }
        }
        let count = page.count as usize;
        e.set_viewing(false);
        assert_eq!(saved, save(&e));
        assert_eq!(e.pdf().pages, count);
        // Or one tall page.
        ex(&mut e, "page", r#"{"flow":"taller"}"#);
        e.set_viewing(true);
        assert_eq!(e.doc.page.count, 1);
        assert_eq!(all_words(&e).iter().filter(|w| w.starts_with("row")).count(), n);
        assert!(e.doc.nodes().iter().all(|n| n.y + n.h <= e.doc.page.h));
        e.set_viewing(false);
        ex(&mut e, "page", r#"{"flow":"pages"}"#);
    }
    assert!(e.doc.node(long).unwrap().h > 1000.0);
}

// spec: document.grows
#[test]
fn repeated_blocks_grow_with_their_words() {
    let mut e = editor();
    let long = "many words that need several lines ".repeat(6);
    e.exec("data", &Json::obj().with("name", "p").with("csv", format!("name,note\nA,short\nB,{long}\nC,x\nD,y"))).unwrap();
    ex(&mut e, "component", r#"{"name":"Row","w":200,"h":90,"nodes":[{"kind":"rect","w":200,"h":90},{"kind":"text","x":10,"y":10,"w":180,"size":14,"text":"{{ prop.name }}"},{"kind":"text","x":10,"y":40,"w":180,"size":14,"text":"{{ prop.note }}"},{"kind":"text","x":10,"y":64,"w":180,"size":10,"text":"below"}]}"#);
    let id = ex(&mut e, "add", r#"{"kind":"component","use":"Row","x":40,"y":40,"w":410,"each":"rows(p)","columns":2,"gap":10}"#).num().unwrap() as u32;
    let n = e.doc.node(id).unwrap();
    let boxes: Vec<[f32; 2]> = n.art.iter().filter_map(|m| if let lilavati_core::art::Prim::Rect { y, h, .. } = m.prim { Some([y, h]) } else { None }).collect();
    assert!(boxes[0][1] > 150.0 && boxes[0] == boxes[1], "{boxes:?}");
    assert_eq!((boxes[2][0], boxes[2][1]), (boxes[0][1] + 10.0, 90.0));
    assert_eq!(n.h, boxes[0][1] + 100.0);
    let y = |w: &str, k: usize| n.art.iter().filter_map(|m| if let lilavati_core::art::Prim::Text { s, y, .. } = &m.prim { Some((s, *y)) } else { None }).filter(|t| t.0.contains(w)).nth(k).unwrap().1;
    assert!(y("below", 1) > y("several", 5) + 10.0);
    assert!(y("below", 1) < boxes[0][1]);
}

// spec: document.rich
#[test]
fn links_and_colors_inside_text() {
    let mut e = editor();
    let id = ex(&mut e, "add", r#"{"kind":"text","md":true,"x":40,"y":40,"w":900,"size":14,"text":"See [the **shop** page](#2), [red]{#cc0000} and [mail](mailto:a@b.c). Not [this](javascript:x) or [1] {a} [b]{zz}"}"#).num().unwrap() as u32;
    let n = e.doc.node(id).unwrap();
    let links: Vec<_> = n.art.iter().filter_map(|m| m.tip.as_ref()).map(|t| t.link.to_string()).collect();
    assert_eq!(links, ["#2", "#2", "#2", "mailto:a@b.c"]);
    let all = words(&e, id);
    assert!(all.contains("red") && all.contains("[this](javascript:x)") && all.contains("[1] {a} [b]{zz}"), "{all}");
    assert!(n.art.iter().any(|m| matches!(&m.prim, lilavati_core::art::Prim::Text { s, color, .. } if &**s == "red" && color.0 == 0xcc0000ff)));
    assert!(e.html().contains("href=\"mailto:a@b.c\""));
}
// spec: document.components
#[test]
fn copies_see_only_their_rows() {
    let mut e = editor();
    e.exec("data", &Json::obj().with("name", "s").with("csv", "place,n\nA,1\nB,10\nA,2\nB,20")).unwrap();
    ex(&mut e, "component", r#"{"name":"P","w":200,"h":50,"nodes":[{"kind":"text","w":200,"size":14,"text":"{{ prop.place }}={{ sum(s.n) }}"},{"kind":"table","y":20,"w":200,"h":120,"data":"s","size":10}]}"#);
    let id = ex(&mut e, "add", r#"{"kind":"component","use":"P","w":200,"each":"{ { place = 'A' }, { place = 'B' } }","only":"place"}"#).num().unwrap() as u32;
    let all = words(&e, id);
    assert!(all.contains("A=3") && all.contains("B=30"), "{all}");
    assert_eq!(all.matches("|A").count(), 2, "{all}");
    let t = ex(&mut e, "add", r#"{"kind":"text","w":200,"text":"{{ sum(s.n) }}"}"#).num().unwrap() as u32;
    assert_eq!(words(&e, t), "33");
}

// spec: document.html
#[test]
fn web_content_has_a_screen_and_a_paper_form() {
    let mut e = editor();
    e.exec("data", &Json::obj().with("name", "s").with("csv", "who,n\nA<b>,1\nB,2")).unwrap();
    let plain = ex(&mut e, "add", r#"{"kind":"html","x":10,"y":10,"w":300,"html":"<ul>{% for _, r in ipairs(rows(s)) do %}<li>{{ r.who }}: {{ r.n }}</li>{% end %}</ul>{% if paper then %}<p>printed</p>{% end %}"}"#).num().unwrap() as u32;
    let live = ex(&mut e, "add", r#"{"kind":"html","x":10,"y":300,"w":300,"h":200,"html":"<p>Hello</p><script>go()</script>"}"#).num().unwrap() as u32;
    let own = ex(&mut e, "add", r#"{"kind":"html","x":10,"y":600,"w":300,"h":200,"html":"<canvas></canvas>","paper":"<b>Only on paper</b>"}"#).num().unwrap() as u32;
    ex(&mut e, "add", r#"{"kind":"video","x":10,"y":800,"w":300,"h":170,"title":"Film","video":"https://youtu.be/yVkdfJ9PkRQ"}"#);
    let note = ex(&mut e, "add", r#"{"kind":"text","x":10,"y":1000,"w":300,"text":"for paper","on":"paper"}"#).num().unwrap() as u32;
    let text = words(&e, plain);
    // Values can't bring tags along, and simple HTML needs no browser.
    assert!(text.contains("A<b>: 1") && !text.contains("printed"), "{text}");
    let list = e.live().get("list").unwrap().arr().unwrap().to_vec();
    assert_eq!(list.iter().map(|n| n.get("id").unwrap().num().unwrap() as u32).collect::<Vec<_>>(), [live, own, own + 1]);
    assert!(!e.doc.node(note).unwrap().shown);
    let (before, saved) = (e.doc.nodes().to_vec(), save(&e));
    let pdf = e.pdf();
    assert!(pdf.missing.is_empty());
    let body = String::from_utf8_lossy(&pdf.bytes).into_owned();
    assert!(body.contains("youtu.be/yVkdfJ9PkRQ"));
    // Printing leaves the screen as it was.
    assert_eq!(before, e.doc.nodes());
    assert_eq!(saved, save(&e));
    let h = e.html();
    assert!(h.contains("sandbox=\"allow-scripts") && !h.contains("allow-same-origin") && !h.contains("<script>go()"), "scripts only run inside a sandbox");
}
// spec: document.html
#[test]
fn any_html_is_survived() {
    let mut e = editor();
    let id = ex(&mut e, "add", r#"{"kind":"html","x":0,"y":0,"w":300,"html":"x"}"#).num().unwrap() as u32;
    let bits = ["<", ">", "</", "<p", "<table>", "<tr>", "<td colspan=9999>", "</td>", "ą", "&#x110000;", "&amp", "\"", "'", "=", "<img src=data:image/png;base64,AAAA>", "<style>a{", "}", "<div style='display:flex;width:-5px;padding:9999px'>", "<li>", "</ul>", "<!--", "-->", "<br>", "é style=", "/", "<script>", "font-size:1e30px", "<ol start=-2147483648>", " "];
    let mut r = 7u32;
    for _ in 0..3000 {
        let mut s = String::new();
        for _ in 0..12 {
            r = r.wrapping_mul(1_103_515_245).wrapping_add(12345);
            s += bits[(r >> 16) as usize % bits.len()];
        }
        e.exec("set", &Json::obj().with("id", id).with("html", &*s)).unwrap();
        let n = e.doc.node(id).unwrap();
        assert!(n.h.is_finite() && n.h >= 0.0, "{s}: {}", n.h);
    }
    // Deep nesting ends in a flat page, not a crash.
    for t in ["<div>", "<table><tr><td>", "<b>", "<ul><li>"] {
        e.exec("set", &Json::obj().with("id", id).with("html", t.repeat(5000))).unwrap();
    }
}

// spec: document.svg
#[test]
fn svg_and_radar_draw_shapes() {
    use lilavati_core::art::Prim;
    let mut e = editor();
    let id = ex(&mut e, "add", r##"{"kind":"html","x":0,"y":0,"w":200,"fill":"#ff0000","html":"<svg width='100' viewBox='0 0 50 50'><g transform='translate(5 5) scale(2)' stroke='currentColor' fill='none'><path d='M0 0h10v10H0zm2,2l1.5.5-1 1'/><circle cx='5' cy='5' r='5'/></g><path d='M0 25a25 25 0 0050 0'/></svg>"}"##).num().unwrap() as u32;
    let n = e.doc.node(id).unwrap();
    assert_eq!(e.live().get("list").unwrap().arr().unwrap().len(), 0, "icons need no browser");
    let paths: Vec<_> = n.art.iter().filter_map(|m| if let Prim::Path { pts, closed, ink } = &m.prim { Some((pts.to_vec(), *closed, *ink)) } else { None }).collect();
    assert_eq!(paths.len(), 4);
    // The view is doubled, then moved by 5 and doubled again.
    assert_eq!(paths[0].0, [[10.0, 10.0], [50.0, 10.0], [50.0, 50.0], [10.0, 50.0]]);
    assert!(paths[0].1 && !paths[1].1 && paths[0].2.stroke.0 == 0xff0000ff && paths[0].2.width == 4.0);
    assert_eq!(paths[1].0, [[18.0, 18.0], [24.0, 20.0], [20.0, 24.0]]);
    let low = paths[3].0.iter().map(|p| p[1]).fold(0.0, f32::max);
    assert!((low - 100.0).abs() < 0.5, "the arc swings down to {low}");
    e.exec("data", &Json::obj().with("name", "t").with("csv", "k,v\na,1\nb,5\nc,3")).unwrap();
    let id = ex(&mut e, "add", r##"{"kind":"chart","type":"radar","data":"t","xcol":"k","ycols":["v"],"w":300,"h":300,"top":10,"colors":["#123456"]}"##).num().unwrap() as u32;
    let n = e.doc.node(id).unwrap();
    assert_eq!(n.art.iter().filter(|m| m.tip.is_some()).count(), 3);
    assert!(n.art.iter().any(|m| matches!(&m.prim, Prim::Path { ink, .. } if ink.stroke.0 == 0x123456ff)));
}
// spec: document.contents
#[test]
fn contents_follow_growing_pages() {
    let mut e = editor();
    e.resize_view(1000.0, 1200.0, 1.0);
    ex(&mut e, "page", r#"{"flow":"pages","count":3}"#);
    let id = ex(&mut e, "add", r#"{"kind":"text","x":40,"y":40,"w":300,"text":"second {page:2} third {page:3}"}"#).num().unwrap() as u32;
    let csv: Vec<String> = (0..200).map(|i| format!("r{i}")).collect();
    e.exec("data", &Json::obj().with("name", "t").with("csv", format!("k\n{}", csv.join("\n")))).unwrap();
    ex(&mut e, "add", r#"{"kind":"table","x":40,"y":1300,"w":300,"h":100,"data":"t","size":12}"#);
    ex(&mut e, "add", r#"{"kind":"text","x":40,"y":2400,"w":300,"text":"the end"}"#);
    e.set_viewing(true);
    let pages = e.doc.page.count;
    assert!(pages > 5);
    assert_eq!(words(&e, id).replace('|', " "), format!("second 2 third {pages}"));
}

// spec: document.phone
#[test]
fn phones_keep_sections_whole_and_stack_components() {
    let mut e = editor();
    e.exec("data", &Json::obj().with("name", "t").with("csv", "k,v\na,1\nb,5")).unwrap();
    // Two headings side by side, each with a chart below.
    let ids: Vec<u32> = [(40, 40, "text"), (420, 40, "text"), (40, 80, "chart"), (420, 80, "chart")]
        .iter()
        .map(|(x, y, kind)| ex(&mut e, "add", &format!(r#"{{"kind":"{kind}","x":{x},"y":{y},"w":330,"h":200,{}}}"#, if *kind == "text" { r#""text":"Heading""# } else { r#""data":"t""# })).num().unwrap() as u32)
        .collect();
    let strip = r##"{"kind":"rect","x":0,"y":0,"w":6,"h":80,"fill":"#ff0000"}"##;
    let body = format!(r##"{{"name":"Row","w":700,"h":80,"nodes":[{{"kind":"rect","x":0,"y":0,"w":700,"h":80,"fill":"#ffffff"}},{strip},{{"kind":"text","x":20,"y":20,"w":300,"text":"left words here"}},{{"kind":"text","x":380,"y":20,"w":300,"text":"right words, too many of them for a phone"}}]}}"##);
    ex(&mut e, "component", &body);
    let row = ex(&mut e, "add", r#"{"kind":"component","use":"Row","x":40,"y":400,"w":700,"h":80}"#).num().unwrap() as u32;
    e.resize_view(390.0, 800.0, 1.0);
    e.set_viewing(true);
    let y: Vec<f32> = ids.iter().map(|i| e.doc.node(*i).unwrap().y).collect();
    assert!(y[0] < y[2] && y[2] < y[1] && y[1] < y[3], "{y:?}");
    use lilavati_core::art::Prim;
    let n = e.doc.node(row).unwrap();
    assert!(n.h > 80.0 && n.w < 390.0);
    let tops: Vec<f32> = n.art.iter().filter_map(|m| if let Prim::Text { x, y, .. } = &m.prim { assert!(*x < n.w); Some(*y) } else { None }).collect();
    assert!(tops.last().unwrap() > tops.first().unwrap());
    assert!(n.art.iter().any(|m| matches!(&m.prim, Prim::Rect { w, h, .. } if *w == 6.0 && (*h - n.h).abs() < 1.0)), "the strip reaches the bottom");
}

// spec: output.check
#[test]
fn the_checker_finds_what_readers_would() {
    let mut e = editor();
    let mut add = |s: &str| ex(&mut e, "add", s).num().unwrap() as u32;
    let a = add(r#"{"kind":"text","x":40,"y":40,"w":300,"text":"one line of words"}"#);
    add(r#"{"kind":"text","x":60,"y":44,"w":300,"text":"another on top"}"#);
    let out = add(r#"{"kind":"text","x":700,"y":200,"w":300,"text":"this leaves the page on the right"}"#);
    let faint = add(r##"{"kind":"text","x":40,"y":300,"w":300,"text":"pale","fill":"#eeeeee"}"##);
    let hidden = add(r#"{"kind":"text","x":40,"y":400,"w":300,"text":"under a box"}"#);
    add(r##"{"kind":"rect","x":30,"y":390,"w":300,"h":60,"fill":"#ff0000"}"##);
    let tiny = add(r#"{"kind":"text","x":40,"y":500,"w":300,"size":5,"text":"small print"}"#);
    let odd = add(r#"{"kind":"text","x":40,"y":560,"w":300,"text":"字"}"#);
    let bad = add(r#"{"kind":"text","x":40,"y":620,"w":600,"text":"{{ nothing.here }}"}"#);
    // White on dark is fine, and so is a word on a see-through box.
    add(r##"{"kind":"rect","x":30,"y":700,"w":300,"h":60,"fill":"#102030"}"##);
    add(r##"{"kind":"text","x":40,"y":710,"w":200,"text":"white","fill":"#ffffff"}"##);
    let found = e.check();
    let has = |id: u32, what: &str| found.iter().any(|p| p.id == id && p.what == what);
    for (id, what) in [(a, "overlap"), (out, "cut off"), (faint, "faint"), (hidden, "covered"), (tiny, "tiny"), (odd, "missing letter"), (bad, "error")] {
        assert!(has(id, what), "{what}: {:?}", found.iter().map(|p| (p.id, p.what, &p.text)).collect::<Vec<_>>());
    }
    assert!(!found.iter().any(|p| p.text == "white"));
}
// spec: data.empty
#[test]
fn nothing_to_show_reads_as_a_dash() {
    let mut e = editor();
    e.exec("data", &Json::obj().with("name", "t").with("csv", "k,v,d\na,1,2026-01-02\nb,,")).unwrap();
    ex(&mut e, "data", r#"{"name":"none","lua":"return where(rows(t), function() return false end)"}"#);
    ex(&mut e, "data", r#"{"name":"broken","lua":"if #t.k > 2 then error('too many') end return { { v = 1 } }"}"#);
    let mut show = |s: &str| {
        let id = e.exec("add", &Json::obj().with("kind", "text").with("w", 700.0).with("text", s)).unwrap().num().unwrap() as u32;
        words(&e, id)
    };
    assert_eq!(show("{{ fmt(t.v[2], 1) }} {{ datefmt(t.d[2]) }} {{ fmt(t.v[9]) }}"), "– – –");
    assert_eq!(show("{{ fmt(4.5, 0) }} {{ fmt(2.5, 0) }} {{ fmt(-2.5, 0) }} {{ fmt(2.675, 2) }} {{ 1.005 }} {{ fmt(4.49, 0) }} {{ fmt(0.4, 0) }} {{ fmt(999.995, 2) }} {{ fmt(-0.2, 0) }}"), "5 3 -3 2.68 1.01 4 0 1000.00 0");
    assert_eq!(show("{{ fmt(avg(none.v), 1) }} {{ avg(none.v) }} {{ #none.v }} {{ sum(none.v) }}"), "– – 0 0");
    e.exec("data", &Json::obj().with("name", "t").with("csv", "k,v,d\na,1,\nb,2,\nc,3,")).unwrap();
    let id = ex(&mut e, "add", r#"{"kind":"text","w":700,"text":"{{ #broken.v }}"}"#).num().unwrap() as u32;
    assert!(words(&e, id).contains("the table broken has an error"));
    // An axis over nothing but empty cells has plain numbers.
    e.exec("data", &Json::obj().with("name", "z").with("csv", "k,v\na,\nb,")).unwrap();
    let id = ex(&mut e, "add", r#"{"kind":"chart","data":"z","xcol":"k","ycols":["v"],"w":300,"h":200}"#).num().unwrap() as u32;
    assert!(!words(&e, id).contains("0.00"), "{}", words(&e, id));
}
#[test]
fn drawings_set_their_own_height() {
    let mut e = editor();
    ex(&mut e, "page", r#"{"flow":"pages"}"#);
    e.exec("data", &Json::obj().with("name", "t").with("csv", "k\na\nb")).unwrap();
    let id = ex(&mut e, "add", r#"{"kind":"custom","x":40,"y":40,"w":300,"h":50,"code":"for i, k in ipairs(t.k) do text{ x = 0, y = i * 30, w = 60, text = k .. ' and many more words' } end\nreturn #t.k * 30 + 10"}"#).num().unwrap() as u32;
    let below = ex(&mut e, "add", r#"{"kind":"text","x":40,"y":130,"w":300,"text":"below"}"#).num().unwrap() as u32;
    assert_eq!(e.doc.node(id).unwrap().h, 70.0);
    assert!(words(&e, id).contains('…'));
    let rows: Vec<String> = (0..60).map(|i| i.to_string()).collect();
    e.exec("data", &Json::obj().with("name", "t").with("csv", format!("k\n{}", rows.join("\n")))).unwrap();
    assert_eq!(e.doc.node(id).unwrap().h, 1810.0);
    e.set_viewing(true);
    assert!(e.doc.page.count >= 2 && e.doc.node(below).unwrap().y > 1800.0);
    e.set_viewing(false);
    assert!(e.check().is_empty());
}
#[test]
fn lists_with_a_small_note_still_break() {
    let mut e = editor();
    ex(&mut e, "page", r#"{"flow":"pages"}"#);
    let items = "<div style='border-left:4px solid #888888;padding:4px 10px;margin-bottom:10px;font-size:14px'>a quote</div>".repeat(90);
    e.exec("add", &Json::obj().with("kind", "html").with("x", 40.0).with("y", 40.0).with("w", 500.0).with("html", format!("{items}<p style='font-size:11px'>a note</p>"))).unwrap();
    ex(&mut e, "add", r#"{"kind":"text","x":40,"y":300,"w":300,"text":"after it"}"#);
    let found: Vec<_> = e.check().iter().map(|p| (p.layout, p.page, p.what, p.text.clone())).collect();
    assert!(found.is_empty(), "{found:?}");
}

// spec: document.settings
#[test]
fn linked_positions_hold() {
    let mut e = editor();
    ex(&mut e, "setting", r#"{"name":"left","type":"number","value":60}"#);
    let id = ex(&mut e, "add", r#"{"kind":"rect","x":10,"y":10,"w":50,"h":50,"bind":{"x":"setting.left"}}"#).num().unwrap() as u32;
    ex(&mut e, "set", &format!(r#"{{"ids":[{id}],"x":300,"y":90}}"#));
    let n = e.doc.node(id).unwrap();
    assert_eq!((n.x, n.y), (60.0, 90.0));
}

// spec: script.payload
#[test]
fn payloads_decide_what_is_shown() {
    let mut e = editor();
    ex(&mut e, "page", r#"{"flow":"pages"}"#);
    let send = |e: &mut Editor, s: &str| e.exec("payload", &Json::obj().with("value", s)).unwrap();
    let say = |e: &mut Editor, s: &str| e.exec("add", &Json::obj().with("kind", "text").with("w", 700.0).with("text", s)).unwrap().num().unwrap() as u32;
    // Without a payload, a slip is still a mistake.
    let a = say(&mut e, "{{ setting.a.b }}");
    assert!(words(&e, a).contains("nil"));
    send(&mut e, r#"{"customer":{"name":"Rasa","tags":["new","vip"]},"total":"1500","note":"","paid":null,"skills":[
        {"name":"a","score":7},{"name":"b","score":"9"},{"name":"c","score":7},{"name":"d"},{"name":"e","score":2},{"name":"f","score":0},{"name":"g","score":-1.5}]}"#);
    let vip = say(&mut e, "{% if payload.total > 1000 then %}VIP{% else %}standard{% end %} {{ payload.customer.name }} {{ payload.customer.tags }}");
    let none = say(&mut e, "[{{ payload.boss.address.street }}] {% if payload.note then %}note{% end %}{% if payload.paid then %}paid{% end %}{{ #payload.lines }}{% for _, l in ipairs(payload.lines) do %}x{% end %} {{ 'to ' .. payload.boss.name }} {{ fmt(payload.sum * 2, 2) }}");
    let best = say(&mut e, "{% for _, s in ipairs(top(payload.skills, 3, 'score')) do %}{{ s.name }}{% end %} {% for _, s in ipairs(bottom(payload.skills, 5, 'score')) do %}{{ s.name }}{% end %}");
    let rest = say(&mut e, "{% for _, s in ipairs(bottom(without(payload.skills, top(payload.skills, 3, 'score')), 5, 'score')) do %}{{ s.name }}{% end %} {{ #top(payload.nothing, 3, 'score') }}");
    let hint = ex(&mut e, "add", r#"{"kind":"rect","x":0,"y":500,"w":10,"h":10,"show":"payload.total > 1000 and not payload.paid","bind":{"fill":"payload.customer.name == 'Rasa' and '#ff0000' or '#00ff00'"}}"#).num().unwrap() as u32;
    ex(&mut e, "component", r#"{"name":"Row","nodes":[{"kind":"text","x":0,"y":0,"w":200,"text":"{{ prop.index }}. {{ prop.name }}"}]}"#);
    let rep = ex(&mut e, "add", r#"{"kind":"component","use":"Row","x":0,"y":600,"w":200,"each":"top(payload.skills, 2, 'score')"}"#).num().unwrap() as u32;
    assert_eq!(words(&e, vip).replace('|', " "), "VIP Rasa new, vip");
    assert_eq!(words(&e, none).replace('|', " "), "[] 0 to  –");
    // Equal scores keep their order, and what has no score isn't ranked.
    assert_eq!(words(&e, best), "bac gfeac");
    assert_eq!(words(&e, rest), "gfe 0");
    assert_eq!(words(&e, rep), "1. b|2. a");
    let n = e.doc.node(hint).unwrap();
    assert!(n.shown && n.fill.0 == 0xff0000ff);
    // Saved with the document, and back.
    let s = save(&e);
    let mut f = editor();
    load(&mut f, &s).unwrap();
    assert_eq!(s, save(&f));
    f.unpack(&e.pack()).unwrap();
    assert_eq!(s, save(&f));
    // The checker names what the payload lacks.
    let found = e.check();
    assert!(found.iter().any(|p| p.what == "not in the payload" && p.text == "boss"), "{:?}", found.iter().map(|p| (p.what, &p.text)).collect::<Vec<_>>());
    // Another payload, and back.
    send(&mut e, r#"{"customer":{"name":"Jonas"},"total":90,"paid":true}"#);
    assert_eq!(words(&e, vip).replace('|', " "), "standard Jonas");
    assert!(!e.doc.node(hint).unwrap().shown && words(&e, rep).is_empty());
    assert!(e.undo());
    assert!(words(&e, vip).starts_with("VIP"));
    for bad in ["5", "\"x\"", "{", &("[".repeat(40) + &"]".repeat(40))] {
        assert!(e.exec("payload", &Json::obj().with("value", bad)).is_err(), "{bad}");
    }
}
// spec: script.payload
#[test]
fn statements_fit_the_score() {
    let mut e = editor();
    e.exec("payload", &Json::obj().with("value", r#"{"who":{"short":"Rasa"},"r":[{"trait":"calm","score":9},{"trait":"calm","score":3},{"trait":"calm","score":5},{"trait":"bold","score":9},{"trait":"calm"}]}"#)).unwrap();
    e.exec("data", &Json::obj().with("name", "lines").with("csv", "trait,from,to,text\ncalm,7,,{name.short} stays calm at {score}\ncalm,,4,easily upset {gone}\ncalm,4,7,like most\n")).unwrap();
    let id = e.exec("add", &Json::obj().with("kind", "text").with("w", 700.0).with("text", "{% for _, r in ipairs(payload.r) do r.name = payload.who %}<{{ statement(rows(lines), r) }}>{% end %}")).unwrap().num().unwrap() as u32;
    assert_eq!(words(&e, id), "<Rasa stays calm at 9><easily upset ><like most><><>");
}

/// A random number source that gives the same numbers every time.
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }
}
// spec: script.plain
#[test]
fn saved_files_need_no_interpreter() {
    let mut e = editor();
    for f in ["assessment", "motivation", "shop", "lesson", "certificate", "invoice"] {
        load(&mut e, &std::fs::read_to_string(format!("{}/../../web/examples/{f}.lua", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
        assert!(e.by_hand, "{f}");
        let s = save(&e);
        load(&mut e, &s).unwrap();
        assert!(!e.by_hand && e.notes.is_empty(), "{f} was saved as plain data");
        assert_eq!(s, save(&e));
        // The interpreter reads the same from it.
        load(&mut e, &format!("local x = 1 {}", s.replacen("-- Lilavati document", "", 1))).unwrap();
        assert!(e.by_hand);
        assert_eq!(s, save(&e), "{f}");
        // So does JSON.
        let j = json_text(&e.save());
        load(&mut e, &j).unwrap();
        assert_eq!(s, save(&e), "{f}");
    }
    // Odd but legal, and not quite legal.
    for s in ["return {nodes={{kind='text',text='a\\065\\n\\\\ \\'',x=-1.5e1,},}} -- end", "return{nodes={{kind='text',text=[==[\n]]x]==]}},data={}};", "--[[ a\n ]] return { nodes = { { [\"kind\"] = \"text\", text = [[a\n\nb]] } } }"] {
        load(&mut e, s).unwrap();
        assert!(!e.by_hand, "{s}");
        let a = save(&e);
        load(&mut e, &format!("local x {s}")).unwrap();
        assert_eq!(a, save(&e), "{s}");
    }
    for s in ["return {nodes={} ", "return {nodes={{kind='text',x=1y}}}", "return {nodes={{kind=\"text}}}", "{\"nodes\": [}"] {
        assert!(load(&mut e, s).is_err(), "{s}");
    }
}
// spec: output.newer
#[test]
fn what_is_unknown_survives() {
    let mut e = editor();
    let src = r##"return { lilavati = 2, plugins = { a = { 1, 2 } }, nodes = {
        { id = 7, kind = "text", x = 5, y = 5, text = "hi", glow = 3, fill = "chartreuse-ish" },
        { id = 8, kind = "globe", x = 50, y = 60, w = 70, h = 80, spin = { rate = 2 } },
        { id = 9, kind = "chart", type = "sankey", data = "t", x = 1, y = 2 } } }"##;
    load(&mut e, src).unwrap();
    assert_eq!(e.notes.len(), 5, "{:?}", e.notes);
    let s = save(&e);
    for part in ["plugins = { a = {1, 2} }", "glow = 3", "chartreuse-ish", "kind = \"globe\"", "spin = { rate = 2 }", "type = \"sankey\""] {
        assert!(s.contains(part), "{part} is missing from {s}");
    }
    // Moving works, and what gets a value we know is ours again.
    ex(&mut e, "set", r##"{"ids":[8],"x":300}"##);
    ex(&mut e, "set", r##"{"ids":[7],"fill":"#ff0000"}"##);
    let s = save(&e);
    assert!(s.contains("kind = \"globe\", x = 300, y = 60, w = 70, h = 80, spin") || s.contains("x = 300"), "{s}");
    assert!(!s.contains("chartreuse") && s.contains("glow = 3") && s.contains("#ff0000"), "{s}");
    let mut f = editor();
    load(&mut f, &s).unwrap();
    assert_eq!(s, save(&f));
    f.unpack(&e.pack()).unwrap();
    assert_eq!(s, save(&f));
    // Setting something aside must never put it to use.
    let mut g = editor();
    load(&mut g, "return { nodes = { { kind = 'rect', link = 'javascript:alert(1)' }, { kind = 'globe', link = 'javascript:alert(2)', html = '<script>' } } }").unwrap();
    assert!(g.doc.nodes().iter().all(|n| n.link.is_empty() && n.href.is_empty()) && !g.html().contains("javascript:") && !g.html().contains("<script>"));
    assert!(g.exec("list", &Json::obj()).is_ok() && !g.pdf().bytes.windows(11).any(|w| w == b"javascript:"));
    // Commands stay strict, so that a slip is told at once.
    assert!(e.exec("add", &Json::parse(r#"{"kind":"text","glow":3}"#).unwrap()).is_err());
    assert!(load(&mut e, "return { lilavati = 99, nodes = {} }").is_err());
}
// spec: output.same
#[test]
fn a_picture_is_stored_once() {
    let mut e = editor();
    let p = format!("data:image/png;base64,{}", lilavati_core::image::to_base64(&[137; 900]));
    ex(&mut e, "setting", &format!(r#"{{"name":"logo","type":"image","value":"{p}"}}"#));
    for y in 0..5 {
        ex(&mut e, "add", &format!(r#"{{"kind":"image","x":0,"y":{y},"src":"{p}"}}"#));
    }
    let s = save(&e);
    assert!(s.matches("iYmJ").count() > 0 && s.matches("data:image").count() == 1 && s.contains("lilavati = 3"), "{s}");
    let mut f = editor();
    load(&mut f, &s).unwrap();
    assert_eq!(e.doc.nodes(), f.doc.nodes());
    assert_eq!(s, save(&f));
    assert!(e.pack().len() < 1500);
}
// spec: output.same
#[test]
fn heights_that_follow_are_left_out() {
    let mut e = editor();
    ex(&mut e, "add", r#"{"kind":"text","x":0,"y":0,"w":200,"text":"{{ payload.t }}"}"#);
    ex(&mut e, "payload", r#"{"value":{"t":"short"}}"#);
    let a = save(&e);
    ex(&mut e, "payload", r#"{"value":{"t":"much longer words that take several lines in a narrow box"}}"#);
    assert_eq!(a.lines().last(), save(&e).lines().last());
    assert_eq!(a.replace("short", "much longer words that take several lines in a narrow box"), save(&e));
}
// spec: merging.elements
#[test]
fn merging_keeps_both_sides() {
    use lilavati_core::merge::{diff, merge};
    let mut e = editor();
    load(&mut e, &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/examples/finance.lua")).unwrap()).unwrap();
    let base = e.save();
    let text = |j: &Json| lilavati_script::text(j);
    let mut change = |cmds: &[(&str, &str)]| {
        e.load(&base).unwrap();
        for (c, a) in cmds {
            ex(&mut e, c, a);
        }
        e.save()
    };
    let a = change(&[("set", r##"{"ids":[2],"x":77}"##), ("add", r#"{"kind":"text","text":"from a","x":1,"y":1}"#), ("setting", r#"{"name":"mine","type":"text","value":"a"}"#), ("delete", r#"{"ids":[5]}"#)]);
    let b = change(&[("set", r##"{"ids":[2],"y":88}"##), ("set", r##"{"ids":[4],"opacity":0.5}"##), ("add", r#"{"kind":"rect","x":9,"y":9}"#), ("page", r#"{"title":"New title"}"#)]);
    let (j, clash) = merge(&base, &a, &b);
    assert!(clash.is_empty(), "{clash:?}");
    let s = text(&j);
    let node = |id: f64| j.get("nodes").unwrap().arr().unwrap().iter().find(|n| n.get("id").and_then(Json::num) == Some(id));
    assert_eq!((node(2.0).unwrap().get("x"), node(2.0).unwrap().get("y")), (Some(&Json::Num(77.0)), Some(&Json::Num(88.0))));
    assert!(node(5.0).is_none() && node(4.0).unwrap().get("opacity").is_some());
    assert!(s.contains("from a") && s.contains("New title") && s.contains("name = \"mine\""));
    assert_eq!(j.get("nodes").unwrap().arr().unwrap().len(), base.get("nodes").unwrap().arr().unwrap().len() + 1);
    let mut f = editor();
    f.load(&j).unwrap();
    assert_eq!(text(&f.save()), s, "the result is a proper document");
    // Nothing changed on one side, or the same on both.
    for (x, y, want) in [(&base, &b, &b), (&a, &base, &a), (&a, &a, &a)] {
        let (j, c) = merge(&base, x, y);
        assert!(c.is_empty() && text(&j) == text(want));
    }
    // A real clash keeps ours and says where.
    let c = change(&[("set", r##"{"ids":[2],"x":11}"##)]);
    let (j, clash) = merge(&base, &a, &c);
    assert!(clash.len() == 1 && clash[0].contains("kept 77, not 11"), "{clash:?}");
    assert_eq!(text(&j), text(&a));
    let d = diff(&base, &a);
    assert!(d.len() == 4 && d.iter().any(|l| l.contains("x: ") && l.ends_with("→ 77")) && d.iter().any(|l| l.starts_with("- nodes")), "{d:?}");
    assert!(diff(&a, &a).is_empty());
}
// spec: merging.nothing
#[test]
fn merging_random_edits_loses_nothing() {
    use lilavati_core::merge::merge;
    let mut dice = Dice(7);
    let list = |v: &[(i64, i64)]| Json::obj().with("nodes", v.iter().map(|(id, x)| Json::obj().with("id", *id as f64).with("x", *x as f64)).collect::<Vec<_>>());
    for round in 0..3000 {
        let base: Vec<(i64, i64)> = (1..=dice.roll(8) as i64).map(|i| (i, 0)).collect();
        // Each side may change, remove and add, but not the same elements.
        let mut side = |mine: i64| {
            let mut v = base.clone();
            v.retain(|(id, _)| id % 2 != mine || dice.roll(4) > 0);
            v.iter_mut().filter(|(id, _)| id % 2 == mine).for_each(|n| if dice.roll(2) == 0 { n.1 = 100 + mine });
            for k in 0..dice.roll(3) as i64 {
                let at = dice.roll(v.len() + 1);
                v.insert(at, (base.len() as i64 + 1 + k, 1000 + mine * 10 + k));
            }
            v
        };
        let (a, b) = (side(0), side(1));
        let (j, clash) = merge(&list(&base), &list(&a), &list(&b));
        let out: Vec<(i64, i64)> = j.get("nodes").and_then(Json::arr).unwrap_or(&[]).iter().map(|n| (n.get("id").unwrap().num().unwrap() as i64, n.get("x").unwrap().num().unwrap() as i64)).collect();
        assert!(clash.is_empty(), "{round}: {base:?} {a:?} {b:?}: {clash:?}");
        let mut ids: Vec<i64> = out.iter().map(|n| n.0).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), out.len(), "{round}: ids are unique: {out:?}");
        // Every edit of either side is there, and nothing else.
        let mut want: Vec<i64> = a.iter().chain(&b).filter(|n| n.0 > base.len() as i64).map(|n| n.1).collect();
        want.extend(base.iter().filter_map(|(id, _)| { let s = if id % 2 == 0 { &a } else { &b }; s.iter().find(|n| n.0 == *id).map(|n| n.1) }));
        let mut got: Vec<i64> = out.iter().map(|n| n.1).collect();
        want.sort();
        got.sort();
        assert_eq!(want, got, "{round}: {base:?} | {a:?} | {b:?} -> {out:?}");
    }
}

// spec: data.languages
#[test]
fn languages_are_configuration() {
    let mut e = editor();
    let id = |j: Json| j.num().unwrap() as u32;
    let say = |e: &mut Editor, s: &str| {
        let i = id(e.exec("add", &Json::obj().with("kind", "text").with("text", s).with("w", 2000u32)).unwrap());
        words(e, i)
    };
    let set = |e: &mut Editor, name: &str, j: &str| e.exec(name, &Json::parse(j).unwrap());
    assert_eq!(say(&mut e, "{{ datefmt('2026-12-24') }} {{ 1234.5 }} {{ money(1234.5, 'USD') }}"), "24 December 2026 1234.5 $1\u{a0}234.50");
    set(&mut e, "page", r#"{"lang":"lt"}"#).unwrap();
    assert_eq!(say(&mut e, "{{ datefmt('2026-12-24') }} {{ 12345.5 }} {{ money(1234.5) }} {{ fmt(2, 1) }}"), "2026 m. gruodžio 24 d. 12\u{a0}345,5 1\u{a0}234,50\u{a0}€ 2,0");
    let days = |e: &mut Editor| say(e, "{% for _, n in ipairs({1, 2, 10, 11, 21, 1.5, 112}) do %}{{ plural(n, 'diena', 'dienos', 'dienų') }} {% end %}");
    assert_eq!(days(&mut e).trim(), "diena dienos dienų dienų diena dienos dienų");
    assert_eq!(say(&mut e, "{% for _, r in ipairs(sortby({{n='Šarūnas'},{n='Sūris 10'},{n='Čia'},{n='Yla'},{n='sūris 9'},{n='Jonas'},{n='Dana'}}, 'n')) do %}{{ r.n }} {% end %}").trim(), "Čia Dana Yla Jonas sūris 9 Sūris 10 Šarūnas");

    // The document changes one rule. Undo brings the usual one back.
    set(&mut e, "language", r#"{"code":"lt","short":"YYYY.MM.DD","words":{"total":"Suma"}}"#).unwrap();
    e.commit();
    assert_eq!(say(&mut e, "{{ datefmt('2026-12-24', 'short') }} {{ datefmt('2026-12-24', 'month') }}"), "2026.12.24 2026 m. gruodis");
    let j = e.save();
    assert_eq!(j.get("languages").unwrap().to_string(), r#"[{"code":"lt","short":"YYYY.MM.DD","words":{"total":"Suma"}}]"#);
    let mut f = editor();
    f.load(&j).unwrap();
    assert_eq!(text(&f.save()), text(&j));
    // Sent back whole, as the page does, only the differences are kept.
    let mut all = set(&mut f, "language", r#"{"code":"lt"}"#).unwrap();
    assert_eq!(all.get("words").unwrap().get("all").and_then(Json::str), Some("Visi"));
    if let Json::Obj(o) = &mut all { o.iter_mut().find(|(k, _)| k == "decimal").unwrap().1 = ".".into() }
    f.exec("language", &all).unwrap();
    assert_eq!(f.save().get("languages").unwrap().to_string(), r#"[{"code":"lt","decimal":".","short":"YYYY.MM.DD","words":{"total":"Suma"}}]"#);

    // A language of its own, with its own plural rule in Lua.
    set(&mut e, "language", r#"{"code":"ga","like":"en","name":"Gaeilge","long":"D MMMM YYYY","months":"Eanáir Feabhra Márta Aibreán Bealtaine Meitheamh Iúil Lúnasa Meán_Fómhair Deireadh_Fómhair Samhain Nollaig","plural":"n == 1 and 1 or n == 2 and 2 or n < 7 and 3 or 4"}"#).unwrap();
    set(&mut e, "page", r#"{"lang":"ga"}"#).unwrap();
    assert_eq!(say(&mut e, "{{ datefmt('2026-12-24') }} {{ plural(2, 'a', 'b', 'c', 'd') }}{{ plural(9, 'a', 'b', 'c', 'd') }} {{ lang }}"), "24 Nollaig 2026 bd ga");
    for bad in [r#"{"code":"x","months":"a b"}"#, r#"{"code":"x","colour":"a"}"#, r#"{"code":"x","like":"nope"}"#, r#"{"short":"a"}"#, r#"{"code":"zz"}"#] {
        assert!(set(&mut e, "language", bad).is_err(), "{bad}");
    }
    assert!(set(&mut e, "page", r#"{"lang":"klingon"}"#).is_err());
    // A rule that isn't Lua is told where it's used, and harms nothing else.
    set(&mut e, "language", r#"{"code":"ga","plural":"n =="}"#).unwrap();
    assert!(say(&mut e, "{{ plural(2, 'a', 'b') }}").contains("plural rule"));

    // One template, many readers.
    set(&mut e, "data", r#"{"name":"words","cols":["key","en","lt"],"rows":[["hi","Hello","Labas"],["bye","Goodbye",""]]}"#).unwrap();
    set(&mut e, "payload", r#"{"value":{"customer":{"language":"lt-LT"}}}"#).unwrap();
    set(&mut e, "page", r#"{"lang":"input.language or payload.customer.language or en"}"#).unwrap();
    let t = "{{ tr('hi') }}, {{ tr('bye') }}, {{ tr{ en = 'one', lt = 'vienas' } }}";
    assert_eq!(say(&mut e, t), "Labas, Goodbye, vienas");
    assert!(e.check().iter().any(|p| p.what == "not translated" && p.text == "lt: bye"));
    set(&mut e, "input", r#"{"name":"language","value":"English"}"#).unwrap();
    assert_eq!(say(&mut e, t), "Hello, Goodbye, one");
    let left: Vec<String> = e.check().into_iter().filter(|p| p.what == "not translated").map(|p| p.text).collect();
    assert!(left.is_empty(), "{left:?}");
    assert!(e.html().contains("<html lang=\"en\">"));
}

// spec: script.empty
#[test]
fn a_table_without_rows_ends() {
    let mut e = editor();
    e.exec("data", &Json::obj().with("name", "none").with("lua", "return {}")).unwrap();
    for code in ["ipairs(none)", "ipairs(rows(none))", "ipairs(none.anything)", "pairs(none)"] {
        let i = e.exec("add", &Json::obj().with("kind", "text").with("text", format!("{{% for _ in {code} do %}}x{{% end %}}end"))).unwrap().num().unwrap() as u32;
        assert_eq!(words(&e, i), "end", "{code}");
    }
    assert!(e.check().iter().all(|p| p.what == "overlap"), "{:?}", e.check().iter().map(|p| p.what.to_string() + &p.text).collect::<Vec<_>>());
    e.exec("add", &Json::obj().with("kind", "text").with("text", "{{ nobody.name }}")).unwrap();
    assert!(e.check().iter().any(|p| p.what == "error" && p.text.contains("nobody")));
}

// spec: output.together
#[test]
fn two_people_edit_at_once() {
    use lilavati_script::{adopt, join};
    let mut dice = Dice(11);
    for round in 0..60 {
        let mut a = editor();
        load(&mut a, include_str!("../../../web/sample.lua")).unwrap();
        let base = save(&a);
        load(&mut a, &base).unwrap();
        let mut b = editor();
        load(&mut b, &base).unwrap();
        // Random edits on both sides.
        for e in [&mut a, &mut b] {
            for _ in 0..1 + dice.roll(6) {
                let ids: Vec<u32> = e.doc.nodes().iter().map(|n| n.id).collect();
                let id = ids[dice.roll(ids.len())];
                let list = || vec![Json::from(id)];
                let v = dice.roll(500) as f64;
                let _ = match dice.roll(9) {
                    0 => e.exec("delete", &Json::obj().with("ids", list())),
                    1 => e.exec("add", &Json::obj().with("kind", "text").with("x", v).with("text", "new {{ 1 + 1 }}")),
                    2 => e.exec("add", &Json::obj().with("kind", "image").with("src", format!("data:image/png;base64,{}", "A".repeat(200 + dice.roll(3) * 4)))),
                    3 => e.exec("order", &Json::obj().with("ids", list()).with("to", "front")),
                    4 => e.exec("page", &Json::obj().with("count", 1 + dice.roll(3))),
                    5 => e.exec("setting", &Json::obj().with("name", format!("s{}", dice.roll(3))).with("value", v)),
                    6 => e.exec("data", &Json::obj().with("name", "more").with("csv", format!("a,b\n1,{v}"))),
                    _ => e.exec("set", &Json::obj().with("ids", list()).with("x", v)),
                };
                e.commit();
            }
        }
        // Taking over gives the same document, and undo gives the old one back.
        let (was, want) = (save(&a), b.save());
        let title = a.doc.title.clone();
        adopt(&mut a, &want).unwrap();
        assert_eq!(save(&a), text(&want), "round {round}");
        if was != text(&want) {
            assert!(a.undo());
            assert_eq!(a.doc.title, title);
            assert_eq!(save(&a), was, "round {round}, undone");
        }
        // Joined from either side, both see the same elements.
        let theirs = save(&b);
        join(&mut a, &base, &theirs).unwrap();
        let joined = save(&a);
        adopt(&mut b, &a.save()).unwrap();
        assert_eq!(save(&b), joined, "round {round}, joined");
    }
}
// spec: output.together
#[test]
fn numbers_from_different_blocks_never_meet() {
    let (mut a, mut b) = (editor(), editor());
    let add = |e: &mut Editor| e.exec("add", &Json::obj().with("kind", "rect")).unwrap().num().unwrap() as u32;
    a.set_block(1);
    b.set_block(3);
    let first = add(&mut b);
    assert_eq!((add(&mut a), first), (1, 2 * (1 << 14) + 1));
    // Taking over others' elements doesn't move the counter.
    let j = b.save();
    lilavati_script::adopt(&mut a, &j).unwrap();
    assert_eq!(add(&mut a), 2);
    a.load(&b.save()).unwrap();
    assert_eq!((add(&mut a), add(&mut a), add(&mut b)), (1, 2, first + 1));
}

// spec: merging.lines
#[test]
fn texts_come_together_line_by_line() {
    use lilavati_core::weave::weave;
    let w = |a: &str, b: &str, c: &str| { let (t, l) = weave(&a.replace('|', "\n"), &b.replace('|', "\n"), &c.replace('|', "\n")); (t.replace('\n', "|"), l.join("|")) };
    let is = |a, b, c, t: &str, l: &str| assert_eq!(w(a, b, c), (t.to_string(), l.to_string()), "{a} / {b} / {c}");
    is("a|b|c|d|e", "A|b|c|d|e", "a|b|c|d|E", "A|b|c|d|E", "");
    is("a|b|c|d|e", "a|x|b|c|d|y|e", "a|b|z|c|d|e", "a|x|b|z|c|d|y|e", "");
    is("a|b", "a|x|b", "a|y|b", "a|x|y|b", "");
    is("a|b", "a|x|b", "a|x|b", "a|x|b", "");
    is("a|b|c", "a|c", "a|b|c|d", "a|c|d", "");
    is("a|line b|c", "a|line X|c", "a|line Y|c", "a|line X|c", "line Y");
    is("a|line b|c", "a|line X|c", "a|line Y|c|d", "a|line X|c|d", "line Y");
    is("a|b|c|d", "a|X|c|d", "a|b|Y|d", "a|X|Y|d", "");
    // Two places in one line, and a line put in beside one that the other changed.
    is("text(a, { size = 1, x = 2 })", "text(a, { size = 9, x = 2 })", "text(a, { size = 1, x = 7 })", "text(a, { size = 9, x = 7 })", "");
    is("p|text(one)|q", "p|new|text(one)|q", "p|text(one, 2)|q", "p|new|text(one, 2)|q", "");
    is("p|text(one)|q", "p|text(one, 5)|q", "p|text(one, 2)|more|q", "p|text(one, 5)|more|q", "text(one, 2)");
    // Random edits of lines of their own: all are there in the end.
    let mut dice = Dice(3);
    for round in 0..4000 {
        let base: Vec<String> = (0..dice.roll(12)).map(|i| format!("line {i}")).collect();
        let mut n = 0;
        let mut side = |who: usize, dice: &mut Dice| {
            let mut v = base.clone();
            let (mut added, mut gone) = (vec![], vec![]);
            for _ in 0..dice.roll(6) {
                n += 1;
                if dice.roll(3) > 0 || v.is_empty() {
                    let l = format!("new {who} {n}");
                    v.insert(dice.roll(v.len() + 1), l.clone());
                    added.push(l);
                } else {
                    let at = dice.roll(v.len());
                    // Each side changes lines of its own.
                    if v[at].strip_prefix("line ").and_then(|k| k.parse::<usize>().ok()).is_some_and(|k| k % 2 == who) {
                        gone.push(v.remove(at));
                    }
                }
            }
            (v.join("\n"), added, gone)
        };
        let (a, b) = (side(0, &mut dice), side(1, &mut dice));
        let (t, _) = weave(&base.join("\n"), &a.0, &b.0);
        let l: Vec<&str> = t.split('\n').collect();
        for x in a.1.iter().chain(&b.1) {
            assert_eq!(l.iter().filter(|y| *y == x).count(), 1, "{round}: {x} in {t:?}\n{base:?}\n{:?}\n{:?}", a.0, b.0);
        }
        for x in base.iter().filter(|x| !a.2.contains(x) && !b.2.contains(x)) {
            assert_eq!(l.iter().filter(|y| *y == x).count(), 1, "{round}: kept {x} in {t:?}\n{:?}\n{:?}", a.0, b.0);
        }
    }
}

// spec: script.makes
#[test]
fn scripts_make_documents() {
    use lilavati_script::Desk;
    let mut d = Desk::default();
    let src = "local c = setting('color', '#112233')\nlocal many = setting('many', 2)\npage{ lang = 'lt', title = 'T' }\ndata('sales', 'city,amount\\nVilnius,1200.5\\nKaunas,800')\nsample{ who = 'Ona' }\n\
        heading('A')\nfor i = 1, many do text('n' .. i, { color = c }) end\ntext(payload.who .. ' ' .. fmt(sum(sales.amount), 2))\nif input.more then note('more') end\ninput{ name = 'more', type = 'toggle' }\n";
    d.open(src).unwrap();
    let texts = |d: &Desk| d.ed.doc.nodes().iter().filter_map(|n| n.to_json(&[]).get("text").and_then(Json::str).map(String::from)).collect::<Vec<_>>();
    assert_eq!(texts(&d), ["A", "n1", "n2", "Ona 2000,50"]);
    // Things stand below each other, and don't touch.
    let n = d.ed.doc.nodes();
    assert!(n.windows(2).all(|w| w[1].y >= w[0].y + w[0].h), "{n:?}");
    // Lines are known, also inside a loop.
    let line = |d: &Desk, i: usize| d.lines.iter().find(|l| l.0 == d.ed.doc.nodes()[i].id).unwrap().1;
    assert_eq!((line(&d, 0), line(&d, 1), line(&d, 3)), (6, 7, 8));
    // A mistake keeps what was there, names the line, and keeps the text.
    assert!(!d.write(&src.replace("heading('A')", "headin('A')")));
    assert_eq!((d.mistake.as_ref().unwrap().line, texts(&d).len()), (6, 4));
    assert!(d.text().contains("headin("));
    for (bad, line, words) in [("text('a', 3)", 1, "{ }"), ("\nrow(5)", 2, "row"), ("x = = 1", 1, ""), ("\n\ndata('text', 'a')", 3, "text"), ("chart{ 'a' ", 1, ""), ("page{ size = 'B9' }", 1, "A4"), ("theme{ colour = 1 }", 1, "colour")] {
        assert!(!d.write(bad), "{bad}");
        let m = d.mistake.as_ref().unwrap();
        assert!(m.line == line && m.what.contains(words) && !m.what.contains('\u{1}'), "{bad}: {} {}", m.line, m.what);
    }
    assert!(d.write(src));
    // The limited view changes settings in a line of its own.
    d.customize("many", &Json::Num(3.0)).unwrap();
    d.customize("color", &Json::from("#abcdef")).unwrap();
    assert_eq!(d.text().lines().next(), Some("customized{ many = 3, color = \"#abcdef\" }"));
    assert_eq!(texts(&d).len(), 5);
    assert!(d.customize("nope", &Json::Num(1.0)).is_err());
    d.customize("many", &Json::Null).unwrap();
    d.customize("color", &Json::Null).unwrap();
    assert_eq!(d.text(), src);
    // Inputs, payloads and tables from outside run the script again.
    d.choose("input", &Json::obj().with("name", "more").with("value", true)).unwrap();
    assert!(texts(&d).contains(&"more".to_string()));
    d.send(Json::obj().with("who", "Jonas")).unwrap();
    d.give(lilavati_core::data::Table::from_csv("sales", "city,amount\nRiga,5\nTallinn,2").unwrap()).unwrap();
    assert!(texts(&d).contains(&"Jonas 7,00".to_string()), "{:?}", texts(&d));
    assert_eq!(d.ed.doc.data.table("sales").unwrap().len, 2);
    assert!(d.write(&src.replace("'A'", "'B'")));
    assert!(texts(&d).contains(&"Jonas 7,00".to_string()), "typing goes on with the same data");
}
// spec: script.makes
#[test]
fn scripts_fill_pages() {
    use lilavati_script::Desk;
    let mut d = Desk::default();
    d.open("page{ margin = 50 }\nfor i = 1, 60 do card{ text('Card ' .. i), pad = 10 } end\nfooter('{page}')").unwrap();
    let p = d.ed.doc.page;
    assert!(p.count > 2);
    for n in d.ed.doc.nodes().iter().filter(|n| !n.every) {
        let i = p.at(n.y);
        let r = p.rect(i);
        assert!(n.y >= r.y0 + 49.9 && n.y + n.h <= r.y1 - 49.9, "{} {} on page {i}", n.y, n.h);
    }
    // The same in a row: cards end on one line.
    d.open("row{ card{ text('a') }, card{ text('b\\nb\\nb') }, gap = 10 }").unwrap();
    let r: Vec<_> = d.ed.doc.nodes().iter().filter(|n| n.kind.name() == "rect").map(|n| (n.y, n.h, n.w)).collect();
    assert!(r.len() == 2 && r[0] == r[1], "{r:?}");
    // Tall pages for the web.
    d.open("page{ size = 'web' }\nfor i = 1, 60 do text('Line ' .. i) end").unwrap();
    assert!(d.ed.doc.page.count == 1 && d.ed.doc.page.h > 1500.0);
}

// spec: script.inputs
#[test]
fn inputs_start_where_the_script_says() {
    use lilavati_script::Desk;
    let mut d = Desk::default();
    let src = "text('n = ' .. (input.n or 0))\ninput{ name = 'n', min = 1, max = 9, value = 5 }";
    let first = |d: &Desk| d.ed.doc.nodes()[0].to_json(&[]).get("text").and_then(Json::str).unwrap().to_string();
    d.open(src).unwrap();
    assert_eq!(first(&d), "n = 5");
    d.choose("input", &Json::obj().with("name", "n").with("value", 7.0)).unwrap();
    assert_eq!(first(&d), "n = 7");
    // Typing elsewhere leaves the reader's choice. Another start begins anew.
    d.write(&format!("{src}\ntext('x')"));
    assert_eq!(first(&d), "n = 7");
    d.write(&src.replace("value = 5", "value = 3"));
    assert_eq!(first(&d), "n = 3");
}

#[test]
fn pieces_for_assessments_draw() {
    use lilavati_script::Desk;
    let mut d = Desk::default();
    let src = "data('s', 'who,skill,score\\nA,Listening to others,40\\nB,Listening to others,70\\nA,Ž,90')\n\
        scales{ { name = 'One', value = 3 }, { name = 'Two', note = 'n', value = 9.5, target = 4, other = 2 }, norm = { 4, 7 }, other = 'All' }\n\
        scales{ { left = 'a', right = 'b', value = 1 }, min = 1, max = 5 }\nscales{ { name = 'P', value = 55 }, min = 0, max = 100, unit = ' %' }\n\
        gauge{ 78, bands = { { to = 50, label = 'x' }, { to = 100, label = 'y' } } }\ngauge(-5)\nbell(0)\nbell(99.9, { label = 'I' })\n\
        heatmap{ 's', x = 'skill', y = 'who', value = 'score' }\ngrid{ 's', x = 'score', y = 'score', label = 'who', names = { 'a', 'b', 'c', 'd' } }\nfunnel{ { 'In', 10 }, { 'Out', 0 } }\nspread{ 's', x = 'score', mark = 60 }";
    for w in [794.0, 390.0] {
        d.open(&format!("page{{ w = {w}, h = 1400, margin = 30 }}\n{src}")).unwrap();
        for n in d.ed.doc.nodes() {
            assert!(n.art.len() > 1 && n.h > 20.0, "{:?}", n.to_json(&[]).to_string());
        }
        let wrong: Vec<String> = d.ed.check().iter().filter(|p| p.what == "error" || p.what == "cut off").map(|p| p.text.clone()).collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }
    for (bad, words) in [("scales{}", "no rows"), ("scales{ { name = 'a' } }", "no value"), ("heatmap{ 'nope', x = 'a', y = 'b', value = 'c' }", "no data named"), ("spread{ { 1, 2 }, bins = 2 }\ngauge('x')", "number"), ("text(mix('red', '#ffffff', 1))", "color")] {
        assert!(!d.write(bad), "{bad}");
        assert!(d.mistake.as_ref().unwrap().what.contains(words), "{bad}: {}", d.mistake.as_ref().unwrap().what);
    }
}

/// Web content is as tall as the browser says, on a page and on a phone.
// spec: document.grows
#[test]
fn web_heights() {
    let mut d = lilavati_script::Desk::default();
    d.open("page{ size = \"web\" }\nweb[[<style>p{color:red}</style><p>a</p>]]\ntext(\"below\")").unwrap();
    let id = d.ed.doc.nodes()[0].id;
    for w in [1200.0, 390.0] {
        d.ed.set_viewing(false);
        d.ed.resize_view(w, 800.0, 1.0);
        d.ed.set_viewing(true);
        assert!(d.measured(id, 500.0 + w));
        let (a, b) = (d.ed.doc.node(id).unwrap().clone(), d.ed.doc.nodes().last().unwrap().y);
        assert_eq!(a.h, 500.0 + w, "at {}", a.w);
        assert!(b > a.y + a.h, "{b} {}", a.y + a.h);
        assert!(!d.measured(id, 500.0 + w));
    }
}

/// A page shrinks back when its web content turns out shorter than guessed.
// spec: document.grows
#[test]
fn page_shrinks() {
    let mut d = lilavati_script::Desk::default();
    d.open(include_str!("../../../web/examples/web.lua")).unwrap();
    let id = d.ed.doc.nodes()[0].id;
    d.ed.resize_view(1200.0, 900.0, 1.0);
    for (v, h) in [(true, 2500.0), (true, 600.0), (true, 580.0), (false, 2500.0), (false, 700.0), (false, 590.0)] {
    d.ed.set_viewing(v);
        d.measured(id, h);
        assert_eq!((d.ed.doc.nodes()[0].h, d.ed.doc.page.h), (h, h));
    }
}

/// Lua in HTML and texts sees local variables, loops over tables, and can't
/// be tricked into tags by what the data says.
// spec: web.safe
#[test]
fn embedded_lua() {
    let run = |s: &str| {
        let mut d = lilavati_script::Desk::default();
        d.open(s).map(|_| match &d.ed.doc.nodes()[0].kind { lilavati_core::model::Kind::Html(h) => h.html.to_string(), lilavati_core::model::Kind::Text(t) => t.text.to_string(), _ => String::new() })
    };
    let data = "data(\"t\", { { a = \"x<b>\", n = 2 }, { a = \"{{ 1 }}\", n = 3 } })\n";
    assert_eq!(run(&format!("{data}local k = 10\nweb[[{{% for i, r in ipairs(t) do %}}<i>{{{{ i * k }}}} {{{{ r.a }}}}</i>{{% end %}}{{{{ #t }}}} {{{{ sum(t, \"n\") }}}}]]")).unwrap(), "<i>10 x&lt;b&gt;</i><i>20 &#123;&#123; 1 }}</i>2 5");
    assert_eq!(run(&format!("{data}web[[<script>f({{{{ json(t) }}}})</script>{{{{ raw(\"<hr>\") }}}}]]")).unwrap(), "<script>f([{\"a\":\"x\\u003cb\\u003e\",\"n\":2},{\"a\":\"{\\u007b 1 }}\",\"n\":3}])</script><hr>");
    assert_eq!(run("local n = 4\ntext(\"{{ n + 1 }} of {{ n }}\")").unwrap(), "5 of 4");
    // Mistakes are told with their line.
    let e = run("local a = 1\nweb[[\n<p>\n{{ a.b.c }}\n</p>]]").unwrap_err();
    assert!(e.contains("line 4"), "{e}");
    let e = run("web[[\n<p>\n{% for %}\n</p>]]").unwrap_err();
    assert!(e.contains("line 3") || e.contains("line 4"), "{e}");
    let e = run("web[[\n<p>{{ 1 </p>]]").unwrap_err();
    assert!(e.contains("}}"), "{e}");
}

/// Helpers for insights: what stands out, sorting by a function, numbers with
/// a trend, steps and areas. Whatever they get, they draw or say what's wrong.
#[test]
fn insights() {
    let run = |s: &str| {
        let mut d = lilavati_script::Desk::default();
        d.open(&format!("data(\"t\", {{ {{ m = \"a\", v = 10 }}, {{ m = \"b\", v = 30 }}, {{ m = \"a\", v = 5 }}, {{ m = \"c\", v = 24 }} }})\n{s}")).map(|_| {
            let bad: Vec<String> = d.ed.check().iter().map(|p| p.text.clone()).collect();
            let first = d.ed.doc.nodes().iter().find_map(|n| if let lilavati_core::model::Kind::Text(t) = &n.kind { Some(t.text.to_string()) } else { None }).unwrap_or_default();
            (first, bad)
        })
    };
    let ok = |s: &str| { let (t, bad) = run(s).unwrap(); assert!(bad.is_empty(), "{s}: {bad:?}"); t };
    assert_eq!(ok("local f = facts(\"t\", { by = \"m\", value = \"v\" }) text(f.best.name .. f.worst.name .. f.total .. \" \" .. fmt(f.change, 2) .. \" \" .. fmt(f.since_first, 2) .. \" \" .. f.count)"), "ba69 -0.20 0.60 3");
    assert_eq!(ok("local o = {} for i, r in ipairs(sortby(rows(t), function(r) return -r.v end)) do o[i] = r.v end text(table.concat(o, \" \"))"), "30 24 10 5");
    for s in ["kpi(\"A\", 1, { change = 0.12, trend = { 1, 2 }, note = \"than before\" })", "kpi(\"A\", 1, { change = 0 })", "kpi(\"A\", 1, { change = \"new\", trend = {} })", "kpi(\"A\", 1, { trend = { 5, 5, 5 }, fill = \"#ffffff\" })", "kpi(\"A\", 1, \"b\")",
        "waterfall{ { \"a\", 5 }, { \"b\", -9 }, { \"c\", total = true } }", "waterfall{ { \"a\", 0 } }", "treemap{ \"t\", name = \"m\", value = \"v\" }", "treemap{ \"t\", name = \"m\", value = \"v\", limit = 2, h = 60 }",
        "grid{ \"t\", x = \"v\", y = \"v\", label = \"m\", names = { \"One\", \"Two\", \"Three\", \"Four\" } }"] {
        ok(s);
    }
    for (s, say) in [("waterfall{ 5 }", "steps"), ("waterfall{}", "no steps"), ("treemap{ \"x\", name = \"m\", value = \"v\" }", "no data"), ("treemap{ \"t\", name = \"m\", value = \"m\" }", "above 0"), ("facts(\"t\", {})", "needs by"), ("kpi(\"A\", 1, { trend = { \"x\" } })", "list of numbers")] {
        let e = run(s).unwrap_err();
        assert!(e.contains(say), "{s}: {e}");
    }
}

/// On a phone, what a script put together stays together and in order.
// spec: document.phone
#[test]
fn phone_keeps_groups() {
    let mut d = lilavati_script::Desk::default();
    d.open("page{ size = \"screen\" }\nrow{ column{ heading(\"A title that is rather long\"), note(\"under it\") }, note(\"right\", { align = \"right\" }) }\nrow{ kpi(\"a\", 1), kpi(\"b\", 2), kpi(\"c\", 3), kpi(\"d\", 4) }\nrow{ card{ input{ name = \"x\", max = 5 } }, column{ heading(\"Ranking\"), chart{ \"t\", x = \"m\", y = \"v\" } }, widths = { 1, 3 } }\nfooter(\"last\")\ndata(\"t\", { { m = \"a\", v = 1 } })").unwrap();
    d.ed.set_viewing(true);
    d.ed.resize_view(390.0, 800.0, 1.0);
    let at = |s: &str| d.ed.doc.nodes().iter().find_map(|n| if let lilavati_core::model::Kind::Text(t) = &n.kind { (&*t.text == s).then_some([n.x, n.y, n.w]) } else { None }).unwrap_or_else(|| panic!("{s}"));
    let chart = d.ed.doc.nodes().iter().find(|n| matches!(n.kind, lilavati_core::model::Kind::Chart(_))).unwrap();
    assert!(at("under it")[1] > at("A title that is rather long")[1]);
    assert_eq!(at("a")[1], at("b")[1]);
    assert_eq!(at("c")[1], at("d")[1]);
    assert!(at("c")[1] > at("a")[1]);
    assert!(chart.y > at("Ranking")[1] && chart.x == at("Ranking")[0] && chart.w > 340.0);
    assert!(at("last")[1] > chart.y + chart.h);
    assert!(d.ed.doc.nodes().iter().all(|n| n.x >= 0.0 && n.x + n.w <= 390.5));
}

fn texts_of(d: &lilavati_script::Desk) -> Vec<String> {
    d.ed.doc.nodes().iter().filter_map(|n| if let lilavati_core::model::Kind::Text(t) = &n.kind { Some(t.text.to_string()) } else { None }).collect()
}

/// Words in several languages: the reader's, the one chosen, the one sent.
// spec: script.languages
#[test]
fn languages_of_a_script() {
    let mut d = lilavati_script::Desk::default();
    let src = "words{ en = { hi = \"Hi, {name}\", n = { \"{n} day\", \"{n} days\" } }, lt = { hi = \"Labas, {name}\", n = { \"{n} diena\", \"{n} dienos\", \"{n} dienų\" } } }\nlanguage{}\ntext(tr(\"hi\", { name = \"<Ieva>\" }))\nfor _, n in ipairs{ 1, 2, 10, 21 } do text(tr(\"n\", { n = n })) end\ntext(\"{{ tr('n', { n = 5 }) }} \" .. fmt(1.5, 1))";
    d.open(src).unwrap();
    assert_eq!(texts_of(&d), ["Hi, <Ieva>", "1 day", "2 days", "10 days", "21 days", "5 days 1.5"]);
    d.read_by("lt-LT");
    assert_eq!(texts_of(&d), ["Labas, <Ieva>", "1 diena", "2 dienos", "10 dienų", "21 diena", "5 dienos 1,5"]);
    d.choose("input", &Json::obj().with("name", "language").with("value", "English")).unwrap();
    assert_eq!(texts_of(&d)[1], "1 day");
    // Someone with en-US finds the menu on English.
    let mut d = lilavati_script::Desk::default();
    d.read_by("en-US");
    d.open(src).unwrap();
    assert_eq!(d.ed.doc.data.input("language").map(|c| c.to_string()).as_deref(), Some("English"));
    // A language that isn't there falls back to the first.
    let mut d = lilavati_script::Desk::default();
    d.read_by("fr");
    d.open(src).unwrap();
    assert_eq!(texts_of(&d)[2], "2 days");
    // The same from CSV, later words over earlier ones, and editable.
    let mut d = lilavati_script::Desk::default();
    d.open("words([[\nkey,lt,en\na,vienas,one\nb,du,\n]], { edit = true })\nwords{ en = { a = \"ONE\" } }\ntext(tr(\"a\"))").unwrap();
    assert!(d.ed.check().iter().any(|p| p.what == "not translated" && p.text == "en: b"));
    d.customize("word_lt_a", &Json::from("VIENAS")).unwrap();
    assert_eq!(texts_of(&d), ["VIENAS"]);
}

/// Components: options with defaults, things inside, mistakes in plain words,
/// and those of another document.
// spec: script.components
#[test]
fn script_components() {
    let run = |s: &str| {
        let mut d = lilavati_script::Desk::default();
        d.open(&format!("component(\"Tile\", {{ title = \"T\", n = 1, big = false, kind = {{ value = \"a\", options = {{ \"a\", \"b\" }} }}, id = {{ required = true }} }}, function(p) return card{{ text(p.title .. p.n .. p.kind .. tostring(p.big) .. p.id), p.inside }} end)\n{s}")).map(|_| texts_of(&d))
    };
    assert_eq!(run("Tile{ id = 7 }").unwrap(), ["T1afalse7"]);
    assert_eq!(run("row{ Tile{ id = 1, title = \"x\", n = 2, big = true, kind = \"b\", w = 200, text(\"in\") }, Tile{ id = 2 } }").unwrap(), ["x2btrue1", "in", "T1afalse2"]);
    assert_eq!(run("for i = 1, 3 do Tile{ id = i } end").unwrap().len(), 3);
    // One may use another, and give several things or none.
    assert_eq!(run("component(\"Two\", {}, function(p) Tile{ id = 1 } text(\"b\") end)\nTwo{}").unwrap(), ["T1afalse1", "b"]);
    assert_eq!(run("component(\"No\", {}, function(p) end)\nNo{}\ntext(\"x\")").unwrap(), ["x"]);
    for (s, say) in [("Tile{}", "needs id"), ("Tile{ id = 1, tilte = 1 }", "has no tilte"), ("Tile{ id = 1, n = \"x\" }", "is a number"), ("Tile{ id = 1, kind = \"c\" }", "one of a, b"), ("component(\"text\", {}, function() end)", "can't be named"), ("component(\"A b\", {}, function() end)", "name of letters"), ("component(\"A\", {})", "needs its options")] {
        let e = run(s).unwrap_err();
        assert!(e.contains(say) && e.contains("line 2"), "{s}: {e}");
    }

    let mut d = lilavati_script::Desk::default();
    let kit = "library()\nlocal c = setting(\"c\", \"#112233\")\ntheme{ accent = c }\nwords{ en = { w = \"word\" } }\npage{ size = \"A4 landscape\", title = \"Kit\" }\ncomponent(\"Big\", { t = \"\" }, function(p)\n  if p.t == \"bad\" then p.no.thing = 1 end\n  return text(tr(\"w\") .. p.t, { color = c })\nend)\ntext(\"not to be seen\")\nBig{ t = \"nor this\" }";
    let src = "use(\"Kit\")\ntext(\"own\")\nBig{ t = \"!\" }";
    assert!(d.open(src).unwrap_err().contains("isn't here yet"));
    assert_eq!(d.needs(src), ["Kit"]);
    d.gather(src, |n| if n == "Kit" { Ok(kit.into()) } else { Err("no".into()) });
    d.open(src).unwrap();
    assert_eq!(texts_of(&d), ["own", "word!"]);
    assert_eq!((d.ed.doc.page.w, &*d.ed.doc.title), (794.0, "Untitled"));
    assert!(d.ed.doc.data.settings.iter().any(|s| &*s.name == "c"));
    // It changes, and the document follows.
    d.share("Kit", Ok(kit.replace("\"word\"", "\"WORD\"").into()));
    assert_eq!(texts_of(&d)[1], "WORD!");
    // A mistake in there says where.
    assert!(!d.write(&src.replace("!", "bad")));
    let m = d.mistake.as_ref().unwrap();
    assert!(m.line == 3 && m.what.contains("in Kit, line 7"), "{} {}", m.line, m.what);
    // Documents that don't share, and ones that use themselves.
    let mut d = lilavati_script::Desk::default();
    d.gather(src, |_| Ok("text(\"private\")".into()));
    assert!(d.open(src).unwrap_err().contains("doesn't share"));
    let mut d = lilavati_script::Desk::default();
    let ring = "library()\nuse(\"Kit\")\ncomponent(\"Big\", { t = \"\" }, function(p) return text(p.t) end)";
    d.gather(src, |_| Ok(ring.into()));
    d.open(src).unwrap();
}

/// PDFs say what is what: headings to jump to, a page of its own for each
/// part, tables by row, and words that stay apart. Pictures show the page.
// spec: pdf.says
#[test]
fn pdf_structure_and_pictures() {
    let mut d = lilavati_script::Desk::default();
    d.open("page{ size = \"A4\", title = \"T\" }\nheading(\"First\")\ntext(\"Some **bold** words\")\nheading(\"Inner\")\ndata(\"t\", { { a = \"x\", n = 1 }, { a = \"y\", n = 2 } })\ntable{ \"t\" }\nchart{ \"t\", x = \"a\", y = \"n\" }\nbox{ h = 4 }\nnewpage()\nheading(\"Second\")\nfooter(\"{page}\")").unwrap();
    let pdf = d.ed.pdf();
    // Streams are compressed; the rest can be read.
    let s = String::from_utf8_lossy(&pdf.bytes).into_owned();
    let count = |w: &str| s.matches(w).count();
    assert_eq!((pdf.pages, count("/S/H1/"), count("/S/H2/"), count("/S/Table/"), count("/S/TR/"), count("/S/TH/"), count("/S/TD/"), count("/S/Figure/")), (2, 1, 2, 1, 3, 2, 4, 1));
    assert!(s.contains("/MediaBox[0 0 595.28 841.89]") && s.contains("/Outlines ") && s.contains("/Marked true"));
    assert_eq!(count("/Dest["), 3);
    use lilavati_core::picture::View;
    for (v, w) in [(View::Page, 794.0), (View::Paper, 400.0), (View::Phone, 390.0)] {
        let p = d.ed.shot(v, 0, w, 0.0, 1500.0);
        let Some(lilavati_core::image::Picture::Raw { w: pw, rgb, .. }) = lilavati_core::image::decode(&p.png) else { panic!("a PNG") };
        assert_eq!(pw, w as u32);
        let dark = rgb.chunks(3).filter(|c| c[0] < 100).count();
        assert!(dark > 200, "{dark} dark pixels");
    }
    // Looking changes nothing.
    assert_eq!(d.ed.pdf().bytes, pdf.bytes);
}

/// A heading, with a note under it, goes to the next page along with its chart.
// spec: document.pages
#[test]
fn headings_stay_with_their_chart() {
    let mut d = lilavati_script::Desk::default();
    d.open("page{ size = \"A4\" }\nbox{ h = 700 }\nheading(\"H\")\nnote(\"what it shows\")\ndata(\"t\", { { a = \"x\", n = 1 } })\nchart{ \"t\", x = \"a\", y = \"n\", h = 300 }").unwrap();
    let p = d.ed.doc.page;
    assert_eq!(d.ed.doc.nodes().iter().map(|n| p.at(n.y)).collect::<Vec<_>>(), [0, 1, 1, 1]);
}

fn laid(src: &str) -> lilavati_script::Desk {
    let mut d = lilavati_script::Desk::default();
    d.open(&format!("page{{ size = \"A4\", margin = 56, gap = 14 }}\n{src}")).unwrap();
    d
}
/// The page each element is on, from 0.
fn on(d: &lilavati_script::Desk) -> Vec<u32> {
    d.ed.doc.nodes().iter().map(|n| d.ed.doc.page.at(n.y)).collect()
}
const LONG: &str = "(\"Several words that make up a sentence, and then some. \"):rep(20)";

// spec: document.pages
#[test]
fn paragraph_rules() {
    // Room for a few lines: the text goes on, on the next page, and what follows stands right below it.
    let d = laid(&format!("box{{ h = 900 }}\ntext({LONG})\ntext(\"after\")"));
    assert_eq!(on(&d), [0, 0, 1, 1]);
    let n = d.ed.doc.nodes();
    assert!((n[3].y - n[2].y - n[2].h - 14.0).abs() < 0.5);
    // In one piece.
    assert_eq!(on(&laid(&format!("box{{ h = 900 }}\ntext({LONG}, {{ keep = true }})"))), [0, 1]);
    // More lines than there is room for must come before the end of the page.
    assert_eq!(on(&laid(&format!("box{{ h = 900 }}\ntext({LONG}, {{ orphans = 6 }})"))), [0, 1]);
    // Never one line alone, on either side.
    for h in 850..960 {
        let d = laid(&format!("box{{ h = {h} }}\ntext({LONG})"));
        for n in d.ed.doc.nodes().iter().skip(1) {
            assert!(n.h > 28.0, "{h}: {}", n.h);
        }
    }
    // Stays with the next one, over several steps, and lets go when that can't be.
    assert_eq!(on(&laid("box{ h = 900 }\ntext(\"a\", { stick = true })\ntext(\"b\", { stick = true })\nbox{ h = 200 }")), [0, 1, 1, 1]);
    assert_eq!(on(&laid("box{ h = 900 }\ntext(\"a\", { stick = true })\nbox{ h = 1000 }")), [0, 0, 1]);
    assert_eq!(on(&laid("heading(\"T\")\nbox{ h = 850 }\nheading(\"a\", { stick = false })\nbox{ h = 200 }")), [0, 0, 0, 1]);
}

// spec: document.pages
#[test]
fn page_rules() {
    assert_eq!(on(&laid("text(\"a\")\ntext(\"b\", { newpage = true })\ntext(\"c\", { newpage = \"right\", after = true })\ntext(\"d\")\ntext(\"e\", { newpage = \"left\" })")), [0, 1, 2, 3, 5]);
    // One page for each, however it is said, and none before the first.
    assert_eq!(on(&laid("card{ text(\"a\"), newpage = true, after = true }\nnewpage()\ntext(\"b\", { newpage = true })")), [0, 0, 1]);
    // Groups stay whole if they fit on a page, unless told otherwise.
    let two = "column{ KEEP box{ h = 100 }, box{ h = 100 } }";
    assert_eq!(on(&laid(&format!("box{{ h = 850 }}\n{}", two.replace("KEEP", "")))), [0, 1, 1]);
    assert_eq!(on(&laid(&format!("box{{ h = 850 }}\n{}", two.replace("KEEP", "keep = false,")))), [0, 0, 1]);
    // Space is lost where a page ends.
    let d = laid("box{ h = 1000 }\nspace(100)\nbox{ h = 50 }");
    assert_eq!(d.ed.doc.nodes()[1].y - d.ed.doc.page.rect(1).y0, 56.0);
}

// spec: document.tables
#[test]
fn table_rules() {
    let rows = "local o = {} for i = 1, 60 do o[i] = { g = \"G\" .. (i - 1) // 6, n = i } end data(\"t\", o)";
    let d = laid(&format!("{}\nbox{{ h = 500 }}\ntable{{ \"t\", merge = \"g\", total = true }}\ntext(\"after\")", rows.replace("60", "54")));
    assert_eq!(on(&d), [0, 0, 1, 1]);
    let cuts: Vec<[f32; 2]> = d.ed.doc.nodes().iter().filter_map(|n| if let lilavati_core::model::Kind::Table(t) = &n.kind { Some(t.cut) } else { None }).collect();
    // Each part goes on where the last one ended, between groups.
    assert!(cuts.len() == 2 && cuts[0][1] == cuts[1][0] && cuts[0][1] % 6.0 == 0.0 && cuts[1][1] == 0.0, "{cuts:?}");
    // Not a single row alone, whatever room there is.
    for h in (300..900).step_by(7) {
        let d = laid(&format!("{rows}\nbox{{ h = {h} }}\ntable{{ \"t\" }}"));
        let mut at = 0.0;
        for n in d.ed.doc.nodes().iter().skip(1) {
            let lilavati_core::model::Kind::Table(t) = &n.kind else { continue };
            assert_eq!(t.cut[0], at);
            assert!(t.cut[1] == 0.0 && 60.0 - at >= 2.0 || t.cut[1] - at >= 2.0, "{h}: {:?}", t.cut);
            at = t.cut[1];
        }
        assert_eq!(at, 0.0);
    }
}

// spec: document.tables
#[test]
fn merged_cells() {
    use lilavati_core::art::Prim;
    let words = |d: &lilavati_script::Desk| -> Vec<String> { d.ed.doc.nodes().iter().flat_map(|n| n.art.iter()).filter_map(|m| if let Prim::Text { s, .. } = &m.prim { Some(s.to_string()) } else { None }).collect() };
    let data = "data(\"t\", { { a = \"x\", b = \"p\", n = 1 }, { a = \"x\", b = \"p\", n = 2 }, { a = \"y\", b = \"p\", n = 3 } })\n";
    let count = |d: &lilavati_script::Desk, w: &str| words(d).iter().filter(|s| *s == w).count();
    let d = laid(&format!("{data}table{{ \"t\", cols = {{ \"a\", \"b\", \"n\" }}, merge = true, groups = {{ {{ \"G\", 2 }}, \"\" }} }}"));
    // A cell doesn't go on where the one to its left ends.
    assert_eq!((count(&d, "x"), count(&d, "y"), count(&d, "p"), count(&d, "G")), (1, 1, 2, 1));
    let d = laid(&format!("{data}table{{ \"t\", cols = {{ \"a\", \"b\", \"n\" }}, cell = [[ if col == \"a\" and row.n == 1 then return {{ text = \"all\", cols = 9, rows = 9 }} end ]] }}"));
    assert_eq!(words(&d), ["a", "b", "n", "all"]);
    let d = laid("html[[<table><tr><td rowspan=2>one<td>two</tr><tr><td>three</tr></table>]]");
    let at: Vec<f32> = d.ed.doc.nodes()[0].art.iter().filter_map(|m| if let Prim::Text { x, .. } = &m.prim { Some(*x) } else { None }).collect();
    assert!(at.len() == 3 && at[1] == at[2] && at[1] > at[0]);
    // An unknown column is told.
    assert!(lilavati_script::Desk::default().open(&format!("{data}table{{ \"t\", merge = \"zz\" }}")).is_ok());
}

// spec: document.tables
#[test]
fn long_words_in_cells() {
    use lilavati_core::art::Prim;
    let said = |d: &lilavati_script::Desk| -> Vec<(String, f32, f32)> { d.ed.doc.nodes().iter().flat_map(|n| n.art.iter()).filter_map(|m| if let Prim::Text { s, y, size, .. } = &m.prim { Some((s.to_string(), *y, *size)) } else { None }).collect() };
    let data = "data(\"t\", { { a = \"short\", b = (\"many words here \"):rep(30) .. \"END\", n = 1 }, { a = \"next\", b = \"x\", n = 2 } })\n";
    let d = laid(&format!("{data}table{{ \"t\", cols = {{ \"a\", \"b\", \"n\" }} }}\ntext(\"after\")"));
    let w = said(&d);
    let at = |s: &str| w.iter().find(|w| w.0.contains(s)).unwrap_or_else(|| panic!("no {s}")).1;
    // All of it is there, in the usual size, and the next row begins below it.
    assert!(at("END") > at("short") + 30.0 && at("next") > at("END"));
    assert!(w.iter().all(|w| w.2 > 11.0 && !w.0.contains('…')));
    // The element is as tall as its rows, so nothing lies on top of it.
    let n = d.ed.doc.nodes();
    assert!(n[0].h > at("next") && n[1].y >= n[0].y + n[0].h);
    let cut = laid(&format!("{data}table{{ \"t\", cols = {{ \"a\", \"b\", \"n\" }}, wrap = false }}"));
    assert!(said(&cut).iter().any(|w| w.0.ends_with('…')));
    // Over pages: every row once, in order, and none past the end of a page.
    let d = laid("local o = {} for i = 1, 80 do o[i] = { id = \"row\" .. i, b = (\"words \"):rep(i * 7 % 60) } end data(\"t\", o)\ntable{ \"t\" }");
    let rows: Vec<String> = said(&d).into_iter().map(|w| w.0).filter(|s| s.starts_with("row")).collect();
    assert_eq!(rows, (1..=80).map(|i| format!("row{i}")).collect::<Vec<_>>());
    let p = d.ed.doc.page;
    assert!(d.ed.doc.nodes().iter().all(|n| n.y + n.h <= p.rect(p.at(n.y)).y0 + p.h - 55.0));
}

// spec: document.html
#[test]
fn html_over_pages() {
    use lilavati_core::model::Kind;
    let cuts = |d: &lilavati_script::Desk| -> Vec<[f32; 2]> { d.ed.doc.nodes().iter().filter_map(|n| if let Kind::Html(h) = &n.kind { Some(h.cut) } else { None }).collect() };
    // Where CSS asks for a new page, there is one.
    let d = laid("html[[<p>a</p><p style=\"break-before:page\">b</p><p style=\"break-after:page\">c</p><p>d</p>]]\ntext(\"after\")");
    assert_eq!(on(&d), [0, 1, 2, 2]);
    // A box that must stay whole goes to the next page, in long HTML that is divided.
    let boxes = "html[[{% for i = 1, 9 do %}<div style=\"break-inside:avoid;height:300px;background:#eee\">{{ i }}</div>{% end %}]]";
    let d = laid(boxes);
    assert!(cuts(&d).iter().all(|c| c[0] % 300.0 == 0.0 && c[1] % 300.0 == 0.0), "{:?}", cuts(&d));
    assert_eq!(cuts(&d).len(), 3);
    // Every row once, and the headings on each page.
    let d = laid("html[[<table><thead><tr><th>Head</th></tr></thead>{% for i = 1, 90 do %}<tr><td>row{{ i }}</td></tr>{% end %}</table>]]");
    let words: Vec<String> = d.ed.doc.nodes().iter().flat_map(|n| n.art.iter()).filter_map(|m| if let lilavati_core::art::Prim::Text { s, .. } = &m.prim { Some(s.to_string()) } else { None }).collect();
    assert_eq!(words.iter().filter(|w| *w == "Head").count(), cuts(&d).len());
    assert_eq!(words.iter().filter(|w| w.starts_with("row")).cloned().collect::<Vec<_>>(), (1..=90).map(|i| format!("row{i}")).collect::<Vec<_>>());
}

// spec: document.contents
#[test]
fn contents_know_their_pages() {
    let d = laid("heading(\"Title\")\ncontents()\nheading(\"One\", { level = 2 })\ntext(\"a\")\nheading(\"Two\", { level = 2, newpage = true })\nheading(\"Not this\", { level = 3 })\ncolumn{ heading(\"Three\", { level = 2, newpage = true }) }");
    let n = d.ed.doc.nodes();
    let words: Vec<(String, String)> = n.iter().filter_map(|n| if let lilavati_core::model::Kind::Text(t) = &n.kind { Some((t.text.to_string(), n.href.split(':').next().unwrap().to_string())) } else { None }).filter(|w| !w.1.is_empty()).collect();
    let want = [("One", "#1"), ("1", "#1"), ("Two", "#2"), ("2", "#2"), ("Three", "#3"), ("3", "#3")];
    assert_eq!(words, want.map(|(a, b)| (a.to_string(), b.to_string())));
}

#[test]
fn map_and_grouped() {
    let d = laid("local r = { { a = \"x\", n = 1 }, { a = \"y\", n = 2 }, { a = \"x\", n = 3 } }\ntext(table.concat(map(r, \"n\"), \"-\"))\nfor _, g in ipairs(grouped(r, \"a\")) do text(g.name .. sum(map(g.items, function(i) return i.n * 2 end))) end");
    let t: Vec<String> = d.ed.doc.nodes().iter().filter_map(|n| if let lilavati_core::model::Kind::Text(t) = &n.kind { Some(t.text.to_string()) } else { None }).collect();
    assert_eq!(t, ["1-2-3", "x8", "y4"]);
}

// spec: document.tables
#[test]
fn long_columns_get_the_room() {
    // A long text beside short ones must not end up in a narrow column.
    let d = laid("data(\"t\", { { a = \"two words\", b = (\"many words here \"):rep(12), c = \"in half a year\" }, { a = \"three small words\", b = (\"many words here \"):rep(10), c = \"this month\" } })\nrow{ table{ \"t\", cols = { \"a\", \"b\", \"c\" }, groups = { \"\", { \"A long name above two of them that needs lines\", 2 } } }, box{ h = 9 }, widths = { 1, 1 } }");
    let n = d.ed.doc.nodes();
    let x = |w: &str| n[0].art.iter().filter_map(|m| if let lilavati_core::art::Prim::Text { s, x, .. } = &m.prim { s.starts_with(w).then_some(*x) } else { None }).next().unwrap();
    assert!(x("c") - x("b") > (x("b") - x("a")) * 1.8);
    assert!(n[0].h < 260.0, "{}", n[0].h);
    assert!(n[0].art.iter().all(|m| !matches!(&m.prim, lilavati_core::art::Prim::Text { s, .. } if s.contains('…'))));
}

#[test]
fn sorting_by_a_heading() {
    use lilavati_core::art::Prim;
    let mut d = laid("data(\"t\", { { a = \"Šarūnas\", n = 2, b = \"\" }, { a = \"Ąžuolas\", n = 30, b = \"\" }, { a = \"Zita\", n = 10, b = \"\" } })\ntable{ \"t\", cols = { \"a\", \"n\", \"b\" }, cell = [[ if col == \"b\" then return { trend = \"3 1 2\" } end ]] }");
    let names = |d: &lilavati_script::Desk| -> Vec<String> { d.ed.doc.nodes()[0].art.iter().filter_map(|m| if let Prim::Text { s, x, .. } = &m.prim { (*x < 60.0 && **s != *"a").then(|| s.to_string()) } else { None }).collect() };
    let tap = |d: &mut lilavati_script::Desk, col: &str| {
        let t = d.ed.doc.nodes()[0].art.iter().find(|m| matches!(&m.prim, Prim::Text { s, .. } if **s == *col)).unwrap().tip.clone().unwrap();
        let (c, v) = t.pick.clone().unwrap();
        let on = d.ed.doc.data.filter(&c) == Some(&v);
        let mut a = Json::obj().with("column", &*c);
        if !on {
            a = a.with("value", v.to_json());
        }
        d.ed.exec("filter", &a).unwrap();
    };
    assert_eq!(names(&d), ["Šarūnas", "Ąžuolas", "Zita"]);
    // Numbers from the greatest, then from the least.
    tap(&mut d, "n");
    assert_eq!(names(&d), ["Ąžuolas", "Zita", "Šarūnas"]);
    tap(&mut d, "n");
    assert_eq!(names(&d), ["Šarūnas", "Zita", "Ąžuolas"]);
    // Words from A, with letters of other languages in their place.
    tap(&mut d, "a");
    assert_eq!(names(&d), ["Ąžuolas", "Šarūnas", "Zita"]);
    // Not where cells or pages depend on the order.
    let d = laid("data(\"t\", { { a = \"x\" }, { a = \"x\" } })\ntable{ \"t\", merge = \"a\" }\ntable{ \"t\", sort = false }");
    assert!(d.ed.doc.nodes().iter().flat_map(|n| n.art.iter()).all(|m| m.tip.is_none()));
}

#[test]
fn time_on_an_axis() {
    use lilavati_core::art::Prim;
    let words = |src: &str| -> Vec<String> { laid(src).ed.doc.nodes()[0].art.iter().filter_map(|m| if let Prim::Text { s, .. } = &m.prim { Some(s.to_string()) } else { None }).collect() };
    let has = |w: &[String], s: &str| w.iter().position(|w| w == s);
    // Out of order, and without March.
    let data = "data(\"t\", { { m = \"2026-04\", n = 3 }, { m = \"2026-01\", n = 1 }, { m = \"2026-02\", n = 2 } })\n";
    let w = words(&format!("{data}chart{{ \"t\", x = \"m\", y = \"n\" }}"));
    assert!(has(&w, "Jan") < has(&w, "Feb") && has(&w, "Feb") < has(&w, "Mar") && has(&w, "Mar") < has(&w, "Apr") && has(&w, "Jan").is_some(), "{w:?}");
    // A line doesn't fall to 0 where nothing is known.
    let w = words(&format!("{data}chart{{ \"t\", x = \"m\", y = \"n\", type = \"line\" }}"));
    assert!(has(&w, "Mar").is_none() && has(&w, "Apr").is_some());
    // The year is told when there are several, and what isn't time stays as it is.
    let w = words("data(\"t\", { { m = \"2025-12\", n = 3 }, { m = \"2026-01\", n = 1 } })\nchart{ \"t\", x = \"m\", y = \"n\" }");
    assert!(has(&w, "Dec 25").is_some() && has(&w, "Jan 26").is_some(), "{w:?}");
    let w = words("data(\"t\", { { m = \"2026-13\", n = 3 }, { m = \"2026-01\", n = 1 } })\nchart{ \"t\", x = \"m\", y = \"n\" }");
    assert!(has(&w, "2026-13").is_some() && has(&w, "2026-01").is_some());
    let w = words("page{ lang = \"lt\" }\ndata(\"t\", { { m = \"2026-03-08\", n = 3 }, { m = \"2026-03-02\", n = 1 } })\nchart{ \"t\", x = \"m\", y = \"n\", type = \"line\" }");
    assert!(!w.iter().any(|w| w.contains("2026")), "{w:?}");
}

/// Options in the reader's language: what was chosen before may be gone.
// spec: script.inputs
#[test]
fn a_choice_that_is_gone() {
    let src = "page{ langs = { \"en\", \"lt\" } }\nwords{ en = { all = \"All\" }, lt = { all = \"Visi\" } }\nlanguage{ w = 100 }\ninput{ name = \"team\", options = { tr(\"all\"), \"Sales\" } }\ntext(\"[\" .. tostring(input.team) .. \"]\")";
    let mut d = lilavati_script::Desk::default();
    d.open(src).unwrap();
    let said = |d: &lilavati_script::Desk| d.ed.doc.nodes().iter().find_map(|n| if let lilavati_core::model::Kind::Text(t) = &n.kind { Some(t.text.to_string()) } else { None }).unwrap();
    let set = |d: &mut lilavati_script::Desk, n: &str, v: &str| {
        d.ed.exec("input", &Json::obj().with("name", n).with("value", v)).unwrap();
        d.follow();
    };
    assert_eq!(said(&d), "[All]");
    set(&mut d, "language", "lt");
    assert_eq!(said(&d), "[Visi]");
    set(&mut d, "team", "Sales");
    set(&mut d, "language", "en");
    assert_eq!(said(&d), "[Sales]");
}

/// The reference is true: every example works and has nothing to complain
/// about, and every word that scripts know is explained.
// spec: script.words
#[test]
fn the_guide_is_true() {
    use lilavati_script::guide::{entries, help, staged};
    let all = entries();
    let mut n = 0;
    for e in &all {
        for x in e.examples().filter(|_| e.id != "samples") {
            let mut d = lilavati_script::Desk::default();
            d.open(&staged(x, 460.0)).unwrap_or_else(|m| panic!("{}: {m}\n{x}", e.id));
            assert!(!d.ed.doc.nodes().is_empty(), "{} shows nothing", e.id);
            let bad: Vec<String> = d.ed.check().iter().map(|p| format!("{}: {} {}", p.layout, p.what, p.text)).collect();
            assert!(bad.is_empty(), "{}: {bad:?}\n{x}", e.id);
            n += 1;
        }
    }
    assert!(n > 35);
    let prelude = include_str!("../src/prelude.lua");
    let list = prelude.split("for _, w in ipairs{").last().unwrap().split('}').next().unwrap();
    for w in list.split('"').skip(1).step_by(2).filter(|w| !["string", "math", "lang", "paper", "control"].contains(w)) {
        assert!(all.iter().any(|e| e.id == w), "{w} isn't explained");
    }
    assert!(help("").unwrap().len() < 20_000);
    assert!(help("table, chart").unwrap().contains("hbar"));
    assert!(help("nonsense-word").unwrap_err().contains("Topics"));
}

/// A filter may leave no rows. Then things say so, and the rest goes on.
// spec: script.empty
#[test]
fn nothing_left_after_filtering() {
    let d = laid("data(\"t\", {})\nchart{ \"t\", x = \"a\", y = \"b\", title = \"T\" }\nchart{ \"t\", x = \"a\", y = \"b\", type = \"scatter\" }\ntable{ \"t\", cols = { \"a\" }, merge = \"a\", total = true }\nspread{ \"t\", x = \"a\" }\nheatmap{ \"t\", x = \"a\", y = \"b\", value = \"c\" }\ntreemap{ \"t\", name = \"a\", value = \"b\" }\ngrid{ \"t\", x = \"a\", y = \"b\" }\nlocal f = facts(\"t\", { by = \"a\", value = \"b\" })\ntext(\"[\" .. f.best.name .. f.total .. \"]\")\ntext(\"end\")");
    assert_eq!(d.ed.doc.nodes().len(), 9);
}

/// People put elements into a slot. That is kept in one line, whatever they write.
// spec: script.slots
#[test]
fn elements_of_others() {
    let src = "component(\"Quote\", { text = \"…\", big = false }, function(p) return text(p.text) end, { about = \"Words\", sample = { text = \"Hi\" } })\nslot(\"notes\", { start = { { \"Quote\", text = \"first\" } }, most = 3 })\n";
    let mut d = Desk::default();
    assert!(d.write(src), "{}", said(d.mistake.as_ref().unwrap()));
    let slot = |d: &Desk| d.ed.doc.data.settings.iter().find(|s| &*s.name == "notes").unwrap().to_json();
    assert_eq!(slot(&d).get("items").unwrap().to_string(), r#"[{"text":"first","1":"Quote"}]"#);
    let odd = "It's \"quoted\"\nand }, { \\ 'odd' ]] -- end";
    let items = Json::Arr(vec![Json::obj().with("1", "Quote").with("text", odd).with("big", true), Json::obj().with("1", "Quote"), Json::obj().with("1", "Gone")]);
    d.customize("notes", &items).unwrap();
    d.customize("saved", &Json::Arr(vec![Json::obj().with("title", "Best").with("item", Json::obj().with("1", "Quote").with("text", odd))])).unwrap();
    d.customize("notes", &items).unwrap();
    assert!(d.text().starts_with("customized{ ") && d.text().ends_with(src));
    assert_eq!(slot(&d).get("items").unwrap().arr().unwrap().len(), 2, "what the document doesn't know is left out");
    let shown = words(&d.ed, d.ed.doc.nodes()[0].id);
    assert!(shown.contains("It's") && shown.contains("odd"), "{shown}");
    assert_eq!(d.placed.get("placed").and_then(Json::arr).unwrap().len(), 2);
    assert_eq!(d.placed.get("saved").and_then(Json::arr).unwrap().len(), 1);
    // Nothing that they write can become part of the script.
    d.customize("notes", &Json::Arr(vec![Json::obj().with("1", "Quote").with("text = 1 } os", "x")])).unwrap_err();
    assert_eq!(slot(&d).get("items").unwrap().arr().unwrap().len(), 2);
    assert!(d.sketch("Quote", &Json::Null).unwrap().starts_with(b"\x89PNG"));
    d.customize("notes", &Json::Arr(vec![])).unwrap();
    assert!(d.ed.doc.nodes().is_empty());
}

#[test]
fn charts_of_a_library_are_asked_for_and_drawn() {
    let mut d = lilavati_script::Desk::default();
    d.open("page{ w = 400, h = 400, margin = 0 }\necharts({ series = { { type = \"pie\", data = {}, label = { formatter = \"{{b}} </script>\" } } } }, { h = 200, pick = \"city\", alt = \"Shares\" })\n").unwrap();
    let all = d.ed.charts();
    let [Json::Str(spec), Json::Num(w), Json::Num(h)] = all.arr().unwrap()[0].arr().unwrap() else { panic!("{}", all.to_string()) };
    assert_eq!((*w, *h), (400.0, 200.0));
    assert!(spec.contains("\"data\":[]") && !spec.contains("</") && !spec.contains("{{"), "{spec}");
    assert_eq!(Json::parse(spec).unwrap().get("option").unwrap().get("series").unwrap().arr().unwrap()[0].get("label").unwrap().get("formatter").unwrap().str(), Some("{{b}} </script>"));
    let svg = "<svg width=\"400\" height=\"200\" viewBox=\"0 0 400 200\"><text x=\"10\" y=\"20\">Drawn</text></svg>";
    d.ed.drawn(&Json::Arr(vec![Json::Arr(vec![spec.clone().into(), (*w).into(), (*h).into(), svg.into(), Json::Null])]));
    assert_eq!(d.ed.charts().arr().unwrap().len(), 0, "it is asked for once");
    let words = |d: &lilavati_script::Desk| d.ed.doc.nodes()[0].art.iter().filter_map(|m| if let lilavati_core::art::Prim::Text { s, .. } = &m.prim { Some(s.to_string()) } else { None }).collect::<Vec<_>>();
    assert_eq!(words(&d), ["Drawn"]);
    // The script runs again, and the drawing is still known.
    d.choose("input", &Json::obj().with("name", "city").with("value", "A")).unwrap();
    assert_eq!(words(&d), ["Drawn"]);
    let e = lilavati_script::Desk::default().open("echarts({ series = { { type = \"bar\", label = { formatter = function() end } } } })").unwrap_err();
    assert!(e.contains("no functions"), "{e}");
}
