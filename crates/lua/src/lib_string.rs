//! The library `string`, with its patterns and `format`.
use crate::stdlib::*;
use crate::*;

fn bytes<H>(l: &mut Lua<H>, a: &[Value], i: usize) -> Result<Str> {
    match arg(a, i) {
        Value::Str(s) => Ok(s.clone()),
        v @ (Value::Int(_) | Value::Num(_)) => l.tostr(v),
        v => Err(format!("argument {} must be a string, not {}", i + 1, v.type_name()).into()),
    }
}
/// Lua's 1-based, possibly negative range to a slice range.
fn range(i: i64, j: i64, n: usize) -> (usize, usize) {
    let n = n as i64;
    let i = if i < 0 { (n + i + 1).max(1) } else { i.max(1) };
    let j = if j < 0 { n + j + 1 } else { j.min(n) };
    if i > j { (0, 0) } else { (i as usize - 1, j as usize) }
}
fn string(b: Vec<u8>) -> Value { Value::Str(b.into()) }

pub(crate) fn open<H>(l: &mut Lua<H>) -> TableRef {
    let t = module(l, "string", &[
        ("len", |l, a| Ok(Value::Int(bytes(l, a, 0)?.len() as i64).into())),
        ("sub", |l, a| { let s = bytes(l, a, 0)?; let (i, j) = range(opt(a, 1, 1)?, opt(a, 2, -1)?, s.len()); l.alloc(j - i)?; Ok(string(s[i..j].to_vec()).into()) }),
        ("upper", |l, a| Ok(Value::from(String::from_utf8_lossy(&bytes(l, a, 0)?).to_uppercase()).into())),
        ("lower", |l, a| Ok(Value::from(String::from_utf8_lossy(&bytes(l, a, 0)?).to_lowercase()).into())),
        ("reverse", |l, a| { let mut v = bytes(l, a, 0)?.to_vec(); v.reverse(); Ok(string(v).into()) }),
        ("rep", |l, a| {
            let s = bytes(l, a, 0)?;
            let n = usize::try_from(int(a, 1)?.max(0)).unwrap_or(usize::MAX);
            let sep = if arg(a, 2).is_nil() { "".as_bytes().into() } else { bytes(l, a, 2)? };
            l.alloc(n.saturating_mul(s.len() + sep.len()))?;
            let mut v = vec![];
            for i in 0..if s.len() + sep.len() == 0 { 0 } else { n } { if i > 0 { v.extend_from_slice(&sep); } v.extend_from_slice(&s); }
            Ok(string(v).into())
        }),
        ("byte", |l, a| { let s = bytes(l, a, 0)?; let i = opt(a, 1, 1)?; let (i, j) = range(i, opt(a, 2, i)?, s.len()); Ok(Vals::Many(s[i..j].iter().map(|b| Value::Int(*b as i64)).collect())) }),
        ("char", |_, a| { let mut v = vec![]; for i in 0..a.len() { v.push(u8::try_from(int(a, i)?).map_err(|_| Error::from("char: value out of range"))?); } Ok(string(v).into()) }),
        ("format", |l, a| { let r = format(l, a)?; l.alloc(r.len())?; Ok(string(r).into()) }),
        ("find", |l, a| find(l, a, true)),
        ("match", |l, a| find(l, a, false)),
        ("gmatch", |l, a| {
            // The walk's state lives in a callable table.
            let (s, p) = (bytes(l, a, 0)?, bytes(l, a, 1)?);
            let (t, m) = (l.table(), l.table());
            let from = opt(a, 2, 1)?;
            let from = if from < 0 { (s.len() as i64 + from).max(0) } else { (from - 1).max(0) };
            for (i, v) in [Value::Str(s), Value::Str(p), Value::Int(from), Value::Int(-1)].into_iter().enumerate() { t.borrow_mut().set(&Value::Int(i as i64 + 1), v); }
            let f = l.native_once("gmatch", |l, a| {
                let t = tab(a, 0)?;
                let (s, p, mut at, last) = { let t = t.borrow(); (t.arr[0].clone(), t.arr[1].clone(), t.arr[2].int().unwrap_or(0) as usize, t.arr[3].int().unwrap_or(-1)) };
                let (Value::Str(s), Value::Str(p)) = (s, p) else { return Ok(Value::Nil.into()) };
                while at <= s.len() {
                    let mut m = M::new(&s, &p);
                    let e = m.run(at, 0)?;
                    l.step(1 + m.work / 16)?;
                    // An empty match right after another one doesn't count, so the walk always ends.
                    if let Some(e) = e.filter(|e| *e as i64 != last) {
                        for i in [2, 3] { t.borrow_mut().arr[i] = Value::Int(e as i64); }
                        return Ok(Vals::Many(m.captures(at, e)));
                    }
                    at += 1;
                }
                Ok(Value::Nil.into())
            });
            m.borrow_mut().set_str("__call", f);
            t.borrow_mut().meta = Some(m);
            Ok(Value::Table(t).into())
        }),
        ("gsub", |l, a| {
            let (s, p) = (bytes(l, a, 0)?, bytes(l, a, 1)?);
            let r = arg(a, 2).clone();
            let max = opt(a, 3, i64::MAX)?;
            let (anchor, pat) = match p.strip_prefix(b"^") { Some(r) => (true, r), None => (false, &p[..]) };
            let (mut out, mut at, mut n) = (vec![], 0, 0);
            // An empty match right after another one doesn't count.
            let mut last = None;
            while at <= s.len() && n < max {
                let mut m = M::new(&s, pat);
                let e = m.run(at, 0)?;
                l.step(1 + m.work / 16)?;
                if let Some(e) = e.filter(|e| Some(*e) != last) {
                    n += 1;
                    last = Some(e);
                    let caps = m.captures(at, e);
                    let v = match &r {
                        Value::Str(t) => {
                            let mut o = vec![];
                            let mut i = 0;
                            while i < t.len() {
                                if t[i] == b'%' {
                                    i += 1;
                                    match t.get(i) {
                                        Some(b'0') => o.extend_from_slice(&s[at..e]),
                                        Some(d @ b'1'..=b'9') => { let c = caps.get((d - b'1') as usize).ok_or("gsub: no such capture")?; let c = l.tostr(c)?; o.extend_from_slice(&c); }
                                        Some(b'%') => o.push(b'%'),
                                        _ => return Err("gsub: bad % in the replacement".into()),
                                    }
                                } else { o.push(t[i]); }
                                i += 1;
                            }
                            string(o)
                        }
                        Value::Table(_) => l.index(&r, &caps[0])?,
                        f @ (Value::Func(_) | Value::Native(_)) => l.call(f, &caps)?.into_iter().next().unwrap_or(Value::Nil),
                        Value::Int(_) | Value::Num(_) => r.clone(),
                        _ => return Err("gsub: the replacement must be a string, table or function".into()),
                    };
                    if v.truthy() { let v = l.tostr(&v)?; l.alloc(v.len())?; out.extend_from_slice(&v); } else { out.extend_from_slice(&s[at..e]); }
                    at = e;
                } else { if at < s.len() { out.push(s[at]); } at += 1; }
                if anchor { break; }
            }
            if at < s.len() { out.extend_from_slice(&s[at..]); }
            l.alloc(out.len())?;
            Ok(Vals::Many(vec![string(out), Value::Int(n)]))
        }),
    ]);
    t.borrow_mut().set_str("__index", Value::Table(t.clone()));
    t
}

