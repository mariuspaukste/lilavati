//! The packed document format, `.lila`: small, quick to read, one file.
//!
//! ```text
//! "LILA" version   header, 5 bytes
//! value            the document, without its large tables and pictures inline
//! crc32            of everything before it, little endian
//! ```
//!
//! A value starts with a tag byte. Text is stored once and referred to by
//! number after that, so property names cost a byte or two. Like JSON, and
//! unlike a fixed schema, it describes itself: a reader passes over fields it
//! doesn't know. Tables are columns: numbers as varint differences, words as a
//! dictionary with run lengths or bit-packed codes. Pictures are raw bytes.
use crate::column::Column;
use crate::data::{Cell, Table};
use crate::image::{base64, to_base64};
use crate::json::Json;
use std::collections::HashMap;
use std::rc::Rc;

pub const MAGIC: &[u8; 4] = b"LILA";
const VERSION: u8 = 1;

mod tag {
    pub const NULL: u8 = 0;
    pub const FALSE: u8 = 1;
    pub const TRUE: u8 = 2;
    pub const INT: u8 = 3;
    /// Tenths, hundredths or thousandths, which is what positions mostly are.
    pub const DECIMAL: u8 = 4;
    pub const FLOAT: u8 = 5;
    pub const TEXT: u8 = 6;
    pub const REF: u8 = 7;
    pub const LIST: u8 = 8;
    pub const MAP: u8 = 9;
    pub const PNG: u8 = 10;
    pub const JPEG: u8 = 11;
    pub const TABLE: u8 = 12;
}

pub fn is_packed(b: &[u8]) -> bool {
    b.starts_with(MAGIC)
}

pub fn pack(doc: &Json, tables: &[Rc<Table>]) -> Vec<u8> {
    let mut w = Writer { out: MAGIC.to_vec(), words: HashMap::new() };
    w.out.push(VERSION);
    w.value(doc);
    w.uint(tables.len() as u64);
    for t in tables {
        w.table(t);
    }
    let crc = crc32(&w.out);
    w.out.extend(crc.to_le_bytes());
    w.out
}

pub fn unpack(b: &[u8]) -> Result<(Json, Vec<Table>), String> {
    if !is_packed(b) || b.len() < 9 {
        return Err("this isn't a packed Lilavati document".into());
    }
    if b[4] > VERSION {
        return Err("this document was made by a newer version of Lilavati".into());
    }
    let (body, crc) = b.split_at(b.len() - 4);
    if crc32(body).to_le_bytes() != crc {
        return Err("the file is damaged or incomplete".into());
    }
    let mut r = Reader { b: body, i: 5, words: vec![], depth: 0 };
    let mut read = || {
        let doc = r.value()?;
        let n = r.len(1)?;
        let tables = (0..n).map(|_| r.table()).collect::<Option<Vec<_>>>()?;
        Some((doc, tables))
    };
    read().ok_or_else(|| "the file can't be read".into())
}

pub(crate) fn crc32(b: &[u8]) -> u32 {
    let mut c = !0u32;
    for x in b {
        c ^= *x as u32;
        for _ in 0..8 {
            c = c >> 1 ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        }
    }
    !c
}
fn zigzag(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}
fn unzigzag(v: u64) -> i64 {
    (v >> 1) as i64 ^ -((v & 1) as i64)
}
const EXACT: f64 = 9_007_199_254_740_992.0;
/// The smallest power of ten that makes every number whole and still exact.
fn scale(v: &[f64]) -> Option<u8> {
    (0..=4).find(|k| {
        let p = 10f64.powi(*k as i32);
        v.iter().filter(|n| !n.is_nan()).all(|n| {
            let s = (n * p).round();
            s.abs() < EXACT && (s / p).to_bits() == n.to_bits()
        })
    })
}

struct Writer {
    out: Vec<u8>,
    words: HashMap<String, u64>,
}

