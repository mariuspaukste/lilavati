//! From text to a tree: words, precedence, scopes and `goto`.
use crate::ast::*;
use crate::value::{parse_number, Value};
use std::rc::Rc;

#[derive(Clone, PartialEq, Debug)]
enum T { Name(String), Str(Vec<u8>), Num(String), Sym(&'static str), Eof }

const WORDS: [&str; 22] = ["and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while"];
const SYMS: [&str; 33] = ["...", "..", "==", "~=", "<=", ">=", "<<", ">>", "//", "::", "+", "-", "*", "/", "%", "^", "#", "&", "~", "|", "<", ">", "=", "(", ")", "{", "}", "[", "]", ";", ":", ",", "."];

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

fn lex(src: &str) -> R<Vec<(T, u32)>> {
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
                    line += b[s..e].iter().filter(|c| **c == b'\n').count() as u32;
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
                let mut l = line;
                line += b[s..e].iter().filter(|c| **c == b'\n').count() as u32;
                if b[s..e].starts_with(b"\r\n") { s += 2; l += 1 } else if b[s..e].starts_with(b"\n") { s += 1; l += 1 }
                out.push((T::Str(b[s..e].to_vec()), l));
                i = a;
                continue;
            }
        }
        if c == b'"' || c == b'\'' {
            let (v, a, l) = string(b, i, line)?;
            out.push((T::Str(v), line));
            i = a;
            line = l;
            continue;
        }
        if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(|c| c.is_ascii_digit())) {
            let st = i;
            let hex = b[i..].starts_with(b"0x") || b[i..].starts_with(b"0X");
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.' || (matches!(b[i], b'+' | b'-') && if hex { matches!(b[i - 1], b'p' | b'P') } else { matches!(b[i - 1], b'e' | b'E') })) { i += 1; }
            out.push((T::Num(src[st..i].into()), line));
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let st = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
            let w = &src[st..i];
            out.push((WORDS.iter().find(|k| **k == w).map_or_else(|| T::Name(w.into()), |k| T::Sym(k)), line));
            continue;
        }
        let s = SYMS.iter().find(|s| b[i..].starts_with(s.as_bytes())).ok_or_else(|| {
            format!("line {line}: unexpected character '{}'", src[i..].chars().next().unwrap_or('?'))
        })?;
        out.push((T::Sym(s), line));
        i += s.len();
    }
    out.push((T::Eof, line));
    Ok(out)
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
    scope: Vec<(String, u32)>,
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

struct P { t: Vec<(T, u32)>, i: usize, fs: Vec<Fs>, depth: u32, fill: Option<Fill>, to: Option<String> }

