//! Minimal JSON: one value type, a strict parser and a compact writer.
use std::fmt::Write;

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Json {
    #[default]
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn obj() -> Json {
        Json::Obj(Vec::new())
    }
    /// Builder-style insert. Does nothing on non-objects.
    /// The same if there is a value.
    pub fn with_some(self, k: &str, v: Option<impl Into<Json>>) -> Json {
        match v { Some(v) => self.with(k, v), None => self }
    }
    pub fn with(mut self, key: &str, v: impl Into<Json>) -> Json {
        if let Json::Obj(o) = &mut self {
            o.push((key.into(), v.into()));
        }
        self
    }
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(o) => o.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn num(&self) -> Option<f64> {
        if let Json::Num(n) = self { Some(*n) } else { None }
    }
    pub fn str(&self) -> Option<&str> {
        if let Json::Str(s) = self { Some(s) } else { None }
    }
    pub fn bool(&self) -> Option<bool> {
        if let Json::Bool(b) = self { Some(*b) } else { None }
    }
    pub fn arr(&self) -> Option<&[Json]> {
        if let Json::Arr(a) = self { Some(a) } else { None }
    }

    pub fn parse(s: &str) -> Result<Json, String> {
        let mut p = Parser { s, b: s.as_bytes(), i: 0, depth: 0 };
        let v = p.value()?;
        p.ws();
        if p.i != p.b.len() {
            return Err(p.err("unexpected text after the value"));
        }
        Ok(v)
    }

    pub fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) if n.is_finite() => {
                let _ = write!(out, "{n}");
            }
            Json::Num(_) => out.push_str("null"),
            Json::Str(s) => write_str(s, out),
            Json::Arr(a) => {
                out.push('[');
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    v.write(out);
                }
                out.push(']');
            }
            Json::Obj(o) => {
                out.push('{');
                for (i, (k, v)) in o.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_str(k, out);
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }
}

impl std::fmt::Display for Json {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let mut s = String::new();
        self.write(&mut s);
        f.write_str(&s)
    }
}

fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // Some programs take the last two for the ends of lines.
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

macro_rules! from {
    ($($t:ty => |$v:ident| $e:expr),* $(,)?) => {$(
        impl From<$t> for Json { fn from($v: $t) -> Json { $e } }
    )*};
}
from! {
    bool => |v| Json::Bool(v),
    f64 => |v| Json::Num(v),
    // Go through the shortest decimal form, so 0.1f32 is written as 0.1.
    f32 => |v| Json::Num(if v.fract() == 0.0 { v as f64 } else { v.to_string().parse().unwrap_or(0.0) }),
    u32 => |v| Json::Num(v as f64),
    usize => |v| Json::Num(v as f64),
    &str => |v| Json::Str(v.into()),
    String => |v| Json::Str(v),
    Vec<Json> => |v| Json::Arr(v),
}

struct Parser<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
    depth: u32,
}

