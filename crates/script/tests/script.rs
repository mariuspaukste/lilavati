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

#[test]
fn sample_has_no_errors() {
    let e = sample();
    for n in e.doc.nodes() {
        let w = words(&e, n.id);
        assert!(!w.contains("line ") && !w.contains("attempt") && !w.contains("No "), "{w}");
    }
}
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
#[test]
fn bad_files_change_nothing() {
    let mut e = sample();
    let before = save(&e);
    for bad in ["return 5", "return {}", "x = ", "return {nodes={{kind='nope'}}}", "while true do end", "return doc.list()", "local t={} t.nodes=t return t", "return {nodes={{kind='rect',link='javascript:alert(1)'}}}"] {
        assert!(load(&mut e, bad).is_err(), "{bad}");
        assert_eq!(before, save(&e), "{bad}");
    }
}
#[test]
fn live_text_filters_and_conditions() {
    let mut e = editor();
    ex(&mut e, "data", r#"{"name":"s","csv":"r,v\nN,10\nS,5\nN,1"}"#);
    let t = ex(&mut e, "add", r#"{"kind":"text","w":500,"text":"{{ sum(s.v) }} of {{ count(s.r) }} {{ s.nope }}"}"#).num().unwrap() as u32;
    let i = ex(&mut e, "add", r#"{"kind":"input","name":"pick","column":"r"}"#).num().unwrap() as u32;
    let c = ex(&mut e, "add", r#"{"kind":"rect","show":"input.pick == 'S'"}"#).num().unwrap() as u32;
    assert_eq!(words(&e, t), "16 of 3 false");
    assert!(!e.doc.node(c).unwrap().shown);
    ex(&mut e, "input", r#"{"name":"pick","value":"S"}"#);
    assert_eq!(words(&e, t), "5 of 1 false");
    assert!(e.doc.node(c).unwrap().shown);
    // Clicking a chart filters the same column, and the control follows.
    ex(&mut e, "filter", r#"{"column":"r","value":"N"}"#);
    assert_eq!(words(&e, i), "N");
    ex(&mut e, "filter", r#"{"column":"r"}"#);
    assert_eq!(words(&e, i), "All");
    ex(&mut e, "set", &format!(r#"{{"id":{t},"text":"{{{{ 1 + nil }}}} ok"}}"#));
    assert!(words(&e, t).contains("arithmetic"));
}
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
#[test]
fn widgets_are_isolated() {
    let mut e = editor();
    ex(&mut e, "add", r#"{"kind":"custom","code":"leak = 7 rect{w=w,h=h}"}"#);
    let b = ex(&mut e, "add", r#"{"kind":"custom","code":"text{text=tostring(leak)}"}"#).num().unwrap() as u32;
    assert_eq!(words(&e, b), "nil");
    let c = ex(&mut e, "add", r#"{"kind":"custom","code":"while true do end"}"#).num().unwrap() as u32;
    assert!(words(&e, c).contains("too long"));
}
#[test]
fn pdf_continues_long_tables() {
    let mut e = sample();
    let p = e.pdf();
    assert!(p.pages > 1 && p.missing.is_empty());
    assert!(p.bytes.starts_with(b"%PDF-1.7"));
}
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

#[test]
fn examples_have_no_errors() {
    for f in ["invoice", "finance", "operations", "website"] {
        let src = std::fs::read_to_string(format!("{}/../../web/examples/{f}.lua", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut e = editor();
        load(&mut e, &src).unwrap_or_else(|x| panic!("{f}: {x}"));
        for t in e.doc.data.tables.iter() {
            assert!(t.error.is_empty(), "{f}: {}: {}", t.name, t.error);
        }
        for n in e.doc.nodes() {
            let w = words(&e, n.id);
            assert!(!["line ", "attempt", "No table", "has no column"].iter().any(|b| w.contains(b)), "{f}: {w}");
        }
        let s = save(&e);
        let mut g = editor();
        load(&mut g, &s).unwrap();
        assert_eq!(s, save(&g), "{f}");
        // Phone layout and back again leaves the document as it was.
        e.resize_view(390.0, 700.0, 1.0);
        e.set_viewing(true);
        for n in e.doc.nodes() {
            assert!(n.x >= -0.5 && n.x + n.w <= 391.0, "{f}: {} sticks out: {} {}", words(&e, n.id), n.x, n.w);
        }
        e.set_viewing(false);
        assert_eq!(s, save(&e), "{f}");
    }
}
#[test]
fn rich_text_handles_any_letters() {
    let mut e = editor();
    for t in ["ąčę **žąsis** `ū` *ė*", "`", "**", "* a * b", "**a", "`š", "# Ž\n- ų\n\n### ", "a**b**c", "***x***"] {
        let a = Json::obj().with("kind", "text").with("md", true).with("text", t).with("w", 60u32);
        e.exec("add", &a).unwrap();
    }
    assert_eq!(words(&e, 1), "ąčę|žąsis|ū|ė");
}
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
