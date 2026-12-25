//! Values, tables and functions, and how numbers and strings turn into each other.
use crate::ast::Proto;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::rc::Rc;

pub type Str = Rc<[u8]>;
pub type TableRef = Rc<RefCell<Table>>;

pub struct Closure {
    pub proto: Rc<Proto>,
    pub ups: Vec<Rc<RefCell<Value>>>,
}

#[derive(Clone, Default)]
pub enum Value {
    #[default]
    Nil,
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(Str),
    Table(TableRef),
    Func(Rc<Closure>),
    Native(u32),
    /// A shared local. Never escapes a stack slot.
    #[doc(hidden)]
    Cell(Rc<RefCell<Value>>),
}

impl From<&str> for Value { fn from(s: &str) -> Value { Value::Str(s.as_bytes().into()) } }
impl From<String> for Value { fn from(s: String) -> Value { Value::Str(s.into_bytes().into()) } }
impl From<f64> for Value {
    /// Whole numbers become integers, as they'd be written in a script.
    fn from(n: f64) -> Value {
        if n.fract() == 0.0 && n.abs() < 9e15 { Value::Int(n as i64) } else { Value::Num(n) }
    }
}
impl From<bool> for Value { fn from(b: bool) -> Value { Value::Bool(b) } }

impl Value {
    #[inline]
    pub fn truthy(&self) -> bool { !matches!(self, Value::Nil | Value::Bool(false)) }
    pub fn is_nil(&self) -> bool { matches!(self, Value::Nil) }
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "boolean",
            Value::Int(_) | Value::Num(_) => "number",
            Value::Str(_) => "string",
            Value::Table(_) => "table",
            _ => "function",
        }
    }
    pub fn num(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Num(n) => Some(*n),
            Value::Str(s) => parse_number(std::str::from_utf8(s).ok()?).and_then(|v| v.num()),
            _ => None,
        }
    }
    pub fn int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            Value::Num(n) if n.fract() == 0.0 && n.abs() < 9.3e18 => Some(*n as i64),
            Value::Str(_) => self.num().and_then(|n| Value::Num(n).int()),
            _ => None,
        }
    }
    pub fn text(&self) -> Option<String> {
        if let Value::Str(s) = self { Some(String::from_utf8_lossy(s).into_owned()) } else { None }
    }
    pub fn raw_eq(&self, o: &Value) -> bool {
        match (self, o) {
            (Value::Nil, Value::Nil) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Int(a), Value::Num(b)) | (Value::Num(b), Value::Int(a)) => order(*a, *b) == Some(std::cmp::Ordering::Equal),
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Table(a), Value::Table(b)) => Rc::ptr_eq(a, b),
            (Value::Func(a), Value::Func(b)) => Rc::ptr_eq(a, b),
            (Value::Native(a), Value::Native(b)) => a == b,
            _ => false,
        }
    }
    /// The basic text form, without metamethods.
    pub fn show(&self) -> String {
        match self {
            Value::Nil => "nil".into(),
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Num(n) => show_num(*n),
            Value::Str(s) => String::from_utf8_lossy(s).into_owned(),
            Value::Table(t) => format!("table: {:p}", Rc::as_ptr(t)),
            Value::Func(f) => format!("function: {:p}", Rc::as_ptr(f)),
            Value::Native(i) => format!("function: builtin {i}"),
            Value::Cell(c) => c.borrow().show(),
        }
    }
}

fn show_num(n: f64) -> String {
    if n.is_nan() { return "nan".into(); }
    if n.is_infinite() { return if n > 0.0 { "inf".into() } else { "-inf".into() }; }
    let s = crate::lib_string::general(n, 14, false);
    if s.contains(['.', 'e']) { s } else { s + ".0" }
}

/// A whole number against one with decimals, exactly: 2^53 + 1 is more than 2.0^53.
pub(crate) fn order(a: i64, b: f64) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering::{Greater, Less};
    if b >= 9223372036854775808.0 { return Some(Less); }
    if b < -9223372036854775808.0 { return Some(Greater); }
    if b.is_nan() { return None; }
    Some(a.cmp(&(b.floor() as i64)).then(if b.fract() == 0.0 { std::cmp::Ordering::Equal } else { Less }))
}

