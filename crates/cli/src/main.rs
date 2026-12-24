//! Fill a template with data and write a PDF, a web page or a document.
use lilavati_core::json::Json;
use lilavati_core::pack::is_packed;

const HELP: &str = "\
lilavati TEMPLATE -o OUT [options]

OUT ends in .pdf, .html, .lua or .lila. Give -o more than once for several.

  --data NAME=FILE     fill the table NAME from a .csv or .json file (- is stdin)
  --payload FILE       fill it with one JSON file of any shape, read as
                       payload.customer.name. If the file is a list, name the
                       outputs with a field: -o report-{id}.pdf, or {n} to count
  --set NAME=VALUE     change a setting, such as a company name
  --input NAME=VALUE   set an input, such as the open tab
  --filter COLUMN=VAL  show only the rows with this value
  --each COLUMN        repeat the PDF for every value of a column
  --today 2026-12-24   pretend it is another day
  --check              look for overlapping, cut off or tiny words
  --settings           list what the template lets you change
";

fn main() {
    if let Err(e) = run(std::env::args().skip(1).collect()) {
        eprintln!("lilavati: {e}");
        std::process::exit(1);
    }
}

fn read(f: &str) -> Result<Vec<u8>, String> {
    let mut b = vec![];
    if f == "-" {
        std::io::Read::read_to_end(&mut std::io::stdin(), &mut b).map_err(|e| e.to_string())?;
        return Ok(b);
    }
    std::fs::read(f).map_err(|e| format!("{f}: {e}"))
}
fn text(f: &str) -> Result<String, String> {
    let b = read(f)?;
    // What Excel calls Unicode text.
    if let Some(b) = b.strip_prefix(b"\xff\xfe") {
        let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return Ok(String::from_utf16_lossy(&u));
    }
    String::from_utf8(b).map_err(|_| format!("{f} isn't UTF-8 text. In a spreadsheet, save it as \"CSV UTF-8\""))
}
/// "12" is a number and "012" is a word, as in a CSV file.
fn value(s: &str) -> Json {
    match s {
        "true" => Json::Bool(true),
        "false" => Json::Bool(false),
        _ => match s.parse::<f64>() {
            Ok(n) if n.is_finite() && n.to_string() == s => Json::Num(n),
            _ => Json::Str(s.into()),
        },
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut ed = lilavati_script::editor();
    ed.set_today(lilavati_script::today());
    let (mut from, mut outs, mut steps, mut each, mut list, mut check) = (None, vec![], vec![], None, false, false);
    let mut payload = None;
    let mut a = args.into_iter();
    while let Some(arg) = a.next() {
        let mut next = || a.next().ok_or_else(|| format!("{arg} needs a value"));
        match &*arg {
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(());
            }
            "-o" => outs.push(next()?),
            "--payload" => payload = Some(next()?),
            "--each" => each = Some(next()?),
            "--settings" => list = true,
            "--check" => check = true,
            "--today" => {
                let d = next()?;
                ed.set_today(lilavati_core::date::parse(&d).ok_or_else(|| format!("{d} is not a date"))?);
            }
            "--data" | "--set" | "--input" | "--filter" => {
                let v = next()?;
                let (k, v) = v.split_once('=').ok_or_else(|| format!("{arg} needs NAME=VALUE"))?;
                steps.push((arg.clone(), k.to_string(), v.to_string()));
            }
            _ if arg.starts_with('-') || from.is_some() => return Err(format!("can't use {arg}\n\n{HELP}")),
            _ => from = Some(arg),
        }
    }
    let from = from.ok_or(HELP)?;
    let doc = read(&from)?;
    if is_packed(&doc) {
        ed.unpack(&doc)?;
    } else {
        lilavati_script::load(&mut ed, &String::from_utf8(doc).map_err(|_| format!("{from} isn't a document"))?)?;
    }
    for (kind, k, v) in &steps {
        let (cmd, a) = match &**kind {
            "--data" => {
                let s = text(v)?;
                let a = Json::obj().with("name", &**k);
                let json = v.ends_with(".json") || s.trim_start().starts_with(['[', '{']);
                ("data", if json { a.with("rows", Json::parse(&s).map_err(|e| format!("{v}: {e}"))?) } else { a.with("csv", s) })
            }
            "--set" => {
                // A mistyped name would otherwise go unnoticed.
                if !ed.doc.data.settings.iter().any(|s| *s.name == **k) {
                    let all: Vec<&str> = ed.doc.data.settings.iter().map(|s| &*s.name).collect();
                    return Err(format!("the template has no setting \"{k}\". It has: {}", all.join(", ")));
                }
                ("setting", Json::obj().with("name", &**k).with("value", value(v)))
            }
            "--input" => ("input", Json::obj().with("name", &**k).with("value", value(v))),
            _ => ("filter", Json::obj().with("column", &**k).with("value", value(v))),
        };
        let r = ed.exec(cmd, &a).map_err(|e| format!("{kind} {k}: {e}"))?;
        if let Some(n) = r.get("notes").and_then(Json::str) {
            eprintln!("lilavati: {k}: {n}");
        }
    }
    // One document, or one for each entry of a list.
    let mut jobs: Vec<Option<Json>> = vec![None];
    if let Some(f) = payload {
        jobs = match Json::parse(&text(&f)?).map_err(|e| format!("{f}: {e}"))? {
            Json::Arr(a) if outs.iter().any(|o| o.contains('{')) => a.into_iter().map(Some).collect(),
            Json::Arr(a) if a.len() != 1 => return Err(format!("{f} holds {} payloads. Put {{n}} or one of their fields in the name, such as -o report-{{id}}.pdf", a.len())),
            Json::Arr(a) => a.into_iter().map(Some).collect(),
            j => vec![Some(j)],
        };
    }
    // Settle all names first, so that a mistake leaves no half of the files.
    let mut made = std::collections::HashSet::new();
    let mut names = vec![];
    for (n, job) in jobs.iter().enumerate() {
        let outs = outs.iter().map(|o| named(o, n + 1, job.as_ref())).collect::<Result<Vec<_>, _>>()?;
        if let Some(o) = outs.iter().find(|o| !made.insert((*o).clone())) {
            return Err(format!("two payloads would both be written to {o}. Add {{n}} to the name"));
        }
        names.push(outs);
    }
    for ((n, job), outs) in jobs.iter().enumerate().zip(names) {
        if let Some(j) = job {
            ed.exec("payload", &Json::obj().with("value", j.clone())).map_err(|e| format!("payload {}: {e}", n + 1))?;
        }
        write(&mut ed, outs, &each, list && n == 0, check)?;
    }
    Ok(())
}

