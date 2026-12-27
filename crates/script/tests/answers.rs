//! A document gets the answer to a query of its server, by the query's name.
use lilavati_script::{said, uses, Desk};

const DOC: &str = "data(\"teams\", { query = \"By team\" })\nfor _, t in ipairs(teams) do text(t.team .. \": \" .. t.mean) end\n";

// spec: script.answers
#[test]
fn an_answer_is_a_table() {
    assert_eq!(uses(DOC), ["query:By team"]);
    assert_eq!(uses("data{ name = 'a', query='X' }\nuse('Kit')\nlocal my_query = 'no' p.query = 'no'"), ["Kit", "query:X"]);
    let mut d = Desk::default();
    assert!(!d.write(DOC));
    assert!(said(d.mistake.as_ref().unwrap()).contains("isn't here yet"));
    d.share("query:By team", Ok("team,mean\nA,8\nB,3\n".into()));
    assert!(d.mistake.is_none(), "{:?}", d.mistake.as_ref().map(said));
    assert_eq!(d.ed.doc.data.tables[0].len, 2);
    assert_eq!(d.text(), DOC, "the answer isn't written into the document");
    d.share("query:By team", Err("this document has no answer".into()));
    assert!(said(d.mistake.as_ref().unwrap()).contains("has no answer"));
}
// spec: script.answers
#[test]
fn other_ways_to_make_one() {
    let mut d = Desk::default();
    assert!(d.write("data(\"a\", { csv = \"x\\n1\\n\" })\ndata(\"b\", { lua = \"return { { y = 2 } }\" })\ndata(\"c\", { { z = 1 }, { z = 2 } })\ntext(#a + #c)\n"), "{:?}", d.mistake.as_ref().map(said));
}
