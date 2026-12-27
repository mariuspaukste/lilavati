//! From text to a tree: words, precedence, scopes and `goto`.
use crate::ast::*;
use crate::names::{Fix, Global, Name, Names, Use};
use crate::value::{parse_number, Value};
use std::rc::Rc;

#[derive(Clone, PartialEq, Debug)]
enum T {
    Name(String), Str(Vec<u8>), Num(String), Sym(&'static str),
    /// `Hello {name}`: words, each with the code after it, its line and its place. Then the last words.
    Mix(Vec<(Vec<u8>, String, u32, u32)>, Vec<u8>),
    Eof,
}
/// A word, its line, and where it begins and ends.
type Tok = (T, u32, u32, u32);
/// For words that a template added and nobody wrote.
const NOWHERE: u32 = u32::MAX;

const WORDS: [&str; 22] = ["and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while"];
const SYMS: [&str; 42] = ["...", "..=", "//=", "+=", "-=", "*=", "/=", "%=", "^=", "!=", "..", "==", "~=", "<=", ">=", "<<", ">>", "//", "::", "+", "-", "*", "/", "%", "^", "#", "&", "~", "|", "<", ">", "=", "(", ")", "{", "}", "[", "]", ";", ":", ",", "."];

type R<X> = Result<X, String>;

fn long(b: &[u8], i: usize) -> Option<(usize, usize, usize)> {
    // [==[ ... ]==]: returns content start, content end, position after.
    let mut n = 0;
    while b.get(i + 1 + n) == Some(&b'=') { n += 1; }
    if b.get(i + 1 + n) != Some(&b'[') { return None; }
    let st = i + n + 2;
    let mut close = vec![b']'];
    close.extend(std::iter::repeat_n(b'=', n));
    close.push(b']');
    let e = b.get(st..)?.windows(n + 2).position(|w| w == close).map(|p| p + st).unwrap_or(usize::MAX);
    Some((st, e, e.saturating_add(n + 2)))
}

/// Where a text, a comment or a list of rows goes over several lines, nobody may move them.
fn lex(src: &str) -> R<Vec<Tok>> { lex_all(src, &mut vec![]) }
fn lex_all(src: &str, still: &mut Vec<(u32, u32)>) -> R<Vec<Tok>> {
    let b = src.as_bytes();
    let (mut i, mut line) = (0, 1u32);
    let mut out = vec![];
    if b.starts_with(b"#!") { while i < b.len() && b[i] != b'\n' { i += 1; } }
    while i < b.len() {
        let c = b[i];
        if c == b'\n' { line += 1; i += 1; continue; }
        if c.is_ascii_whitespace() { i += 1; continue; }
        if b[i..].starts_with(b"--") {
            i += 2;
            if b.get(i) == Some(&b'[') {
                if let Some((s, e, a)) = long(b, i) {
                    if e == usize::MAX { return Err(format!("line {line}: unfinished comment")); }
                    let l = line;
                    line += b[s..e].iter().filter(|c| **c == b'\n').count() as u32;
                    if line > l { still.push((l + 1, line)); }
                    i = a;
                    continue;
                }
            }
            while i < b.len() && b[i] != b'\n' { i += 1; }
            continue;
        }
        if c == b'[' {
            if let Some((mut s, e, a)) = long(b, i) {
                if e == usize::MAX { return Err(format!("line {line}: unfinished long string")); }
                let (mut l, first) = (line, line);
                line += b[s..e].iter().filter(|c| **c == b'\n').count() as u32;
                if b[s..e].starts_with(b"\r\n") { s += 2; l += 1 } else if b[s..e].starts_with(b"\n") { s += 1; l += 1 }
                if line > first { still.push((first + 1, line)); }
                out.push((T::Str(b[s..e].to_vec()), l, i as u32, a as u32));
                i = a;
                continue;
            }
        }
        if c == b'"' || c == b'\'' {
            let (v, a, l) = string(b, i, line)?;
            if l > line { still.push((line + 1, l)); }
            out.push((T::Str(v), line, i as u32, a as u32));
            i = a;
            line = l;
            continue;
        }
        if c == b'`' {
            let (t, a, l) = mix(src, i, line)?;
            if l > line { still.push((line + 1, l)); }
            out.push((t, line, i as u32, a as u32));
            i = a;
            line = l;
            continue;
        }
        if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(|c| c.is_ascii_digit())) {
            let st = i;
            let hex = b[i..].starts_with(b"0x") || b[i..].starts_with(b"0X");
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.' || (matches!(b[i], b'+' | b'-') && if hex { matches!(b[i - 1], b'p' | b'P') } else { matches!(b[i - 1], b'e' | b'E') })) { i += 1; }
            out.push((T::Num(src[st..i].into()), line, st as u32, i as u32));
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let st = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
            let w = &src[st..i];
            out.push((WORDS.iter().find(|k| **k == w).map_or_else(|| T::Name(w.into()), |k| T::Sym(k)), line, st as u32, i as u32));
            continue;
        }
        let s = SYMS.iter().find(|s| b[i..].starts_with(s.as_bytes())).ok_or_else(|| {
            match src[i..].chars().next().unwrap_or('?') {
                '!' => format!("line {line}: write not instead of !"),
                c @ ('“' | '”' | '„' | '‘' | '’' | '«' | '»') => format!("line {line}: {c} is a quote for reading. Code needs a plain \" or '"),
                c => format!("line {line}: unexpected character '{c}'"),
            }
        })?;
        out.push((T::Sym(if *s == "!=" { "~=" } else { s }), line, i as u32, (i + s.len()) as u32));
        i += s.len();
    }
    out.push((T::Eof, line, b.len() as u32, b.len() as u32));
    Ok(out)
}

