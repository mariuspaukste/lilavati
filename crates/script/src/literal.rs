//! Reads a document that is plain data: `return { ... }` with nothing but
//! tables, text, numbers, true and false. That is what we save. Such a file
//! is read straight into values, without running anything, which is quicker
//! and leaves nothing to abuse. Everything else is left to the interpreter.
use lilavati_core::json::Json;
use std::collections::HashSet;

/// None when the file needs the interpreter, or has a mistake it should name.
pub fn read(src: &str) -> Option<Json> {
    values(src, false)
}
/// `mixed` reads { "Quote", text = "…" } too: what has no name gets its number for one.
pub fn values(src: &str, mixed: bool) -> Option<Json> {
    let mut r = Reader { b: src.as_bytes(), s: src, i: 0, mixed };
    r.space()?;
    if !r.word("return") {
        return None;
    }
    r.space()?;
    let v = r.table(0)?;
    r.space()?;
    r.eat(b';');
    r.space()?;
    (r.i == r.b.len()).then_some(v)
}

struct Reader<'a> {
    b: &'a [u8],
    s: &'a str,
    i: usize,
    mixed: bool,
}

impl Reader<'_> {
    fn peek(&self) -> u8 {
        self.b.get(self.i).copied().unwrap_or(0)
    }
    fn eat(&mut self, c: u8) -> bool {
        let y = self.peek() == c && self.i < self.b.len();
        self.i += y as usize;
        y
    }
    /// A whole word, not the start of a longer one.
    fn word(&mut self, w: &str) -> bool {
        let end = self.i + w.len();
        let y = self.b[self.i.min(self.b.len())..].starts_with(w.as_bytes()) && !self.b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
        if y {
            self.i = end;
        }
        y
    }
    fn space(&mut self) -> Option<()> {
        loop {
            while self.peek().is_ascii_whitespace() {
                self.i += 1;
            }
            if !self.b[self.i.min(self.b.len())..].starts_with(b"--") {
                return Some(());
            }
            self.i += 2;
            if self.peek() == b'[' && matches!(self.b.get(self.i + 1), Some(b'[' | b'=')) {
                self.long()?;
            } else {
                while self.i < self.b.len() && self.peek() != b'\n' {
                    self.i += 1;
                }
            }
        }
    }
    /// [[text]] or [==[text]==]. A line break right after the opening is dropped.
    fn long(&mut self) -> Option<String> {
        self.i += 1;
        let from = self.i;
        while self.eat(b'=') {}
        let close = format!("]{}]", "=".repeat(self.i - from));
        if !self.eat(b'[') {
            return None;
        }
        let rest = &self.s[self.i..];
        let end = rest.find(&close)?;
        self.i += end + close.len();
        let t = &rest[..end];
        // The interpreter has rules of its own for these.
        (!t.contains('\r')).then(|| t.strip_prefix('\n').unwrap_or(t).to_string())
    }
    fn text(&mut self) -> Option<String> {
        let quote = self.peek();
        self.i += 1;
        let mut out: Vec<u8> = vec![];
        loop {
            // Copy what needs no care in one go.
            let from = self.i;
            while !matches!(self.peek(), b'\\' | b'\n' | b'\r' | 0) && self.peek() != quote {
                self.i += 1;
            }
            out.extend_from_slice(&self.b[from..self.i]);
            let c = self.peek();
            self.i += 1;
            match c {
                c if c == quote && self.i <= self.b.len() => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = self.peek();
                    self.i += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'\\' | b'"' | b'\'' => out.push(e),
                        b'0'..=b'9' => {
                            let mut n = (e - b'0') as u32;
                            for _ in 0..2 {
                                if self.peek().is_ascii_digit() {
                                    n = n * 10 + (self.peek() - b'0') as u32;
                                    self.i += 1;
                                }
                            }
                            out.push(u8::try_from(n).ok()?);
                        }
                        _ => return None,
                    }
                }
                _ => return None,
            }
        }
    }
    fn number(&mut self) -> Option<Json> {
        let from = self.i;
        self.eat(b'-');
        let start = self.i;
        while matches!(self.peek(), b'0'..=b'9' | b'.' | b'e' | b'E') || (matches!(self.peek(), b'+' | b'-') && matches!(self.b[self.i - 1], b'e' | b'E')) {
            self.i += 1;
        }
        // Not 0x10, 3px or a.b
        if start == self.i || self.peek().is_ascii_alphanumeric() || self.peek() == b'_' {
            return None;
        }
        let t = &self.s[from..self.i];
        // Whole numbers go through the interpreter's own kind of number.
        let n = match t.parse::<i64>() {
            Ok(n) => n as f64,
            Err(_) => t.parse::<f64>().ok()?,
        };
        Some(Json::Num(n))
    }
    fn value(&mut self, depth: u32) -> Option<Json> {
        match self.peek() {
            b'{' => self.table(depth + 1),
            b'"' | b'\'' => self.text().map(Json::Str),
            b'[' => self.long().map(Json::Str),
            b'-' | b'0'..=b'9' | b'.' => self.number(),
            _ if self.word("true") => Some(Json::Bool(true)),
            _ if self.word("false") => Some(Json::Bool(false)),
            _ if self.word("nil") => Some(Json::Null),
            _ => None,
        }
    }
    fn table(&mut self, depth: u32) -> Option<Json> {
        if depth > 32 || !self.eat(b'{') {
            return None;
        }
        let (mut list, mut map): (Vec<Json>, Vec<(String, Json)>) = (vec![], vec![]);
        loop {
            self.space()?;
            if self.eat(b'}') {
                break;
            }
            let key = if self.peek() == b'[' && !matches!(self.b.get(self.i + 1), Some(b'[' | b'=')) {
                self.i += 1;
                self.space()?;
                let k = if matches!(self.peek(), b'"' | b'\'') { self.text()? } else { return None };
                self.space()?;
                if !self.eat(b']') {
                    return None;
                }
                Some(k)
            } else if self.peek().is_ascii_alphabetic() || self.peek() == b'_' {
                let from = self.i;
                while self.peek().is_ascii_alphanumeric() || self.peek() == b'_' {
                    self.i += 1;
                }
                let k = self.s[from..self.i].to_string();
                if matches!(&*k, "true" | "false" | "nil") {
                    self.i = from;
                    None
                } else {
                    Some(k)
                }
            } else {
                None
            };
            self.space()?;
            match key {
                Some(k) => {
                    if !self.eat(b'=') {
                        return None;
                    }
                    self.space()?;
                    let v = self.value(depth)?;
                    // In Lua, setting nil is setting nothing.
                    if v != Json::Null {
                        map.push((k, v));
                    }
                }
                None => match self.value(depth)? {
                    // What a gap does to a list isn't for us to say.
                    Json::Null => return None,
                    v => list.push(v),
                },
            }
            self.space()?;
            if !self.eat(b',') && !self.eat(b';') {
                self.space()?;
                if !self.eat(b'}') {
                    return None;
                }
                break;
            }
        }
        if map.is_empty() && !list.is_empty() {
            return Some(Json::Arr(list));
        }
        if !list.is_empty() {
            if !self.mixed {
                return None;
            }
            map.splice(0..0, list.into_iter().enumerate().map(|(i, v)| ((i + 1).to_string(), v)));
        }
        let few = map.len() < 12;
        let twice = if few { (1..map.len()).any(|i| map[..i].iter().any(|o| o.0 == map[i].0)) } else { map.iter().map(|m| &m.0).collect::<HashSet<_>>().len() < map.len() };
        (!twice).then_some(Json::Obj(map))
    }
}
