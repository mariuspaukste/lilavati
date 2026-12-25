//! The basic functions, `table`, `math` and `os`, without files, network or processes.
use crate::value::parse_number;
use crate::*;

pub(crate) fn arg(a: &[Value], i: usize) -> &Value { a.get(i).unwrap_or(&Value::Nil) }
pub(crate) fn int(a: &[Value], i: usize) -> Result<i64> {
    let v = arg(a, i);
    v.int().ok_or_else(|| format!("argument {} must be a whole number, not {}", i + 1, if v.num().is_some() { v.show() } else { v.type_name().into() }).into())
}
pub(crate) fn num(a: &[Value], i: usize) -> Result<f64> {
    arg(a, i).num().ok_or_else(|| format!("argument {} must be a number, not {}", i + 1, arg(a, i).type_name()).into())
}
pub(crate) fn tab(a: &[Value], i: usize) -> Result<TableRef> {
    match arg(a, i) { Value::Table(t) => Ok(t.clone()), v => Err(format!("argument {} must be a table, not {}", i + 1, v.type_name()).into()) }
}
pub(crate) fn opt(a: &[Value], i: usize, d: i64) -> Result<i64> { if arg(a, i).is_nil() { Ok(d) } else { int(a, i) } }

pub(crate) fn module<H>(l: &mut Lua<H>, name: &str, f: &[(&str, Native<H>)]) -> TableRef {
    let t = l.table();
    for (n, f) in f { let v = l.native(*f); t.borrow_mut().set_str(n, v); }
    l.globals.borrow_mut().set_str(name, Value::Table(t.clone()));
    t
}

