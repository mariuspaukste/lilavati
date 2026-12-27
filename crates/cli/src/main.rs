//! Fill a template with data and write a PDF, a web page or a document.
use lilavati_core::json::Json;
use lilavati_core::pack::is_packed;

const HELP: &str = "\
lilavati TEMPLATE -o OUT [options]

TEMPLATE is a script, or a document of another tool: .docx, .psd, .xlsx,
.md, .ipynb, .tex, .html or .csv.
OUT ends in .pdf, .html, .png, .lua, .lila or .json. Give -o more than once for several.

  --data NAME=FILE     fill the table NAME from a .csv or .json file (- is stdin)
  --payload FILE       fill it with one JSON file of any shape, read as
                       payload.customer.name. If the file is a list, name the
                       outputs with a field: -o report-{id}.pdf, or {n} to count
  --set NAME=VALUE     change a setting, such as a company name
  --input NAME=VALUE   set an input, such as the open tab
  --filter COLUMN=VAL  show only the rows with this value
  --each COLUMN        repeat the PDF for every value of a column
  --today 2026-12-24   pretend it is another day
  --font FILE          bring in a font (.ttf, .woff), or all in a folder
  --charts COMMAND     a program that draws the charts of echarts( ), such as
                       node web/charts.mjs. Without it they are left out
  --check              look for overlapping, cut off or tiny words
  --settings           list what the template lets you change
  --split              with a .lua output, put tables of 50 rows or more in .csv
                       files beside it, and have the document load them

lilavati import FILE [-o OUT.lua]  make a script of a document of another tool:
                                   .docx, .psd, .xlsx, .md, .ipynb, .tex,
                                   .html, .csv
lilavati port FOLDER [-o OUT.lua] [--rules FILE] [--unseen FOLDER]
                                   learn a report from old PDFs, payloads (.json of
                                   the same name) and narratives, compare everyone,
                                   and say what is left to do. --unseen are people
                                   to test it on
lilavati svg FILE.pdf -o FOLDER    the pages of a PDF as SVG
lilavati fit SHELL.lua LIBRARY.csv [-o OUT.lua]
                                   put narratives where they stood in a shell from a
                                   PDF, or from Word with import --places
lilavati narrative FILES [--rules FILE] [-o OUT.csv | --into TEMPLATE.lua --name NAME]
                                   texts of another system (JSON, XML, CSV, Excel, one
                                   file or one a language) as a library. Without rules
                                   they are guessed and shown
lilavati tryout FILE.lua [--pairs] [--payload FILE] [--vary NAMES] [-o DIR]
                                  lay it out for few made-up people who together get
                                  every text, and tell what breaks or is never said.
                                  -o keeps their payloads and PDFs.
lilavati texts FILE.lua [NAME]     look over texts chosen by data: gaps, languages.
                                   --xliff LANG or --csv with -o OUT for translators,
                                   --take FILE to put back what they send
lilavati diff OLD NEW              what changed, element by element
lilavati merge BASE OURS THEIRS    combine two people's changes into OURS
lilavati compare OLD NEW [--json] [--tolerance 2] [--ignore PATTERN]
                                   two PDFs, or two folders with files of the same name:
                                   words, places, letters, lines. In a PATTERN * is anything
                                   and # a digit. Ends with 1 unless all are the same
lilavati show FILE                 print any document as Lua
lilavati schema                    JSON Schema of the document, for editors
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

