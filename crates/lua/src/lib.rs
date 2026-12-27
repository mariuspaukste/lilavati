//! A small interpreter for a large part of Lua 5.4.
//!
//! Scripts can only reach what the host gives them: there is no file, network
//! or OS access. Work, memory and call depth are limited, so a bad script ends
//! with an error instead of hanging the program.
//!
//! Left out: coroutines, `load`, `require`, `io` and `os`.
//!
//! Taken from Luau, because people expect them: `+=` and its like, `continue`,
//! `if a then b else c` as a value, and `Hello {name}` between backticks. Also
//! `!=` for `~=`.
mod ast;
mod lex;
mod lib_string;
mod lib_utf8;
pub mod names;
mod parse;
mod stdlib;
mod tidy;
mod value;

use ast::*;
use std::cell::RefCell;
use std::rc::{Rc, Weak};
pub use parse::Fill;
pub use value::{Closure, Str, Table, TableRef, Value};

pub struct Error(pub Value);
impl<T: Into<String>> From<T> for Error {
    fn from(s: T) -> Error { Error(Value::from(s.into())) }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match &self.0 {
            Value::Table(_) => f.write_str("the script raised an error object"),
            v => f.write_str(&v.show()),
        }
    }
}
impl std::fmt::Debug for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{self}") }
}
pub type Result<T> = std::result::Result<T, Error>;

pub enum Vals { Zero, One(Value), Many(Vec<Value>) }
impl Vals {
    pub fn first(self) -> Value {
        match self { Vals::Zero => Value::Nil, Vals::One(v) => v, Vals::Many(v) => v.into_iter().next().unwrap_or(Value::Nil) }
    }
    pub fn all(self) -> Vec<Value> { match self { Vals::Zero => vec![], Vals::One(v) => vec![v], Vals::Many(v) => v } }
}
impl<T: Into<Value>> From<T> for Vals { fn from(v: T) -> Vals { Vals::One(v.into()) } }

pub type Native<H> = fn(&mut Lua<H>, &[Value]) -> Result<Vals>;

enum Ctl { Go, Break, Continue, Goto(u32), Return(Vals) }

struct Frame<'a> { base: usize, clo: &'a Closure, extra: &'a [Value] }

pub struct Lua<H> {
    /// Whatever native functions need to reach.
    pub host: H,
    pub globals: TableRef,
    /// Built-ins that scripts can't see or replace, whatever `globals` is.
    hidden: TableRef,
    /// Take nil for "nothing there" instead of a mistake: its fields are nil, it
    /// has no length, compares as false and adds up to nil. For data from outside,
    /// where parts may be missing. Unknown globals are still mistakes.
    pub lenient: bool,
    natives: Vec<Native<H>>,
    strings: Value,
    stack: Vec<Value>,
    depth: u32,
    steps: u64,
    /// Turns templates into code while compiling.
    pub fill: Option<Fill>,
    /// The line of the main chunk that is being worked on.
    pub at: u32,
    mem: u64,
    /// What `print` wrote.
    pub output: String,
    pub(crate) seed: u64,
    tables: Vec<Weak<RefCell<Table>>>,
    cells: Vec<Weak<RefCell<Value>>>,
    sweep: usize,
}

const MAX_DEPTH: u32 = 150;
const MAX_MEM: u64 = 1 << 30;

impl<H> Drop for Lua<H> {
    fn drop(&mut self) {
        // Reference counts can't free loops, so break them here.
        let cells: Vec<_> = self.cells.iter().filter_map(Weak::upgrade).collect();
        for c in &cells { if let Ok(mut c) = c.try_borrow_mut() { *c = Value::Nil; } }
        let tables: Vec<_> = self.tables.iter().filter_map(Weak::upgrade).collect();
        for t in &tables { if let Ok(mut t) = t.try_borrow_mut() { t.arr.clear(); t.clear(); } }
    }
}

impl<H> Lua<H> {
    pub fn new(host: H) -> Lua<H> {
        let mut l = Lua {
            host, globals: Rc::default(), hidden: Rc::default(), lenient: false, natives: vec![], strings: Value::Nil, stack: vec![], depth: 0,
            steps: 0, fill: None, at: 0, mem: 0, output: String::new(), seed: 0x2545_F491_4F6C_DD1D, tables: vec![], cells: vec![], sweep: 4096,
        };
        l.tables.push(Rc::downgrade(&l.globals));
        stdlib::open(&mut l);
        l
    }
    /// Allow this many steps from now on.
    pub fn steps_left(&self) -> u64 { self.steps }
    pub fn set_budget(&mut self, steps: u64) { self.steps = steps; self.mem = 0; }

