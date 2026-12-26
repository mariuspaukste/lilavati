//! Serves the page with the engine running natively, for work on the page
//! without a WASM build: cargo run -p lilavati-web --example devserver
//! then open http://127.0.0.1:8080/?native
use lilavati_web::App;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

fn main() -> std::io::Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
    let mut app = App::default();
    let l = TcpListener::bind("127.0.0.1:8080")?;
    println!("http://127.0.0.1:8080/?native");
    for s in l.incoming().flatten() {
        let mut r = BufReader::new(s);
        let mut line = String::new();
        if r.read_line(&mut line).is_err() {
            continue;
        }
        let mut len = 0;
        loop {
            let mut h = String::new();
            if r.read_line(&mut h).unwrap_or(0) <= 2 {
                break;
            }
            if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0; len];
        if r.read_exact(&mut body).is_err() {
            continue;
        }
        let path = line.split(' ').nth(1).unwrap_or("/").split('?').next().unwrap_or("/").to_string();
        let (code, kind, out) = match &*path {
            "/engine/reset" => {
                app = App::default();
                (200, "text/plain", vec![])
            }
            "/engine/input" => {
                let f: Vec<f32> = body.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
                let r = app.input(f[0] as u32, f[1], f[2], f[3]);
                (200, "text/plain", r.to_string().into_bytes())
            }
            "/engine/paint" => {
                let f: Vec<f32> = body.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
                app.paint(f[0] as u32, f[1] as u32, f[2]);
                (200, "application/octet-stream", app.out.clone())
            }
            "/engine/exec" => {
                let n = body[0] as usize;
                app.exec(&String::from_utf8_lossy(&body[1..1 + n]), &body[1 + n..]);
                (200, "application/octet-stream", app.out.clone())
            }
            p => {
                let p = if p == "/" { "index.html" } else { &p[1..] };
                let kind = match p.rsplit('.').next() {
                    Some("html") => "text/html",
                    Some("js" | "mjs") => "text/javascript",
                    Some("css") => "text/css",
                    Some("svg") => "image/svg+xml",
                    _ => "application/octet-stream",
                };
                match std::fs::read(root.join(p)) {
                    Ok(b) if !p.contains("..") => (200, kind, b),
                    _ => (404, "text/plain", b"not found".to_vec()),
                }
            }
        };
        let mut s = r.into_inner();
        let _ = write!(s, "HTTP/1.1 {code} OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", out.len());
        let _ = s.write_all(&out);
    }
    Ok(())
}