/// A document beside this one, by its name with or without .lua.
fn near(folder: &std::path::Path, name: &str) -> Result<String, String> {
    // Without a server, the answer to a query is a file with its name.
    let answer = name.strip_prefix("query:").map(|n| format!("{n}.csv"));
    let p = std::path::Path::new(answer.as_deref().unwrap_or(name));
    // A document from someone else must not pull in other files.
    if p.components().any(|c| !matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir)) {
        return Err(format!("\"{name}\" is outside the document's folder"));
    }
    let f = folder.join(p);
    let f = if answer.is_some() || f.extension().is_some_and(|e| e == "lua") { f } else { folder.join(format!("{name}.lua")) };
    std::fs::read_to_string(&f).map_err(|_| format!("there is no {} beside the document", f.file_name().map_or(name.into(), |n| n.to_string_lossy())))
}
/// A document of another tool as a script, with the pictures beside it.
fn ported(from: &str, src: &[u8]) -> Result<String, String> {
    let folder = std::path::Path::new(from).parent().unwrap_or(std::path::Path::new("")).to_path_buf();
    lilavati_script::port::port_bytes(from, src, &|n| {
        // Spreadsheets beside a Word file with its name: Offer.docx, Offer.texts.xlsx
        if n == "\u{0}" {
            let stem = std::path::Path::new(from).file_stem()?.to_string_lossy().into_owned();
            let all = std::fs::read_dir(if folder.as_os_str().is_empty() { std::path::Path::new(".") } else { &folder }).ok()?;
            let mut f: Vec<String> = all.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|f| f.starts_with(&stem) && [".xlsx", ".csv"].iter().any(|e| f.ends_with(e))).collect();
            f.sort();
            return Some(f.join("\n").into_bytes());
        }
        // A document from someone else must not pull in other files.
        let p = std::path::Path::new(n);
        let near = p.components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir));
        near.then(|| std::fs::read(folder.join(p)).ok()).flatten()
    })
}
/// Open a document, and the data files beside it.
fn open(desk: &mut lilavati_script::Desk, from: &str, given: &[String]) -> Result<(), String> {
    let doc = read(from)?;
    if is_packed(&doc) {
        desk.unpack(&doc)?;
    } else {
        let foreign = from.rsplit_once('.').is_some_and(|(_, e)| lilavati_script::port::KINDS.contains(&&*e.to_ascii_lowercase()));
        let src = if foreign { ported(from, &doc)? } else { String::from_utf8(doc).map_err(|_| format!("{from} isn't a document"))? };
        let beside = std::path::Path::new(from).parent().unwrap_or(std::path::Path::new(""));
        desk.gather(&src, |n| near(beside, n));
        desk.open(&src)?;
    }
    let far: Vec<(String, String, bool, usize)> = desk.ed.doc.data.tables.iter().filter(|t| !t.url.is_empty() && !given.iter().any(|g| **g == *t.name)).map(|t| (t.name.to_string(), t.url.to_string(), t.beside(), t.len)).collect();
    for (name, url, beside, len) in far {
        if !beside {
            if len == 0 {
                return Err(format!("the table {name} loads from {url}. Fetch it yourself and give it with --data {name}=FILE"));
            }
            eprintln!("lilavati: {name} uses the rows saved in the document, not {url}");
            continue;
        }
        let p = std::path::Path::new(&url);
        // A document from someone else must not pull in other files.
        if p.components().any(|c| !matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir)) {
            return Err(format!("the table {name} points outside the document's folder: {url}"));
        }
        let f = std::path::Path::new(from).parent().unwrap_or(std::path::Path::new("")).join(p);
        let s = text(&f.to_string_lossy())?;
        let t = if s.trim_start().starts_with(['[', '{']) {
            lilavati_core::data::Table::from_json(&name, None, &Json::parse(&s).map_err(|e| format!("{url}: {e}"))?)
        } else {
            lilavati_core::data::Table::from_csv(&name, &s)
        };
        desk.give(t.map_err(|e| format!("{url}: {e}"))?)?;
    }
    Ok(())
}
fn values(f: &str) -> Result<Json, String> {
    let mut ed = lilavati_script::editor();
    // Data beside a document has files of its own to compare.
    let doc = read(f)?;
    if doc.iter().all(u8::is_ascii_whitespace) {
        return Ok(Json::obj());
    }
    if is_packed(&doc) {
        ed.unpack(&doc)?;
    } else {
        lilavati_script::load(&mut ed, &String::from_utf8(doc).map_err(|_| format!("{f} isn't a document"))?).map_err(|e| format!("{f}: {e}"))?;
    }
    Ok(ed.save())
}
fn merge(a: &[String]) -> Result<(), String> {
    let [base, ours, theirs, ..] = a else { return Err("merge needs BASE OURS THEIRS".into()) };
    let raw = [read(base)?, read(ours)?, read(theirs)?];
    let (out, clash) = if raw.iter().any(|r| is_packed(r)) {
        let (j, clash) = lilavati_core::merge::merge(&values(base)?, &values(ours)?, &values(theirs)?);
        let mut ed = lilavati_script::editor();
        ed.load(&j).map_err(|e| format!("the result doesn't open: {e}"))?;
        (if is_packed(&raw[1]) { ed.pack() } else { lilavati_script::save(&ed).into_bytes() }, clash)
    } else {
        // Scripts stay scripts, and come together line by line.
        let t = raw.map(|r| String::from_utf8_lossy(&r).into_owned());
        let (t, clash) = lilavati_script::join_texts(&t[0], &t[1], &t[2])?;
        lilavati_script::Desk::default().open(&t).map_err(|e| format!("the result doesn't open: {e}"))?;
        (t.into_bytes(), clash)
    };
    std::fs::write(ours, out).map_err(|e| format!("{ours}: {e}"))?;
    if clash.is_empty() {
        return Ok(());
    }
    clash.iter().for_each(|c| eprintln!("{c}"));
    Err(format!("both sides changed {}. Yours stayed; look at the lines above", if clash.len() == 1 { "the same thing".into() } else { format!("{} things", clash.len()) }))
}