    pub fn native(&mut self, f: Native<H>) -> Value {
        self.natives.push(f);
        Value::Native(self.natives.len() as u32 - 1)
    }
    /// Something of the host's own that scripts can't reach.
    pub fn keep(&mut self, name: &str, v: Value) { self.hidden.borrow_mut().set_str(name, v); }
    pub fn hidden(&self, name: &str) -> Value { self.hidden.borrow().get_str(name) }
    pub fn set_native(&mut self, name: &str, f: Native<H>) {
        let v = self.native(f);
        self.globals.borrow_mut().set_str(name, v);
    }
    pub fn table(&mut self) -> TableRef {
        let t = TableRef::default();
        self.tables.push(Rc::downgrade(&t));
        if self.tables.len() + self.cells.len() > self.sweep {
            self.tables.retain(|t| t.strong_count() > 0);
            self.cells.retain(|c| c.strong_count() > 0);
            self.sweep = ((self.tables.len() + self.cells.len()) * 2).max(4096);
        }
        t
    }
    fn cell(&mut self, v: Value) -> Value {
        let c = Rc::new(RefCell::new(v));
        self.cells.push(Rc::downgrade(&c));
        Value::Cell(c)
    }

    /// Compile a script into a function.
    pub fn load(&mut self, src: &str) -> Result<Value> {
        Ok(Value::Func(Rc::new(Closure { proto: parse::parse(src, self.fill)?, ups: vec![] })))
    }
    pub fn run(&mut self, src: &str) -> Result<Vec<Value>> {
        let f = self.load(src)?;
        self.call(&f, &[])
    }
    pub fn call(&mut self, f: &Value, args: &[Value]) -> Result<Vec<Value>> {
        let at = self.stack.len();
        self.stack.extend_from_slice(args);
        let r = self.enter(f, at);
        self.stack.truncate(at);
        r.map(Vals::all)
    }
    #[inline]
    fn step(&mut self, n: u64) -> Result<()> {
        if self.steps < n { self.steps = 0; return Err("the script took too long and was stopped".into()); }
        self.steps -= n;
        Ok(())
    }
    pub(crate) fn alloc(&mut self, n: usize) -> Result<()> {
        self.mem = self.mem.saturating_add(n as u64);
        if self.mem > MAX_MEM { return Err("the script used too much memory".into()); }
        self.step(n as u64 / 64)
    }

    /// Call with arguments already on the stack from `at` on.
    fn enter(&mut self, f: &Value, at: usize) -> Result<Vals> {
        match f {
            Value::Func(c) => {
                self.step(1)?;
                if self.depth >= MAX_DEPTH { return Err("stack overflow: functions call each other too deeply".into()); }
                self.depth += 1;
                let p = &*c.proto;
                let n = p.params as usize;
                let extra: Vec<Value> = if p.vararg && self.stack.len() > at + n { self.stack.drain(at + n..).collect() } else { vec![] };
                self.stack.resize(at + n, Value::Nil);
                for i in 0..n {
                    if p.captured[i] { let v = std::mem::take(&mut self.stack[at + i]); self.stack[at + i] = self.cell(v); }
                }
                self.stack.resize(at + p.slots as usize, Value::Nil);
                let r = self.block(&p.body, &Frame { base: at, clo: c, extra: &extra });
                self.depth -= 1;
                self.stack.truncate(at);
                match r? { Ctl::Return(v) => Ok(v), _ => Ok(Vals::Zero) }
            }
            Value::Native(i) => {
                self.step(1)?;
                if self.depth >= MAX_DEPTH { return Err("stack overflow: functions call each other too deeply".into()); }
                self.depth += 1;
                let args: Vec<Value> = self.stack.drain(at..).collect();
                let r = self.natives[*i as usize](self, &args);
                self.depth -= 1;
                r
            }
            v => match self.meta(v, "__call") {
                Value::Nil => Err(format!("attempt to call a {} value", v.type_name()).into()),
                m if self.depth < MAX_DEPTH => {
                    self.stack.insert(at, v.clone());
                    self.depth += 1;
                    let r = self.enter(&m, at);
                    self.depth -= 1;
                    r
                }
                _ => Err("stack overflow".into()),
            },
        }
    }