/// `Hello {name}, {n + 1}`: text with values in it, as Luau writes it.
fn mix(src: &str, at: usize, from: u32) -> R<(T, usize, u32)> {
    let b = src.as_bytes();
    let (mut i, mut line, mut st, mut out) = (at + 1, from, at + 1, vec![]);
    // The words so far, read as those between quotes are.
    let words = |a: usize, z: usize, line: u32| -> R<Vec<u8>> {
        let mut q = vec![b'"'];
        let mut k = a;
        while k < z {
            match b[k] {
                b'\\' if matches!(b.get(k + 1), Some(b'{' | b'}' | b'`')) => { q.push(b[k + 1]); k += 2; }
                b'\\' => { q.push(b[k]); if k + 1 < z { q.push(b[k + 1]); } k += 2; }
                b'"' => { q.extend(b"\\\""); k += 1; }
                b'\n' => { q.extend(b"\\n"); k += 1; }
                c => { q.push(c); k += 1; }
            }
        }
        q.push(b'"');
        string(&q, 0, line).map(|x| x.0)
    };
    loop {
        match b.get(i) {
            None => return Err(format!("line {from}: a text that begins with ` needs another ` at its end")),
            Some(b'`') => { let last = words(st, i, line)?; return Ok((T::Mix(out, last), i + 1, line)); }
            Some(b'\\') => { if b.get(i + 1) == Some(&b'\n') { line += 1; } i += 2; }
            Some(b'\n') => { line += 1; i += 1; }
            Some(b'{') => {
                let said = words(st, i, line)?;
                let (open, first) = (i + 1, line);
                let (mut deep, mut quote) = (1, None);
                i += 1;
                while deep > 0 {
                    let Some(c) = b.get(i) else { return Err(format!("line {first}: a {{ in a text with values needs its }}")) };
                    match (quote, c) {
                        (_, b'\n') => line += 1,
                        (Some(_), b'\\') => i += 1,
                        (Some(q), c) if q == *c => quote = None,
                        (None, b'"' | b'\'' | b'`') => quote = Some(*c),
                        (None, b'{') => deep += 1,
                        (None, b'}') => deep -= 1,
                        _ => {}
                    }
                    i += 1;
                }
                out.push((said, src[open..i - 1].to_string(), first, open as u32));
                st = i;
            }
            _ => i += 1,
        }
    }
}

/// UTF-8 of up to six bytes, as Lua writes it.
pub(crate) fn put_char(v: &mut Vec<u8>, c: u32) {
    if c < 0x80 { return v.push(c as u8); }
    let more = (1..6).find(|n| c < 1 << (5 * n + 6)).unwrap_or(5);
    v.push((0xFF00u32 >> (more + 1)) as u8 | (c >> (6 * more)) as u8);
    for k in (0..more).rev() { v.push(0x80 | (c >> (6 * k) & 0x3F) as u8); }
}

fn string(b: &[u8], mut i: usize, mut line: u32) -> R<(Vec<u8>, usize, u32)> {
    let q = b[i];
    let at = line;
    let err = |m: &str| Err(format!("line {at}: {m}"));
    let mut v = vec![];
    i += 1;
    loop {
        match b.get(i) {
            None | Some(b'\n') => return err("unfinished string"),
            Some(c) if *c == q => return Ok((v, i + 1, line)),
            Some(b'\\') => {
                i += 1;
                let c = match b.get(i) { Some(c) => *c, None => return err("unfinished string") };
                i += 1;
                match c {
                    b'n' => v.push(b'\n'), b't' => v.push(b'\t'), b'r' => v.push(b'\r'), b'a' => v.push(7), b'b' => v.push(8), b'f' => v.push(12), b'v' => v.push(11),
                    b'\\' | b'"' | b'\'' => v.push(c),
                    b'\n' => { line += 1; v.push(b'\n') }
                    b'z' => while let Some(c) = b.get(i).filter(|c| c.is_ascii_whitespace()) { line += (*c == b'\n') as u32; i += 1; },
                    b'x' => match b.get(i..i + 2).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                        Some(x) => { v.push(x); i += 2; }
                        None => return err("bad \\x escape"),
                    },
                    b'u' => {
                        let e = b[i..].iter().position(|c| *c == b'}').map(|p| i + p);
                        let ch = e.filter(|_| b[i] == b'{').and_then(|e| std::str::from_utf8(&b[i + 1..e]).ok()).and_then(|h| u32::from_str_radix(h, 16).ok()).filter(|h| *h < 1 << 31);
                        match ch { Some(ch) => { put_char(&mut v, ch); i = e.unwrap() + 1; } None => return err("bad \\u escape") }
                    }
                    b'0'..=b'9' => {
                        let mut n = (c - b'0') as u32;
                        for _ in 0..2 { if let Some(d) = b.get(i).filter(|d| d.is_ascii_digit()) { n = n * 10 + (d - b'0') as u32; i += 1; } }
                        if n > 255 { return err("bad escape"); }
                        v.push(n as u8);
                    }
                    _ => return err("bad escape"),
                }
            }
            Some(c) => { v.push(*c); i += 1; }
        }
    }
}

#[derive(Default)]
struct Fs {
    /// Name, slot, and its number among all names that were found.
    scope: Vec<(String, u32, usize)>,
    captured: Vec<bool>,
    ups: Vec<UpSrc>,
    up_names: Vec<String>,
    vararg: bool,
    loops: u32,
    /// Labels by the number of their block's first statement, and jumps that found none yet.
    labels: Vec<Vec<(String, u32)>>,
    jumps: Vec<(String, u32, u32)>,
    marks: u32,
}

/// Given the function that a text is passed to and the text, gives the code it
/// stands for if it is a template.
pub type Fill = fn(&str, &str) -> Result<Option<String>, String>;

struct P { t: Vec<Tok>, i: usize, fs: Vec<Fs>, depth: u32, fill: Option<Fill>, to: Option<String>, src: Rc<str>, seen: Option<Names>, options: Option<String>, fix: Option<Fix> }

pub fn parse(src: &str, fill: Option<Fill>) -> R<Rc<Proto>> { read(src, fill, false).0 }