fn run(args: Vec<String>) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("merge") => return merge(&args[1..]),
        Some("diff") => {
            let [a, b, ..] = &args[1..] else { return Err("diff needs OLD NEW".into()) };
            lilavati_core::merge::diff(&values(a)?, &values(b)?).iter().for_each(|l| println!("{l}"));
            return Ok(());
        }
        Some("compare") => return compare(&args[1..]),
        Some("show") => {
            print!("{}", lilavati_script::text(&values(args.get(1).ok_or("show needs a FILE")?)?));
            return Ok(());
        }
        // The pages of a PDF as drawings that need nothing beside them.
        Some("svg") => {
            let from = args.get(1).ok_or("svg needs a FILE")?;
            let to = args.iter().position(|a| a == "-o").and_then(|i| args.get(i + 1)).ok_or("svg needs -o FOLDER")?;
            let s = lilavati_core::pdf::read::sketch::shell(lilavati_core::pdf::read::trace::trace(&read(from)?)?);
            std::fs::create_dir_all(to).map_err(|e| format!("{to}: {e}"))?;
            for i in 0..s.t.pages.len() { std::fs::write(format!("{to}/{}.svg", i + 1), s.svg(i)).map_err(|e| e.to_string())?; }
            s.t.notes.iter().for_each(|n| eprintln!("- {n}"));
            return Ok(());
        }
        Some("import") => {
            let from = args.get(1).ok_or("import needs a FILE")?;
            let b = read(from)?;
            let to = args.iter().position(|a| a == "-o").and_then(|i| args.get(i + 1));
            if let (Some(to), true) = (to, b[..b.len().min(1024)].windows(4).any(|w| w == b"%PDF")) {
                let stem = std::path::Path::new(from).file_stem().map_or("Report".into(), |s| s.to_string_lossy().replace(['_', '-'], " "));
                let s = lilavati_script::port::pdf::shell(&stem, &b)?;
                let base = to.strip_suffix(".lua").unwrap_or(to);
                let put = |n: &str, b: &[u8]| std::fs::write(n, b).map_err(|e| format!("{n}: {e}"));
                put(to, s.script.as_bytes())?;
                put(&format!("{base}.words.csv"), s.words.as_bytes())?;
                if !s.fonts.is_empty() { std::fs::create_dir_all(format!("{base}.fonts")).map_err(|e| e.to_string())?; for (n, f) in &s.fonts { put(&format!("{base}.fonts/{n}"), f)?; } }
                eprintln!("{} pages, {} texts, {} fonts", s.pages, s.texts, s.fonts.len());
                s.notes.iter().for_each(|n| eprintln!("- {n}"));
                return Ok(());
            }
            let mut s = ported(from, &b)?;
            // Each text a place in one table, for Word files too.
            if args.iter().any(|a| a == "--places") {
                let l = lilavati_script::port::places::lift(&s);
                if let Some(to) = to { let n = format!("{}.words.csv", to.strip_suffix(".lua").unwrap_or(to)); std::fs::write(&n, l.words).map_err(|e| format!("{n}: {e}"))?; }
                eprintln!("{} texts", l.texts);
                s = l.script;
            }
            match args.iter().position(|a| a == "-o").and_then(|i| args.get(i + 1)) {
                Some(to) => std::fs::write(to, s).map_err(|e| format!("{to}: {e}"))?,
                None => print!("{s}"),
            }
            return Ok(());
        }
        // A folder of old PDFs, payloads and narratives in, a template and what is left to do out.
        Some("port") => {
            let ask = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1));
            let opts = ["-o", "--rules", "--name", "--unseen"];
            let all = |l: Vec<&String>| -> Result<Vec<(String, Vec<u8>)>, String> {
                let mut files = vec![];
                for f in l { let p = std::path::Path::new(f); if p.is_dir() { let mut v: Vec<_> = std::fs::read_dir(p).map_err(|e| format!("{f}: {e}"))?.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect(); v.sort(); for p in v { let n = p.to_string_lossy().to_string(); files.push((n.clone(), read(&n)?)); } } else { files.push((f.clone(), read(f)?)); } }
                Ok(files)
            };
            let files = all(args.iter().enumerate().skip(1).filter(|(i, a)| !a.starts_with('-') && !opts.contains(&&*args[i - 1])).map(|x| x.1).collect())?;
            let rules = ask("--rules").map(|f| Json::parse(&text(f)?).map_err(|e| format!("{f}: {e}"))).transpose()?;
            let mut desk = lilavati_script::Desk::default();
            println!("{}", desk.move_over(&files, rules.as_ref(), ask("--name").map_or("Report", |n| n), false)?);
            // People that the rules weren't learned from show whether they are right.
            if let Some(f) = ask("--unseen") { println!("{}", desk.move_over(&all(vec![f])?, None, "", true)?); }
            if let (Some(to), false) = (ask("-o"), desk.fonts.is_empty()) { let d = format!("{}.fonts", to.strip_suffix(".lua").unwrap_or(to)); std::fs::create_dir_all(&d).map_err(|e| format!("{d}: {e}"))?; for (n, b) in &desk.fonts { let f = format!("{d}/{}", n.strip_prefix("whole ").map_or(n.clone(), |n| format!("{n}.ttf"))); std::fs::write(&f, b).map_err(|e| format!("{f}: {e}"))?; } println!("Its fonts are in {d}. Give them with --font {d}"); }
            if let Some(to) = ask("-o") { std::fs::write(to, desk.text()).map_err(|e| format!("{to}: {e}"))?; }
            return Ok(());
        }
        // Narratives take the places of a shell.
        Some("fit") => {
            let ask = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1));
            let (shell, lib) = (args.get(1).ok_or("fit needs a SHELL.lua")?, args.get(2).ok_or("fit needs a LIBRARY.csv")?);
            let f = lilavati_script::port::places::fit(&text(shell)?, &text(lib)?, ask("--name").map_or("library", |n| n))?;
            let to = ask("-o").map_or(shell.as_str(), |s| s.as_str());
            std::fs::write(to, &f.script).map_err(|e| format!("{to}: {e}"))?;
            let n = format!("{}.fit.csv", to.strip_suffix(".lua").unwrap_or(to));
            std::fs::write(&n, &f.report).map_err(|e| format!("{n}: {e}"))?;
            eprintln!("{} places speak from the library, {} are near a narrative, {} have none; {} narratives stand nowhere", f.exact, f.near, f.open, f.unused);
            return Ok(());
        }
        // Texts of other systems, as rows.
        Some("narrative") => {
            let opts = ["--rules", "--into", "--name", "-o"];
            let ask = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1));
            let files: Vec<(String, Vec<u8>)> = args.iter().enumerate().skip(1).filter(|(i, a)| !a.starts_with('-') && !opts.contains(&&*args[i - 1])).map(|(_, f)| Ok((f.clone(), read(f)?))).collect::<Result<_, String>>()?;
            if files.is_empty() { return Err("narrative needs FILES".into()) }
            let rules = ask("--rules").map(|f| Json::parse(&text(f)?).map_err(|e| format!("{f}: {e}"))).transpose()?;
            let r = lilavati_script::narrative::read(&files, rules.as_ref())?;
            eprintln!("{} texts in {}", r.rows, r.languages.join(", "));
            if rules.is_none() { eprintln!("Rules that were guessed. Put them right and give them as --rules:\n{}\nThe ways there are:", r.rules) }
            if rules.is_none() { r.shapes.iter().take(40).for_each(|(s, n, t)| eprintln!("  {n:5} {s}   {t}")) }
            r.notes.iter().for_each(|n| eprintln!("- {n}"));
            match (ask("--into"), ask("-o")) {
                (Some(t), to) => std::fs::write(to.unwrap_or(t), lilavati_script::narrative::put(&text(t)?, ask("--name").map_or("library", |n| n), &r.csv)).map_err(|e| e.to_string())?,
                (None, Some(to)) => std::fs::write(to, &r.csv).map_err(|e| format!("{to}: {e}"))?,
                _ => print!("{}", r.csv),
            }
            return Ok(());
        }
        Some("tryout") => {
            let from = args.get(1).ok_or("tryout needs a FILE")?;
            let ask = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1));
            let mut desk = lilavati_script::Desk::default();
            desk.ed.set_today(lilavati_script::today());
            open(&mut desk, from, &[])?;
            if let Some(p) = ask("--payload") { desk.send(Json::parse(&text(p)?)?)?; }
            let vary: Vec<Json> = ask("--vary").map_or(vec![], |v| v.split(',').map(|v| Json::from(v.trim())).collect());
            let j = Json::obj().with("pairs", args.iter().any(|a| a == "--pairs")).with("vary", vary).with("count", 100_000usize);
            let t = desk.tryout(&j)?;
            print!("{}", t.told());
            if let Some(dir) = ask("-o") {
                std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
                for run in 0..t.runs() {
                    std::fs::write(format!("{dir}/{run:03}.json"), t.person(run).to_string()).map_err(|e| format!("{dir}: {e}"))?;
                }
            }
            return Ok(());
        }
        Some("texts") => {
            let from = args.get(1).ok_or("texts needs a FILE")?;
            let ask = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1));
            let name = args.get(2).filter(|a| !a.starts_with('-')).map_or("", |s| s);
            let mut desk = lilavati_script::Desk::default();
            open(&mut desk, from, &[])?;
            let say = |s: &str, to: Option<&String>| to.map_or_else(|| { print!("{s}"); Ok(()) }, |to| std::fs::write(to, s).map_err(|e| format!("{to}: {e}")));
            let j = Json::obj().with("name", name);
            if let Some(f) = ask("--take") {
                let r = desk.narrate(&j.with("do", "take").with("file", text(f)?))?;
                std::fs::write(from, desk.text()).map_err(|e| format!("{from}: {e}"))?;
                println!("{} texts changed", r.get("changed").map_or(String::new(), Json::to_string));
                r.get("notes").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::str).for_each(|n| println!("- {n}"));
            } else if let Some(l) = ask("--xliff") {
                say(desk.narrate(&j.with("do", "xliff").with("to", &**l))?.str().unwrap_or(""), ask("-o"))?;
            } else if args.iter().any(|a| a == "--csv") {
                say(desk.narrate(&j.with("do", "csv"))?.str().unwrap_or(""), ask("-o"))?;
            } else {
                let r = desk.narrate(&j)?;
                let list = |k: &str| r.get(k).and_then(Json::arr).unwrap_or(&[]).to_vec();
                println!("{} texts", list("rows").len());
                for l in list("languages") {
                    println!("{}: {} missing", l.get("code").and_then(Json::str).unwrap_or(""), l.get("missing").and_then(Json::arr).map_or(0, <[Json]>::len));
                }
                list("empty").iter().filter_map(Json::str).for_each(|e| println!("nothing for {e}"));
                list("doubts").len().gt(&0).then(|| desk.narrate(&Json::obj().with("name", name).with("do", "check"))).transpose()?.as_ref().and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::str).for_each(|e| println!("{e}"));
            }
            return Ok(());
        }
        Some("schema") => {
            println!("{}", lilavati_core::commands::schema());
            return Ok(());
        }
        _ => {}
    }
    let mut desk = lilavati_script::Desk::default();
    desk.ed.set_today(lilavati_script::today());
    let (mut from, mut outs, mut steps, mut each, mut list, mut check) = (None, vec![], vec![], None, false, false);
    let (mut payload, mut split, mut charts) = (None, false, None);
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
            "--split" => split = true,
            "--charts" => charts = Some(next()?),
            "--font" => {
                let at = std::path::PathBuf::from(next()?);
                let files: Vec<_> = if at.is_dir() { std::fs::read_dir(&at).map_err(|e| format!("{}: {e}", at.display()))?.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "ttf" || e == "woff")).collect() } else { vec![at] };
                for f in files { lilavati_core::fonts::add(&std::fs::read(&f).map_err(|e| format!("{}: {e}", f.display()))?, None).map_err(|e| format!("{}: {e}", f.display()))?; }
            }
            "--each" => each = Some(next()?),
            "--settings" => list = true,
            "--check" => check = true,
            "--today" => {
                let d = next()?;
                desk.ed.set_today(lilavati_core::date::parse(&d).ok_or_else(|| format!("{d} is not a date"))?);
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
    open(&mut desk, &from, &steps.iter().filter(|s| s.0 == "--data").map(|s| s.1.clone()).collect::<Vec<_>>())?;
    for n in &desk.ed.notes {
        eprintln!("lilavati: {n}. It is kept in the file but not used");
    }
    for (kind, k, v) in &steps {
        let say = |e: String| format!("{kind} {k}: {e}");
        match &**kind {
            "--data" => {
                let s = text(v)?;
                let json = v.ends_with(".json") || s.trim_start().starts_with(['[', '{']);
                let t = if json {
                    let j = Json::parse(&s).map_err(|e| format!("{v}: {e}"))?;
                    lilavati_core::data::Table::from_json(k, j.get("cols"), j.get("rows").unwrap_or(&j)).map_err(say)?
                } else {
                    let (t, notes) = lilavati_core::csv::read(k, &s).map_err(say)?;
                    notes.iter().for_each(|n| eprintln!("lilavati: {k}: {n}"));
                    t
                };
                desk.give(t).map_err(say)?;
            }
            "--set" => {
                // A mistyped name would otherwise go unnoticed.
                if !desk.ed.doc.data.settings.iter().any(|s| *s.name == **k) {
                    let all: Vec<&str> = desk.ed.doc.data.settings.iter().map(|s| &*s.name).collect();
                    return Err(format!("the template has no setting \"{k}\". It has: {}", all.join(", ")));
                }
                desk.customize(k, &value(v)).map_err(say)?;
            }
            "--input" => desk.choose("input", &Json::obj().with("name", &**k).with("value", value(v))).map_err(say)?,
            _ => desk.choose("filter", &Json::obj().with("column", &**k).with("value", value(v))).map_err(say)?,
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
            desk.send(j.clone()).map_err(|e| format!("payload {}: {e}", n + 1))?;
        }
        if let Some(c) = &charts {
            drawn(&mut desk.ed, c)?;
        }
        write(&mut desk, outs, &each, list && n == 0, check, split, &charts)?;
    }
    Ok(())
}