    pub(crate) fn meta(&self, v: &Value, ev: &str) -> Value {
        match v { Value::Table(t) => t.borrow().meta.as_ref().map_or(Value::Nil, |m| m.borrow().get_str(ev)), _ => Value::Nil }
    }
    pub fn index(&mut self, o: &Value, k: &Value) -> Result<Value> {
        let mut o = o.clone();
        for _ in 0..50 {
            let next = match &o {
                Value::Table(t) => {
                    let t = t.borrow();
                    let v = t.get(k);
                    let Some(m) = t.meta.as_ref().filter(|_| v.is_nil()) else { return Ok(v) };
                    let h = m.borrow().get_str("__index");
                    if h.is_nil() { return Ok(Value::Nil); }
                    h
                }
                Value::Str(_) => self.strings.clone(),
                v => return Err(format!("attempt to index a {} value{}", v.type_name(), key_name(k)).into()),
            };
            if matches!(next, Value::Func(_) | Value::Native(_)) { return Ok(self.call(&next, &[o, k.clone()])?.into_iter().next().unwrap_or(Value::Nil)); }
            o = next;
        }
        Err("too many linked __index tables".into())
    }
    pub fn set_index(&mut self, o: &Value, k: &Value, v: Value) -> Result<()> {
        let mut o = o.clone();
        for _ in 0..50 {
            let next = match &o {
                Value::Table(t) => {
                    // A table can be its own metatable, so this comes before it is taken for writing.
                    let h = match &t.borrow().meta { Some(m) => m.borrow().get_str("__newindex"), None => Value::Nil };
                    let mut b = t.borrow_mut();
                    if h.is_nil() || !b.get(k).is_nil() {
                        match k { Value::Nil => return Err("table index is nil".into()), Value::Num(n) if n.is_nan() => return Err("table index is NaN".into()), _ => {} }
                        let grew = b.set(k, v);
                        drop(b);
                        return if grew { self.alloc(48) } else { Ok(()) };
                    }
                    h
                }
                x => return Err(format!("attempt to index a {} value{}", x.type_name(), key_name(k)).into()),
            };
            if matches!(next, Value::Func(_) | Value::Native(_)) { self.call(&next, &[o, k.clone(), v])?; return Ok(()); }
            o = next;
        }
        Err("too many linked __newindex tables".into())
    }

    pub(crate) fn tostr(&mut self, v: &Value) -> Result<Str> {
        if let Value::Str(s) = v { return Ok(s.clone()); }
        let m = self.meta(v, "__tostring");
        if !m.is_nil() {
            return match self.call(&m, std::slice::from_ref(v))?.into_iter().next() { Some(Value::Str(s)) => Ok(s), _ => Err("'__tostring' must return a string".into()) };
        }
        Ok(v.show().into_bytes().into())
    }

    // ---- statements

    fn block(&mut self, b: &[Stmt], f: &Frame) -> Result<Ctl> {
        let mut i = 0;
        while let Some(s) = b.get(i) {
            i += 1;
            match self.stmt(s, f)? {
                Ctl::Go => {}
                Ctl::Goto(to) => match b.iter().position(|s| matches!(s, Stmt::Label(l) if *l == to)) { Some(p) => i = p + 1, None => return Ok(Ctl::Goto(to)) },
                c => return Ok(c),
            }
        }
        Ok(Ctl::Go)
    }
    #[inline]
    fn declare(&mut self, f: &Frame, s: u32, v: Value) {
        let v = if f.clo.proto.captured[s as usize] { self.cell(v) } else { v };
        self.stack[f.base + s as usize] = v;
    }

