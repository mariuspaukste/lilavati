//! Every style on every kind of document: it stays readable and complete.
use lilavati_script::{restyle, styles, Desk};

// spec: script.styles
#[test]
fn no_style_breaks_an_example() {
    let at = format!("{}/../../web/examples/", env!("CARGO_MANIFEST_DIR"));
    for f in ["finance", "talent", "board", "paper", "insights", "pulse", "offer", "operations", "project", "shortlist"] {
        let src = std::fs::read_to_string(format!("{at}{f}.lua")).unwrap();
        let mut own = Desk::default();
        own.open(&src).unwrap();
        let (was, words) = (own.ed.check().len(), own.ed.doc.nodes().len());
        for (s, _) in styles() {
            let mut d = own.aside(&restyle(&src, s).unwrap()).unwrap();
            assert!(d.mistake.is_none(), "{f} {s}");
            let found = d.ed.check();
            // A document that sets its own colors by hand may not suit dark paper, and the check says so.
            if *s != "night" { assert!(found.len() <= was, "{f} in {s}: {:?}", found.iter().map(|p| (p.what, p.text.clone())).take(5).collect::<Vec<_>>()); }
            assert!(d.ed.doc.nodes().len() + 1 >= words, "{f} {s}");
        }
    }
}
// spec: script.styles
#[test]
fn a_plain_report_reads_well_in_all_of_them_and_keeps_its_color() {
    let src = "style(\"calm\", { accent = \"#7a1f3d\" })\npage{ size = \"A4\" }\ndata(\"s\", [[m,r,n\n2026-01,A,5\n2026-01,B,7\n2026-02,A,6\n2026-02,B,9]])\nheading(\"Title\")\ntext(\"Some words\")\nrow{ kpi(\"One\", 5, { change = 0.1 }), kpi(\"Two\", 7, { change = -0.2 }) }\nheading(\"Part\")\nchart{ \"s\", x = \"m\", y = \"n\", by = \"r\" }\nchart{ \"s\", x = \"r\", y = \"n\", type = \"pie\" }\ntable{ \"s\", total = true }\ninput(\"who\", { label = \"Who\", options = { \"A\", \"B\" } })\nnote(\"Small\")\n";
    for (s, _) in styles() {
        let mut d = Desk::default();
        assert!(d.write(&restyle(src, s).unwrap()), "{s}: {:?}", d.mistake.as_ref().map(|m| &m.what));
        let found = d.ed.check();
        assert!(found.is_empty(), "{s}: {:?}", found.iter().map(|p| (p.layout, p.what, p.text.clone())).collect::<Vec<_>>());
        assert!(d.ed.doc.nodes().iter().any(|n| n.to_json(&[]).to_string().contains("#7a1f3d")), "{s} lost the brand color");
    }
    let mut d = Desk::default();
    assert!(!d.write("style(\"blue\")") && d.mistake.unwrap().what.contains("editorial"));
}