impl<H> Lua<H> {
    pub(crate) fn native_once(&mut self, key: &str, f: Native<H>) -> Value {
        let v = self.hidden.borrow().get_str(key);
        if !v.is_nil() { return v; }
        let v = self.native(f);
        self.hidden.borrow_mut().set_str(key, v.clone());
        v
    }
}

fn find<H>(l: &mut Lua<H>, a: &[Value], pos: bool) -> Result<Vals> {
    let (s, p) = (bytes(l, a, 0)?, bytes(l, a, 1)?);
    let i = opt(a, 2, 1)?;
    let mut at = if i < 0 { (s.len() as i64 + i).max(0) } else { (i - 1).clamp(0, s.len() as i64 + 1) } as usize;
    if at > s.len() { return Ok(Value::Nil.into()); }
    if pos && (arg(a, 3).truthy() || !p.iter().any(|c| b"^$*+?.([%-".contains(c))) {
        l.step(s.len() as u64 / 16)?;
        let hit = if p.is_empty() { Some(0) } else { s[at..].windows(p.len()).position(|w| w == &p[..]) };
        return Ok(hit.map_or(Value::Nil.into(), |k| Vals::Many(vec![Value::Int((at + k + 1) as i64), Value::Int((at + k + p.len()) as i64)])));
    }
    let (anchor, pat) = match p.strip_prefix(b"^") { Some(r) => (true, r), None => (false, &p[..]) };
    while at <= s.len() {
        let mut m = M::new(&s, pat);
        let e = m.run(at, 0)?;
        l.step(1 + m.work / 16)?;
        if let Some(e) = e {
            let mut c = if pos && m.caps.is_empty() { vec![] } else { m.captures(at, e) };
            if pos { c.splice(0..0, [Value::Int(at as i64 + 1), Value::Int(e as i64)]); }
            return Ok(Vals::Many(c));
        }
        if anchor { break; }
        at += 1;
    }
    Ok(Value::Nil.into())
}

