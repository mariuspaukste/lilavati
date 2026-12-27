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
// spec: script.languages
#[test]
fn a_share_is_written_as_the_language_does() {
    for (lang, is) in [("en", "38% 12.5% –"), ("de", "38\u{a0}% 12,5\u{a0}% –"), ("nl", "38% 12,5% –")] {
        let mut d = Desk::default();
        assert!(d.write(&format!("page{{ lang = \"{lang}\" }}\ntext(\"{{{{ percent(0.38) }}}} \" .. percent(0.125, 1) .. \" \" .. percent(nil))")), "{:?}", d.mistake.as_ref().map(|m| &m.what));
        let seen = d.ed.html();
        assert!(seen.contains(is), "{lang}: {}", &seen[seen.len().saturating_sub(900)..]);
    }
    let mut own = Desk::default();
    assert!(own.write("local function percent(v) return v .. \" pct\" end\ntext(percent(3))"));
}
// spec: script.styles
#[test]
fn a_brand_color_brings_its_own_shades_and_no_twin() {
    let of = |style: &str, accent: &str| {
        let mut d = Desk::default();
        assert!(d.write(&format!("style(\"{style}\", {{ accent = \"{accent}\" }})\ndata(\"s\", [[m,r,n\n1,A,5\n1,B,7\n1,C,6]])\nheading(\"T\")\nchart{{ \"s\", x = \"m\", y = \"n\", by = \"r\" }}")), "{:?}", d.mistake.as_ref().map(|m| &m.what));
        d.ed.doc.nodes().iter().map(|n| n.to_json(&[]).to_string()).collect::<String>()
    };
    let e = of("editorial", "#1f6f8b");
    assert!(e.contains("#1f6f8b") && e.contains("#b4472f") && !e.contains("#1f7fa8"), "the blue that looks the same is left out");
    assert!(!of("classic", "#1f8a5b").contains("#17375e"), "no navy heading beside a green brand");
}