/// The tree, and with `seen` all names of the script, also if it is only half right.
pub(crate) fn read(src: &str, fill: Option<Fill>, seen: bool) -> (R<Rc<Proto>>, Option<Names>, Option<Fix>) {
    let t = match lex(src) { Ok(t) => t, Err(e) => { let fix = quotes(src, &e); return (Err(e), None, fix); } };
    let mut p = P { fill, to: None, t, i: 0, fs: vec![Fs { vararg: true, ..Fs::default() }], depth: 0, src: src.into(), seen: seen.then(Names::default), options: None, fix: None };
    let r = (|| {
        let body = p.block()?;
        if *p.peek() != T::Eof { return Err(if p.is("end") { p.stray() } else { p.near("unexpected") }); }
        p.landed()?;
        let f = p.fs.pop().unwrap();
        Ok(Rc::new(Proto { params: 0, vararg: true, slots: f.captured.len() as u32, captured: f.captured, ups: f.ups, body, name: "script".into() }))
    })();
    (r, p.seen, p.fix)
}
/// A line where a text between quotes doesn't end most likely needs one at its end.
fn quotes(src: &str, e: &str) -> Option<Fix> {
    let n: usize = e.strip_prefix("line ")?.split_once(": unfinished string")?.0.parse().ok()?;
    let from: usize = src.split_inclusive('\n').take(n - 1).map(str::len).sum();
    let line = src[from..].lines().next()?;
    // The quote that is open at the end of the line.
    let (mut open, mut b) = (None, line.char_indices());
    while let Some((i, c)) = b.next() {
        match (open, c) { (Some(_), '\\') => { b.next(); } (Some((q, _)), c) if q == c => open = None, (None, '"' | '\'') => open = Some((c, i)), _ => {} }
    }
    let (q, st) = open?;
    // Brackets that stand open before it want their ends after it.
    let bare = |s: &str, c: char| s.matches(c).count() as i32;
    let tail = &line[st..];
    let end = tail.trim_end();
    let mut cut = end.len();
    for (o, c) in [('(', ')'), ('{', '}')] { if bare(&line[..st], o) > bare(&line[..st], c) { cut = cut.min(end.trim_end_matches([c, ' ', ',']).len()); } }
    let at = (from + st + cut.max(1)) as u32;
    // Nothing closes the bracket on this line, and the next one isn't part of it.
    let next = src[from + line.len()..].lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let alone = cut == end.len() && !next.starts_with([' ', '\t', ')', '}']);
    let put = if alone && bare(&line[..st], '(') > bare(&line[..st], ')') { format!("{q})") } else { q.to_string() };
    Some(Fix { at, to: at, put })
}

/// Give a jump, wherever it is in these statements, the label it goes to.
fn aim(b: &mut [Stmt], id: u32, to: u32) -> bool {
    b.iter_mut().any(|s| match s {
        Stmt::Goto(g) if *g == id => { *g = to; true }
        Stmt::Do(b) | Stmt::While(_, b) | Stmt::Repeat(b, _) | Stmt::NumFor(_, _, b, _) | Stmt::GenFor(_, _, b, _) => aim(b, id, to),
        Stmt::If(arms, other) => arms.iter_mut().any(|a| aim(&mut a.1, id, to)) || aim(other, id, to),
        _ => false,
    })
}