    fn stmt(&mut self, s: &Stmt, f: &Frame) -> Result<Ctl> {
        self.step(1)?;
        match s {
            Stmt::Local(slots, e) => {
                if let ([s], [e]) = (&slots[..], &e[..]) {
                    let v = self.eval(e, f)?;
                    self.declare(f, *s, v);
                } else {
                    let mut v = self.list(e, f)?.into_iter();
                    for s in slots { self.declare(f, *s, v.next().unwrap_or(Value::Nil)); }
                }
            }
            Stmt::LocalFunc(s, p) => {
                self.declare(f, *s, Value::Nil);
                let v = self.closure(p, f);
                self.store(&Expr::Local(*s), v, f)?;
            }
            Stmt::Assign(l, r) => {
                if let ([l], [r]) = (&l[..], &r[..]) {
                    let v = self.eval(r, f)?;
                    self.store(l, v, f)?;
                } else {
                    let mut v = self.list(r, f)?.into_iter();
                    for l in l { self.store(l, v.next().unwrap_or(Value::Nil), f)?; }
                }
            }
            Stmt::Change(op, l, r, line) => {
                if let Expr::Index(e, at) = l {
                    // What is changed is looked for once.
                    let (o, k) = (self.eval(&e.0, f)?, self.eval(&e.1, f)?);
                    let was = self.index(&o, &k).map_err(|x| add_line(x, *at))?;
                    let v = self.eval(r, f)?;
                    let v = self.binary(*op, was, v).map_err(|x| add_line(named(x, l, r), *line))?;
                    self.set_index(&o, &k, v).map_err(|x| add_line(x, *at))?;
                } else {
                    let (was, v) = (self.eval(l, f)?, self.eval(r, f)?);
                    let v = self.binary(*op, was, v).map_err(|x| add_line(named(x, l, r), *line))?;
                    self.store(l, v, f)?;
                }
            }
            Stmt::Call(e) => { self.multi(e, f)?; }
            Stmt::Do(b) => return self.block(b, f),
            Stmt::While(c, b) => {
                while self.eval(c, f)?.truthy() {
                    self.step(1)?;
                    match self.block(b, f)? { Ctl::Go | Ctl::Continue => {} Ctl::Break => break, r => return Ok(r) }
                }
            }
            Stmt::Repeat(b, c) => loop {
                self.step(1)?;
                match self.block(b, f)? { Ctl::Go | Ctl::Continue => {} Ctl::Break => break, r => return Ok(r) }
                if self.eval(c, f)?.truthy() { break; }
            },
            Stmt::If(arms, other) => {
                for (c, b) in arms { if self.eval(c, f)?.truthy() { return self.block(b, f); } }
                return self.block(other, f);
            }
            Stmt::NumFor(s, e, b, line) => {
                let (a, z) = (self.eval(&e.0, f)?, self.eval(&e.1, f)?);
                let st = match &e.2 { Some(e) => self.eval(e, f)?, None => Value::Int(1) };
                if let (Value::Int(a), Value::Int(st)) = (&a, &st) {
                    let (mut i, st) = (*a, *st);
                    if st == 0 { return Err(at(*line, "'for' step is zero")); }
                    let z = match z { Value::Int(z) => z, v => { let v = v.num().ok_or_else(|| at(*line, "'for' limit must be a number"))?; if st > 0 { v.floor() as i64 } else { v.ceil() as i64 } } };
                    while if st > 0 { i <= z } else { i >= z } {
                        self.step(1)?;
                        self.declare(f, *s, Value::Int(i));
                        match self.block(b, f)? { Ctl::Go | Ctl::Continue => {} Ctl::Break => break, r => return Ok(r) }
                        i = match i.checked_add(st) { Some(i) => i, None => break };
                    }
                } else {
                    let n = |v: &Value| v.num().ok_or_else(|| at(*line, "'for' values must be numbers"));
                    let (mut i, z, st) = (n(&a)?, n(&z)?, n(&st)?);
                    if st == 0.0 { return Err(at(*line, "'for' step is zero")); }
                    while if st > 0.0 { i <= z } else { i >= z } {
                        self.step(1)?;
                        self.declare(f, *s, Value::Num(i));
                        match self.block(b, f)? { Ctl::Go | Ctl::Continue => {} Ctl::Break => break, r => return Ok(r) }
                        i += st;
                    }
                }
            }
            Stmt::GenFor(slots, e, b, line) => {
                let mut v = self.list(e, f)?.into_iter();
                let (it, st, mut k) = (v.next().unwrap_or(Value::Nil), v.next().unwrap_or(Value::Nil), v.next().unwrap_or(Value::Nil));
                loop {
                    self.step(1)?;
                    let top = self.stack.len();
                    self.stack.push(st.clone());
                    self.stack.push(k);
                    let r = self.enter(&it, top).map_err(|e| add_line(e, *line));
                    self.stack.truncate(top);
                    let mut v = r?.all().into_iter();
                    k = v.next().unwrap_or(Value::Nil);
                    if k.is_nil() { break; }
                    self.declare(f, slots[0], k.clone());
                    for s in &slots[1..] { self.declare(f, *s, v.next().unwrap_or(Value::Nil)); }
                    match self.block(b, f)? { Ctl::Go | Ctl::Continue => {} Ctl::Break => break, r => return Ok(r) }
                }
            }
            Stmt::Return(e) => return Ok(Ctl::Return(match &e[..] { [] => Vals::Zero, [e] => self.multi(e, f)?, e => Vals::Many(self.list(e, f)?) })),
            Stmt::Break => return Ok(Ctl::Break),
            Stmt::Continue => return Ok(Ctl::Continue),
            Stmt::Goto(l) => return Ok(Ctl::Goto(*l)),
            Stmt::Label(_) => {}
        }
        Ok(Ctl::Go)
    }