pub fn parse_number(s: &str) -> Option<Value> {
    let t = s.trim();
    let (neg, u) = match t.strip_prefix('-') { Some(r) => (true, r), None => (false, t.strip_prefix('+').unwrap_or(t)) };
    if let Some(h) = u.strip_prefix("0x").or_else(|| u.strip_prefix("0X")) {
        if !h.is_empty() && h.bytes().all(|c| c.is_ascii_hexdigit()) {
            // What is too long wraps around.
            let v = h.bytes().fold(0u64, |v, c| v << 4 | (c as char).to_digit(16).unwrap_or(0) as u64) as i64;
            return Some(Value::Int(if neg { v.wrapping_neg() } else { v }));
        }
        let (m, e) = h.split_once(['p', 'P']).unwrap_or((h, "0"));
        let (a, b) = m.split_once('.').unwrap_or((m, ""));
        if a.len() + b.len() == 0 || !a.bytes().chain(b.bytes()).all(|c| c.is_ascii_hexdigit()) { return None; }
        let digits = a.bytes().chain(b.bytes()).fold(0.0, |v, c| v * 16.0 + (c as char).to_digit(16).unwrap_or(0) as f64);
        let v = digits * 2f64.powi(e.parse::<i32>().ok()?.saturating_sub(4 * b.len() as i32));
        return Some(Value::Num(if neg { -v } else { v }));
    }
    // Rust also reads "inf" and "nan", which Lua doesn't.
    if !u.starts_with(|c: char| c.is_ascii_digit() || c == '.') { return None; }
    if u.bytes().all(|c| c.is_ascii_digit()) {
        if let Ok(i) = t.parse::<i64>() { return Some(Value::Int(i)); }
    }
    u.parse::<f64>().ok().map(|v| Value::Num(if neg { -v } else { v }))
}

#[derive(Default)]
pub struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, b: &[u8]) {
        for c in b.chunks(8) {
            let mut w = [0; 8];
            w[..c.len()].copy_from_slice(c);
            self.write_u64(u64::from_le_bytes(w));
        }
    }
    fn write_u64(&mut self, v: u64) { self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95); }
    fn write_u8(&mut self, v: u8) { self.write_u64(v as u64) }
    fn write_usize(&mut self, v: usize) { self.write_u64(v as u64) }
    fn write_i64(&mut self, v: i64) { self.write_u64(v as u64) }
}

/// Position in the array part, or a position no array has.
/// `usize` is 32 bits in WASM, so a plain cast would wrap large keys around.
#[inline]
fn slot(i: i64) -> usize { if i >= 1 { usize::try_from(i - 1).unwrap_or(usize::MAX) } else { usize::MAX } }

struct Key(Value);
impl PartialEq for Key { fn eq(&self, o: &Key) -> bool { self.0.raw_eq(&o.0) } }
impl Eq for Key {}
impl Hash for Key {
    fn hash<S: Hasher>(&self, h: &mut S) {
        match &self.0 {
            Value::Bool(b) => h.write_u8(*b as u8),
            Value::Int(i) => h.write_i64(*i),
            Value::Num(n) => h.write_u64(n.to_bits()),
            Value::Str(s) => h.write(s),
            Value::Table(t) => h.write_usize(Rc::as_ptr(t) as *const u8 as usize),
            Value::Func(f) => h.write_usize(Rc::as_ptr(f) as *const u8 as usize),
            Value::Native(i) => h.write_u64(*i as u64 | 1 << 40),
            _ => {}
        }
    }
}

/// Keeps keys in the order they were added, so walking a table is predictable.
#[derive(Default)]
pub struct Table {
    pub arr: Vec<Value>,
    items: Vec<(Value, Value)>,
    index: HashMap<Key, u32, BuildHasherDefault<Fx>>,
    dead: usize,
    pub meta: Option<TableRef>,
}