impl P {
    /// Every jump of a function that ends here must have found its label.
    fn landed(&mut self) -> R<()> {
        match self.f().jumps.first() { Some((name, _, line)) => Err(format!("line {line}: goto finds no label '{name}' here")), None => Ok(()) }
    }
    fn peek(&self) -> &T { &self.t[self.i].0 }
    fn line(&self) -> u32 { self.t[self.i].1 }
    /// Where the next word begins, and where the last one ended.
    fn from(&self) -> u32 { self.t[self.i].2 }
    fn done(&self) -> u32 { if self.i == 0 { 0 } else { self.t[self.i - 1].3 } }
    fn next(&mut self) -> T { let t = self.t[self.i].0.clone(); if self.i + 1 < self.t.len() { self.i += 1; } t }
    fn is(&self, s: &str) -> bool { matches!(self.peek(), T::Sym(x) if *x == s) }
    fn eat(&mut self, s: &str) -> bool { let y = self.is(s); if y { self.i += 1; } y }
    fn near(&self, m: &str) -> String {
        let t = match self.peek() { T::Name(s) => s.clone(), T::Str(_) => "a string".into(), T::Num(n) => n.clone(), T::Sym(s) => format!("'{s}'"), T::Mix(..) => "a string".into(), T::Eof => "end of script".into() };
        format!("line {}: {m} {t}", self.line())
    }
    fn want(&mut self, s: &'static str) -> R<()> {
        if self.eat(s) { return Ok(()); }
        if let Some(e) = self.slip() { return Err(e); }
        // What is missing at the end of a line is missing there, not where the next one begins.
        if matches!(s, "then" | "do" | "=" | "in") && self.i > 0 {
            let (line, at) = (self.t[self.i - 1].1, self.done());
            if line < self.line() { self.mend(at, at, &format!(" {s}")); return Err(format!("line {line}: '{s}' is missing at the end")); }
            if s == "then" && self.is("=") { let (a, z) = (self.from(), self.t[self.i].3); self.mend(a, z, "=="); return Err(format!("line {line}: to compare, write == with two signs")); }
        }
        Err(self.near(&format!("expected '{s}' but found")))
    }
    /// The end of what began with the word number `open`.
    fn close(&mut self, s: &'static str, open: usize) -> R<()> {
        if self.is(s) {
            let (a, z) = ((self.t[open].2, self.t[open].3), (self.from(), self.t[self.i].3));
            if let Some(n) = self.seen.as_mut().filter(|_| a.0 != NOWHERE && z.0 != NOWHERE) { n.pairs.push([a, z]); }
            self.i += 1;
            return Ok(());
        }
        if let Some(e) = self.slip() { return Err(e); }
        Err(if matches!(s, "end" | "until") { self.unended(open, s) } else {
            let (line, at) = (self.t[open].1, self.done());
            if self.t[self.i - 1].1 < self.line() || *self.peek() == T::Eof { self.mend(at, at, s); }
            let what = match self.t[open].0 { T::Sym(o) => o, _ => s };
            if line == self.line() { self.near(&format!("expected '{s}' but found")) } else { format!("line {line}: this {what} is never closed. A {s} is missing") }
        })
    }
    fn mend(&mut self, at: u32, to: u32, put: &str) { if at != NOWHERE && self.fix.is_none() { self.fix = Some(Fix { at, to, put: put.into() }); } }
    /// Words of other languages that people write out of habit.
    fn slip(&mut self) -> Option<String> {
        let (t, line, a, z) = self.t[self.i].clone();
        let next = self.t.get(self.i + 1).filter(|n| n.2 == z).map(|n| n.0.clone());
        let (put, z) = match (&t, next) {
            (T::Sym("&"), Some(T::Sym("&"))) => ("and", z + 1),
            (T::Sym("|"), Some(T::Sym("|"))) => ("or", z + 1),
            _ => return None,
        };
        self.mend(a, z, put);
        Some(format!("line {line}: write {put} instead of {}", &self.src.get(a as usize..z as usize).unwrap_or("this")))
    }
    fn indent(&self, at: u32) -> Option<usize> {
        let at = at as usize;
        let from = self.src.get(..at)?.rfind('\n').map_or(0, |i| i + 1);
        let l = &self.src[from..];
        Some(l.len() - l.trim_start_matches([' ', '\t']).len())
    }
    /// Something has no end. How far lines stand in tells which it is.
    fn unended(&mut self, open: usize, s: &str) -> String {
        if self.t[open].2 == NOWHERE || self.indent(self.t[open].2).is_none() { return self.near(&format!("expected '{s}' (to close line {}) but found", self.t[open].1)); }
        let mut stack: Vec<usize> = vec![];
        let (mut blame, mut looped) = (None, false);
        for i in 0..self.t.len() {
            match &self.t[i].0 {
                T::Sym("function" | "repeat") => stack.push(i),
                T::Sym("if") => {
                    // An if inside an expression has no end.
                    if matches!(i.checked_sub(1).map(|p| &self.t[p].0), Some(T::Sym("=" | "(" | "," | "{" | "return" | ".." | "and" | "or" | "+" | "-" | "*" | "/" | "[" | "not"))) { continue; }
                    if i > 0 && self.t[i - 1].0 == T::Sym("else") && self.t[i - 1].1 == self.t[i].1 {
                        let (a, z, line) = (self.t[i - 1].2, self.t[i].3, self.t[i].1);
                        self.mend(a, z, "elseif");
                        return format!("line {line}: write elseif as one word, or this if needs an end of its own");
                    }
                    stack.push(i);
                }
                T::Sym("for" | "while") => { stack.push(i); looped = true; }
                T::Sym("do") => if !std::mem::take(&mut looped) { stack.push(i) },
                T::Sym("end" | "until") => {
                    let Some(o) = stack.pop() else { break };
                    let alone = self.t[i - 1].1 < self.t[i].1;
                    if alone && self.t[o].1 < self.t[i].1 && self.indent(self.t[i].2) < self.indent(self.t[o].2) { blame = Some(o); break; }
                }
                _ => {}
            }
        }
        let o = blame.or(stack.last().copied()).unwrap_or(open);
        let (at, far) = (self.t[o].2, self.indent(self.t[o].2).unwrap_or(0));
        // It belongs after the lines that stand further in.
        let from = self.src[at as usize..].find('\n').map(|i| i + at as usize + 1);
        let put = from.map_or(self.src.len(), |from| {
            let (mut end, mut p) = (from, from);
            for l in self.src[from..].split_inclusive('\n') {
                p += l.len();
                if l.trim().is_empty() { continue; }
                if l.len() - l.trim_start_matches([' ', '\t']).len() <= far { break; }
                end = p;
            }
            end
        });
        let word = match self.t[o].0 { T::Sym("repeat") => "until", _ => "end" };
        if word == "end" {
            let own = put == 0 || self.src.as_bytes()[put - 1] == b'\n';
            self.mend(put as u32, put as u32, &format!("{}{}end{}", if own { "" } else { "\n" }, " ".repeat(far), if own { "\n" } else { "" }));
        }
        let what = match self.t[o].0 { T::Sym(s) => s, _ => "block" };
        format!("line {}: this {what} has no '{word}'", self.t[o].1)
    }
    /// An end too many.
    fn stray(&mut self) -> String {
        let (line, a, z) = (self.line(), self.from(), self.t[self.i].3);
        self.mend(a, z, "");
        format!("line {line}: there is nothing that this end belongs to")
    }
    /// The next name stands for something new.
    fn note(&mut self, kind: &'static str) {
        let at = self.t[self.i.saturating_sub(1)].2;
        if let Some(n) = &mut self.seen { n.kind = kind; n.here = at; }
    }
    /// The code from here on can see the names that were just made.
    fn visible(&mut self) {
        let done = self.done();
        if let Some(n) = &mut self.seen { for b in n.all.iter_mut().rev().take_while(|b| b.after == NOWHERE) { b.after = done; } }
    }
    fn stood(&mut self, from: u32) {
        let to = self.done();
        if let Some(n) = self.seen.as_mut().filter(|_| from != NOWHERE && to != NOWHERE) { n.statements.push((from, to)); }
    }
    fn leave(&mut self, keep: usize) {
        let at = self.from();
        let f = self.f();
        // After a mistake this may be a function further in.
        let gone = f.scope.split_off(keep.min(f.scope.len()));
        if let Some(n) = &mut self.seen { for g in gone { n.all[g.2].to = at; } }
    }
    fn name(&mut self) -> R<String> { match self.peek().clone() { T::Name(n) => { self.i += 1; Ok(n) } _ => Err(self.near("expected a name but found")) } }

    fn f(&mut self) -> &mut Fs { self.fs.last_mut().unwrap() }
    fn declare(&mut self, n: String) -> u32 {
        let f = self.f();
        let s = f.captured.len() as u32;
        f.captured.push(false);
        let id = match &mut self.seen {
            Some(k) => { k.all.push(Name { name: n.clone(), kind: k.kind, at: k.here, after: NOWHERE, to: NOWHERE, uses: vec![], writes: vec![] }); k.all.len() - 1 }
            None => 0,
        };
        self.f().scope.push((n, s, id));
        s
    }
    fn find_up(&mut self, lv: usize, n: &str) -> Option<u32> {
        if let Some(i) = self.fs[lv].up_names.iter().position(|u| u == n) { return Some(i as u32); }
        if lv == 0 { return None; }
        let local = self.fs[lv - 1].scope.iter().rev().find(|x| x.0 == n).map(|x| x.1);
        let src = match local {
            Some(s) => { self.fs[lv - 1].captured[s as usize] = true; UpSrc::Local(s) }
            None => UpSrc::Up(self.find_up(lv - 1, n)?),
        };
        let f = &mut self.fs[lv];
        f.ups.push(src);
        f.up_names.push(n.into());
        Some(f.ups.len() as u32 - 1)
    }
    fn var(&mut self, n: &str) -> Expr {
        if self.seen.is_some() {
            let id = self.fs.iter().rev().find_map(|f| f.scope.iter().rev().find(|x| x.0 == n)).map(|x| x.2);
            let (at, line) = (self.t[self.i - 1].2, self.t[self.i - 1].1);
            let k = self.seen.as_mut().unwrap();
            match id { Some(i) => k.all[i].uses.push(at), None => k.globals.push(Global { name: n.into(), at, line, how: Use::Read }) }
        }
        if let Some((_, s, _)) = self.f().scope.iter().rev().find(|x| x.0 == n) { return Expr::Local(*s); }
        match self.find_up(self.fs.len() - 1, n) { Some(u) => Expr::Up(u), None => Expr::Global(Value::from(n)) }
    }

