//! Where a line of text may end: the Unicode Line Breaking Algorithm (UAX #14)
//! in full, checked against Unicode's own test file, and on top of it a few
//! habits of typographers that depend on the language.
mod classes;
use classes::RANGES;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
#[rustfmt::skip]
enum C { AL, BA, HH, BB, BK, B2, CB, CL, CP, CR, EB, EM, EX, GL, HL, HY, H2, H3, ID, IN, IS, JL, JV, JT, LF, NL, NS, NU, OP, PO, PR, QU, RI, SP, SY, VF, VI, WJ, ZW, ZWJ, CM, AK, AP, AS }
use C::*;
#[rustfmt::skip]
const ALL: [C; 44] = [AL, BA, HH, BB, BK, B2, CB, CL, CP, CR, EB, EM, EX, GL, HL, HY, H2, H3, ID, IN, IS, JL, JV, JT, LF, NL, NS, NU, OP, PO, PR, QU, RI, SP, SY, VF, VI, WJ, ZW, ZWJ, CM, AK, AP, AS];

/// A sign as the rules see it.
#[derive(Clone, Copy)]
struct Sign {
    c: C,
    /// Wide, as in East Asia.
    east: bool,
    /// An opening quote, or room kept for a picture.
    first: bool,
    /// A closing quote.
    last: bool,
    /// The dotted circle stands for any letter of some scripts.
    dotted: bool,
}
fn sign(c: char) -> Sign {
    let i = RANGES.partition_point(|r| r.0 <= c as u32) - 1;
    let v = RANGES[i].1;
    Sign { c: ALL[(v & 63) as usize], east: v & 64 != 0, first: v & 128 != 0, last: v & 256 != 0, dotted: c == '\u{25cc}' }
}

/// For each character whether a line may end before it. The first never has it.
pub fn opportunities(text: &[char]) -> Vec<bool> {
    let raw: Vec<Sign> = text.iter().map(|c| sign(*c)).collect();
    let n = raw.len();
    let mut out = vec![false; n];
    // LB9 and LB10: marks belong to what they stand on, or count as letters.
    // `base` holds what is left, and `of` where in it each character is.
    let mut base: Vec<Sign> = Vec::with_capacity(n);
    let mut head: Vec<bool> = Vec::with_capacity(n);
    let mut joined = Vec::with_capacity(n);
    for (i, s) in raw.iter().enumerate() {
        let on = i > 0 && matches!(s.c, CM | ZWJ) && !matches!(raw[i - 1].c, BK | CR | LF | NL | SP | ZW);
        head.push(!on);
        if on {
            joined.pop();
            joined.push(s.c == ZWJ);
        } else {
            base.push(if matches!(s.c, CM | ZWJ) { Sign { c: AL, east: false, ..*s } } else { *s });
            joined.push(s.c == ZWJ);
        }
    }
    let mut k = 0;
    // How the signs behind go together: a number, and pairs of flags.
    let mut flags = 0;
    // Where a number that is not over yet began, up to its closing bracket.
    let (mut number, mut closed) = (false, false);
    for i in 0..n {
        if !head[i] {
            continue;
        }
        if k > 0 {
            out[i] = rules(&base, k, joined[k - 1], flags, number, closed);
        }
        let c = base[k].c;
        flags = if c == RI { flags + 1 } else { 0 };
        (number, closed) = match c {
            NU => (true, false),
            SY | IS if number && !closed => (true, false),
            CL | CP if number && !closed => (true, true),
            _ => (false, false),
        };
        k += 1;
    }
    out
}