/// Lua pattern matching.
struct M<'a> { s: &'a [u8], p: &'a [u8], caps: Vec<(usize, isize)>, depth: u32, work: u64 }
const OPEN: isize = -1;
const POS: isize = -2;

impl<'a> M<'a> {
    fn new(s: &'a [u8], p: &'a [u8]) -> M<'a> { M { s, p, caps: vec![], depth: 0, work: 0 } }
    fn captures(&self, a: usize, e: usize) -> Vec<Value> {
        if self.caps.is_empty() { return vec![string(self.s[a..e].to_vec())]; }
        self.caps.iter().map(|(st, n)| if *n == POS { Value::Int(*st as i64 + 1) } else { string(self.s[*st..*st + (*n).max(0) as usize].to_vec()) }).collect()
    }
    fn class_end(&self, mut p: usize) -> Result<usize> {
        let c = self.p[p];
        p += 1;
        if c == b'%' { return if p < self.p.len() { Ok(p + 1) } else { Err("pattern ends with %".into()) }; }
        if c == b'[' {
            if self.p.get(p) == Some(&b'^') { p += 1; }
            loop {
                match self.p.get(p) { None => return Err("pattern is missing ]".into()), Some(b'%') if p + 1 < self.p.len() => p += 2, Some(b'%') => return Err("pattern is missing ]".into()), _ => p += 1 }
                if self.p.get(p) == Some(&b']') { return Ok(p + 1); }
            }
        }
        Ok(p)
    }
    fn single(&self, s: usize, p: usize, ep: usize) -> bool {
        let Some(&c) = self.s.get(s) else { return false };
        match self.p[p] {
            b'.' => true,
            b'%' => class(c, self.p[p + 1]),
            b'[' => self.in_set(c, p, ep),
            x => x == c,
        }
    }
    fn in_set(&self, c: u8, p: usize, ep: usize) -> bool {
        let mut i = p + 1;
        let not = self.p[i] == b'^';
        if not { i += 1; }
        let end = ep - 1;
        let mut hit = false;
        while i < end {
            if self.p[i] == b'%' { hit |= class(c, self.p[i + 1]); i += 2; }
            else if i + 2 < end && self.p[i + 1] == b'-' { hit |= self.p[i] <= c && c <= self.p[i + 2]; i += 3; }
            else { hit |= self.p[i] == c; i += 1; }
        }
        hit != not
    }
    fn run(&mut self, mut s: usize, mut p: usize) -> Result<Option<usize>> {
        self.depth += 1;
        if self.depth > 180 { return Err("pattern is too complex".into()); }
        let r = loop {
            self.work += 1;
            if self.work > 5_000_000 { return Err("pattern took too long".into()); }
            if p == self.p.len() { break Some(s); }
            match self.p[p] {
                b'(' => {
                    let pos = self.p.get(p + 1) == Some(&b')');
                    self.caps.push((s, if pos { POS } else { OPEN }));
                    let r = self.run(s, p + if pos { 2 } else { 1 })?;
                    if r.is_none() { self.caps.pop(); }
                    break r;
                }
                b')' => {
                    let i = self.caps.iter().rposition(|c| c.1 == OPEN).ok_or("pattern has a stray )")?;
                    self.caps[i].1 = (s - self.caps[i].0) as isize;
                    let r = self.run(s, p + 1)?;
                    if r.is_none() { self.caps[i].1 = OPEN; }
                    break r;
                }
                b'$' if p + 1 == self.p.len() => break if s == self.s.len() { Some(s) } else { None },
                b'%' if self.p.get(p + 1) == Some(&b'b') => {
                    let (Some(&x), Some(&y)) = (self.p.get(p + 2), self.p.get(p + 3)) else { return Err("%b needs two characters".into()) };
                    if self.s.get(s) != Some(&x) { break None; }
                    let (mut n, mut i) = (1, s + 1);
                    while i < self.s.len() && n > 0 { let c = self.s[i]; if c == y { n -= 1 } else if c == x { n += 1 } i += 1; }
                    if n > 0 { break None; }
                    s = i;
                    p += 4;
                    continue;
                }
                // Where a set begins: the character before isn't in it, the one here is.
                b'%' if self.p.get(p + 1) == Some(&b'f') => {
                    p += 2;
                    if self.p.get(p) != Some(&b'[') { return Err("%f needs a set in [ ] after it".into()); }
                    let ep = self.class_end(p)?;
                    let before = if s == 0 { 0 } else { self.s[s - 1] };
                    if self.in_set(before, p, ep) || !self.in_set(self.s.get(s).copied().unwrap_or(0), p, ep) { break None; }
                    p = ep;
                    continue;
                }
                b'%' if self.p.get(p + 1).is_some_and(|c| c.is_ascii_digit()) => {
                    let &(st, n) = self.caps.get((self.p[p + 1] as usize).wrapping_sub(b'1' as usize)).ok_or("no such capture")?;
                    let c = &self.s[st..st + n.max(0) as usize];
                    if !self.s[s..].starts_with(c) { break None; }
                    s += c.len();
                    p += 2;
                    continue;
                }
                _ => {}
            }
            let ep = self.class_end(p)?;
            match self.p.get(ep) {
                Some(b'?') => {
                    if self.single(s, p, ep) { if let Some(e) = self.run(s + 1, ep + 1)? { break Some(e); } }
                    p = ep + 1;
                }
                Some(q @ (b'*' | b'+')) => {
                    let mut n = 0;
                    while self.single(s + n, p, ep) { n += 1; }
                    self.work += n as u64;
                    let min = (*q == b'+') as usize;
                    let mut r = None;
                    loop {
                        if n < min { break; }
                        r = self.run(s + n, ep + 1)?;
                        if r.is_some() || n == 0 { break; }
                        n -= 1;
                    }
                    break r;
                }
                Some(b'-') => {
                    break loop {
                        if let Some(e) = self.run(s, ep + 1)? { break Some(e); }
                        if !self.single(s, p, ep) { break None; }
                        s += 1;
                    };
                }
                _ => { if !self.single(s, p, ep) { break None; } s += 1; p = ep; }
            }
        };
        self.depth -= 1;
        Ok(r)
    }
}

