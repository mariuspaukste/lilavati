//! Lua's own test suite (github.com/lua/lua, testes/), a part at a time. Parts
//! that need what documents don't have (coroutines, files, the debugger, bytes
//! packed into strings) are counted as gaps; the numbers below may only grow.
use lilavati_lua::{Lua, Value};
use std::path::Path;

/// Statements at the top of a file, each with its line. What is local to the
/// file becomes global, so that parts can run one by one.
fn parts(src: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = vec![];
    let mut now = String::new();
    let mut start = 1;
    let mut gap = false;
    for (i, l) in src.lines().enumerate() {
        if now.trim().is_empty() {
            start = i + 1;
            now.clear();
        } else if gap && l.starts_with(|c: char| c.is_ascii_alphabetic()) && !["end", "else", "until", "then"].iter().any(|w| l.starts_with(w)) {
            // Can't be read, so it ends where the next one seems to begin.
            out.push((start, std::mem::take(&mut now)));
            start = i + 1;
        }
        gap = l.trim().is_empty() || l == "end";
        let l = match l.strip_prefix("local function ") {
            Some(r) => format!("function {r}"),
            None => match l.strip_prefix("local ") {
                Some(r) if r.contains(';') => r.split_once(';').map(|(a, b)| format!("{};{}", if a.contains('=') { a.into() } else { format!("{a} = nil") }, b.replace(" local ", " ").replace("<const>", ""))).unwrap_or_default(),
                Some(r) if r.contains('=') => r.replace("<const>", "").replace("<close>", ""),
                Some(r) => format!("{} = nil", r.trim_end_matches(';').split("--").next().unwrap_or(r)),
                None => l.replace("; local ", "; "),
            },
        };
        now += &l;
        now.push('\n');
        // Whole as soon as it can be read.
        if Lua::new(()).load(&now).is_ok() && !l.trim().is_empty() {
            out.push((start, std::mem::take(&mut now)));
        }
    }
    if !now.trim().is_empty() {
        out.push((start, now));
    }
    out
}

// spec: lua.official
#[test]
fn lua_tests_itself() {
    // Without optimizing, deep calls need more room than a test's thread has.
    std::thread::Builder::new().stack_size(64 << 20).spawn(all_files).unwrap().join().unwrap();
}
fn all_files() {
    // How many parts of each file work.
    const WANT: [(&str, usize); 15] = [
        ("bitwise", 97), ("calls", 135), ("closure", 86), ("constructs", 130), ("events", 222), ("goto", 51), ("literals", 104), ("locals", 53),
        ("math", 293), ("nextvar", 192), ("pm", 211), ("sort", 91), ("strings", 195), ("utf8", 64), ("vararg", 74),
    ];
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/specs/lua");
    let show = std::env::var("SHOW").unwrap_or_default();
    let mut bad = vec![];
    for (name, want) in WANT {
        let src = String::from_utf8_lossy(&std::fs::read(dir.join(format!("{name}.lua"))).unwrap()).into_owned();
        let mut l = Lua::new(());
        l.set_budget(400_000_000);
        l.run("_port = true _soft = true _nomsg = true package = {} os = {} function collectgarbage() return 0 end function os.clock() return 0 end function string.packsize() return 8 end").unwrap();
        let all = parts(&src);
        let mut good = 0;
        for (line, p) in &all {
            l.set_budget(30_000_000);
            match l.run(p).map(|v: Vec<Value>| v.len()) {
                Ok(_) => good += 1,
                Err(e) if show == name => println!("{name}:{line}: {} | {}", e.to_string().chars().take(150).collect::<String>(), p.lines().next().unwrap_or("")),
                Err(_) => {}
            }
        }
        println!("{name}: {good} of {}", all.len());
        if good < want {
            bad.push(format!("{name}: {good}, not {want}"));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