/// Write large tables as CSV files beside `to`, and return the document that
/// loads them. A table that wouldn't come back exactly stays inside.
fn apart(ed: &mut lilavati_core::editor::Editor, to: &str) -> Result<String, String> {
    use lilavati_core::data::Table;
    let Json::Obj(mut doc) = ed.save() else { return Err("nothing to save".into()) };
    let cell = |s: String| if s.contains([',', '"', '\n', '\r']) || s.trim() != s { format!("\"{}\"", s.replace('"', "\"\"")) } else { s };
    for t in ed.doc.data.tables.iter().filter(|t| t.len >= 50 && t.code.is_empty() && t.url.is_empty()) {
        let mut csv = t.cols.iter().map(|c| cell(c.clone())).collect::<Vec<_>>().join(",") + "\n";
        for r in 0..t.len {
            // The shortest number that reads back the same, not a rounded one.
            csv += &(0..t.cols.len()).map(|c| match t.cell(r, c) { lilavati_core::data::Cell::Num(n) => n.to_string(), v => cell(v.to_string()) }).collect::<Vec<_>>().join(",");
            csv.push('\n');
        }
        let name = format!("{}.csv", t.name.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect::<String>());
        if Table::from_csv(&t.name, &csv).ok().is_none_or(|b| b.cols != t.cols || b.columns != t.columns) {
            eprintln!("lilavati: {} stays in the document, because as CSV it would lose something", t.name);
            continue;
        }
        let f = std::path::Path::new(to).with_file_name(&name);
        std::fs::write(&f, csv).map_err(|e| format!("{}: {e}", f.display()))?;
        if let Some((_, Json::Arr(all))) = doc.iter_mut().find(|(k, _)| k == "data") {
            if let Some(j) = all.iter_mut().find(|j| j.get("name").and_then(Json::str) == Some(&*t.name)) {
                *j = Json::obj().with("name", &*t.name).with("url", name);
            }
        }
    }
    Ok(lilavati_script::text(&Json::Obj(doc)))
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

/// Has a program outside draw the charts that wait. Whether there were any.
fn drawn(ed: &mut lilavati_core::editor::Editor, command: &str) -> Result<bool, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut any = false;
    for _ in 0..4 {
        if ed.doc.data.charts.borrow().waiting() == 0 {
            break;
        }
        any = true;
        let say = |e: std::io::Error| format!("{command}: {e}");
        let mut words = command.split_whitespace();
        let mut p = Command::new(words.next().unwrap_or("node")).args(words).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(say)?;
        let ask = ed.charts().to_string();
        p.stdin.take().unwrap().write_all(ask.as_bytes()).map_err(say)?;
        let r = p.wait_with_output().map_err(say)?;
        let r = Json::parse(&String::from_utf8_lossy(&r.stdout)).map_err(|_| format!("{command} gave no drawings"))?;
        ed.drawn(&r);
    }
    Ok(any)
}