    fn deeper(&mut self) -> R<()> {
        self.depth += 1;
        if self.depth > 120 { Err(format!("line {}: nested too deeply", self.line())) } else { Ok(()) }
    }
    fn block(&mut self) -> R<Vec<Stmt>> {
        let keep = self.f().scope.len();
        let r = self.stmts();
        self.leave(keep);
        r
    }
    fn stmts(&mut self) -> R<Vec<Stmt>> {
        self.deeper()?;
        let mut out = vec![];
        let from = self.f().jumps.len();
        self.f().labels.push(vec![]);
        loop {
            if self.eat(";") { continue; }
            if ["end", "else", "elseif", "until"].iter().any(|s| self.is(s)) || *self.peek() == T::Eof { break; }
            let begun = self.from();
            if self.eat("return") {
                let e = if ["end", "else", "elseif", "until", ";"].iter().any(|s| self.is(s)) || *self.peek() == T::Eof { vec![] } else { self.exprs()? };
                self.stood(begun);
                self.eat(";");
                out.push(Stmt::Return(e));
                if !(["end", "else", "elseif", "until"].iter().any(|s| self.is(s)) || *self.peek() == T::Eof) { return Err(self.near("return must come last, before")); }
                break;
            }
            let begun = self.from();
            let s = self.stmt()?;
            self.stood(begun);
            self.visible();
            out.push(s);
        }
        // Jumps from here and from blocks inside find this block's labels; the others look further out.
        let f = self.f();
        let labels = f.labels.pop().unwrap_or_default();
        let mut inner = f.jumps.split_off(from);
        inner.retain(|(name, id, _)| match labels.iter().find(|l| l.0 == *name) {
            Some(l) => { aim(&mut out, *id, l.1); false }
            None => true,
        });
        f.jumps.extend(inner);
        self.depth -= 1;
        Ok(out)
    }
    fn looped(&mut self) -> R<Vec<Stmt>> { self.f().loops += 1; let b = self.block()?; self.f().loops -= 1; Ok(b) }

