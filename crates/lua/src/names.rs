//! What an editor asks about a script: which names there are, where each is used
//! and until where it is known, what a mistake needs, and how lines should stand.
use crate::parse::{read, Fill};

/// A change that would mend a mistake: `put` instead of what stands from `at` to `to`.
#[derive(Clone, Debug, PartialEq)]
pub struct Fix { pub at: u32, pub to: u32, pub put: String }

/// A name that the script gives to something. All places are bytes from the beginning.
#[derive(Debug)]
pub struct Name {
    pub name: String,
    /// local, value (of a function), loop, function or self.
    pub kind: &'static str,
    pub at: u32,
    /// It is known from here to there.
    pub after: u32,
    pub to: u32,
    pub uses: Vec<u32>,
    pub writes: Vec<u32>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Use { Read, Call, Write, Function }
#[derive(Debug)]
pub struct Global { pub name: String, pub at: u32, pub line: u32, pub how: Use }

#[derive(Default, Debug)]
pub struct Names {
    pub all: Vec<Name>,
    pub globals: Vec<Global>,
    /// payload.customer.name, each word with its place.
    pub paths: Vec<Vec<(String, u32)>>,
    /// Function, option and place, for tables that a function gets.
    pub options: Vec<(String, String, u32)>,
    /// Words and brackets that belong together, from and to.
    pub pairs: Vec<[(u32, u32); 2]>,
    /// Where each statement begins and ends.
    pub statements: Vec<(u32, u32)>,
    pub(crate) kind: &'static str,
    pub(crate) here: u32,
}

/// All that can be told about a script without running it. What stands before a
/// mistake is known in any case.
pub fn look(src: &str, fill: Option<Fill>) -> (Names, Option<(String, Option<Fix>)>) {
    let (r, names, fix) = read(src, fill, true);
    (names.unwrap_or_default(), r.err().map(|e| (e, fix)))
}

/// The same script with its lines as far in as what they stand in. Texts and
/// tables between [[ ]] stay as they are, and so does the meaning of all else.
pub fn tidy(src: &str) -> Result<String, String> {
    crate::parse::tidy(src)
}