/// Whether a line may end between `s[k - 1]` and `s[k]`. The numbers are those of the annex.
fn rules(s: &[Sign], k: usize, joiner: bool, flags: usize, number: bool, closed: bool) -> bool {
    let (p, x) = (s[k - 1], s[k]);
    let (a, b) = (p.c, x.c);
    let at = |i: usize| s.get(i).map(|s| s.c);
    // The last one that isn't a space, and what is before it.
    let solid = |from: usize| (0..from).rev().find(|i| s[*i].c != SP);
    let hard = |c: C| matches!(c, BK | CR | LF | NL);
    // 4 to 6
    if a == CR && b == LF { return false; }
    if hard(a) { return true; }
    if hard(b) { return false; }
    // 7, 8, 8a
    if matches!(b, SP | ZW) { return false; }
    let before = solid(k);
    if before.is_some_and(|i| s[i].c == ZW) { return true; }
    if joiner { return false; }
    // 11 to 13
    if a == WJ || b == WJ || a == GL { return false; }
    if b == GL && !matches!(a, SP | HY | HH) { return false; }
    if matches!(b, CL | CP | EX | SY) { return false; }
    // 14
    if before.is_some_and(|i| s[i].c == OP) { return false; }
    // 15a: an opening quote holds what comes, also over spaces.
    if let Some(i) = before.filter(|i| s[*i].c == QU && s[*i].first) {
        if i == 0 || matches!(s[i - 1].c, BK | CR | LF | NL | OP | QU | GL | SP | ZW) { return false; }
    }
    // 15b
    if b == QU && x.last && at(k + 1).is_none_or(|c| matches!(c, SP | GL | WJ | CL | QU | CP | EX | IS | SY | BK | CR | LF | NL | ZW)) { return false; }
    // 15c, 15d
    if a == SP && b == IS && at(k + 1) == Some(NU) { return true; }
    if b == IS { return false; }
    // 16, 17
    if b == NS && before.is_some_and(|i| matches!(s[i].c, CL | CP)) { return false; }
    if b == B2 && before.is_some_and(|i| s[i].c == B2) { return false; }
    // 18
    if a == SP { return true; }
    // 19, 19a
    if b == QU && !x.first || a == QU && !p.last { return false; }
    if b == QU && (!p.east || s.get(k + 1).is_none_or(|n| !n.east)) { return false; }
    if a == QU && (!x.east || k < 2 || !s[k - 2].east) { return false; }
    // 20, 20a
    if a == CB || b == CB { return true; }
    if matches!(a, HY | HH) && matches!(b, AL | HL) && (k < 2 || matches!(s[k - 2].c, BK | CR | LF | NL | SP | ZW | CB | GL)) { return false; }
    // 21 to 22
    if matches!(b, BA | HH | HY | NS) || a == BB { return false; }
    if matches!(a, HY | HH) && k >= 2 && s[k - 2].c == HL && b != HL { return false; }
    if a == SY && b == HL || b == IN { return false; }
    // 23 to 24
    let letter = |c: C| matches!(c, AL | HL);
    if letter(a) && b == NU || a == NU && letter(b) { return false; }
    if a == PR && matches!(b, ID | EB | EM) || matches!(a, ID | EB | EM) && b == PO { return false; }
    if matches!(a, PR | PO) && letter(b) || letter(a) && matches!(b, PR | PO) { return false; }
    // 25: numbers with their signs
    if number && matches!(b, PO | PR) || number && !closed && b == NU { return false; }
    if matches!(a, PO | PR) && (b == NU || b == OP && (at(k + 1) == Some(NU) || at(k + 1) == Some(IS) && at(k + 2) == Some(NU))) { return false; }
    if matches!(a, HY | IS) && b == NU { return false; }
    // 26, 27
    if a == JL && matches!(b, JL | JV | H2 | H3) || matches!(a, JV | H2) && matches!(b, JV | JT) || matches!(a, JT | H3) && b == JT { return false; }
    if matches!(a, JL | JV | JT | H2 | H3) && b == PO || a == PR && matches!(b, JL | JV | JT | H2 | H3) { return false; }
    // 28, 28a
    if letter(a) && letter(b) { return false; }
    let stem = |s: Sign| s.dotted || matches!(s.c, AK | AS);
    if a == AP && stem(x) || stem(p) && matches!(b, VF | VI) { return false; }
    if a == VI && k >= 2 && stem(s[k - 2]) && (b == AK || x.dotted) { return false; }
    if stem(p) && stem(x) && at(k + 1) == Some(VF) { return false; }
    // 29, 30
    if a == IS && letter(b) { return false; }
    if (letter(a) || a == NU) && b == OP && !x.east || a == CP && !p.east && (letter(b) || b == NU) { return false; }
    // 30a, 30b
    if a == RI && b == RI { return flags % 2 == 0; }
    if b == EM && (a == EB || p.first && a != QU) { return false; }
    true
}