    fn stmt(&mut self) -> R<Stmt> {
        let (line, open) = (self.line(), self.i);
        if self.eat("local") {
            if self.eat("function") {
                let n = self.name()?;
                self.note("function");
                let s = self.declare(n.clone());
                return Ok(Stmt::LocalFunc(s, self.func(n, false, open + 1)?));
            }
            let mut names = vec![];
            loop {
                let n = self.name()?;
                names.push((n, self.i - 1));
                if self.eat("<") { self.name()?; self.want(">")?; }
                if !self.eat(",") { break; }
            }
            let e = if self.eat("=") { self.exprs()? } else { vec![] };
            let at: Vec<u32> = names.iter().map(|n| self.t[n.1].2).collect();
            return Ok(Stmt::Local(names.into_iter().zip(at).map(|((n, _), at)| { if let Some(k) = &mut self.seen { k.kind = "local"; k.here = at; } self.declare(n) }).collect(), e));
        }
        if self.eat("if") {
            let mut arms = vec![];
            let mut other = vec![];
            loop {
                let c = self.expr(0)?;
                self.want("then")?;
                arms.push((c, self.block()?));
                if self.eat("elseif") { continue; }
                if self.eat("else") { other = self.block()?; }
                self.close("end", open)?;
                return Ok(Stmt::If(arms, other));
            }
        }
        if self.eat("while") {
            let c = self.expr(0)?;
            self.want("do")?;
            let b = self.looped()?;
            self.close("end", open)?;
            return Ok(Stmt::While(c, b));
        }
        if self.eat("do") { let b = self.block()?; self.close("end", open)?; return Ok(Stmt::Do(b)); }
        if self.eat("repeat") {
            // The condition can see the body's locals.
            let keep = self.f().scope.len();
            self.f().loops += 1;
            let b = self.stmts()?;
            self.f().loops -= 1;
            self.close("until", open)?;
            let c = self.expr(0)?;
            self.leave(keep);
            return Ok(Stmt::Repeat(b, c));
        }
        if self.eat("for") {
            let n = (self.name()?, self.t[self.i - 1].2);
            let keep = self.f().scope.len();
            let named = |p: &mut P, n: (String, u32)| { if let Some(k) = &mut p.seen { k.kind = "loop"; k.here = n.1; } p.declare(n.0) };
            let st = if self.eat("=") {
                let a = self.expr(0)?;
                self.want(",")?;
                let b = self.expr(0)?;
                let c = if self.eat(",") { Some(self.expr(0)?) } else { None };
                self.want("do")?;
                let s = named(self, n);
                self.visible();
                Stmt::NumFor(s, Box::new((a, b, c)), self.looped()?, line)
            } else {
                let mut ns = vec![n];
                while self.eat(",") { let n = self.name()?; ns.push((n, self.t[self.i - 1].2)); }
                self.want("in")?;
                let e = self.exprs()?;
                self.want("do")?;
                let s = ns.into_iter().map(|n| named(self, n)).collect();
                self.visible();
                Stmt::GenFor(s, e, self.looped()?, line)
            };
            self.close("end", open)?;
            self.leave(keep);
            return Ok(st);
        }
        if self.eat("function") {
            let mut n = self.name()?;
            let mut target = self.var(&n);
            let bare = !(self.is(".") || self.is(":"));
            if bare { self.wrote(self.t[self.i - 1].2, Use::Function); }
            let mut method = false;
            while !method && (self.is(".") || self.is(":")) {
                method = self.next() == T::Sym(":");
                let k = self.name()?;
                n = format!("{n}.{k}");
                target = Expr::Index(Box::new((target, Expr::Const(Value::from(&*k)))), line);
            }
            let f = self.func(n, method, open)?;
            return Ok(Stmt::Assign(vec![target], vec![Expr::Func(f)]));
        }
        if self.eat("break") {
            if self.f().loops == 0 { return Err(format!("line {line}: break outside a loop")); }
            return Ok(Stmt::Break);
        }
        if self.eat("goto") {
            let name = self.name()?;
            let f = self.f();
            f.marks += 1;
            f.jumps.push((name, f.marks, line));
            return Ok(Stmt::Goto(f.marks));
        }
        if self.eat("::") {
            let name = self.name()?;
            self.want("::")?;
            let f = self.f();
            if f.labels.iter().flatten().any(|l| l.0 == name) { return Err(format!("line {line}: there is a label '{name}' already")); }
            f.marks += 1;
            let id = f.marks;
            f.labels.last_mut().unwrap().push((name, id));
            return Ok(Stmt::Label(id));
        }
        // `continue` is a name as well, so what follows decides.
        if self.peek() == &T::Name("continue".into()) && self.f().loops > 0 && !matches!(self.t[self.i + 1].0, T::Sym("=" | "," | "." | "(" | "[" | ":" | "{") | T::Str(_)) {
            self.i += 1;
            return Ok(Stmt::Continue);
        }
        let begun = self.i;
        let e = match self.slip() { Some(e) => return Err(e), None => self.suffixed()? };
        let at = self.t[begun].2;
        if self.i == begun + 1 && (self.is("=") || self.is(",")) { self.wrote(at, Use::Write); }
        let op = match self.peek() { T::Sym("+=") => Some(Op::Add), T::Sym("-=") => Some(Op::Sub), T::Sym("*=") => Some(Op::Mul), T::Sym("/=") => Some(Op::Div), T::Sym("//=") => Some(Op::IDiv), T::Sym("%=") => Some(Op::Mod), T::Sym("^=") => Some(Op::Pow), T::Sym("..=") => Some(Op::Concat), _ => None };
        if let Some(op) = op {
            if !matches!(e, Expr::Local(_) | Expr::Up(_) | Expr::Global(_) | Expr::Index(..)) { return Err(format!("line {line}: cannot assign to this")); }
            if self.i == begun + 1 { if let Some(n) = &mut self.seen { if let Some(b) = n.all.iter_mut().find(|b| b.uses.last() == Some(&at)) { b.writes.push(at); } } }
            self.i += 1;
            return Ok(Stmt::Change(op, e, self.expr(0)?, line));
        }
        if self.is("=") || self.is(",") {
            let mut l = vec![e];
            while self.eat(",") { let b = self.i; l.push(self.suffixed()?); if self.i == b + 1 { self.wrote(self.t[b].2, Use::Write); } }
            self.want("=")?;
            if !l.iter().all(|e| matches!(e, Expr::Local(_) | Expr::Up(_) | Expr::Global(_) | Expr::Index(..))) { return Err(format!("line {line}: cannot assign to this")); }
            return Ok(Stmt::Assign(l, self.exprs()?));
        }
        if matches!(e, Expr::Call(..) | Expr::Method(..)) { return Ok(Stmt::Call(e)); }
        if let Some(e) = self.slip() { return Err(e); }
        // i++ and i--
        if self.is("+") && self.t[self.i + 1].0 == T::Sym("+") { let (a, z) = (self.from(), self.t[self.i + 1].3); self.mend(a, z, " += 1"); return Err(format!("line {line}: write += 1 instead of ++")); }
        Err(self.near("unexpected"))
    }

    /// The name at this place was set there, not asked for.
    fn wrote(&mut self, at: u32, how: Use) {
        let Some(n) = &mut self.seen else { return };
        if let Some(g) = n.globals.last_mut().filter(|g| g.at == at) { g.how = how; return; }
        if let Some(b) = n.all.iter_mut().find(|b| b.uses.last() == Some(&at)) { b.uses.pop(); b.writes.push(at); }
    }

    fn func(&mut self, name: String, method: bool, open: usize) -> R<Rc<Proto>> {
        let was = self.options.take();
        let r = self.func_(name, method, open);
        self.options = was;
        r
    }
    fn func_(&mut self, name: String, method: bool, open: usize) -> R<Rc<Proto>> {
        self.fs.push(Fs::default());
        if let (true, Some(k)) = (method, &mut self.seen) { k.kind = "self"; k.here = NOWHERE; }
        let mut n = 0;
        if method { self.declare("self".into()); n += 1; }
        self.want("(")?;
        if !self.eat(")") {
            loop {
                if self.eat("...") { self.f().vararg = true; break; }
                let a = self.name()?;
                self.note("value");
                self.declare(a);
                n += 1;
                if !self.eat(",") { break; }
            }
            self.want(")")?;
        }
        self.visible();
        let body = self.block()?;
        self.leave(0);
        self.close("end", open)?;
        self.landed()?;
        let f = self.fs.pop().unwrap();
        Ok(Rc::new(Proto { params: n, vararg: f.vararg, slots: f.captured.len() as u32, captured: f.captured, ups: f.ups, body, name }))
    }