    fn store(&mut self, l: &Expr, v: Value, f: &Frame) -> Result<()> {
        match l {
            Expr::Local(s) => {
                let slot = &mut self.stack[f.base + *s as usize];
                if let Value::Cell(c) = slot { *c.borrow_mut() = v } else { *slot = v }
                Ok(())
            }
            Expr::Up(u) => { *f.clo.ups[*u as usize].borrow_mut() = v; Ok(()) }
            Expr::Global(k) => { self.globals.borrow_mut().set(k, v); Ok(()) }
            Expr::Index(e, line) => {
                let o = self.eval(&e.0, f)?;
                let k = self.eval(&e.1, f)?;
                self.set_index(&o, &k, v).map_err(|x| add_line(x, *line))
            }
            _ => unreachable!("the parser only lets assignable expressions through"),
        }
    }

    // ---- expressions

    fn closure(&mut self, p: &Rc<Proto>, f: &Frame) -> Value {
        let ups = p.ups.iter().map(|u| match u {
            UpSrc::Up(i) => f.clo.ups[*i as usize].clone(),
            UpSrc::Local(s) => match &self.stack[f.base + *s as usize] {
                Value::Cell(c) => c.clone(),
                _ => Rc::default(),
            },
        }).collect();
        Value::Func(Rc::new(Closure { proto: p.clone(), ups }))
    }
    fn list(&mut self, e: &[Expr], f: &Frame) -> Result<Vec<Value>> {
        let mut out = Vec::with_capacity(e.len());
        for (i, x) in e.iter().enumerate() {
            if i + 1 == e.len() { out.extend(self.multi(x, f)?.all()); } else { out.push(self.eval(x, f)?); }
        }
        Ok(out)
    }
    fn push_args(&mut self, e: &[Expr], f: &Frame) -> Result<()> {
        for (i, x) in e.iter().enumerate() {
            if i + 1 == e.len() {
                match self.multi(x, f)? { Vals::Zero => {} Vals::One(v) => self.stack.push(v), Vals::Many(v) => self.stack.extend(v) }
            } else { let v = self.eval(x, f)?; self.stack.push(v); }
        }
        Ok(())
    }
    fn multi(&mut self, e: &Expr, f: &Frame) -> Result<Vals> {
        match e {
            Expr::Call(c, line) => {
                let g = self.eval(&c.0, f)?;
                let top = self.stack.len();
                let r = self.push_args(&c.1, f).and_then(|_| {
                    if matches!(g, Value::Nil) { return Err(format!("attempt to call {}, which is nil", describe(&c.0)).into()); }
                    if self.depth == 1 { self.at = *line; }
                    self.enter(&g, top)
                });
                self.stack.truncate(top);
                r.map_err(|x| add_line(x, *line))
            }
            Expr::Method(c, line) => {
                let o = self.eval(&c.0, f)?;
                let g = self.index(&o, &c.1).map_err(|x| add_line(x, *line))?;
                let top = self.stack.len();
                self.stack.push(o);
                let r = self.push_args(&c.2, f).and_then(|_| {
                    if matches!(g, Value::Nil) { return Err(format!("attempt to call method '{}', which is nil", c.1.show()).into()); }
                    self.enter(&g, top)
                });
                self.stack.truncate(top);
                r.map_err(|x| add_line(x, *line))
            }
            Expr::Vararg => Ok(Vals::Many(f.extra.to_vec())),
            e => Ok(Vals::One(self.eval(e, f)?)),
        }
    }