impl Parser<'_> {
    fn err(&self, m: &str) -> String {
        format!("JSON error at byte {}: {m}", self.i)
    }
    fn ws(&mut self) {
        while matches!(self.b.get(self.i), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.i += 1;
        }
    }
    fn lit(&mut self, t: &str, v: Json) -> Result<Json, String> {
        if self.b[self.i..].starts_with(t.as_bytes()) {
            self.i += t.len();
            Ok(v)
        } else {
            Err(self.err("unknown word"))
        }
    }
    fn value(&mut self) -> Result<Json, String> {
        self.ws();
        match self.b.get(self.i) {
            None => Err(self.err("unexpected end")),
            Some(b'n') => self.lit("null", Json::Null),
            Some(b't') => self.lit("true", Json::Bool(true)),
            Some(b'f') => self.lit("false", Json::Bool(false)),
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b'[') => self.nested(|p| {
                let mut a = Vec::new();
                p.ws();
                if p.eat(b']') {
                    return Ok(Json::Arr(a));
                }
                loop {
                    a.push(p.value()?);
                    p.ws();
                    if p.eat(b']') {
                        return Ok(Json::Arr(a));
                    }
                    if !p.eat(b',') {
                        return Err(p.err("expected , or ]"));
                    }
                }
            }),
            Some(b'{') => self.nested(|p| {
                let mut o = Vec::new();
                p.ws();
                if p.eat(b'}') {
                    return Ok(Json::Obj(o));
                }
                loop {
                    p.ws();
                    if p.b.get(p.i) != Some(&b'"') {
                        return Err(p.err("expected a key"));
                    }
                    let k = p.string()?;
                    p.ws();
                    if !p.eat(b':') {
                        return Err(p.err("expected :"));
                    }
                    o.push((k, p.value()?));
                    p.ws();
                    if p.eat(b'}') {
                        return Ok(Json::Obj(o));
                    }
                    if !p.eat(b',') {
                        return Err(p.err("expected , or }"));
                    }
                }
            }),
            Some(b'-' | b'0'..=b'9') => {
                let st = self.i;
                self.eat(b'-');
                // Digits after the point and the e, and no zero in front.
                let whole = self.digits();
                let mut ok = whole == 1 || (whole > 1 && self.b[self.i - whole] != b'0');
                if self.eat(b'.') {
                    ok &= self.digits() > 0;
                }
                if self.eat(b'e') || self.eat(b'E') {
                    let _ = self.eat(b'+') || self.eat(b'-');
                    ok &= self.digits() > 0;
                }
                let n = if ok { self.s[st..self.i].parse().ok() } else { None };
                n.map(Json::Num).ok_or_else(|| self.err("bad number"))
            }
            _ => Err(self.err("unexpected character")),
        }
    }
    fn nested(&mut self, f: impl FnOnce(&mut Self) -> Result<Json, String>) -> Result<Json, String> {
        self.depth += 1;
        if self.depth > 64 {
            return Err(self.err("nested too deeply"));
        }
        self.i += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }
    fn digits(&mut self) -> usize {
        let n = self.b[self.i..].iter().take_while(|c| c.is_ascii_digit()).count();
        self.i += n;
        n
    }
    fn eat(&mut self, c: u8) -> bool {
        let hit = self.b.get(self.i) == Some(&c);
        self.i += hit as usize;
        hit
    }
    fn hex4(&mut self) -> Result<u32, String> {
        let h = self.b.get(self.i..self.i + 4).ok_or_else(|| self.err("bad \\u escape"))?;
        let mut v = 0;
        for c in h {
            v = v * 16 + (*c as char).to_digit(16).ok_or_else(|| self.err("bad \\u escape"))?;
        }
        self.i += 4;
        Ok(v)
    }
    fn string(&mut self) -> Result<String, String> {
        self.i += 1;
        let mut out = String::new();
        loop {
            let st = self.i;
            while !matches!(self.b.get(self.i), None | Some(b'"' | b'\\' | 0..0x20)) {
                self.i += 1;
            }
            out.push_str(&self.s[st..self.i]);
            match self.b.get(self.i) {
                None => return Err(self.err("unterminated string")),
                Some(0..0x20) => return Err(self.err("a line break or other control character inside a string")),
                Some(b'"') => {
                    self.i += 1;
                    return Ok(out);
                }
                _ => {
                    let c = *self.b.get(self.i + 1).ok_or_else(|| self.err("unterminated string"))?;
                    self.i += 2;
                    out.push(match c {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'"' | b'\\' | b'/' => c as char,
                        b'u' => {
                            let mut v = self.hex4()?;
                            if (0xD800..0xDC00).contains(&v) && self.b[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let lo = self.hex4()?;
                                if (0xDC00..0xE000).contains(&lo) {
                                    v = 0x10000 + ((v - 0xD800) << 10) + (lo - 0xDC00);
                                }
                            }
                            char::from_u32(v).unwrap_or('\u{FFFD}')
                        }
                        _ => return Err(self.err("bad escape")),
                    });
                }
            }
        }
    }
}