impl Table {
    fn norm(k: &Value) -> Value {
        match k {
            Value::Num(n) if n.fract() == 0.0 && n.abs() < 9e15 => Value::Int(*n as i64),
            k => k.clone(),
        }
    }
    #[inline]
    pub fn get(&self, k: &Value) -> Value {
        if let Value::Int(i) = k {
            if let Some(v) = self.arr.get(slot(*i)) { return v.clone(); }
        }
        if self.items.is_empty() { return Value::Nil; }
        // A few keys are quicker to compare than to hash.
        if self.items.len() <= 6 {
            return self.items.iter().find(|(q, _)| q.raw_eq(k)).map_or(Value::Nil, |(_, v)| v.clone());
        }
        self.index.get(&Key(Self::norm(k))).map_or(Value::Nil, |i| self.items[*i as usize].1.clone())
    }
    pub fn get_str(&self, k: &str) -> Value { self.get(&Value::from(k)) }

    /// `k` must not be nil or NaN. Returns whether the table grew.
    pub fn set(&mut self, k: &Value, v: Value) -> bool {
        let k = Self::norm(k);
        if let Value::Int(i) = k {
            let n = self.arr.len();
            let at = slot(i);
            if at < n {
                if v.is_nil() && at == n - 1 {
                    self.arr.pop();
                    while matches!(self.arr.last(), Some(Value::Nil)) { self.arr.pop(); }
                } else {
                    self.arr[at] = v;
                }
                return false;
            }
            if at == n && !v.is_nil() {
                if !self.items.is_empty() { self.remove(&Value::Int(i)); }
                self.arr.push(v);
                // Pull over any items that now follow on.
                while !self.items.is_empty() {
                    let k = Value::Int(self.arr.len() as i64 + 1);
                    let v = self.get(&k);
                    if v.is_nil() { break; }
                    self.remove(&k);
                    self.arr.push(v);
                }
                return true;
            }
        }
        if let Some(i) = self.index.get(&Key(k.clone())) {
            let slot = &mut self.items[*i as usize].1;
            match (slot.is_nil(), v.is_nil()) {
                (false, true) => self.dead += 1,
                (true, false) => self.dead -= 1,
                _ => {}
            }
            *slot = v;
            return false;
        }
        if v.is_nil() { return false; }
        if self.dead > 8 && self.dead * 2 > self.items.len() {
            self.items.retain(|(_, v)| !v.is_nil());
            self.dead = 0;
            self.index = self.items.iter().enumerate().map(|(i, (k, _))| (Key(k.clone()), i as u32)).collect();
        }
        self.index.insert(Key(k.clone()), self.items.len() as u32);
        self.items.push((k, v));
        true
    }
    pub fn set_str(&mut self, k: &str, v: impl Into<Value>) { self.set(&Value::from(k), v.into()); }
    fn remove(&mut self, k: &Value) {
        if let Some(i) = self.index.get(&Key(k.clone())) {
            let s = &mut self.items[*i as usize].1;
            if !s.is_nil() { *s = Value::Nil; self.dead += 1; }
        }
    }
    pub fn len(&self) -> usize { self.arr.len() }
    pub fn is_empty(&self) -> bool { self.arr.is_empty() && self.items.len() == self.dead }
    /// The entry after `k`, or None for an unknown key.
    pub fn next(&self, k: &Value) -> Option<Option<(Value, Value)>> {
        let mut i = match Self::norm(k) {
            Value::Nil => 0,
            Value::Int(i) if slot(i) < self.arr.len() => i as usize,
            // The array may have shrunk since the walk passed this key.
            k => match self.index.get(&Key(k)) { Some(i) => self.arr.len() + *i as usize + 1, None => return None },
        };
        while i < self.arr.len() {
            if !self.arr[i].is_nil() { return Some(Some((Value::Int(i as i64 + 1), self.arr[i].clone()))); }
            i += 1;
        }
        Some(self.items[i - self.arr.len()..].iter().find(|(_, v)| !v.is_nil()).cloned())
    }
    /// Named entries, in order.
    pub fn fields(&self) -> impl Iterator<Item = &(Value, Value)> { self.items.iter().filter(|(_, v)| !v.is_nil()) }
    pub fn clear(&mut self) { *self = Table::default(); }
}