    fn eval(&mut self, e: &Expr, f: &Frame) -> Result<Value> {
        Ok(match e {
            Expr::Const(v) => v.clone(),
            Expr::Local(s) => match &self.stack[f.base + *s as usize] { Value::Cell(c) => c.borrow().clone(), v => v.clone() },
            Expr::Up(u) => f.clo.ups[*u as usize].borrow().clone(),
            Expr::Global(k) => {
                let g = self.globals.borrow();
                let v = g.get(k);
                if !v.is_nil() || g.meta.is_none() { return Ok(v); }
                drop(g);
                self.index(&Value::Table(self.globals.clone()), k)?
            }
            Expr::Index(e, line) => {
                let o = self.eval(&e.0, f)?;
                let k = self.eval(&e.1, f)?;
                if let Value::Table(t) = &o { let v = t.borrow().get(&k); if !v.is_nil() { return Ok(v); } }
                if o.is_nil() && self.lenient && !matches!(e.0, Expr::Global(_)) { return Ok(Value::Nil); }
                if o.is_nil() { return Err(at(*line, &format!("attempt to index {}, which is nil", describe(&e.0)))); }
                self.index(&o, &k).map_err(|x| add_line(x, *line))?
            }
            Expr::Call(..) | Expr::Method(..) => self.multi(e, f)?.first(),
            Expr::Vararg => f.extra.first().cloned().unwrap_or(Value::Nil),
            Expr::Paren(e) => self.eval(e, f)?,
            Expr::If(arms, other) => { for (c, v) in arms { if self.eval(c, f)?.truthy() { return self.eval(v, f); } } self.eval(other, f)? }
            Expr::Func(p) => self.closure(p, f),
            Expr::Bin(Op::And, e, _) => { let a = self.eval(&e.0, f)?; if a.truthy() { self.eval(&e.1, f)? } else { a } }
            Expr::Bin(Op::Or, e, _) => { let a = self.eval(&e.0, f)?; if a.truthy() { a } else { self.eval(&e.1, f)? } }
            Expr::Bin(op, e, line) => {
                let a = self.eval(&e.0, f)?;
                let b = self.eval(&e.1, f)?;
                self.binary(*op, a, b).map_err(|x| add_line(named(x, &e.0, &e.1), *line))?
            }
            Expr::Un(op, e, line) => { let v = self.eval(e, f)?; self.unary(*op, v).map_err(|x| add_line(x, *line))? }
            Expr::Table(items, line) => {
                let t = self.table();
                self.alloc(64)?;
                let mut n = 0;
                for (i, (k, v)) in items.iter().enumerate() {
                    match k {
                        Some(k) => { let k = self.eval(k, f)?; let v = self.eval(v, f)?; self.set_index(&Value::Table(t.clone()), &k, v).map_err(|x| add_line(x, *line))?; }
                        None if i + 1 == items.len() => {
                            let v = self.multi(v, f)?.all();
                            self.alloc(v.len() * 32)?;
                            let mut t = t.borrow_mut();
                            for v in v { n += 1; t.set(&Value::Int(n), v); }
                        }
                        None => { let v = self.eval(v, f)?; self.alloc(32)?; n += 1; t.borrow_mut().set(&Value::Int(n), v); }
                    }
                }
                Value::Table(t)
            }
        })
    }

    fn unary(&mut self, op: Un, v: Value) -> Result<Value> {
        let ev = match (op, &v) {
            (Un::Not, v) => return Ok(Value::Bool(!v.truthy())),
            (Un::Neg, Value::Int(i)) => return Ok(Value::Int(i.wrapping_neg())),
            (Un::Neg, Value::Num(n)) => return Ok(Value::Num(-n)),
            (Un::Neg, _) => "__unm",
            (Un::Len, Value::Str(s)) => return Ok(Value::Int(s.len() as i64)),
            (Un::Len, _) => "__len",
            (Un::BNot, _) => { if let Some(i) = v.int() { return Ok(Value::Int(!i)); } "__bnot" }
        };
        let m = self.meta(&v, ev);
        if !m.is_nil() { return Ok(self.call(&m, &[v.clone(), v])?.into_iter().next().unwrap_or(Value::Nil)); }
        match (op, &v) {
            (Un::Len, Value::Table(t)) => Ok(Value::Int(t.borrow().len() as i64)),
            (Un::Neg, v) if v.num().is_some() => Ok(Value::Num(-v.num().unwrap())),
            (_, Value::Nil) if self.lenient => Ok(if op == Un::Len { Value::Int(0) } else { Value::Nil }),
            (Un::Len, v) => Err(format!("attempt to get the length of a {} value", v.type_name()).into()),
            (_, v) => Err(format!("attempt to do arithmetic on a {} value", v.type_name()).into()),
        }
    }

