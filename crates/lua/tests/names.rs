//! What an editor asks: names and their places, mistakes with their mending,
//! lines in order. And what was taken from Luau.
use lilavati_lua::names::{look, tidy, Use};
use lilavati_lua::Lua;

fn run(src: &str) -> Result<String, String> {
    let mut l = Lua::new(());
    l.set_budget(20_000_000);
    l.run(src).map(|v| v.iter().map(|v| v.show()).collect::<Vec<_>>().join(" ")).map_err(|e| e.to_string())
}
#[track_caller]
fn is(src: &str, want: &str) { assert_eq!(run(src).as_deref(), Ok(want), "{src}"); }
/// What is told, and the script once it is mended.
#[track_caller]
fn mended(src: &str, told: &str, want: &str) {
    let (_, e) = look(src, None);
    let (what, fix) = e.unwrap_or_else(|| panic!("{src} has no mistake"));
    assert_eq!(what, told, "{src}");
    let f = fix.unwrap_or_else(|| panic!("{src}: {what}: no fix"));
    let new = format!("{}{}{}", &src[..f.at as usize], f.put, &src[f.to as usize..]);
    assert_eq!(new, want);
    assert!(look(&new, None).1.is_none(), "{new}: {:?}", look(&new, None).1);
}

// spec: lua.comforts
#[test]
fn taken_from_luau() {
    is("local a = 1 a += 2 a *= 5 a -= 1 a /= 2 return a", "7.0");
    is("local s = 'a' s ..= 'b' .. 'c' return s", "abc");
    is("local n = 0 local t = { 5 } local function i() n += 1 return 1 end t[i()] += 1 return t[1], n", "6 1");
    is("local s = 0 for i = 1, 5 do if i % 2 == 0 then continue end s += i end return s", "9");
    is("local i, s = 0, 0 while i < 5 do i += 1 if i == 2 then continue end s += i end repeat i -= 1 if i == 1 then continue end s += 1 until i <= 0 return s", "17");
    is("local continue = 3 for i = 1, 2 do continue = continue + 1 end return continue", "5");
    is("local n = 7 return if n > 5 then 'high' elseif n > 3 then 'middle' else 'low'", "high");
    is("local t = { if false then 1 else 2, 3 } return t[1] + t[2], (if true then 1 else 2) + 1", "5 2");
    is("local n = 2 return `{n} and {n + 1}`, `{'}'}` .. `a\\{b\\}\\`c`, ``", "2 and 3 }a{b}`c ");
    is("local t = { a = { b = 4 } } return `x{t.a.b}y{`in {t.a.b}`}`, #`a\nb`", "x4yin 4 3");
    is("return 1 != 2, 1 ~= 1", "true false");
    is("return ('a'):rep(2), string.upper`x`", "aa X");
    assert!(run("return `a{1`").unwrap_err().contains("needs its }"));
    assert!(run("return `a").unwrap_err().contains("at its end"));
    assert!(run("return if true then 1").unwrap_err().contains("needs an else"));
    assert!(run("local a = 1\n\nlocal b = `x\ny{nothing.a}`").unwrap_err().starts_with("line 4"), "{:?}", run("local a = 1\n\nlocal b = `x\ny{nothing.a}`"));
}
// spec: lua.mistakes
#[test]
fn mistakes_are_told_where_they_are_and_mended() {
    mended("for i = 1, 3 do\n  f(i)\n\ng()\n", "line 1: this for has no 'end'", "for i = 1, 3 do\n  f(i)\nend\n\ng()\n");
    mended("for i = 1, 3 do\n  if i > 1 then\n    f(i)\nend\ng()\n", "line 2: this if has no 'end'", "for i = 1, 3 do\n  if i > 1 then\n    f(i)\n  end\nend\ng()\n");
    mended("local function a()\n  return 1", "line 1: this function has no 'end'", "local function a()\n  return 1\nend");
    mended("if a then\n  f()\nelse if b then\n  g()\nend\n", "line 3: write elseif as one word, or this if needs an end of its own", "if a then\n  f()\nelseif b then\n  g()\nend\n");
    mended("f()\nend\n", "line 2: there is nothing that this end belongs to", "f()\n\n");
    mended("f(\"a\"\ng(\"b\")\n", "line 1: this ( is never closed. A ) is missing", "f(\"a\")\ng(\"b\")\n");
    mended("local t = { 1, 2\nlocal u = 3", "line 1: this { is never closed. A } is missing", "local t = { 1, 2}\nlocal u = 3");
    mended("if a = 1 then f() end", "line 1: to compare, write == with two signs", "if a == 1 then f() end");
    mended("if a > 1\n  f()\nend", "line 1: 'then' is missing at the end", "if a > 1 then\n  f()\nend");
    mended("for i = 1, 2\n  f()\nend", "line 1: 'do' is missing at the end", "for i = 1, 2 do\n  f()\nend");
    mended("if a && b then f() end", "line 1: write and instead of &&", "if a and b then f() end");
    mended("if a || b then f() end", "line 1: write or instead of ||", "if a or b then f() end");
    mended("local n = 1\nn++\n", "line 2: write += 1 instead of ++", "local n = 1\nn += 1\n");
    mended("f(\"a)\ng(\"b\")", "line 1: unfinished string", "f(\"a\")\ng(\"b\")");
    mended("heading(\"Hello\nf()", "line 1: unfinished string", "heading(\"Hello\")\nf()");
}
// spec: lua.names
#[test]
fn names_are_found_where_they_are_known() {
    let src = "local a = 1\nlocal function f(x, y)\n  local a = x + a\n  for i, r in ipairs(y) do a += r.size end\n  return a\nend\nprint(f(a, {}), `{a}`)\nb = zoo.name\n";
    let (n, e) = look(src, None);
    assert!(e.is_none(), "{e:?}");
    let at = |s: &str, k: usize| src.match_indices(s).nth(k).unwrap().0 as u32;
    let of = |name: &str, k: usize| n.all.iter().filter(|b| b.name == name).nth(k).unwrap();
    assert_eq!((of("a", 0).at, of("a", 0).kind, of("a", 0).uses.len()), (6, "local", 3), "{:?}", of("a", 0));
    assert_eq!((of("a", 1).uses.len(), of("a", 1).writes.len()), (2, 1), "{:?}", of("a", 1));
    assert_eq!((of("x", 0).kind, of("x", 0).at, of("r", 0).kind), ("value", at("x, y", 0), "loop"));
    assert_eq!(of("a", 0).after, 11);
    assert_eq!(&src[..of("r", 0).after as usize][src[..of("r", 0).after as usize].len() - 2..], "do");
    assert!(of("x", 0).to < at("print", 0));
    for b in &n.all { for p in b.uses.iter().chain(&b.writes).chain([&b.at]) { assert!(src[*p as usize..].starts_with(&b.name), "{} at {p}", b.name); } }
    assert!(n.globals.iter().any(|g| g.name == "b" && g.how == Use::Write) && n.globals.iter().any(|g| g.name == "print" && g.how == Use::Call));
    assert!(n.paths.iter().any(|p| p.len() == 2 && p[0].0 == "zoo" && p[1] == ("name".into(), at("name", 0))), "{:?}", n.paths);
    assert_eq!(n.pairs.iter().filter(|p| &src[p[0].0 as usize..p[0].1 as usize] == "for").count(), 1);
    // Half a script tells what it can.
    assert_eq!(look("local one = 1\nprint(one", None).0.all[0].uses.len(), 1);
}
// spec: lua.order
#[test]
fn lines_are_put_in_order() {
    let untidy = "local t = {\n1,\n      2,\n}\nfor i = 1, 3 do\nif i > 1 then\nf(i, {\na = 1 })\n   else\n-- why\ng()\nend\nend\nlocal s = [[\n  kept\nas it is]]\nlocal x = 1\n+ 2\nh(function()\nreturn 1\nend)\nlocal v = if x then\n1 else 2\nk()\n";
    let want = "local t = {\n  1,\n  2,\n}\nfor i = 1, 3 do\n  if i > 1 then\n    f(i, {\n      a = 1 })\n  else\n    -- why\n    g()\n  end\nend\nlocal s = [[\n  kept\nas it is]]\nlocal x = 1\n  + 2\nh(function()\n  return 1\nend)\nlocal v = if x then\n1 else 2\nk()\n";
    assert_eq!(tidy(untidy).unwrap(), want);
    assert_eq!(tidy(want).unwrap(), want);
    assert!(tidy("for").is_err());
}
