//! Words from right to left, as they come out of the engine.
use lilavati_core::bidi::{visual, END, RTL};
use lilavati_core::font::Face;

// spec: letters.order
#[test]
fn as_it_stands_on_paper() {
    let f = Face::default().font();
    assert_eq!(visual(&format!("{RTL}(אבג 90%).{END}"), f), ".(90% גבא)");
    assert_eq!(visual("Name שלום.", f), "Name םולש.");
    // Width doesn't depend on the marks around it.
    let face = Face::default();
    assert_eq!(face.width("אבג", 10.0), face.width(&format!("{RTL}אבג{END}"), 10.0));
}
/// In a Hebrew document a line that begins with a Latin name is Hebrew too.
// spec: letters.order
#[test]
fn the_language_decides() {
    use lilavati_core::bidi::from_right;
    assert!(from_right("he") && from_right("ar-EG") && !from_right("hu") && !from_right("en"));
}
