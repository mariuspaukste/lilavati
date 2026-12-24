//! cargo run --release -p lilavati-core --example bench
use lilavati_core::editor::Editor;
use lilavati_core::json::Json;
use lilavati_core::render::List;
use std::time::Instant;

fn time(name: &str, n: u32, mut f: impl FnMut(u32)) {
    let t = Instant::now();
    for i in 0..n {
        f(i);
    }
    println!("{name:<44}{:>10.1} µs", t.elapsed().as_secs_f64() * 1e6 / n as f64);
}

fn main() {
    let mut e = Editor::default();
    e.resize_view(1600.0, 1200.0, 1.0);
    let mut l = List::default();
    println!("10,000 elements, a third of them text");
    time("add one", 10_000, |i| {
        let kind = ["rect", "ellipse", "text"][i as usize % 3];
        let mut a = Json::obj().with("kind", kind).with("x", (i % 100) * 16).with("y", (i / 100) * 12).with("w", 14u32).with("h", 10u32);
        if kind == "text" {
            a = a.with("text", "some words to wrap").with("size", 4u32);
        }
        e.exec("add", &a).unwrap();
    });
    time("repaint everything in view", 100, |i| {
        e.pan(if i % 2 == 0 { 1.0 } else { -1.0 }, 0.0);
        e.paint(&mut l);
    });
    e.pointer_down([807.0, 605.0], 0);
    time("drag one element, one frame", 2000, |i| {
        e.pointer_move([820.0 + (i % 200) as f32, 640.0], 0);
        e.paint(&mut l);
        e.paint_overlay(&mut l);
    });
    e.pointer_up([820.0, 640.0], 0);
    e.exec("select", &Json::obj().with("ids", e.doc.nodes().iter().map(|n| Json::from(n.id)).collect::<Vec<_>>())).unwrap();
    e.pointer_down([7.0, 5.0], 0);
    time("drag all 10,000 at once, one frame", 30, |i| {
        e.pointer_move([30.0 + i as f32, 40.0], 0);
        e.paint(&mut l);
    });
    e.pointer_up([30.0, 40.0], 0);
    time("undo and redo that", 20, |_| {
        e.undo();
        e.redo();
    });
    let csv: String = std::iter::once("month,region,amount\n".to_string()).chain((0..100_000).map(|i| format!("M{},R{},{}\n", i % 12, i % 5, i % 977))).collect();
    let mut e = Editor::default();
    time("load 100,000 rows of CSV", 5, |_| drop(e.exec("data", &Json::obj().with("name", "sales").with("csv", &*csv)).unwrap()));
    e.exec("add", &Json::parse(r#"{"kind":"chart","xcol":"month","ycols":["amount"]}"#).unwrap()).unwrap();
    time("filter them and redraw a chart", 20, |i| drop(e.exec("filter", &Json::obj().with("column", "region").with("value", format!("R{}", i % 5))).unwrap()));
    let (text, packed) = (e.save().to_string(), e.pack());
    println!("100,000 rows saved: {:.0} kB of CSV, {:.0} kB as text, {:.0} kB packed", csv.len() as f64 / 1e3, text.len() as f64 / 1e3, packed.len() as f64 / 1e3);
    time("open the packed file", 10, |_| Editor::default().unpack(&packed).unwrap());
    e.exec("add", &Json::parse(r#"{"kind":"table","w":700,"h":1000}"#).unwrap()).unwrap();
    let t = Instant::now();
    let p = e.pdf();
    println!("PDF of a 20,000-row table: {} pages, {:.1} MB, {:.0} ms", p.pages, p.bytes.len() as f64 / 1e6, t.elapsed().as_secs_f64() * 1e3);
    for flow in ["pages", "taller"] {
        e.exec("page", &Json::obj().with("flow", flow)).unwrap();
        time(&format!("view it laid out: {flow}"), 3, |_| {
            e.set_viewing(false);
            e.set_viewing(true);
        });
        e.set_viewing(false);
    }
}
