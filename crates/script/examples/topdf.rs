//! Turn a document into a PDF: cargo run -p lilavati-script --example topdf -- in.lua out.pdf
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [from, to] = &a[..] else { return Err("usage: topdf in.lua out.pdf".into()) };
    let mut ed = lilavati_script::editor();
    lilavati_script::load(&mut ed, &std::fs::read_to_string(from)?)?;
    let pdf = ed.pdf();
    std::fs::write(to, &pdf.bytes)?;
    println!("{} pages", pdf.pages);
    Ok(())
}