    pub(crate) fn less(&mut self, a: &Value, b: &Value, eq: bool) -> Result<bool> {
        Ok(match (a, b) {
            (Value::Int(a), Value::Int(b)) => if eq { a <= b } else { a < b },
            (Value::Num(a), Value::Num(b)) => if eq { a <= b } else { a < b },
            (Value::Int(a), Value::Num(b)) => value::order(*a, *b).is_some_and(|o| if eq { o.is_le() } else { o.is_lt() }),
            (Value::Num(a), Value::Int(b)) => value::order(*b, *a).is_some_and(|o| if eq { o.is_ge() } else { o.is_gt() }),
            (Value::Str(a), Value::Str(b)) => if eq { a <= b } else { a < b },
            _ => {
                let ev = if eq { "__le" } else { "__lt" };
                let mut m = self.meta(a, ev);
                if m.is_nil() { m = self.meta(b, ev); }
                if m.is_nil() && self.lenient {
                    if a.is_nil() || b.is_nil() { return Ok(false); }
                    // "87" from a form is as good as 87.
                    if let (Some(x), Some(y)) = (a.num(), b.num()) { return Ok(if eq { x <= y } else { x < y }); }
                }
                if m.is_nil() { return Err(format!("attempt to compare {} with {}", a.type_name(), b.type_name()).into()); }
                self.call(&m, &[a.clone(), b.clone()])?.first().is_some_and(Value::truthy)
            }
        })
    }