    fn exprs(&mut self) -> R<Vec<Expr>> {
        let mut v = vec![self.expr(0)?];
        while self.eat(",") { v.push(self.expr(0)?); }
        Ok(v)
    }
    fn args(&mut self) -> R<Vec<Expr>> {
        if let T::Str(s) = self.peek().clone() { let line = self.line(); self.i += 1; return Ok(vec![self.text(s, line)?]); }
        if matches!(self.peek(), T::Mix(..)) { return Ok(vec![self.simple()?]); }
        if self.is("{") { return Ok(vec![self.table()?]); }
        let open = self.i;
        self.want("(")?;
        if self.eat(")") { return Ok(vec![]); }
        let e = self.exprs()?;
        self.close(")", open)?;
        Ok(e)
    }
    fn suffixed(&mut self) -> R<Expr> {
        let mut e = match self.peek().clone() {
            T::Name(n) => { self.i += 1; self.var(&n) }
            T::Sym("(") => { let open = self.i; self.i += 1; let was = self.options.take(); let e = self.expr(0)?; self.options = was; self.close(")", open)?; Expr::Paren(Box::new(e)) }
            _ => return Err(self.near("unexpected")),
        };
        let mut path = self.seen.is_some().then(|| match &self.t[self.i - 1] { (T::Name(n), _, at, _) => vec![(n.clone(), *at)], _ => vec![] }).filter(|p| !p.is_empty());
        // Long chains nest in the tree, so they count towards the depth limit too.
        let depth = self.depth;
        loop {
            let line = self.line();
            let more = [".", "[", ":", "(", "{"].iter().any(|s| self.is(s)) || matches!(self.peek(), T::Str(_) | T::Mix(..));
            if !more {
                self.depth = depth;
                if let (Some(n), Some(p)) = (&mut self.seen, path.filter(|p| p.len() > 1)) { n.paths.push(p); }
                return Ok(e);
            }
            self.deeper()?;
            if self.eat(".") { let k = self.name()?; if let Some(p) = &mut path { p.push((k.clone(), self.t[self.i - 1].2)); } e = Expr::Index(Box::new((e, Expr::Const(Value::from(&*k)))), line); }
            else if self.is("[") {
                if let (Some(n), Some(p)) = (&mut self.seen, path.take().filter(|p| p.len() > 1)) { n.paths.push(p); }
                self.i += 1; let k = self.expr(0)?; self.want("]")?; e = Expr::Index(Box::new((e, k)), line); }
            else if self.eat(":") { let k = self.name()?; let a = self.args()?; e = Expr::Method(Box::new((e, Value::from(&*k), a)), line); }
            else {
                // Which function a text goes to decides whether it is a template.
                let to = match &e { Expr::Global(n) => Some(n.show().to_string()), _ => None };
                // What is called isn't a field of data.
                if let Some(mut p) = path.take() { p.pop(); if let Some(n) = self.seen.as_mut().filter(|_| p.len() > 1) { n.paths.push(p); } }
                if let (Some(n), Some(_)) = (&mut self.seen, &to) { let at = self.t[self.i - 1].2; if let Some(g) = n.globals.last_mut().filter(|g| g.at == at) { g.how = Use::Call; } }
                let was = (std::mem::replace(&mut self.to, to.clone()), std::mem::replace(&mut self.options, to.filter(|_| self.seen.is_some())));
                let a = self.args();
                (self.to, self.options) = was;
                e = Expr::Call(Box::new((e, a?)), line);
            }
        }
    }
    /// A text, or the code that a template turns it into. That is compiled in
    /// place, so it sees the same local variables as the code around it.
    fn text(&mut self, s: Vec<u8>, line: u32) -> R<Expr> {
        // A piece of a longer text, put together with .., may hold half of a {{ }}.
        let piece = self.is("..") || self.i > 1 && self.t[self.i - 2].0 == T::Sym("..");
        let code = match (self.fill, &self.to, std::str::from_utf8(&s)) {
            (Some(f), Some(to), Ok(t)) if piece => f(to, t).unwrap_or(None),
            (Some(f), Some(to), Ok(t)) => f(to, t).map_err(|e| format!("line {line}: {e}"))?,
            _ => None,
        };
        let Some(code) = code else { return Ok(Expr::Const(Value::Str(s.into()))) };
        let at = |e: String| match e.strip_prefix("line ").and_then(|r| r.split_once(':')).and_then(|(n, m)| Some((n.parse::<u32>().ok()?, m))) {
            Some((n, m)) => format!("line {}:{m}", n + line - 1),
            None => e,
        };
        let mut t = lex(&code).map_err(at)?;
        t.iter_mut().for_each(|t| { t.1 += line - 1; t.2 = NOWHERE; t.3 = NOWHERE; });
        if self.seen.is_some() { let k = self.i - 1; self.placed(&mut t, self.t[k].2, self.t[k].3); }
        let (was, i) = (std::mem::replace(&mut self.t, t), std::mem::replace(&mut self.i, 0));
        let to = self.to.take();
        let e = self.expr(0).and_then(|e| if *self.peek() == T::Eof { Ok(e) } else { Err(self.near("a template can't go on with")) });
        (self.t, self.i, self.to) = (was, i, to);
        e
    }
    /// Where the names of a template stand in the script. They come in the same order.
    fn placed(&self, t: &mut [Tok], from: u32, to: u32) {
        if from == NOWHERE { return; }
        let src = self.src.clone();
        let Some(raw) = src.get(from as usize..to as usize) else { return };
        let mut at = vec![];
        let mut i = 0;
        while let Some(o) = ["{{", "{%"].iter().filter_map(|m| raw[i..].find(m)).min() {
            let st = i + o + 2;
            let Some(n) = raw[st..].find(if raw[st - 1..].starts_with('%') { "%}" } else { "}}" }) else { break };
            // Between quotes a quote is written \", which code doesn't know.
            if let Ok(l) = lex(&raw[st..st + n].replace("\\\"", " \"")) { at.extend(l.into_iter().filter_map(|t| if let T::Name(w) = t.0 { Some((w, t.2 + from + st as u32)) } else { None })); }
            i = st + n;
        }
        let mut at = at.into_iter().peekable();
        for t in t {
            let T::Name(w) = &t.0 else { continue };
            if at.peek().is_some_and(|a| a.0 == *w) { let a = at.next().unwrap().1; t.2 = a; t.3 = a + w.len() as u32; }
        }
    }
    fn table(&mut self) -> R<Expr> {
        let (line, open, to) = (self.line(), self.i, self.options.take());
        let r = self.table_(line, open, to.as_deref());
        self.options = to;
        r
    }
    fn table_(&mut self, line: u32, open: usize, to: Option<&str>) -> R<Expr> {
        self.want("{")?;
        let mut v = vec![];
        while !self.is("}") {
            if self.eat("[") {
                let k = self.expr(0)?;
                self.want("]")?;
                self.want("=")?;
                v.push((Some(k), self.expr(0)?));
            } else if matches!((self.peek(), &self.t[(self.i + 1).min(self.t.len() - 1)].0), (T::Name(_), T::Sym("="))) {
                let k = self.name()?;
                if let (Some(n), Some(to)) = (&mut self.seen, to) { n.options.push((to.into(), k.clone(), self.t[self.i - 1].2)); }
                self.i += 1;
                v.push((Some(Expr::Const(Value::from(&*k))), self.expr(0)?));
            } else { v.push((None, self.expr(0)?)); }
            if !self.eat(",") && !self.eat(";") { break; }
        }
        self.close("}", open)?;
        Ok(Expr::Table(v, line))
    }
    fn simple(&mut self) -> R<Expr> {
        let line = self.line();
        Ok(match self.peek().clone() {
            T::Num(n) => { self.i += 1; Expr::Const(parse_number(&n).ok_or_else(|| format!("line {line}: bad number {n}"))?) }
            T::Str(s) => { self.i += 1; self.text(s, line)? }
            T::Mix(parts, last) => {
                self.i += 1;
                let show = Expr::Global(Value::from(if self.fill.is_some() { "_show" } else { "tostring" }));
                let mut e = None;
                let join = |e: Option<Expr>, n: Expr| Some(match e { Some(e) => Expr::Bin(Op::Concat, Box::new((e, n)), line), None => n });
                for (said, code, at_line, at) in parts {
                    if !said.is_empty() || e.is_none() { e = join(e, Expr::Const(Value::Str(said.into()))); }
                    let mut t = lex(&code).map_err(|m| match m.strip_prefix("line ").and_then(|r| r.split_once(':')).and_then(|(n, m)| Some((n.parse::<u32>().ok()?, m))) { Some((n, m)) => format!("line {}:{m}", n + at_line - 1), None => m })?;
                    t.iter_mut().for_each(|t| { t.1 += at_line - 1; t.2 += at; t.3 += at; });
                    if t.len() < 2 { return Err(format!("line {at_line}: there is nothing between {{ and }}")); }
                    let was = (std::mem::replace(&mut self.t, t), std::mem::replace(&mut self.i, 0), self.to.take(), self.options.take());
                    let v = self.expr(0).and_then(|e| if *self.peek() == T::Eof { Ok(e) } else { Err(self.near("a value can't go on with")) });
                    (self.t, self.i, self.to, self.options) = was;
                    e = join(e, Expr::Call(Box::new((match &show { Expr::Global(g) => Expr::Global(g.clone()), _ => unreachable!() }, vec![v?])), at_line));
                }
                if !last.is_empty() || e.is_none() { e = join(e, Expr::Const(Value::Str(last.into()))); }
                Expr::Paren(Box::new(e.unwrap()))
            }
            // One value or another: if a then b else c
            T::Sym("if") => {
                self.i += 1;
                let mut arms = vec![];
                loop {
                    let c = self.expr(0)?;
                    self.want("then")?;
                    arms.push((c, self.expr(0)?));
                    if self.eat("elseif") { continue; }
                    if !self.eat("else") { return Err(self.near("an if that gives a value needs an else, before")); }
                    break Expr::If(arms, Box::new(self.expr(0)?));
                }
            }
            T::Sym("nil") => { self.i += 1; Expr::Const(Value::Nil) }
            T::Sym("true") => { self.i += 1; Expr::Const(Value::Bool(true)) }
            T::Sym("false") => { self.i += 1; Expr::Const(Value::Bool(false)) }
            T::Sym("...") => { self.i += 1; if !self.f().vararg { return Err(format!("line {line}: '...' outside a function that takes it")); } Expr::Vararg }
            T::Sym("{") => self.table()?,
            T::Sym("function") => { self.i += 1; Expr::Func(self.func("anonymous".into(), false, self.i - 1)?) }
            _ => self.suffixed()?,
        })
    }
    fn expr(&mut self, min: u8) -> R<Expr> {
        self.deeper()?;
        let line = self.line();
        let un = match self.peek() { T::Sym("-") => Some(Un::Neg), T::Sym("not") => Some(Un::Not), T::Sym("#") => Some(Un::Len), T::Sym("~") => Some(Un::BNot), _ => None };
        let mut l = match un {
            Some(u) => {
                self.i += 1;
                match (u, self.expr(21)?) {
                    (Un::Neg, Expr::Const(Value::Int(i))) => Expr::Const(Value::Int(i.wrapping_neg())),
                    (Un::Neg, Expr::Const(Value::Num(n))) => Expr::Const(Value::Num(-n)),
                    (u, e) => Expr::Un(u, Box::new(e), line),
                }
            }
            None => self.simple()?,
        };
        let depth = self.depth;
        loop {
            let T::Sym(s) = self.peek() else { break };
            if matches!(*s, "&" | "|") && self.t[self.i + 1].0 == T::Sym(s) { break; }
            let (op, lp, rp) = match *s {
                "or" => (Op::Or, 1, 2), "and" => (Op::And, 3, 4),
                "<" => (Op::Lt, 5, 6), ">" => (Op::Gt, 5, 6), "<=" => (Op::Le, 5, 6), ">=" => (Op::Ge, 5, 6), "~=" => (Op::Ne, 5, 6), "==" => (Op::Eq, 5, 6),
                "|" => (Op::BOr, 7, 8), "~" => (Op::BXor, 9, 10), "&" => (Op::BAnd, 11, 12), "<<" => (Op::Shl, 13, 14), ">>" => (Op::Shr, 13, 14),
                ".." => (Op::Concat, 16, 15), "+" => (Op::Add, 17, 18), "-" => (Op::Sub, 17, 18),
                "*" => (Op::Mul, 19, 20), "/" => (Op::Div, 19, 20), "//" => (Op::IDiv, 19, 20), "%" => (Op::Mod, 19, 20), "^" => (Op::Pow, 24, 23),
                _ => break,
            };
            if lp < min { break; }
            let line = self.line();
            self.i += 1;
            self.deeper()?;
            let r = self.expr(rp)?;
            l = Expr::Bin(op, Box::new((l, r)), line);
        }
        self.depth = depth - 1;
        if self.is("&") || self.is("|") { if let Some(e) = self.slip() { return Err(e); } }
        Ok(l)
    }
}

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