pub fn parse(src: &str, fill: Option<Fill>) -> R<Rc<Proto>> {
    let mut p = P { fill, to: None, t: lex(src)?, i: 0, fs: vec![Fs { vararg: true, ..Fs::default() }], depth: 0 };
    let body = p.block()?;
    if *p.peek() != T::Eof { return Err(p.near("unexpected")); }
    p.landed()?;
    let f = p.fs.pop().unwrap();
    Ok(Rc::new(Proto { params: 0, vararg: true, slots: f.captured.len() as u32, captured: f.captured, ups: f.ups, body, name: "script".into() }))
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
    fn next(&mut self) -> T { let t = self.t[self.i].0.clone(); if self.i + 1 < self.t.len() { self.i += 1; } t }
    fn is(&self, s: &str) -> bool { matches!(self.peek(), T::Sym(x) if *x == s) }
    fn eat(&mut self, s: &str) -> bool { let y = self.is(s); if y { self.i += 1; } y }
    fn near(&self, m: &str) -> String {
        let t = match self.peek() { T::Name(s) => s.clone(), T::Str(_) => "a string".into(), T::Num(n) => n.clone(), T::Sym(s) => format!("'{s}'"), T::Eof => "end of script".into() };
        format!("line {}: {m} {t}", self.line())
    }
    fn want(&mut self, s: &str) -> R<()> { if self.eat(s) { Ok(()) } else { Err(self.near(&format!("expected '{s}' but found"))) } }
    fn close(&mut self, s: &str, from: u32) -> R<()> {
        if self.eat(s) { Ok(()) } else { Err(self.near(&format!("expected '{s}' (to close line {from}) but found"))) }
    }
    fn name(&mut self) -> R<String> { match self.peek().clone() { T::Name(n) => { self.i += 1; Ok(n) } _ => Err(self.near("expected a name but found")) } }

    fn f(&mut self) -> &mut Fs { self.fs.last_mut().unwrap() }
    fn declare(&mut self, n: String) -> u32 {
        let f = self.f();
        let s = f.captured.len() as u32;
        f.captured.push(false);
        f.scope.push((n, s));
        s
    }
    fn find_up(&mut self, lv: usize, n: &str) -> Option<u32> {
        if let Some(i) = self.fs[lv].up_names.iter().position(|u| u == n) { return Some(i as u32); }
        if lv == 0 { return None; }
        let local = self.fs[lv - 1].scope.iter().rev().find(|(s, _)| s == n).map(|x| x.1);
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
        if let Some((_, s)) = self.f().scope.iter().rev().find(|(s, _)| s == n) { return Expr::Local(*s); }
        match self.find_up(self.fs.len() - 1, n) { Some(u) => Expr::Up(u), None => Expr::Global(Value::from(n)) }
    }

    fn deeper(&mut self) -> R<()> {
        self.depth += 1;
        if self.depth > 120 { Err(format!("line {}: nested too deeply", self.line())) } else { Ok(()) }
    }
    fn block(&mut self) -> R<Vec<Stmt>> {
        let keep = self.f().scope.len();
        let r = self.stmts();
        self.f().scope.truncate(keep);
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
            if self.eat("return") {
                let e = if ["end", "else", "elseif", "until", ";"].iter().any(|s| self.is(s)) || *self.peek() == T::Eof { vec![] } else { self.exprs()? };
                self.eat(";");
                out.push(Stmt::Return(e));
                if !(["end", "else", "elseif", "until"].iter().any(|s| self.is(s)) || *self.peek() == T::Eof) { return Err(self.near("return must come last, before")); }
                break;
            }
            out.push(self.stmt()?);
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
        let line = self.line();
        if self.eat("local") {
            if self.eat("function") {
                let n = self.name()?;
                let s = self.declare(n.clone());
                return Ok(Stmt::LocalFunc(s, self.func(n, false, line)?));
            }
            let mut names = vec![];
            loop {
                names.push(self.name()?);
                if self.eat("<") { self.name()?; self.want(">")?; }
                if !self.eat(",") { break; }
            }
            let e = if self.eat("=") { self.exprs()? } else { vec![] };
            return Ok(Stmt::Local(names.into_iter().map(|n| self.declare(n)).collect(), e));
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
                self.close("end", line)?;
                return Ok(Stmt::If(arms, other));
            }
        }
        if self.eat("while") {
            let c = self.expr(0)?;
            self.want("do")?;
            let b = self.looped()?;
            self.close("end", line)?;
            return Ok(Stmt::While(c, b));
        }
        if self.eat("do") { let b = self.block()?; self.close("end", line)?; return Ok(Stmt::Do(b)); }
        if self.eat("repeat") {
            // The condition can see the body's locals.
            let keep = self.f().scope.len();
            self.f().loops += 1;
            let b = self.stmts()?;
            self.f().loops -= 1;
            self.close("until", line)?;
            let c = self.expr(0)?;
            self.f().scope.truncate(keep);
            return Ok(Stmt::Repeat(b, c));
        }
        if self.eat("for") {
            let n = self.name()?;
            let keep = self.f().scope.len();
            let st = if self.eat("=") {
                let a = self.expr(0)?;
                self.want(",")?;
                let b = self.expr(0)?;
                let c = if self.eat(",") { Some(self.expr(0)?) } else { None };
                self.want("do")?;
                let s = self.declare(n);
                Stmt::NumFor(s, Box::new((a, b, c)), self.looped()?, line)
            } else {
                let mut ns = vec![n];
                while self.eat(",") { ns.push(self.name()?); }
                self.want("in")?;
                let e = self.exprs()?;
                self.want("do")?;
                let s = ns.into_iter().map(|n| self.declare(n)).collect();
                Stmt::GenFor(s, e, self.looped()?, line)
            };
            self.close("end", line)?;
            self.f().scope.truncate(keep);
            return Ok(st);
        }
        if self.eat("function") {
            let mut n = self.name()?;
            let mut target = self.var(&n);
            let mut method = false;
            while !method && (self.is(".") || self.is(":")) {
                method = self.next() == T::Sym(":");
                let k = self.name()?;
                n = format!("{n}.{k}");
                target = Expr::Index(Box::new((target, Expr::Const(Value::from(&*k)))), line);
            }
            let f = self.func(n, method, line)?;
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
        let e = self.suffixed()?;
        if self.is("=") || self.is(",") {
            let mut l = vec![e];
            while self.eat(",") { l.push(self.suffixed()?); }
            self.want("=")?;
            if !l.iter().all(|e| matches!(e, Expr::Local(_) | Expr::Up(_) | Expr::Global(_) | Expr::Index(..))) { return Err(format!("line {line}: cannot assign to this")); }
            return Ok(Stmt::Assign(l, self.exprs()?));
        }
        if matches!(e, Expr::Call(..) | Expr::Method(..)) { Ok(Stmt::Call(e)) } else { Err(self.near("unexpected")) }
    }

    fn func(&mut self, name: String, method: bool, line: u32) -> R<Rc<Proto>> {
        self.fs.push(Fs::default());
        let mut n = 0;
        if method { self.declare("self".into()); n += 1; }
        self.want("(")?;
        if !self.eat(")") {
            loop {
                if self.eat("...") { self.f().vararg = true; break; }
                let a = self.name()?;
                self.declare(a);
                n += 1;
                if !self.eat(",") { break; }
            }
            self.want(")")?;
        }
        let body = self.block()?;
        self.close("end", line)?;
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
        if self.is("{") { return Ok(vec![self.table()?]); }
        self.want("(")?;
        if self.eat(")") { return Ok(vec![]); }
        let e = self.exprs()?;
        self.want(")")?;
        Ok(e)
    }
    fn suffixed(&mut self) -> R<Expr> {
        let mut e = match self.peek().clone() {
            T::Name(n) => { self.i += 1; self.var(&n) }
            T::Sym("(") => { self.i += 1; let e = self.expr(0)?; self.want(")")?; Expr::Paren(Box::new(e)) }
            _ => return Err(self.near("unexpected")),
        };
        // Long chains nest in the tree, so they count towards the depth limit too.
        let depth = self.depth;
        loop {
            let line = self.line();
            let more = [".", "[", ":", "(", "{"].iter().any(|s| self.is(s)) || matches!(self.peek(), T::Str(_));
            if !more { self.depth = depth; return Ok(e); }
            self.deeper()?;
            if self.eat(".") { let k = self.name()?; e = Expr::Index(Box::new((e, Expr::Const(Value::from(&*k)))), line); }
            else if self.eat("[") { let k = self.expr(0)?; self.want("]")?; e = Expr::Index(Box::new((e, k)), line); }
            else if self.eat(":") { let k = self.name()?; let a = self.args()?; e = Expr::Method(Box::new((e, Value::from(&*k), a)), line); }
            else {
                // Which function a text goes to decides whether it is a template.
                let to = match &e { Expr::Global(n) => Some(n.show().to_string()), _ => None };
                let was = std::mem::replace(&mut self.to, to);
                let a = self.args();
                self.to = was;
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
        t.iter_mut().for_each(|t| t.1 += line - 1);
        let (was, i) = (std::mem::replace(&mut self.t, t), std::mem::replace(&mut self.i, 0));
        let to = self.to.take();
        let e = self.expr(0).and_then(|e| if *self.peek() == T::Eof { Ok(e) } else { Err(self.near("a template can't go on with")) });
        (self.t, self.i, self.to) = (was, i, to);
        e
    }
    fn table(&mut self) -> R<Expr> {
        let line = self.line();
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
                self.i += 1;
                v.push((Some(Expr::Const(Value::from(&*k))), self.expr(0)?));
            } else { v.push((None, self.expr(0)?)); }
            if !self.eat(",") && !self.eat(";") { break; }
        }
        self.close("}", line)?;
        Ok(Expr::Table(v, line))
    }
    fn simple(&mut self) -> R<Expr> {
        let line = self.line();
        Ok(match self.peek().clone() {
            T::Num(n) => { self.i += 1; Expr::Const(parse_number(&n).ok_or_else(|| format!("line {line}: bad number {n}"))?) }
            T::Str(s) => { self.i += 1; self.text(s, line)? }
            T::Sym("nil") => { self.i += 1; Expr::Const(Value::Nil) }
            T::Sym("true") => { self.i += 1; Expr::Const(Value::Bool(true)) }
            T::Sym("false") => { self.i += 1; Expr::Const(Value::Bool(false)) }
            T::Sym("...") => { self.i += 1; if !self.f().vararg { return Err(format!("line {line}: '...' outside a function that takes it")); } Expr::Vararg }
            T::Sym("{") => self.table()?,
            T::Sym("function") => { self.i += 1; Expr::Func(self.func("anonymous".into(), false, line)?) }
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
        Ok(l)
    }
}