fn class(c: u8, k: u8) -> bool {
    let r = match k.to_ascii_lowercase() {
        b'a' => c.is_ascii_alphabetic(), b'd' => c.is_ascii_digit(), b'l' => c.is_ascii_lowercase(), b's' => c.is_ascii_whitespace() || c == 11, b'u' => c.is_ascii_uppercase(),
        b'w' => c.is_ascii_alphanumeric(), b'x' => c.is_ascii_hexdigit(), b'p' => c.is_ascii_punctuation(), b'c' => c.is_ascii_control(), b'g' => c.is_ascii_graphic(), b'z' => c == 0,
        _ => return c == k,
    };
    r != k.is_ascii_uppercase()
}

/// C's %g.
pub(crate) fn general(n: f64, prec: usize, alt: bool) -> String {
    if n == 0.0 { return if n.is_sign_negative() { "-0".into() } else { "0".into() }; }
    let p = prec.max(1);
    let e = format!("{:.*e}", p - 1, n);
    let (m, x) = e.split_once('e').unwrap();
    let x: i32 = x.parse().unwrap();
    let trim = |s: &str| if s.contains('.') && !alt { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() };
    if x < -4 || x >= p as i32 { format!("{}e{}{:02}", trim(m), if x < 0 { '-' } else { '+' }, x.abs()) } else { trim(&format!("{:.*}", (p as i32 - 1 - x).max(0) as usize, n)) }
}

