//! Where words may be divided, by Franklin Liang's patterns, as in TeX. They
//! come from the hyph-utf8 collection (see patterns/README.md).
use std::collections::HashMap;
use std::sync::OnceLock;

struct Known {
    /// Letters of a pattern, and how much each place between them counts.
    patterns: HashMap<Vec<char>, Vec<u8>>,
    whole: HashMap<&'static str, &'static str>,
    longest: usize,
}
const EN: &str = include_str!("../patterns/hyph-en-us.pat.txt");
const LT: &str = include_str!("../patterns/hyph-lt.pat.txt");
/// Words that the patterns get wrong.
const EXCEPT: [&str; 14] = ["as-so-ciate", "as-so-ciates", "dec-li-na-tion", "oblig-a-tory", "phil-an-thropic", "present", "presents", "project", "projects", "reci-procity", "re-cog-ni-zance", "ref-or-ma-tion", "ret-ri-bu-tion", "ta-ble"];

fn read(src: &'static str, except: &[&'static str]) -> Known {
    let mut patterns = HashMap::new();
    for p in src.split_whitespace() {
        let (mut letters, mut weights) = (vec![], vec![0u8]);
        for c in p.chars() {
            match c.to_digit(10) {
                Some(d) => *weights.last_mut().unwrap() = d as u8,
                None => {
                    letters.push(c);
                    weights.push(0);
                }
            }
        }
        patterns.insert(letters, weights);
    }
    let longest = patterns.keys().map(Vec::len).max().unwrap_or(0);
    let whole = except.iter().map(|w| (*w, *w)).collect();
    Known { patterns, whole, longest }
}

/// The text with soft hyphens where its words may be divided.
pub fn soft(s: &str, lang: &str) -> String {
    static KNOWN: [OnceLock<Known>; 2] = [const { OnceLock::new() }; 2];
    let known = match lang.get(..2) {
        Some("en") => KNOWN[0].get_or_init(|| read(EN, &EXCEPT)),
        Some("lt") => KNOWN[1].get_or_init(|| read(LT, &[])),
        _ => return s.into(),
    };
    let mut out = String::with_capacity(s.len() + s.len() / 6);
    let mut word = String::new();
    for c in s.chars().chain(['\0']) {
        if c.is_alphabetic() {
            word.push(c);
            continue;
        }
        divide(&word, known, &mut out);
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

fn divide(word: &str, known: &Known, out: &mut String) {
    let n = word.chars().count();
    // Short words stay whole, and so do names in capitals.
    if n < 5 || word.chars().skip(1).any(char::is_uppercase) {
        return out.push_str(word);
    }
    let small = word.to_lowercase();
    if small.chars().count() != n {
        return out.push_str(word);
    }
    let mut weights = vec![0u8; n + 3];
    if let Some(w) = known.whole.iter().find(|w| w.0.replace('-', "") == small) {
        let mut at = 0;
        for c in w.1.chars() {
            if c == '-' { weights[at + 1] = 1 } else { at += 1 }
        }
    } else {
        let letters: Vec<char> = ['.'].into_iter().chain(small.chars()).chain(['.']).collect();
        for i in 0..letters.len() {
            for len in 1..=known.longest.min(letters.len() - i) {
                if let Some(p) = known.patterns.get(&letters[i..i + len]) {
                    for (k, w) in p.iter().enumerate() {
                        weights[i + k] = weights[i + k].max(*w);
                    }
                }
            }
        }
    }
    for (i, c) in word.chars().enumerate() {
        // Two letters at least before it, and three after it.
        if i >= 2 && n - i >= 3 && weights[i + 1] % 2 == 1 {
            out.push('\u{ad}');
        }
        out.push(c);
    }
}