/// Whether nothing in it needs the rules: words of letters and numbers with a
/// space between them, and signs that stand right behind a word.
fn plain(text: &[char], single: bool) -> bool {
    let mut p = ' ';
    text.iter().enumerate().all(|(i, &c)| {
        let word = |c: char| c.is_ascii_alphanumeric() || (c as u32) < 0x250 && c.is_alphabetic();
        let ok = word(c) && !(single && p == ' ' && text.get(i + 1) == Some(&' ')) || c == ' ' || matches!(c, '.' | ',' | ';' | ':' | '!' | '?') && word(p);
        p = c;
        ok
    })
}
/// Languages in which a word of one letter doesn't end a line.
fn single(lang: &str) -> bool {
    matches!(lang.get(..2).unwrap_or(""), "pl" | "cs" | "sk" | "uk" | "ru" | "be" | "sl" | "hr")
}
/// The same as `opportunities`, and what careful typesetters add to it. None if
/// a line may end at each space and nowhere else.
/// With `strict`, only Unicode's rules count, as in browsers.
pub fn habits(text: &[char], lang: &str, strict: bool) -> Option<Vec<bool>> {
    let single = !strict && single(lang);
    if plain(text, single) {
        return None;
    }
    let mut out = opportunities(text);
    if strict {
        return Some(out);
    }
    let at = |i: usize| text.get(i).copied();
    for i in 1..text.len() {
        let (a, b) = (text[i - 1], text[i]);
        if a == ' ' {
            let w = i.checked_sub(2).map_or(' ', |i| text[i]);
            // A dash between words ends a line rather than beginning one.
            if matches!(b, '–' | '—') && matches!(at(i + 1), None | Some(' ')) && w != ' ' { out[i] = false; }
            // A number and its sign: 5 %, 20 €.
            if matches!(b, '%' | '‰' | '°' | '€' | '$' | '£') && w.is_ascii_digit() { out[i] = false; }
            if single && w.is_alphabetic() && i.checked_sub(3).is_none_or(|i| !text[i].is_alphanumeric()) { out[i] = false; }
        } else if matches!(a, '-' | '\u{2010}') && b.is_alphabetic() {
            // 2026-ųjų, e-mail, T-shirt: too little would be left on one side.
            let w = i.checked_sub(2).map_or(' ', |i| text[i]);
            if w.is_ascii_digit() || i.checked_sub(3).is_none_or(|i| !text[i].is_alphanumeric()) { out[i] = false; }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Unicode's own file, all of it: LineBreakTest.txt, about 19 000 lines.
    // spec: letters.breaks
    #[test]
    fn as_unicode_says() {
        let file = lilavati_test_file("LineBreakTest.txt");
        let (mut n, mut wrong) = (0, vec![]);
        for l in file.lines() {
            let l = l.split('#').next().unwrap().trim();
            if l.is_empty() { continue; }
            let (mut text, mut want) = (vec![], vec![]);
            for t in l.split_whitespace() {
                match t { "÷" => want.push(true), "×" => want.push(false), h => text.push(char::from_u32(u32::from_str_radix(h, 16).unwrap()).unwrap()) }
            }
            want.pop();
            n += 1;
            if opportunities(&text) != want { wrong.push(l.to_string()); }
        }
        assert!(n > 15_000, "{n}");
        assert!(wrong.is_empty(), "{} of {n} wrong, such as {:#?}", wrong.len(), &wrong[..wrong.len().min(12)]);
    }
    fn shown(s: &str, lang: &str) -> String {
        let t: Vec<char> = s.chars().collect();
        let Some(o) = habits(&t, lang, false) else { return s.replace(' ', " |") };
        t.iter().zip(o).map(|(c, b)| if b { format!("|{c}") } else { c.to_string() }).collect()
    }
    // spec: letters.habits
    #[test]
    fn habits_of_languages() {
        for (lang, s) in [
            ("en", "Only |words, |and |more."), ("en", "one – |two |and |5 % |of |it"), ("en", "a |well-|known |e-mail |and/|or |not"),
            ("lt", "Nuo |2026-ųjų |metų |(žr. |„Priedas“) |20 € |per |mėn."), ("lt", "o |ir |aš"), ("pl", "Mieszkam |w Warszawie |i z tobą"), ("cs", "k domu |a v lese"),
            ("fr", "Vraiment ? |Oui !"), ("de", "der |»Name« |und |3,5–|4,5 |Meter"), ("en", "see |https://|example.org/|a/|b?|c=d |now"), ("ja", "漢|字|と|か|な。"),
        ] {
            assert_eq!(shown(&s.replace('|', ""), lang), s, "{lang}");
        }
    }
    fn lilavati_test_file(name: &str) -> String {
        std::fs::read_to_string(format!("{}/tests/unicode/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }
}