    fn binary(&mut self, op: Op, a: Value, b: Value) -> Result<Value> {
        use Value::{Bool, Int, Num};
        match (op, &a, &b) {
            (Op::Add, Int(a), Int(b)) => return Ok(Int(a.wrapping_add(*b))),
            (Op::Sub, Int(a), Int(b)) => return Ok(Int(a.wrapping_sub(*b))),
            (Op::Mul, Int(a), Int(b)) => return Ok(Int(a.wrapping_mul(*b))),
            (Op::Add, Num(a), Num(b)) => return Ok(Num(a + b)),
            (Op::Sub, Num(a), Num(b)) => return Ok(Num(a - b)),
            (Op::Mul, Num(a), Num(b)) => return Ok(Num(a * b)),
            (Op::Lt, a, b) => return self.less(a, b, false).map(Bool),
            (Op::Le, a, b) => return self.less(a, b, true).map(Bool),
            (Op::Gt, a, b) => return self.less(b, a, false).map(Bool),
            (Op::Ge, a, b) => return self.less(b, a, true).map(Bool),
            (Op::Eq | Op::Ne, a, b) => {
                let mut r = a.raw_eq(b);
                if let (false, Value::Table(_), Value::Table(_)) = (r, a, b) {
                    let mut m = self.meta(a, "__eq");
                    if m.is_nil() { m = self.meta(b, "__eq"); }
                    if !m.is_nil() { r = self.call(&m, &[a.clone(), b.clone()])?.first().is_some_and(Value::truthy); }
                }
                return Ok(Bool(r == (op == Op::Eq)));
            }
            (Op::Concat, Value::Str(_) | Int(_) | Num(_), Value::Str(_) | Int(_) | Num(_)) => {
                let (a, b) = (self.tostr(&a)?, self.tostr(&b)?);
                self.alloc(a.len() + b.len())?;
                return Ok(Value::Str([&*a, &*b].concat().into()));
            }
            _ => {}
        }
        let ev = match op {
            Op::Add => "__add", Op::Sub => "__sub", Op::Mul => "__mul", Op::Div => "__div", Op::IDiv => "__idiv", Op::Mod => "__mod", Op::Pow => "__pow",
            Op::Concat => "__concat", Op::BAnd => "__band", Op::BOr => "__bor", Op::BXor => "__bxor", Op::Shl => "__shl", _ => "__shr",
        };
        let mut m = self.meta(&a, ev);
        if m.is_nil() { m = self.meta(&b, ev); }
        if !m.is_nil() { return Ok(self.call(&m, &[a, b])?.into_iter().next().unwrap_or(Value::Nil)); }
        if self.lenient && (a.is_nil() || b.is_nil()) {
            if op != Op::Concat { return Ok(Value::Nil); }
            let v = if a.is_nil() { b } else { a };
            return Ok(if v.is_nil() { Value::from("") } else { Value::Str(self.tostr(&v)?) });
        }
        if op == Op::Concat {
            let v = if matches!(a, Value::Str(_) | Int(_) | Num(_)) { &b } else { &a };
            return Err(format!("attempt to join a {} value to text", v.type_name()).into());
        }
        if matches!(op, Op::BAnd | Op::BOr | Op::BXor | Op::Shl | Op::Shr) {
            let (Some(x), Some(y)) = (a.int(), b.int()) else { return Err("bitwise operators need whole numbers".into()) };
            let shift = |x: i64, n: i64| match n { 0..=63 => ((x as u64) << n) as i64, -63..=-1 => ((x as u64) >> -n) as i64, _ => 0 };
            return Ok(Int(match op { Op::BAnd => x & y, Op::BOr => x | y, Op::BXor => x ^ y, Op::Shl => shift(x, y), _ => shift(x, y.saturating_neg()) }));
        }
        if let (Int(x), Int(y), Op::IDiv | Op::Mod) = (&a, &b, op) {
            if *y == 0 { return Err("attempt to divide by zero".into()); }
            let (q, r) = (x.wrapping_div(*y), x.wrapping_rem(*y));
            let fix = r != 0 && (r < 0) != (*y < 0);
            return Ok(Int(if op == Op::Mod { if fix { r + y } else { r } } else if fix { q - 1 } else { q }));
        }
        let (Some(x), Some(y)) = (a.num(), b.num()) else {
            let v = if a.num().is_none() { &a } else { &b };
            return Err(format!("attempt to do arithmetic on a {} value", v.type_name()).into());
        };
        Ok(match op {
            Op::Add | Op::Sub | Op::Mul => {
                let v = match op { Op::Add => x + y, Op::Sub => x - y, _ => x * y };
                // "10" + 1 is 11, not 11.0.
                if !matches!(a, Num(_)) && !matches!(b, Num(_)) { Value::from(v) } else { Num(v) }
            }
            Op::Div => Num(x / y),
            Op::IDiv => Num((x / y).floor()),
            Op::Pow => Num(x.powf(y)),
            _ => { let r = x % y; Num(if r != 0.0 && (r < 0.0) != (y < 0.0) { r + y } else { r }) }
        })
    }
}

/// Say which of the two has no value, if a name tells it.
fn named(x: Error, a: &Expr, b: &Expr) -> Error {
    let Value::Str(s) = &x.0 else { return x };
    let s = String::from_utf8_lossy(s);
    if s.starts_with("line ") || !s.contains("nil") { return x; }
    let word = |e: &Expr| match e {
        Expr::Global(n) => Some(n.show()),
        Expr::Index(e, _) => match &e.1 { Expr::Const(k @ Value::Str(_)) => Some(k.show()), _ => None },
        _ => None,
    };
    // With two names it isn't known which one it was.
    match (word(a), word(b)) { (Some(n), None) | (None, Some(n)) => format!("{s}: {n} has no value").into(), _ => x }
}
fn describe(e: &Expr) -> String {
    match e {
        Expr::Global(n) => format!("'{}'", n.show()),
        Expr::Index(e, _) => match &e.1 { Expr::Const(k) => format!("field '{}'", k.show()), _ => "a table entry".into() },
        Expr::Local(_) | Expr::Up(_) => "a local variable".into(),
        _ => "a value".into(),
    }
}
fn key_name(k: &Value) -> String { if let Value::Str(_) = k { format!(" (field '{}')", k.show()) } else { String::new() } }
fn at(line: u32, m: &str) -> Error { format!("line {line}: {m}").into() }
/// Say where an error happened, once.
fn add_line(e: Error, line: u32) -> Error {
    match &e.0 { Value::Str(s) if !s.starts_with(b"line ") => at(line, &String::from_utf8_lossy(s)), _ => e }
}
