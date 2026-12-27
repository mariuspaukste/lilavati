use lilavati_lua::{Lua, Value};

fn run(src: &str) -> Result<String, String> {
    let mut l = Lua::new(());
    l.set_budget(20_000_000);
    l.run(src).map(|v| v.iter().map(Value::show).collect::<Vec<_>>().join(" ")).map_err(|e| e.to_string())
}
#[track_caller]
fn is(src: &str, want: &str) {
    assert_eq!(run(src).as_deref(), Ok(want), "{src}");
}
#[track_caller]
fn fails(src: &str, part: &str) {
    let e = run(src).expect_err(src);
    assert!(e.contains(part), "{e:?} should mention {part:?}");
}

#[test]
fn arithmetic() {
    is("return 1+2*3, 7//2, -7//2, -7%3, 7/2, 2^10, 10//0.0", "7 3 -4 2 3.5 1024.0 inf");
    is("return 2^3^2, -2^2, not nil == true, 1 .. 2", "512.0 -4.0 true 12");
    is("return '10'+1, 3 == 3.0, 0x10, 1e3, 5 & 3, 1 << 4, ~0", "11 true 16 1000.0 1 16 -1");
    is("return 1 < 2, 'a' < 'b', 2 >= 2.5, 3.0", "true true false 3.0");
    fails("return 1//0", "divide by zero");
}
#[test]
fn control_and_scope() {
    is("local s=0 for i=1,10 do if i==5 then break end s=s+i end return s", "10");
    is("local s='' for i=3,1,-1 do s=s..i end return s", "321");
    is("local i=0 repeat local j=i i=i+1 until j==3 return i", "4");
    is("local n=0 while true do n=n+1 if n>4 then break end end return n", "5");
    is("local a,b,c=(function() return 1,2,3 end)() return a,b,c", "1 2 3");
    is("return (select(2,'a','b','c'))", "b");
    is("local a,b=1,2 a,b=b,a return a,b", "2 1");
}
#[test]
fn closures() {
    is("local f={} for i=1,3 do f[i]=function() i=i+1 return i end end return f[1](),f[1](),f[2]()", "2 3 3");
    is("local function fib(n) if n<2 then return n end return fib(n-1)+fib(n-2) end return fib(20)", "6765");
    is("local function f(...) return select('#',...), ... end return f(nil,2)", "2 nil 2");
    is("local x=1 local function g() x=x+1 return function() return x end end local h=g() x=9 return h()", "9");
}
#[test]
fn tables_and_meta() {
    is("local t={1,2,3,x=4,[10]=5} t[4]=9 return #t,t.x,t[10]", "4 4 5");
    is("local s='' for k,v in pairs{b=1,a=2,3} do s=s..k..v end return s", "13b1a2");
    is("local t={} for i=1,100 do t[i]=i end for i=1,100 do t[i]=nil end return #t, next(t)", "0 nil");
    is("local t={[3]=3,[2]=2} t[1]=1 return #t", "3");
    is("local C={} C.__index=C function C.new(v) return setmetatable({v=v},C) end function C:get() return self.v end return C.new(7):get()", "7");
    is("local m={__add=function(a,b) return a.v+b.v end,__eq=function() return true end,__lt=function() return true end,__call=function(s,x) return x end,__len=function() return 42 end} local a,b=setmetatable({v=1},m),setmetatable({v=2},m) return a+b,a==b,a<b,a(5),#a", "3 true true 5 42");
    is("local t={5,2,8,1} table.sort(t) local u={5,2,8} table.sort(u,function(a,b) return a>b end) return table.concat(t,','),table.concat(u,',')", "1,2,5,8 8,5,2");
    is("local t={1,2,3} table.insert(t,2,9) local r=table.remove(t,1) return r,table.concat(t,' ')", "1 9 2 3");
}
#[test]
fn keys_past_32_bits() {
    is("local t={1,2} t[4294967297]=9 return t[1],t[4294967297],t[4294967298],#t", "1 9 nil 2");
    is("return ('abc'):find('a',4294967297), (select('#',select(4294967297,1,2)))", "nil 0");
}
#[test]
fn strings() {
    is("return ('hello world'):find('wor'), ('key=val'):match('(%w+)=(%w+)')", "7 key val");
    is("return ('abc'):gsub('%w','%0%0')", "aabbcc 3");
    is("local s='' for w in ('one two  three'):gmatch('%a+') do s=s..w..'.' end return s", "one.two.three.");
    is("return string.format('%5.2f|%-5s|%05d|%x|%q|%g|%s', 3.14159, 'ab', -42, 255, 'a\"b', 0.1, true)", " 3.14|ab   |-0042|ff|\"a\\\"b\"|0.1|true");
    is("return ('x'):rep(3,'-'), ('abc'):sub(-2), ('abc'):byte(1,2), ('  trim '):match('^%s*(.-)%s*$')", "x-x-x bc 97 trim");
    is("return ('f(a(b)c)d'):match('%b()'), ('ąžuolas'):upper()", "(a(b)c) ĄŽUOLAS");
    is("return [[\nline]], [==[a]]b]==], '\\65\\x42\\u{43}'", "line a]]b ABC");
}
#[test]
fn errors() {
    fails("local x\nx.y=1", "line 2");
    fails("return foo.bar", "'foo', which is nil");
    fails("foo()", "attempt to call 'foo'");
    fails("return 1 +", "end of script");
    fails("if x then", "line 1: this if has no");
    is("return pcall(error,{1}) , (select(2,pcall(error,'boom')))", "false boom");
    is("local ok,e=pcall(function() local a=nil+1 end) return ok,e", "false line 1: attempt to do arithmetic on a nil value");
}
// spec: lua.limits
#[test]
fn limits() {
    // Unoptimized builds use large stack frames.
    std::thread::Builder::new().stack_size(64 << 20).spawn(limit_cases).unwrap().join().unwrap();
}
fn limit_cases() {
    fails("while true do end", "too long");
    fails("while true do pcall(function() while true do end end) end", "too long");
    fails("local function f() return f() + 1 end return f()", "stack overflow");
    fails("local s='x' while true do s=s..s end", "too");
    fails("return ('x'):rep(1e12)", "too");
    fails("return ('a'):rep(5000):match(('a*'):rep(30)..'b')", "too");
    fails(&format!("return {}1{}", "(".repeat(5000), ")".repeat(5000)), "nested");
    fails(&format!("return {}1", "not ".repeat(5000)), "nested");
}
// spec: lua.freed
#[test]
fn cycles_are_freed() {
    for _ in 0..50 {
        run("local t={} t.t=t for i=1,1000 do t[i]={t} end local function f() return f end g=f").unwrap();
    }
}

