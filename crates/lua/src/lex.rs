//! From text to words: names, numbers, texts and signs, each with its line and
//! its place.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum T {
    Name(String), Str(Vec<u8>), Num(String), Sym(&'static str),
    /// `Hello {name}`: words, each with the code after it, its line and its place. Then the last words.
    Mix(Vec<(Vec<u8>, String, u32, u32)>, Vec<u8>),
    Eof,
}
/// A word, its line, and where it begins and ends.
pub(crate) type Tok = (T, u32, u32, u32);
/// For words that a template added and nobody wrote.
pub(crate) const NOWHERE: u32 = u32::MAX;

pub(crate) const WORDS: [&str; 22] = ["and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while"];
const SYMS: [&str; 42] = ["...", "..=", "//=", "+=", "-=", "*=", "/=", "%=", "^=", "!=", "..", "==", "~=", "<=", ">=", "<<", ">>", "//", "::", "+", "-", "*", "/", "%", "^", "#", "&", "~", "|", "<", ">", "=", "(", ")", "{", "}", "[", "]", ";", ":", ",", "."];

pub(crate) type R<X> = Result<X, String>;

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
pub(crate) fn lex(src: &str) -> R<Vec<Tok>> { lex_all(src, &mut vec![]) }
pub(crate) fn lex_all(src: &str, still: &mut Vec<(u32, u32)>) -> R<Vec<Tok>> {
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