impl Writer {
    fn uint(&mut self, mut v: u64) {
        while v > 127 {
            self.out.push(v as u8 | 128);
            v >>= 7;
        }
        self.out.push(v as u8);
    }
    fn bytes(&mut self, b: &[u8]) {
        self.uint(b.len() as u64);
        self.out.extend_from_slice(b);
    }
    fn text(&mut self, s: &str) {
        if let Some(k) = self.words.get(s) {
            let k = *k;
            self.out.push(tag::REF);
            return self.uint(k);
        }
        self.words.insert(s.into(), self.words.len() as u64);
        self.out.push(tag::TEXT);
        self.bytes(s.as_bytes());
    }
    fn number(&mut self, n: f64) {
        match scale(&[n]) {
            Some(0) => {
                self.out.push(tag::INT);
                self.uint(zigzag(n as i64));
            }
            Some(k) => {
                self.out.extend([tag::DECIMAL, k]);
                self.uint(zigzag((n * 10f64.powi(k as i32)).round() as i64));
            }
            None => {
                self.out.push(tag::FLOAT);
                self.out.extend(n.to_le_bytes());
            }
        }
    }
    fn value(&mut self, j: &Json) {
        match j {
            Json::Null => self.out.push(tag::NULL),
            Json::Bool(b) => self.out.push(if *b { tag::TRUE } else { tag::FALSE }),
            Json::Num(n) => self.number(*n),
            Json::Str(s) => {
                for (t, head) in [(tag::PNG, "data:image/png;base64,"), (tag::JPEG, "data:image/jpeg;base64,")] {
                    if let Some(rest) = s.strip_prefix(head) {
                        let raw = base64(rest);
                        // Only when it comes back letter for letter.
                        if to_base64(&raw) == rest {
                            self.out.push(t);
                            return self.bytes(&raw);
                        }
                    }
                }
                self.text(s);
            }
            Json::Arr(a) => {
                self.out.push(tag::LIST);
                self.uint(a.len() as u64);
                a.iter().for_each(|v| self.value(v));
            }
            Json::Obj(o) => {
                self.out.push(tag::MAP);
                self.uint(o.len() as u64);
                for (k, v) in o {
                    self.text(k);
                    self.value(v);
                }
            }
        }
    }
    fn table(&mut self, t: &Table) {
        self.out.push(tag::TABLE);
        self.text(&t.name);
        self.text(&t.code);
        self.text(&t.url);
        self.uint(t.every as u64);
        // Computed rows are computed again on opening.
        let len = if t.code.is_empty() { t.len } else { 0 };
        self.uint(if t.code.is_empty() { t.cols.len() } else { 0 } as u64);
        self.uint(len as u64);
        if t.code.is_empty() {
            for (name, c) in t.cols.iter().zip(&t.columns) {
                self.text(name);
                self.column(c);
            }
        }
    }
    fn column(&mut self, c: &Column) {
        match c {
            Column::Num(v) => {
                let gaps = v.iter().any(|n| n.is_nan());
                let k = scale(v);
                self.out.push(k.unwrap_or(9) | (gaps as u8) << 4);
                if gaps {
                    let bits: Vec<u32> = v.iter().map(|n| n.is_nan() as u32).collect();
                    self.bits(&bits, 1);
                }
                let mut last = 0i64;
                for n in v.iter().filter(|n| !n.is_nan()) {
                    match k {
                        Some(k) => {
                            let s = (n * 10f64.powi(k as i32)).round() as i64;
                            self.uint(zigzag(s - last));
                            last = s;
                        }
                        None => self.out.extend(n.to_le_bytes()),
                    }
                }
            }
            Column::Text { words, codes } => {
                let mut runs: Vec<(u32, u64)> = vec![];
                for c in codes {
                    match runs.last_mut() {
                        Some((k, n)) if k == c => *n += 1,
                        _ => runs.push((*c, 1)),
                    }
                }
                let width = 32 - (words.len().max(1) as u32 - 1).leading_zeros();
                let packed = codes.len() * width as usize / 8;
                let by_runs = runs.len() * 2 < packed;
                self.out.push(if by_runs { 32 } else { 33 });
                self.uint(words.len() as u64);
                words.iter().for_each(|w| self.bytes(w.as_bytes()));
                if by_runs {
                    self.uint(runs.len() as u64);
                    for (k, n) in runs {
                        self.uint(k as u64);
                        self.uint(n);
                    }
                } else {
                    self.bits(codes, width);
                }
            }
            Column::Mixed(v) => {
                self.out.push(34);
                v.iter().for_each(|c| self.value(&c.to_json()));
            }
        }
    }
    fn bits(&mut self, v: &[u32], width: u32) {
        let (mut acc, mut n) = (0u64, 0);
        for x in v {
            acc |= (*x as u64) << n;
            n += width;
            while n >= 8 {
                self.out.push(acc as u8);
                acc >>= 8;
                n -= 8;
            }
        }
        if n > 0 {
            self.out.push(acc as u8);
        }
    }
}

/// Every read is checked: a file may come from anywhere.
struct Reader<'a> {
    b: &'a [u8],
    i: usize,
    words: Vec<String>,
    depth: u32,
}

impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        self.i += 1;
        self.b.get(self.i - 1).copied()
    }
    fn uint(&mut self) -> Option<u64> {
        let mut v = 0;
        for s in (0..64).step_by(7) {
            let b = self.byte()?;
            v |= ((b & 127) as u64) << s;
            if b < 128 {
                return Some(v);
            }
        }
        None
    }
    /// A count of things that take at least `size` bytes each, so a damaged
    /// count can't ask for more memory than the file could fill.
    fn len(&mut self, size: usize) -> Option<usize> {
        let n = usize::try_from(self.uint()?).ok()?;
        (n.checked_mul(size)? <= self.b.len() - self.i.min(self.b.len())).then_some(n)
    }
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let r = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(r)
    }
    fn bytes(&mut self) -> Option<&[u8]> {
        let n = self.len(1)?;
        self.take(n)
    }
    fn string(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?.to_vec()).ok()
    }
    fn text(&mut self) -> Option<String> {
        match self.byte()? {
            tag::TEXT => {
                let s = self.string()?;
                self.words.push(s.clone());
                Some(s)
            }
            tag::REF => {
                let k = usize::try_from(self.uint()?).ok()?;
                self.words.get(k).cloned()
            }
            _ => None,
        }
    }
    fn float(&mut self) -> Option<f64> {
        Some(f64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn value(&mut self) -> Option<Json> {
        self.depth += 1;
        if self.depth > 64 {
            return None;
        }
        let v = match *self.b.get(self.i)? {
            tag::TEXT | tag::REF => Json::Str(self.text()?),
            t => {
                self.i += 1;
                match t {
                    tag::NULL => Json::Null,
                    tag::FALSE => Json::Bool(false),
                    tag::TRUE => Json::Bool(true),
                    tag::INT => Json::Num(unzigzag(self.uint()?) as f64),
                    tag::DECIMAL => {
                        let k = self.byte()?.min(9);
                        Json::Num(unzigzag(self.uint()?) as f64 / 10f64.powi(k as i32))
                    }
                    tag::FLOAT => Json::Num(self.float()?),
                    tag::PNG => Json::Str(format!("data:image/png;base64,{}", to_base64(self.bytes()?))),
                    tag::JPEG => Json::Str(format!("data:image/jpeg;base64,{}", to_base64(self.bytes()?))),
                    tag::LIST => {
                        let n = self.len(1)?;
                        Json::Arr((0..n).map(|_| self.value()).collect::<Option<_>>()?)
                    }
                    tag::MAP => {
                        let n = self.len(2)?;
                        Json::Obj((0..n).map(|_| Some((self.text()?, self.value()?))).collect::<Option<_>>()?)
                    }
                    _ => return None,
                }
            }
        };
        self.depth -= 1;
        Some(v)
    }
    fn table(&mut self) -> Option<Table> {
        if self.byte()? != tag::TABLE {
            return None;
        }
        let (name, code, url) = (self.text()?, self.text()?, self.text()?);
        let every = u32::try_from(self.uint()?).ok()?;
        let cols = self.len(2)?;
        let len = usize::try_from(self.uint()?).ok()?;
        // Runs can hold many rows in few bytes. This is far above any real table.
        if len > 50_000_000 {
            return None;
        }
        let mut t = Table::from_columns(&name, vec![], vec![]);
        for _ in 0..cols {
            t.cols.push(self.text()?);
            let c = self.column(len)?;
            t.columns.push(c);
        }
        (t.len, t.code, t.url, t.every) = (len, code.as_str().into(), url.as_str().into(), every);
        Some(t)
    }
    fn column(&mut self, len: usize) -> Option<Column> {
        let t = self.byte()?;
        Some(match t {
            32 | 33 => {
                let n = self.len(1)?;
                let words = (0..n).map(|_| Some(Rc::from(self.string()?))).collect::<Option<Vec<Rc<str>>>>()?;
                let codes = if t == 32 {
                    let runs = self.len(2)?;
                    let mut v = vec![];
                    for _ in 0..runs {
                        let (k, n) = (self.uint()? as u32, usize::try_from(self.uint()?).ok()?);
                        if n > len - v.len() {
                            return None;
                        }
                        v.resize(v.len() + n, k);
                    }
                    v
                } else {
                    self.bits(len, 32 - (words.len().max(1) as u32 - 1).leading_zeros())?
                };
                if codes.len() != len || codes.iter().any(|c| *c as usize >= words.len()) {
                    return None;
                }
                Column::Text { words, codes }
            }
            34 => Column::Mixed((0..len).map(|_| Some(Cell::from_json(&self.value()?))).collect::<Option<_>>()?),
            t if t < 32 => {
                let gaps = if t & 16 != 0 { self.bits(len, 1)? } else { vec![] };
                let k = t & 15;
                let p = 10f64.powi(k as i32);
                let mut last = 0i64;
                let mut v = Vec::with_capacity(len.min(self.b.len()));
                for r in 0..len {
                    v.push(if gaps.get(r) == Some(&1) {
                        f64::NAN
                    } else if k == 9 {
                        self.float()?
                    } else {
                        last = last.wrapping_add(unzigzag(self.uint()?));
                        last as f64 / p
                    });
                }
                Column::Num(v)
            }
            _ => return None,
        })
    }
    fn bits(&mut self, len: usize, width: u32) -> Option<Vec<u32>> {
        if width == 0 {
            return Some(vec![0; len]);
        }
        let b = self.take((len.checked_mul(width as usize)?).div_ceil(8))?;
        let (mut acc, mut n, mut i) = (0u64, 0, 0);
        let mask = (1u64 << width) - 1;
        Some((0..len).map(|_| {
            while n < width {
                acc |= (b[i] as u64) << n;
                i += 1;
                n += 8;
            }
            let v = (acc & mask) as u32;
            acc >>= width;
            n -= width;
            v
        }).collect())
    }
}