fn format<H>(l: &mut Lua<H>, a: &[Value]) -> Result<Vec<u8>> {
    let f = bytes(l, a, 0)?;
    let mut out = vec![];
    let (mut i, mut n) = (0, 0);
    while i < f.len() {
        if f[i] != b'%' { out.push(f[i]); i += 1; continue; }
        i += 1;
        if f.get(i) == Some(&b'%') { out.push(b'%'); i += 1; continue; }
        let (mut left, mut zero, mut plus, mut space, mut alt) = (false, false, false, false, false);
        while let Some(c) = f.get(i) { match c { b'-' => left = true, b'0' => zero = true, b'+' => plus = true, b' ' => space = true, b'#' => alt = true, _ => break } i += 1; }
        let digits = |i: &mut usize| { let mut v = None; while let Some(d) = f.get(*i).filter(|c| c.is_ascii_digit()) { v = Some(v.unwrap_or(0usize) * 10 + (d - b'0') as usize); *i += 1; if v > Some(999) { break; } } v };
        let width = digits(&mut i).unwrap_or(0);
        let prec = if f.get(i) == Some(&b'.') { i += 1; Some(digits(&mut i).unwrap_or(0)) } else { None };
        if width > 999 || prec > Some(99) { return Err("format: width or precision too large".into()); }
        let c = *f.get(i).ok_or("format: the string ends inside a %")?;
        i += 1;
        n += 1;
        if n >= a.len() { return Err(format!("format: argument {n} is missing").into()); }
        let sign = |neg: bool, s: String| if neg { format!("-{s}") } else if plus { format!("+{s}") } else if space { format!(" {s}") } else { s };
        let mut numeric = true;
        let body: Vec<u8> = match c {
            b'd' | b'i' => { let v = int(a, n)?; let mut s = v.unsigned_abs().to_string(); if let Some(p) = prec { while s.len() < p { s.insert(0, '0'); } } sign(v < 0, s).into() }
            b'u' => (int(a, n)? as u64).to_string().into(),
            b'x' => format!("{}{:x}", if alt { "0x" } else { "" }, int(a, n)?).into(),
            b'X' => format!("{}{:X}", if alt { "0X" } else { "" }, int(a, n)?).into(),
            b'o' => format!("{}{:o}", if alt { "0" } else { "" }, int(a, n)?).into(),
            b'c' => { numeric = false; vec![int(a, n)? as u8] }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => {
                let v = num(a, n)?;
                let m = v.abs();
                let p = prec.unwrap_or(6);
                let s = if !v.is_finite() { zero = false; if v.is_nan() { "nan".into() } else { "inf".into() } } else {
                    match c.to_ascii_lowercase() {
                        b'f' => format!("{m:.p$}"),
                        b'e' => { let s = format!("{m:.p$e}"); let (x, e) = s.split_once('e').unwrap(); let e: i32 = e.parse().unwrap(); format!("{x}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs()) }
                        _ => general(m, p, alt),
                    }
                };
                let s = sign(v.is_sign_negative() && !v.is_nan(), s);
                if c.is_ascii_uppercase() { s.to_uppercase().into() } else { s.into() }
            }
            b's' => { numeric = false; let s = l.tostr(&a[n])?; s[..prec.unwrap_or(s.len()).min(s.len())].to_vec() }
            b'q' if !matches!(a[n], Value::Str(_)) => {
                numeric = false;
                match &a[n] {
                    Value::Table(_) | Value::Func(_) | Value::Native(_) => return Err("format: %q takes text, numbers, true, false and nil".into()),
                    Value::Num(v) if v.is_nan() => b"(0/0)".to_vec(),
                    Value::Num(v) if v.is_infinite() => if *v > 0.0 { b"1e9999".to_vec() } else { b"-1e9999".to_vec() },
                    Value::Int(i64::MIN) => b"0x8000000000000000".to_vec(),
                    v => l.tostr(v)?.to_vec(),
                }
            }
            b'q' => {
                numeric = false;
                let mut o = vec![b'"'];
                for b in bytes(l, a, n)?.iter() { match b { b'"' | b'\\' => o.extend([b'\\', *b]), b'\n' => o.extend(b"\\\n"), b'\r' => o.extend(b"\\13"), 0 => o.extend(b"\\000"), b => o.push(*b) } }
                o.push(b'"');
                o
            }
            c => return Err(format!("format: unknown option %{}", c as char).into()),
        };
        // Pad by characters, so accented text lines up too.
        let len = String::from_utf8_lossy(&body).chars().count();
        let pad = width.saturating_sub(len);
        if left { out.extend(body); out.extend(std::iter::repeat_n(b' ', pad)); }
        else if zero && numeric { let k = matches!(body.first(), Some(b'-' | b'+' | b' ')) as usize; out.extend(&body[..k]); out.extend(std::iter::repeat_n(b'0', pad)); out.extend(&body[k..]); }
        else { out.extend(std::iter::repeat_n(b' ', pad)); out.extend(body); }
    }
    Ok(out)
}