pub(crate) fn open<H>(l: &mut Lua<H>) {
    l.set_native("print", |l, a| {
        for (i, v) in a.iter().enumerate() {
            let s = l.tostr(v)?;
            if l.output.len() < 100_000 {
                if i > 0 { l.output.push('\t'); }
                l.output.push_str(&String::from_utf8_lossy(&s));
            }
        }
        if l.output.len() < 100_000 { l.output.push('\n'); }
        Ok(Vals::Zero)
    });
    l.set_native("type", |_, a| if a.is_empty() { Err("type needs an argument".into()) } else { Ok(arg(a, 0).type_name().into()) });
    l.set_native("tostring", |l, a| Ok(Value::Str(l.tostr(arg(a, 0))?).into()));
    l.set_native("tonumber", |_, a| {
        if !arg(a, 1).is_nil() {
            let b = int(a, 1)?;
            if !(2..=36).contains(&b) { return Err("base must be from 2 to 36".into()); }
            return Ok(arg(a, 0).text().and_then(|s| i64::from_str_radix(s.trim(), b as u32).ok()).map_or(Value::Nil, Value::Int).into());
        }
        Ok(match arg(a, 0) { v @ (Value::Int(_) | Value::Num(_)) => v.clone(), Value::Str(s) => std::str::from_utf8(s).ok().and_then(parse_number).unwrap_or(Value::Nil), _ => Value::Nil }.into())
    });
    l.set_native("next", |_, a| match tab(a, 0)?.borrow().next(arg(a, 1)) {
        None => Err("invalid key to 'next'".into()),
        Some(None) => Ok(Value::Nil.into()),
        Some(Some((k, v))) => Ok(Vals::Many(vec![k, v])),
    });
    l.set_native("pairs", |l, a| {
        let m = l.meta(arg(a, 0), "__pairs");
        if !m.is_nil() { return Ok(Vals::Many(l.call(&m, a)?)); }
        if l.lenient && arg(a, 0).is_nil() {
            let n = l.hidden.borrow().get_str("next");
            let t = l.table();
            return Ok(Vals::Many(vec![n, Value::Table(t), Value::Nil]));
        }
        tab(a, 0)?;
        let n = l.hidden.borrow().get_str("next");
        Ok(Vals::Many(vec![n, a[0].clone(), Value::Nil]))
    });
    let step = l.native(|l, a| {
        let i = int(a, 1)?.wrapping_add(1);
        let v = l.index(arg(a, 0), &Value::Int(i))?;
        Ok(if v.is_nil() { Value::Nil.into() } else { Vals::Many(vec![Value::Int(i), v]) })
    });
    l.hidden.borrow_mut().set_str("ipairs", step);
    let next = l.globals.borrow().get_str("next");
    l.hidden.borrow_mut().set_str("next", next);
    l.set_native("ipairs", |l, a| {
        if arg(a, 0).is_nil() && l.lenient {
            let n = l.hidden.borrow().get_str("ipairs");
            let t = l.table();
            return Ok(Vals::Many(vec![n, Value::Table(t), Value::Int(0)]));
        }
        if arg(a, 0).is_nil() { return Err("ipairs needs a table, not nil".into()); }
        let n = l.hidden.borrow().get_str("ipairs");
        Ok(Vals::Many(vec![n, a[0].clone(), Value::Int(0)]))
    });
    l.set_native("rawget", |_, a| Ok(tab(a, 0)?.borrow().get(arg(a, 1)).into()));
    l.set_native("rawset", |l, a| {
        let t = tab(a, 0)?;
        if matches!(arg(a, 1), Value::Nil) || matches!(arg(a, 1), Value::Num(n) if n.is_nan()) { return Err("table index is nil or NaN".into()); }
        l.alloc(48)?;
        t.borrow_mut().set(arg(a, 1), arg(a, 2).clone());
        Ok(a[0].clone().into())
    });
    l.set_native("rawequal", |_, a| Ok(arg(a, 0).raw_eq(arg(a, 1)).into()));
    l.set_native("rawlen", |_, a| Ok(Value::Int(match arg(a, 0) { Value::Str(s) => s.len(), _ => tab(a, 0)?.borrow().len() } as i64).into()));
    l.set_native("setmetatable", |_, a| {
        let t = tab(a, 0)?;
        if t.borrow().meta.as_ref().is_some_and(|m| !m.borrow().get_str("__metatable").is_nil()) { return Err("this metatable is protected".into()); }
        let m = if arg(a, 1).is_nil() { None } else { Some(tab(a, 1)?) };
        t.borrow_mut().meta = m;
        Ok(a[0].clone().into())
    });
    l.set_native("getmetatable", |_, a| Ok(match arg(a, 0) { Value::Table(t) => t.borrow().meta.clone().map_or(Value::Nil, |m| {
        let own = m.borrow().get_str("__metatable");
        if own.is_nil() { Value::Table(m) } else { own }
    }), _ => Value::Nil }.into()));
    l.set_native("select", |_, a| {
        if arg(a, 0).text().as_deref() == Some("#") { return Ok(Value::Int(a.len() as i64 - 1).into()); }
        let i = int(a, 0)?;
        let n = a.len() as i64;
        let i = if i < 0 { n + i } else { i };
        if i < 1 { return Err("select index out of range".into()); }
        Ok(Vals::Many(a.get(i.min(n + 1) as usize..).unwrap_or(&[]).to_vec()))
    });
    l.set_native("error", |_, a| Err(Error(arg(a, 0).clone())));
    l.set_native("assert", |l, a| {
        if arg(a, 0).truthy() { return Ok(Vals::Many(a.to_vec())); }
        Err(match a.get(1) { Some(v @ Value::Str(_)) => Error(v.clone()), Some(v) if !v.is_nil() => Error(v.clone()), _ => { let _ = l; "assertion failed".into() } })
    });
    l.set_native("pcall", |l, a| {
        let (depth, top) = (l.depth, l.stack.len());
        match l.call(arg(a, 0), a.get(1..).unwrap_or(&[])) {
            Ok(mut v) => { v.insert(0, Value::Bool(true)); Ok(Vals::Many(v)) }
            // Running out of time or memory must end the script for good.
            Err(e) if l.steps == 0 || l.mem > MAX_MEM => Err(e),
            Err(e) => { l.depth = depth; l.stack.truncate(top); Ok(Vals::Many(vec![Value::Bool(false), e.0])) }
        }
    });

    // Like pcall, with a function that gets the mistake.
    l.set_native("xpcall", |l, a| {
        let (depth, top) = (l.depth, l.stack.len());
        match l.call(arg(a, 0), a.get(2..).unwrap_or(&[])) {
            Ok(mut v) => { v.insert(0, Value::Bool(true)); Ok(Vals::Many(v)) }
            Err(e) if l.steps == 0 || l.mem > MAX_MEM => Err(e),
            Err(e) => {
                l.depth = depth;
                l.stack.truncate(top);
                let mut v = l.call(arg(a, 1), &[e.0])?;
                v.insert(0, Value::Bool(false));
                Ok(Vals::Many(v))
            }
        }
    });
    // A script made from text, or nothing and why.
    l.set_native("load", |l, a| {
        let mut src = vec![];
        match arg(a, 0) {
            Value::Str(s) => src.extend_from_slice(s),
            f => while let Some(Value::Str(s)) = l.call(f, &[])?.into_iter().next().filter(|v| !matches!(v, Value::Str(s) if s.is_empty())) {
                l.alloc(s.len())?;
                src.extend_from_slice(&s);
            },
        }
        if a.len() > 3 { return Err("load: a script can't be given globals of its own here".into()); }
        l.alloc(src.len())?;
        Ok(match l.load(&String::from_utf8_lossy(&src)) {
            Ok(f) => f.into(),
            Err(e) => Vals::Many(vec![Value::Nil, e.0]),
        })
    });
    let all = Value::Table(l.globals.clone());
    l.globals.borrow_mut().set_str("_G", all);

    let t = module(l, "math", &[
        ("floor", |_, a| whole(a, f64::floor)),
        ("ceil", |_, a| whole(a, f64::ceil)),
        ("abs", |_, a| Ok(match arg(a, 0) { Value::Int(i) => Value::Int(i.wrapping_abs()), _ => Value::Num(num(a, 0)?.abs()) }.into())),
        ("sqrt", |_, a| Ok(Value::Num(num(a, 0)?.sqrt()).into())),
        ("sin", |_, a| Ok(Value::Num(num(a, 0)?.sin()).into())),
        ("cos", |_, a| Ok(Value::Num(num(a, 0)?.cos()).into())),
        ("tan", |_, a| Ok(Value::Num(num(a, 0)?.tan()).into())),
        ("asin", |_, a| Ok(Value::Num(num(a, 0)?.asin()).into())),
        ("acos", |_, a| Ok(Value::Num(num(a, 0)?.acos()).into())),
        ("atan", |_, a| Ok(Value::Num(num(a, 0)?.atan2(if arg(a, 1).is_nil() { 1.0 } else { num(a, 1)? })).into())),
        ("exp", |_, a| Ok(Value::Num(num(a, 0)?.exp()).into())),
        ("log", |_, a| { let x = num(a, 0)?; Ok(Value::Num(if arg(a, 1).is_nil() { x.ln() } else { x.ln() / num(a, 1)?.ln() }).into()) }),
        ("fmod", |_, a| Ok(match (arg(a, 0), arg(a, 1)) {
            (Value::Int(_), Value::Int(0)) => return Err("fmod: can't divide by zero".into()),
            (Value::Int(x), Value::Int(y)) => Value::Int(x.wrapping_rem(*y)),
            _ => Value::Num(num(a, 0)? % num(a, 1)?),
        }.into())),
        ("modf", |_, a| {
            let x = num(a, 0)?;
            let whole = if let Value::Int(i) = arg(a, 0) { Value::Int(*i) } else { Value::from(x.trunc()) };
            Ok(Vals::Many(vec![whole, Value::Num(if x.is_infinite() { 0.0 } else { x.fract() })]))
        }),
        ("ult", |_, a| Ok(Value::Bool((int(a, 0)? as u64) < int(a, 1)? as u64).into())),
        ("deg", |_, a| Ok(Value::Num(num(a, 0)? * (180.0 / std::f64::consts::PI)).into())),
        ("rad", |_, a| Ok(Value::Num(num(a, 0)? * (std::f64::consts::PI / 180.0)).into())),
        ("tointeger", |_, a| Ok(match arg(a, 0) { Value::Str(_) => Value::Nil, v => v.int().map_or(Value::Nil, Value::Int) }.into())),
        ("type", |_, a| Ok(match arg(a, 0) { Value::Int(_) => "integer".into(), Value::Num(_) => "float".into(), _ => Value::Nil }.into())),
        ("max", |l, a| best(l, a, true)),
        ("min", |l, a| best(l, a, false)),
        ("randomseed", |l, a| { l.seed = (num(a, 0).unwrap_or(1.0).to_bits() ^ 0x9E37_79B9_7F4A_7C15) | 1; Ok(Vals::Zero) }),
        ("random", |l, a| {
            // xorshift64*: the same numbers every run, so documents rebuild the same.
            l.seed ^= l.seed >> 12;
            l.seed ^= l.seed << 25;
            l.seed ^= l.seed >> 27;
            let r = l.seed.wrapping_mul(0x2545_F491_4F6C_DD1D);
            if a.is_empty() { return Ok(Value::Num((r >> 11) as f64 / (1u64 << 53) as f64).into()); }
            let (lo, hi) = if a.len() > 1 { (int(a, 0)?, int(a, 1)?) } else { (1, int(a, 0)?) };
            if lo > hi { return Err("random: the range is empty".into()); }
            let n = (hi as i128 - lo as i128 + 1) as u128;
            Ok(Value::Int((lo as i128 + (r as u128 % n) as i128) as i64).into())
        }),
    ]);
    t.borrow_mut().set_str("pi", Value::Num(std::f64::consts::PI));
    t.borrow_mut().set_str("huge", Value::Num(f64::INFINITY));
    t.borrow_mut().set_str("maxinteger", Value::Int(i64::MAX));
    t.borrow_mut().set_str("mininteger", Value::Int(i64::MIN));

    module(l, "table", &[
        ("insert", |l, a| {
            let t = tab(a, 0)?;
            l.alloc(48)?;
            let mut t = t.borrow_mut();
            let n = t.len() as i64;
            if a.len() < 3 { t.set(&Value::Int(n + 1), arg(a, 1).clone()); return Ok(Vals::Zero); }
            let i = int(a, 1)?;
            if i < 1 || i > n + 1 { return Err("position out of range".into()); }
            t.arr.insert(i as usize - 1, a[2].clone());
            drop(t);
            l.step((n - i + 1) as u64 / 64)?;
            Ok(Vals::Zero)
        }),
        ("remove", |l, a| {
            let t = tab(a, 0)?;
            let n = t.borrow().len() as i64;
            if n == 0 { return Ok(Value::Nil.into()); }
            let i = opt(a, 1, n)?;
            if i == n + 1 { return Ok(Value::Nil.into()); }
            if i < 1 || i > n { return Err("position out of range".into()); }
            l.step((n - i) as u64 / 64)?;
            let v = t.borrow_mut().arr.remove(i as usize - 1);
            Ok(v.into())
        }),
        ("concat", |l, a| {
            let t = tab(a, 0)?;
            let sep = if arg(a, 1).is_nil() { "".as_bytes().into() } else { l.tostr(arg(a, 1))? };
            let (i, j) = (opt(a, 2, 1)?, opt(a, 3, t.borrow().len() as i64)?);
            let mut out = vec![];
            for k in i..=j {
                let v = t.borrow().get(&Value::Int(k));
                if !matches!(v, Value::Str(_) | Value::Int(_) | Value::Num(_)) { return Err(format!("concat: item {k} is a {}", v.type_name()).into()); }
                let s = l.tostr(&v)?;
                l.alloc(s.len() + sep.len())?;
                if k > i { out.extend_from_slice(&sep); }
                out.extend_from_slice(&s);
                l.step(1)?;
            }
            Ok(Value::Str(out.into()).into())
        }),
        ("unpack", |l, a| {
            let t = tab(a, 0)?;
            let (i, j) = (opt(a, 1, 1)?, opt(a, 2, t.borrow().len() as i64)?);
            if j.saturating_sub(i) > 100_000 { return Err("too many values to unpack".into()); }
            l.alloc((j - i + 1).max(0) as usize * 32)?;
            let t = t.borrow();
            Ok(Vals::Many((i..=j).map(|k| t.get(&Value::Int(k))).collect()))
        }),
        ("pack", |l, a| {
            let t = l.table();
            l.alloc(a.len() * 32)?;
            for (i, v) in a.iter().enumerate() { t.borrow_mut().set(&Value::Int(i as i64 + 1), v.clone()); }
            t.borrow_mut().set_str("n", Value::Int(a.len() as i64));
            Ok(Value::Table(t).into())
        }),
        ("sort", |l, a| {
            let t = tab(a, 0)?;
            let mut v = t.borrow().arr.clone();
            let f = arg(a, 1).clone();
            let mut w = 1;
            // Merge sort: safe with any comparison function, and stable.
            while w < v.len() {
                let mut out = Vec::with_capacity(v.len());
                for c in v.chunks(w * 2) {
                    let (x, y) = c.split_at(w.min(c.len()));
                    let (mut i, mut j) = (0, 0);
                    while i < x.len() && j < y.len() {
                        l.step(1)?;
                        let y_first = if f.is_nil() { l.less(&y[j], &x[i], false)? } else { l.call(&f, &[y[j].clone(), x[i].clone()])?.first().is_some_and(Value::truthy) };
                        if y_first { out.push(y[j].clone()); j += 1; } else { out.push(x[i].clone()); i += 1; }
                    }
                    out.extend_from_slice(&x[i..]);
                    out.extend_from_slice(&y[j..]);
                }
                v = out;
                w *= 2;
            }
            t.borrow_mut().arr = v;
            Ok(Vals::Zero)
        }),
    ]);
    crate::lib_utf8::open(l);
    let s = crate::lib_string::open(l);
    l.strings = Value::Table(s);
}

fn whole(a: &[Value], f: fn(f64) -> f64) -> Result<Vals> {
    if let Value::Int(i) = arg(a, 0) { return Ok(Value::Int(*i).into()); }
    Ok(Value::from(f(num(a, 0)?)).into())
}
fn best<H>(l: &mut Lua<H>, a: &[Value], max: bool) -> Result<Vals> {
    num(a, 0)?;
    let mut b = a[0].clone();
    for (i, v) in a.iter().enumerate().skip(1) {
        num(a, i)?;
        if if max { l.less(&b, v, false)? } else { l.less(v, &b, false)? } { b = v.clone(); }
    }
    Ok(b.into())
}