/// Put a payload's own fields into the name of its file.
fn named(o: &str, n: usize, j: Option<&Json>) -> Result<String, String> {
    let (mut out, mut rest) = (String::new(), o);
    while let Some((a, b)) = rest.split_once('{') {
        let Some((k, after)) = b.split_once('}') else { break };
        out += a;
        if k == "n" {
            out += &n.to_string();
        } else {
            let v = k.split('.').try_fold(j.unwrap_or(&Json::Null), |v, k| v.get(k)).ok_or_else(|| format!("payload {n} has no {k} for the name {o}"))?;
            // Only what is safe in a file name, so that data can't choose a folder.
            let v: String = v.str().map_or_else(|| v.to_string(), String::from);
            let v: String = v.chars().map(|c| if c.is_alphanumeric() || "-_ ".contains(c) { c } else { '-' }).take(80).collect();
            out += v.trim();
        }
        rest = after;
    }
    Ok(out + rest)
}

fn write(ed: &mut lilavati_core::editor::Editor, outs: Vec<String>, each: &Option<String>, list: bool, check: bool) -> Result<(), String> {
    for t in ed.doc.data.tables.iter().filter(|t| !t.error.is_empty()) {
        return Err(format!("table {}: {}", t.name, t.error));
    }
    if list {
        for s in ed.doc.data.settings.iter() {
            println!("{}={}\t{}", s.name, s.value.to_string().replace('\n', "\\n"), s.label);
        }
    }
    if check {
        let found = ed.check();
        for p in &found {
            println!("{} {}, {}: {}", p.layout, p.page, p.what, p.text.replace('\n', " "));
        }
        if !found.is_empty() {
            return Err(format!("{} to look at", found.len()));
        }
    }
    if outs.is_empty() && !list && !check {
        return Err(format!("nothing to write. Add -o\n\n{HELP}"));
    }
    for to in outs {
        let bytes = match to.rsplit('.').next() {
            Some("pdf") => {
                let pdf = match each {
                    Some(c) => ed.pdf_each(c)?,
                    None => ed.pdf(),
                };
                if !pdf.missing.is_empty() {
                    eprintln!("lilavati: the built-in fonts lack {}", pdf.missing.iter().collect::<String>());
                }
                pdf.bytes
            }
            Some("html") => ed.html().into_bytes(),
            Some("lua") => lilavati_script::save(&ed).into_bytes(),
            Some("lila") => ed.pack(),
            _ => return Err(format!("{to}: end the name in .pdf, .html, .lua or .lila")),
        };
        std::fs::write(&to, bytes).map_err(|e| format!("{to}: {e}"))?;
    }
    Ok(())
}
