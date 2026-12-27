//! The engine behind two pipes, for tests of the server on a computer that
//! can't build WebAssembly. tests/native.mjs is the other end.
//!   pipe IN OUT
use std::io::{Read, Write};

fn main() -> std::io::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut from = std::fs::File::open(&a[0])?;
    let mut to = std::fs::OpenOptions::new().write(true).open(&a[1])?;
    let mut app = lilavati_web::App::default();
    let mut head = [0; 9];
    // 4 bytes with the length of the name, 4 with that of the argument.
    while from.read_exact(&mut head).is_ok() {
        let n = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]) as usize;
        let mut b = vec![0; n(1) + n(5)];
        from.read_exact(&mut b)?;
        if head[0] == 1 { app = Default::default(); app.out.clear(); } else { app.exec(&String::from_utf8_lossy(&b[..n(1)]), &b[n(1)..]); }
        to.write_all(&(app.out.len() as u32).to_le_bytes())?;
        to.write_all(&app.out)?;
    }
    Ok(())
}
