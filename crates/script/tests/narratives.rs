//! Texts chosen by data, as reports use them.
use lilavati_core::json::Json;
use lilavati_script::Desk;

const ONLY_LT: &str = r#"page{ size = "A4" }
sample{ language = "en", name = "Rasa", gender = "f", score = 9 }
texts("t", [==[
part,score,gender,en,lt,de
line,high,,{name} is glad.,{name} yra patenkintas.,{name} ist froh.
line,high,f,,{name} yra patenkinta.,
line,low,,{name} is not glad.,,
line,,,In between.,Per vidurį.,
]==], { bands = { score = { low = "1-3", high = "8-10" } } })
text(say("t", { part = "line", score = payload.score, gender = payload.gender, name = payload.name }))
for _, s in ipairs(says("t", { part = "tip", score = payload.score })) do text(s) end
"#;
fn shown(d: &mut Desk) -> String { d.ed.html() }
fn send(d: &mut Desk, lang: &str, score: i32) -> String {
    d.send(Json::parse(&format!(r#"{{"language":"{lang}","name":"Rasa","gender":"f","score":{score}}}"#)).unwrap()).unwrap();
    shown(d)
}

/// A row for women that only Lithuanian needs is no business of the others.
// spec: texts.languages
#[test]
fn a_language_may_have_texts_of_its_own() {
    let mut d = Desk::default();
    d.open(ONLY_LT).unwrap();
    assert!(shown(&mut d).contains("Rasa is glad."));
    assert!(send(&mut d, "lt", 9).contains("Rasa yra patenkinta."));
    assert!(send(&mut d, "de", 9).contains("Rasa ist froh."));
    assert!(d.ed.check().iter().all(|p| p.what != "not translated"), "nothing is missing there, and a list may be empty");
    // A text that is missing is told of, and a general one stands in for it.
    assert!(send(&mut d, "lt", 2).contains("Per vidurį."));
    assert!(d.ed.check().iter().any(|p| p.what == "not translated" && p.text.starts_with("lt: line/low")));
    let r = d.narrate(&Json::parse(r#"{"name":"t"}"#).unwrap()).unwrap();
    let missing: Vec<usize> = r.get("languages").unwrap().arr().unwrap().iter().map(|l| l.get("missing").unwrap().arr().unwrap().len()).collect();
    assert_eq!(missing, [0, 1, 2]);
}
#[test]
fn bands_have_names() {
    let mut d = Desk::default();
    d.open(ONLY_LT).unwrap();
    assert!(send(&mut d, "en", 3).contains("is not glad") && send(&mut d, "en", 4).contains("In between"));
    assert!(d.open(&ONLY_LT.replace("score = { low", "mood = { low")).unwrap_err().contains("bands are for a column mood"));
}
/// Every text comes up with few people, and one that can't is named.
// spec: texts.people
#[test]
fn a_few_people_show_every_text() {
    let mut d = Desk::default();
    let mut s = String::from("page{ size = \"A4\", langs = { \"en\", \"lt\" } }\nsample{ scores = {");
    for i in 0..18 { s += &format!("s{i} = 5, "); }
    s += "} }\ntexts(\"t\", [==[\nscale,score,en,lt\n";
    for i in 0..18 { for b in ["1-3", "4-7", "8-10"] { s += &format!("s{i},{b},Text {i} {b},Tekstas {i} {b}\n"); } }
    s += "s99,1-10,Nobody,Niekas\n]==])\nfor k, v in pairs(payload.scores) do text(say(\"t\", { scale = k, score = v })) end\n";
    d.open(&s).unwrap();
    let t = d.tryout(&Json::parse(r#"{"count":1000}"#).unwrap()).unwrap();
    let r = t.report();
    let n = |k: &str| r.get(k).and_then(Json::num).unwrap();
    assert_eq!((n("people"), n("runs"), n("left"), n("texts"), n("said")), (3.0, 6.0, 0.0, 55.0, 54.0));
    assert!(r.get("never").unwrap().to_string().contains("s99/1-10#1"));
    let t = d.tryout(&Json::parse(r#"{"count":1,"pairs":true}"#).unwrap()).unwrap();
    assert!(t.runs() < 60 && t.left() == t.runs() - 1);
    // The document itself stays as it was.
    assert_eq!(d.sent().get("scores").unwrap().get("s3").unwrap().num(), Some(5.0));
}
/// All texts of the large example are of use.
#[test]
fn the_example_says_all_of_its_texts() {
    let mut d = Desk::default();
    d.open(include_str!("../../../web/examples/drivers.lua")).unwrap();
    let r = d.tryout(&Json::parse(r#"{"count":1000}"#).unwrap()).unwrap().report();
    assert_eq!(r.get("said"), r.get("texts"));
    assert_eq!(r.get("found").unwrap().arr().unwrap().len(), 0, "{:?}", r.get("found"));
}
/// Texts for hundreds of things don't fit into one report. They are shared out.
#[test]
fn hundreds_of_things_are_shared_out() {
    let mut s = String::from("page{ size = \"A4\" }\nsample{ list = { { id = \"T0\", score = 5 }, { id = \"T1\", score = 5 } } }\ntexts(\"t\", [==[\nid,score,en\n");
    for i in 0..130 { for b in ["1-3", "4-7", "8-10"] { s += &format!("T{i},{b},Text {i} for {b}.\n"); } }
    s += "]==])\nfor _, x in ipairs(payload.list) do text(say(\"t\", { id = x.id, score = x.score })) end\n";
    let mut d = Desk::default();
    d.open(&s).unwrap();
    let r = d.tryout(&Json::parse(r#"{"count":1000}"#).unwrap()).unwrap().report();
    let n = |k: &str| r.get(k).and_then(Json::num).unwrap();
    assert_eq!((n("texts"), n("said"), n("people")), (390.0, 390.0, 12.0));
}
/// Texts move into a document that several reports use.
#[test]
fn texts_get_a_document_of_their_own() {
    let mut d = Desk::default();
    d.open(ONLY_LT).unwrap();
    let before = shown(&mut d);
    let (lib, script) = d.lend("t", "Our \"texts\"").unwrap();
    assert!(script.contains("name = \"Rasa\"") && !script.contains("yra patenkinta") && script.lines().any(|l| l == r#"use("Our \"texts\"")"#), "{script}");
    assert!(lib.contains("high = \"8-10\" } } })") && lib.starts_with("--"));
    let mut own = Desk::default();
    own.open(&lib).unwrap();
    assert!(own.mistake.is_none());
    d.share("Our \"texts\"", Ok(lib.as_str().into()));
    d.narrate(&Json::parse(r#"{"do":"lend","name":"t","to":"Our \"texts\"","put":true}"#).unwrap()).unwrap();
    assert_eq!(shown(&mut d), before);
    assert!(d.lend("t", "again").unwrap_err().contains("already"));
    // Words that stand in brackets alone.
    let mut w = Desk::default();
    w.open("page{ size = \"A4\" }\nwords[==[\nkey,en\na,One\n]==]\ntext(tr(\"a\"))\n").unwrap();
    let (lib, script) = w.lend("words", "W").unwrap();
    assert!(lib.ends_with("a,One\n]==]\n") && script == "page{ size = \"A4\" }\nuse(\"W\")\ntext(tr(\"a\"))\n", "{script}");
}
/// The example says in which language it wants to be read, wherever it stands.
// spec: script.languages
#[test]
fn the_language_of_the_example() {
    let mut d = Desk::default();
    d.open("page{ size = \"A4\", langs = { \"en\", \"de\" } }\nsample{ language = \"de\" }\nwords[==[\nkey,en,de\na,One,Eins\n]==]\ntext(tr(\"a\"))\n").unwrap();
    assert!(shown(&mut d).contains("Eins"));
    d.send(Json::parse(r#"{"language":"en"}"#).unwrap()).unwrap();
    assert!(shown(&mut d).contains("One"));
}