#[test]
fn goto_goes_to_its_label() {
    let run = |s: &str| { let mut l = lilavati_lua::Lua::new(()); l.set_budget(100_000); l.run(s).map(|v| v.iter().map(|v| v.show()).collect::<Vec<_>>().join(" ")).map_err(|e| e.to_string()) };
    assert_eq!(run("local t = {} for i = 1, 5 do if i % 2 == 0 then goto continue end t[#t+1] = i ::continue:: end return table.concat(t, ',')").unwrap(), "1,3,5");
    assert_eq!(run("for i = 1, 3 do for j = 1, 3 do if i * j == 4 then goto out end end end ::out:: return 'done'").unwrap(), "done");
    assert_eq!(run("local i = 0 ::top:: i = i + 1 if i < 10 then goto top end return i").unwrap(), "10");
    // The nearest one counts, and one in another function doesn't.
    assert_eq!(run("local n = 0 do goto a ::a:: n = n + 1 end ::b:: return n").unwrap(), "1");
    assert!(run("goto nowhere").unwrap_err().contains("line 1: goto finds no label 'nowhere'"));
    assert!(run("::a:: (function() goto a end)()").is_err());
    assert!(run("do ::a:: end goto a").is_err());
    assert!(run("::a:: ::a::").is_err());
}
