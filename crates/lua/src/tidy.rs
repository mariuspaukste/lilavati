//! Puts the lines of a script in order. Only spaces at their beginnings and ends
//! change, and a script that would come out as another one is left alone.
use crate::lex::{lex, lex_all, Tok, R, T};
use crate::parse::parse;

pub(crate) fn tidy(src: &str) -> R<String> {
    parse(src, None)?;
    let mut still = vec![];
    let t = lex_all(src, &mut still)?;
    let mut out = String::with_capacity(src.len());
    // What is open, with how far the line stands in that opened it.
    let mut open: Vec<(usize, u32)> = vec![];
    let (mut k, mut looped, mut had) = (0, false, false);
    for (i, l) in src.split('\n').enumerate() {
        let n = i as u32 + 1;
        if i > 0 { out.push('\n'); }
        let fixed = still.iter().any(|s| n >= s.0 && n <= s.1);
        let bare = l.trim_matches([' ', '\t', '\r']);
        let first = k;
        // Words of a long text count for the line they begin on, whatever it says of itself.
        let line_of = |t: &Tok| 1 + src[..t.2 as usize].bytes().filter(|b| *b == b'\n').count() as u32;
        while k < t.len() - 1 && (t[k].1 == n || t[k].1 < n || matches!(t[k].0, T::Str(_)) && line_of(&t[k]) == n) { k += 1; }
        let row = &t[first..k];
        let shuts = |s: &T| matches!(s, T::Sym("end" | "until" | "else" | "elseif" | ")" | "}" | "]"));
        // A line that begins with ends stands where the first of what they close began.
        let mut far = open.last().map_or(0, |o| o.0 + 2);
        let mut p = open.len();
        for (j, w) in row.iter().enumerate() { if !shuts(&w.0) || p == 0 || j > 0 && matches!(w.0, T::Sym("else" | "elseif")) { break; } p -= 1; far = open[p].0; }
        if fixed { out.push_str(l.trim_end_matches('\r')); far = l.len() - l.trim_start().len(); if p < open.len() { far = open[p].0; } }
        else if !bare.is_empty() {
            // A line that goes on with the one above stands one step further in.
            let goes = matches!(row.first().map(|w| &w.0), Some(T::Sym("and" | "or" | ".." | "+" | "*" | "/" | "==" | "~=" | "<" | ">" | "<=" | ">=" | "." | ":" | "=")));
            let after = had && first > 0 && matches!(t[first - 1].0, T::Sym("and" | "or" | ".." | "+" | "-" | "*" | "/" | "=" | "==" | "not"));
            let step = if (goes || after) && !row.is_empty() { 2 } else { 0 };
            for _ in 0..far + step { out.push(' '); }
            out.push_str(bare);
        }
        if !row.is_empty() { had = true; }
        for (j, w) in row.iter().enumerate() {
            match &w.0 {
                T::Sym("function" | "repeat" | "(" | "{" | "[") => open.push((far, 0)),
                T::Sym("if") => {
                    let q = first + j;
                    // One that gives a value has no end.
                    let value = q > 0 && matches!(t[q - 1].0, T::Sym("=" | "(" | "," | "{" | "return" | ".." | "and" | "or" | "+" | "-" | "*" | "/" | "[" | "not" | "then" | "else" | "==" | "~=" | "<" | ">" | "+=" | "..=" | "-=" | "*=")) && !(matches!(t[q - 1].0, T::Sym("then" | "else")) && !valued(&t, q - 1));
                    if !value { open.push((far, 0)); }
                }
                T::Sym("for" | "while") => { open.push((far, 0)); looped = true; }
                T::Sym("do") => if !std::mem::take(&mut looped) { open.push((far, 0)) },
                T::Sym("end" | "until" | ")" | "}" | "]") => { open.pop(); }
                _ => {}
            }
        }
    }
    // Only spaces at the beginning and end of lines may have changed.
    let same = |a: &[Tok], b: &[Tok]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.0 == y.0 || matches!((&x.0, &y.0), (T::Mix(..), T::Mix(..))));
    if same(&t, &lex(&out)?) { Ok(out) } else { Err("this script can't be put in order".into()) }
}
/// Whether the then or else at `i` belongs to an if that gives a value.
fn valued(t: &[Tok], i: usize) -> bool {
    let mut deep = 0;
    for j in (0..i).rev() {
        match t[j].0 {
            T::Sym("end") => deep += 1,
            T::Sym("function" | "do" | "repeat") if deep > 0 => deep -= 1,
            T::Sym("if") if deep > 0 => deep -= 1,
            T::Sym("if") => return j > 0 && matches!(t[j - 1].0, T::Sym("=" | "(" | "," | "{" | "return" | ".." | "and" | "or" | "+" | "-" | "*" | "/" | "[" | "not" | "==" | "~=" | "+=" | "..=")),
            _ => {}
        }
    }
    false
}