fn write(desk: &mut lilavati_script::Desk, outs: Vec<String>, each: &Option<String>, list: bool, check: bool, split: bool, charts: &Option<String>) -> Result<(), String> {
    let slips = if check { desk.tips() } else { vec![] };
    let ed = &mut desk.ed;
    for t in ed.doc.data.tables.iter().filter(|t| !t.error.is_empty()) {
        return Err(format!("table {}: {}", t.name, t.error));
    }
    if list {
        for s in ed.doc.data.settings.iter() {
            println!("{}={}\t{}", s.name, s.value.to_string().replace('\n', "\\n"), s.label);
        }
    }
    if check {
        let mut found = ed.check();
        if let Some(c) = charts {
            if drawn(ed, c)? {
                found = ed.check();
            }
        }
        for t in slips.iter().filter(|t| t.level > 0) { println!("line {}: {}", t.line, t.what); }
        for p in &found {
            println!("{} {}, {}: {}", p.layout, p.page, p.what, p.text.replace('\n', " "));
        }
        let n = found.len() + slips.iter().filter(|t| t.level > 0).count();
        if n > 0 {
            return Err(format!("{n} to look at"));
        }
    }
    if outs.is_empty() && !list && !check {
        return Err(format!("nothing to write. Add -o\n\n{HELP}"));
    }
    for to in outs {
        let bytes = loop {
          let made = match to.rsplit('.').next() {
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
            // Every page is a picture of its own: page.png, page-2.png and so on.
            Some("png") => {
                let w = ed.doc.page.w;
                let first = ed.shot(lilavati_core::picture::View::Paper, 0, w, 0.0, 12_000.0);
                for i in 1..first.pages {
                    let f = format!("{}-{}.png", to.trim_end_matches(".png"), i + 1);
                    std::fs::write(&f, ed.shot(lilavati_core::picture::View::Paper, i, w, 0.0, 12_000.0).png).map_err(|e| format!("{f}: {e}"))?;
                }
                first.png
            }
            Some("json") => lilavati_script::json_text(&ed.save()).into_bytes(),
            Some("lua") if split => apart(ed, &to)?.into_bytes(),
            Some("lua") => lilavati_script::save(ed).into_bytes(),
            Some("lila") => ed.pack(),
            _ => return Err(format!("{to}: end the name in .pdf, .html, .lua, .lila or .json")),
          };
          // On paper a chart may be wider, and is drawn once more.
          match charts {
              Some(c) if drawn(ed, c)? => continue,
              _ => break made,
          }
        };
        std::fs::write(&to, bytes).map_err(|e| format!("{to}: {e}"))?;
    }
    Ok(())
}

