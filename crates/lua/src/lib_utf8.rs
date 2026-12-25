//! The library `utf8`.
use crate::parse::put_char;
use crate::stdlib::*;
use crate::*;

fn text(a: &[Value]) -> Result<Str> {
    match arg(a, 0) { Value::Str(s) => Ok(s.clone()), v => Err(format!("argument 1 must be a string, not {}", v.type_name()).into()) }
}
fn inside(b: Option<&u8>) -> bool { b.is_some_and(|b| b & 0xC0 == 0x80) }

/// The character at a byte and how many bytes it takes.
fn read(s: &[u8], lax: bool) -> Option<(u32, usize)> {
    let c = *s.first()? as u32;
    if c < 0x80 { return Some((c, 1)); }
    let more = (c as u8).leading_ones() as usize;
    if !(2..=6).contains(&more) { return None; }
    let mut v = c & (0x7F >> more);
    for i in 1..more { if !inside(s.get(i)) { return None; } v = v << 6 | s[i] as u32 & 0x3F; }
    let least = [0, 0, 0x80, 0x800, 0x1_0000, 0x20_0000, 0x400_0000][more];
    (v >= least && (lax || char::from_u32(v).is_some())).then_some((v, more))
}

pub(crate) fn open<H>(l: &mut Lua<H>) {
    let t = module(l, "utf8", &[
        ("char", |_, a| {
            let mut v = vec![];
            for i in 0..a.len() { put_char(&mut v, u32::try_from(int(a, i)?).ok().filter(|c| *c < 1 << 31).ok_or("utf8.char: value out of range")?); }
            Ok(Value::Str(v.into()).into())
        }),
        // How many characters, or nothing and the byte that is wrong.
        ("len", |l, a| {
            let s = text(a)?;
            let n = s.len() as i64;
            let (i, j) = (place(opt(a, 1, 1)?, n), place(opt(a, 2, -1)?, n));
            if i < 1 || i > n + 1 { return Err("utf8.len: initial position is out of bounds".into()); }
            if j > n { return Err("utf8.len: final position is out of bounds".into()); }
            l.step(s.len() as u64 / 16)?;
            let (mut at, mut count) = (i as usize - 1, 0);
            while (at as i64) < j {
                let Some((_, k)) = read(&s[at..], arg(a, 3).truthy()) else { return Ok(Vals::Many(vec![Value::Nil, Value::Int(at as i64 + 1)])) };
                at += k;
                count += 1;
            }
            Ok(Value::Int(count).into())
        }),
        ("codepoint", |l, a| {
            let s = text(a)?;
            let n = s.len() as i64;
            let i = place(opt(a, 1, 1)?, n);
            let j = place(opt(a, 2, i)?, n);
            if i < 1 || j > n { return Err("utf8.codepoint: position is out of bounds".into()); }
            l.alloc(16 * (j - i + 1).max(0) as usize)?;
            let (mut at, mut v) = (i as usize - 1, vec![]);
            while (at as i64) < j {
                let (c, k) = read(&s[at..], arg(a, 3).truthy()).ok_or("invalid UTF-8 code")?;
                v.push(Value::Int(c as i64));
                at += k;
            }
            Ok(Vals::Many(v))
        }),
        // The byte where the n-th character from a position starts.
        ("offset", |_, a| {
            let s = text(a)?;
            let len = s.len() as i64;
            let mut n = int(a, 1)?;
            let mut i = place(opt(a, 2, if n >= 0 { 1 } else { len + 1 })?, len) - 1;
            if i < 0 || i > len { return Err("utf8.offset: position is out of bounds".into()); }
            let cont = |i: i64| inside(s.get(i as usize));
            if n == 0 {
                while i > 0 && cont(i) { i -= 1; }
                return Ok(Value::Int(i + 1).into());
            }
            if cont(i) { return Err("utf8.offset: the position is inside a character".into()); }
            while n < 0 && i > 0 { i -= 1; while i > 0 && cont(i) { i -= 1; } n += 1; }
            if n > 0 { n -= 1; while n > 0 && i < len { i += 1; while cont(i) { i += 1; } n -= 1; } }
            Ok(if n == 0 { Value::Int(i + 1) } else { Value::Nil }.into())
        }),
        ("codes", |l, a| {
            let s = text(a)?;
            let next = if arg(a, 1).truthy() { l.native_once("codes_lax", |_, a| next(a, true)) } else { l.native_once("codes", |_, a| next(a, false)) };
            Ok(Vals::Many(vec![next, Value::Str(s), Value::Int(0)]))
        }),
    ]);
    t.borrow_mut().set_str("charpattern", Value::Str(b"[\0-\x7F\xC2-\xFD][\x80-\xBF]*".as_slice().into()));
}
/// A place counted from the end becomes one from the start.
fn place(i: i64, n: i64) -> i64 { if i >= 0 { i } else if -i > n { 0 } else { n + i + 1 } }
fn next(a: &[Value], lax: bool) -> Result<Vals> {
    let s = text(a)?;
    let mut i = int(a, 1)?.max(0) as usize;
    while i > 0 && inside(s.get(i)) { i += 1; }
    if i >= s.len() { return Ok(Value::Nil.into()); }
    let (c, k) = read(&s[i..], lax).filter(|(_, k)| !inside(s.get(i + k))).ok_or("invalid UTF-8 code")?;
    let _ = k;
    Ok(Vals::Many(vec![Value::Int(i as i64 + 1), Value::Int(c as i64)]))
}