/// PDFs of another maker against ours.
fn compare(args: &[String]) -> Result<(), String> {
    use lilavati_core::compare::{compare, told, May};
    let after = |k: &str| args.windows(2).filter(|w| w[0] == k).map(|w| w[1].clone()).collect::<Vec<_>>();
    let may = May { tolerance: after("--tolerance").first().and_then(|t| t.parse().ok()).unwrap_or(2.0), ignore: after("--ignore"), areas: vec![] };
    let files: Vec<&String> = { let mut skip = false; args.iter().filter(|a| { let now = std::mem::replace(&mut skip, matches!(&***a, "--tolerance" | "--ignore")); !now && !a.starts_with("--") }).collect() };
    let [old, new] = files[..] else { return Err("compare needs OLD NEW".into()) };
    let (old, new) = (std::path::Path::new(old), std::path::Path::new(new));
    let open = |p: &std::path::Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
    let mut pairs = vec![];
    if old.is_dir() { for f in std::fs::read_dir(old).map_err(|e| e.to_string())?.flatten() { if f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) { pairs.push((f.path(), new.join(f.file_name()))); } } pairs.sort(); } else { pairs.push((old.into(), new.into())); }
    let (mut same, many) = (0, pairs.len());
    let mut all = vec![];
    for (a, b) in pairs {
        let r = open(&a).and_then(|x| compare(&x, &open(&b)?, &may));
        let name = a.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let j = r.unwrap_or_else(|e| Json::obj().with("is", "failed").with("error", e));
        same += (j.get("is").and_then(Json::str) == Some("same")) as usize;
        if !args.iter().any(|a| a == "--json") { let t = j.get("error").and_then(Json::str).map_or_else(|| told(&j), Into::into); println!("{}{}", if many > 1 { format!("{name}: ") } else { String::new() }, if many > 1 { t.lines().next().unwrap_or("") } else { &t }); }
        all.push(Json::obj().with("name", name).with("result", j));
    }
    if args.iter().any(|a| a == "--json") { println!("{}", Json::from(all)); } else if many > 1 { println!("{same} of {many} are the same"); }
    if same == many { Ok(()) } else { std::process::exit(1) }
}
