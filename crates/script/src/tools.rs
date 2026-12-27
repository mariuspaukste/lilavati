//! What Claude can do with a document. It works on the script, like a person.
use crate::desk::{said, Desk};
use lilavati_core::json::Json;

pub fn desk_tools() -> Vec<Json> {
    let tool = |name: &str, help: &str, props: &str, need: &str| {
        let s = format!(r#"{{"type":"object","properties":{{{props}}},"required":[{need}]}}"#);
        Json::obj().with("name", name).with("description", help).with("input_schema", Json::parse(&s).expect("a schema"))
    };
    vec![
        tool("help", "How document scripts are written. Read it once before writing: it has every element and helper in short. With a topic, such as table, chart or paper, it gives all about it, with examples that work.", r#""topic":{"type":"string","description":"a word of the vocabulary, or several with commas"}"#, ""),
        tool("read_script", "The Lua script that makes the open document, with its number of lines.", r#""from":{"type":"integer","description":"first line"},"to":{"type":"integer"}"#, ""),
        tool("edit_script", "Change parts of the script. Each old text must be there exactly once, or give all = true to change it everywhere. Or replace whole lines with from and to, as read_script counts them, or put new ones in with after. Everyone who has the document open sees the result at once. Answers with the mistake and its line, or with what the layout check found.", r#""edits":{"type":"array","items":{"type":"object","properties":{"old":{"type":"string"},"new":{"type":"string"},"all":{"type":"boolean"},"from":{"type":"integer","description":"first line to replace, instead of old"},"to":{"type":"integer","description":"last line to replace"},"after":{"type":"integer","description":"put new after this line, 0 for the top"}},"required":["new"]}}"#, r#""edits""#),
        tool("write_script", "Replace the whole script. For a new document, or when most of it changes.", r#""script":{"type":"string"}"#, r#""script""#),
        tool("import", "Turn a document of another tool into the script of the open document, all of it at once: Word, Photoshop, SVG from Figma or Illustrator, Excel, Markdown, a Jupyter notebook, LaTeX, a web page or CSV. A .lua is a script of Lilavati and is taken as it is. In designs {name} is a field of the payload, {#list} … {/list} repeats, and {say library part={name} score={score}} takes a text from the narrative library. Much quicker than writing it anew. Then change the script as you like.", r#""name":{"type":"string","description":"file name with its ending, such as paper.tex, notes.md, model.ipynb, page.html or sales.csv"},"text":{"type":"string","description":"the whole file; a .docx, .psd or .xlsx as base64"},"texts":{"type":"string","description":"with Word: the narrative library as CSV, such as part,score,en,lt"}"#, r#""name""#),
        tool("port", "Move a report over from another system until it is the same. Give the old PDFs (three or more people, better eight to twenty), for each the payload as .json of the same name, and the narratives in any form. It draws the shell, brings the fonts, puts the narratives in their places, finds the field behind each text, number, bar and color, makes everyone anew, and says what still differs, where, and what to do. Then work through its list: edit_script, port with do = check, and again until all are the same. Don't tell the person that it is done before check says so. What data can't show, ask the person. Steps: help with topic port.", r#""files":{"type":"object","description":"content by file name: PDFs and Excel as base64, JSON, CSV and XML as text. Files given before are kept, so more people can follow later"},"rules":{"type":"object","description":"how the narratives are read, as for the tool narrative"},"do":{"enum":["build","check"],"description":"build, the default, makes the script from all that is known, and writes over changes by hand. check only compares the script as it is now"},"name":{"type":"string","description":"title of the report"},"folder":{"type":"string","description":"only on a computer: a folder inside the working folder with all of these files, in place of files"}"#, ""),
        tool("texts", "The narrative library of a document: texts(…) chosen by score and other data. Without do: every text with its conditions, where nothing is said for a score, what isn't translated. do = find tries facts such as { driver: \"Goals\", score: 8 }. do = todo with to = lt gives only what still needs translating, as CSV with id, note, original and an empty column to fill in; do = take puts that back, or an XLIFF or CSV of a translator. do = check asks what a second reader would: lost names, other numbers, a length that is odd. do = language with to = de adds a language. do = xliff or csv gives a file for translators. do = set changes one cell.", r#""do":{"type":"string","enum":["report","find","todo","check","csv","xliff","take","set","language"]},"name":{"type":"string","description":"which texts, if there are several"},"facts":{"type":"object"},"language":{"type":"string"},"from":{"type":"string","description":"xliff: language of the originals"},"to":{"type":"string","description":"xliff, todo: language to translate into"},"file":{"type":"string","description":"take: the XLIFF or CSV"},"row":{"type":"integer","description":"set: from 0; one more than there are makes a new one"},"col":{"type":"integer","description":"set: from 0"},"value":{"type":"string"},"remove":{"type":"boolean","description":"set: take the row out"}"#, ""),
        tool("narrative", "Bring over texts that another system keeps, in whatever form: JSON, XML, CSV or Excel, one file or one for each language. Call it with files alone first: it guesses rules, shows every way to a text with an example, and says what is odd. Put the rules right as the person's instructions say, and call again with rules: then the texts stand in the document as texts(…), word for word. A way is keys with / between: {lang}/{driver}/{score}; {driver=title,score=from..to} takes fields of the thing at that place; * is any key, ** any number. More about it: help with topic migrate.", r#""files":{"type":"object","description":"content by file name, such as { \"en.json\": \"…\", \"lt.json\": \"…\" }. Excel as base64"},"rules":{"type":"object","description":"take: ways, as text or { from, part: \"tip\" }; skip: ways; values: { score: { low: \"1-3\" } }; names: { \"%FIRST%\": \"name\" }; html, join: true or false; main, lang: a language"},"library":{"type":"string","description":"name of the texts in the document, library as usual"},"do":{"type":"string","enum":["look","put"],"description":"put without rules takes the guessed ones"}"#, r#""files""#),
        tool("tryout", "Lay the report out for a few made-up people who together get every text: each score goes through all its bands, in every language. Tells which texts are never said, what breaks on which page, and how many pages it gets. A report with 18 scores has billions of forms, and 5 people show all of its texts. With pairs, each two scores meet in all their bands. Give run to see one of them in the document.", r#""pairs":{"type":"boolean"},"vary":{"type":"array","items":{"type":"string"},"description":"names of fields in the payload to change; those that look like scores if left out"},"most":{"type":"integer","description":"people at most, 200 as usual"},"more":{"type":"boolean","description":"go on where the last call ended"},"run":{"type":"integer","description":"fill the document with the payload of this run"}"#, ""),
        tool("look", "What the script made: pages, what each column of the data holds (range, sum, values, empty ones), settings, and each element with the line it comes from, its text, place and size.", "", ""),
        tool("check", "What a reader would stumble over on the page, on a phone and on paper: words that overlap, are cut off, tiny or hard to see, and errors.", "", ""),
        tool("customize", "Set one of the document's settings, such as its brand color, without touching the rest of the script. Without a value it goes back to what the script says.", r#""name":{"type":"string"},"value":{"type":["string","number","boolean"],"description":"what it becomes"}"#, r#""name""#),
        tool("payload", "Fill the document from one JSON value, instead of the script's own sample.", r#""value":{"type":["object","array"],"description":"the JSON value itself"}"#, r#""value""#),
    ]
}

/// The line that comes closest to what was looked for.
fn near(text: &str, old: &str) -> String {
    let want = old.lines().map(str::trim).find(|l| l.len() > 3).unwrap_or(old.trim());
    let parts = |s: &str| -> Vec<String> { s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect() };
    let words = parts(want);
    let best = text.lines().enumerate().map(|(i, l)| { let have = parts(l); (words.iter().filter(|w| have.contains(w)).count(), i, l) }).max_by_key(|b| (b.0, std::cmp::Reverse(b.1)));
    match best {
        Some((n, i, l)) if n > 0 && n * 2 >= words.len() => format!("Closest is line {}: {}", i + 1, l.chars().take(200).collect::<String>()),
        _ => "Read the script again.".into(),
    }
}

impl Desk {
    /// Files of the old system come in, a script and what is left to do go out.
    fn port(&mut self, a: &Json) -> Result<String, String> {
        // A server keeps the files and gives all of them each time, with what was learned from whom, since between two calls it may have had another document open.
        if let Some(b) = a.get("before") {
            let mut m = crate::port::mover::Moving { round: b.get("round").and_then(Json::num).unwrap_or(0.0) as u32, ..Default::default() };
            if let Some([g, s]) = b.get("last").and_then(Json::arr) { m.last = g.num().zip(s.num()).map(|(g, s)| (g as usize, s)); }
            m.learned = b.get("learned").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(|n| n.str().map(String::from)).collect();
            self.moving = Some(Box::new(m));
        }
        let mut files = vec![];
        if let Some(Json::Obj(o)) = a.get("files") { for (n, v) in o {
            let packed = [".pdf", ".xlsx", ".docx", ".ttf", ".otf", ".woff"].iter().any(|e| n.to_lowercase().ends_with(e));
            files.push((n.to_string(), match v { Json::Str(s) if packed => lilavati_core::image::base64(s), Json::Str(s) => s.as_bytes().to_vec(), v => v.to_string().into_bytes() }));
        } }
        self.move_over(&files, a.get("rules"), a.get("name").and_then(Json::str).unwrap_or("Report"), a.get("do").and_then(Json::str) == Some("check"))
    }
    /// What a server keeps of moving a report over: fonts it brought, whom it learned from, and how it went.
    pub fn ported(&self) -> Json {
        let Some(m) = &self.moving else { return Json::Null };
        let fonts = self.fonts.iter().map(|f| { let j = Json::obj().with("data", lilavati_core::image::to_base64(&f.1)); match f.0.strip_prefix("whole ") { Some(n) => j.with("name", n), None => j } }).collect::<Vec<_>>();
        Json::obj().with("fonts", fonts).with("learned", m.cases.iter().filter(|c| c.used).map(|c| Json::from(c.name.as_str())).collect::<Vec<_>>()).with("round", m.round).with("last", m.last.map_or(Json::Null, |l| Json::Arr(vec![Json::from(l.0 as f64), Json::from(l.1)])))
    }
    /// The same for a program that has the files themselves.
    pub fn move_over(&mut self, files: &[(String, Vec<u8>)], rules: Option<&Json>, name: &str, check: bool) -> Result<String, String> {
        let mut m = self.moving.take().unwrap_or_default();
        let r = self.moved(&mut m, files, rules, name, check);
        self.moving = Some(m);
        r
    }
    fn moved(&mut self, m: &mut crate::port::mover::Moving, files: &[(String, Vec<u8>)], rules: Option<&Json>, name: &str, check: bool) -> Result<String, String> {
        if !files.is_empty() || !check { m.take(files, rules)?; }
        if m.cases.is_empty() { return Err("there is nothing to compare with yet. Give the old PDFs first".into()); }
        let mut open = vec![];
        if !check {
            let (s, fonts, o) = m.build(name)?;
            for f in &fonts { let _ = lilavati_core::fonts::add(&f.1, f.0.strip_prefix("whole ")); }
            self.fonts = fonts;
            open = o;
            if !self.write(&s) { return Ok(format!("The script that came out has a mistake. {}", self.result())); }
        }
        if let Some(e) = &self.mistake { return Ok(format!("The script stops, so nothing can be compared. {}", said(e))); }
        m.round += 1;
        let r = m.judge(&mut |p| { if let Some(p) = p { self.send(p.clone())?; } if let Some(e) = &self.mistake { return Err(said(e)); } Ok(self.ed.pdf().bytes) });
        // The first person stays in the document, to be looked at.
        if let Some(p) = m.cases[0].payload.clone() { let _ = self.send(p); }
        Ok(m.told(&r, &open, &self.text()))
    }
    fn result(&mut self) -> String {
        if let Some(m) = &self.mistake {
            let (line, text) = (m.line as usize, self.text());
            let near: String = text.lines().enumerate().skip(line.saturating_sub(3)).take(if line > 0 { 5 } else { 0 }).map(|(i, l)| format!("\n{}{:>4} | {}", if i + 1 == line { '>' } else { ' ' }, i + 1, l.chars().take(160).collect::<String>())).collect();
            let mend = self.tips().into_iter().find(|t| t.level == 2 && t.fix.is_some()).map_or(String::new(), |t| format!("\n{}{}", t.what, if t.title.is_empty() { String::new() } else { format!(" ({})", t.title) }));
            let mend = if mend.trim().is_empty() || said(m).contains(mend.trim()) { String::new() } else { mend };
            // All that can be seen without running it, so that one round mends everything.
            let mut seen = std::collections::HashSet::new();
            let more: Vec<_> = self.tips().into_iter().filter(|t| t.level > 0 && t.line != m.line && seen.insert((t.line, t.what.clone()))).collect();
            let also: String = more.iter().take(12).map(|t| format!("\n- line {}: {}", t.line, t.what)).collect();
            let also = if also.is_empty() { also } else { format!("\nAlso in the script, so mend these in the same go:{also}") };
            return format!("The script is saved, but it stopped, so the document still shows the last version that worked. {}{near}{mend}{also}", said(m));
        }
        let found = self.ed.check();
        let pages = self.ed.doc.page.count;
        let mut s = format!("Done. {pages} page{}, {} elements.", if pages == 1 { "" } else { "s" }, self.ed.doc.nodes().len());
        let slips: Vec<_> = self.tips().into_iter().filter(|t| t.level > 0).collect();
        if !slips.is_empty() { s += " In the script:"; }
        for t in slips.iter().take(8) { s += &format!("\n- line {}: {}", t.line, t.what); }
        let typed = self.typed();
        if !typed.is_empty() {
            s += "\nNumbers typed by hand that nothing in the data gives. Let the script work them out, with {{ }} or fmt, or ask where they are from:";
            for (line, n, words) in typed.iter().take(8) { s += &format!("\n- line {line}: {n} in \"{words}\""); }
        }
        if !found.is_empty() {
            s += &format!(" The check found {}:", found.len());
            for p in found.iter().take(8) {
                s += &format!("\n- {}, page {}{}: {}: {}", p.layout, p.page, self.line(p.id), p.what, p.text.chars().take(120).collect::<String>());
            }
        }
        s
    }
    fn line(&self, id: u32) -> String {
        self.lines.iter().find(|l| l.0 == id && l.1 > 0).map_or(String::new(), |l| format!(", from line {}", l.1))
    }
    pub fn tool(&mut self, name: &str, a: &Json) -> Result<String, String> {
        let text = |k: &str| a.get(k).and_then(Json::str).ok_or_else(|| format!("{k} is missing"));
        match name {
            "help" => crate::guide::help(a.get("topic").and_then(Json::str).unwrap_or("")),
            "read_script" => {
                let t = self.text();
                let n = t.lines().count();
                let of = |k: &str, or: usize| a.get(k).and_then(Json::num).map_or(or, |v| v.max(1.0) as usize);
                let (from, to) = (of("from", 1), of("to", n).min(n));
                let mut s = format!("{n} lines{}\n", self.mistake.as_ref().map_or(String::new(), |m| format!(". It stops: {}", said(m))));
                let mut size = 0;
                for (i, l) in t.lines().enumerate().skip(from - 1).take((to + 1).saturating_sub(from)) {
                    size += l.len();
                    if size > 90_000 {
                        s += &format!("… cut here. Go on with from = {}", i + 1);
                        break;
                    }
                    s += l;
                    s.push('\n');
                }
                Ok(s)
            }
            "write_script" => {
                self.write(text("script")?);
                Ok(self.result())
            }
            "import" => {
                let words = a.get("texts").and_then(Json::str).map(|t| t.as_bytes().to_vec());
                let near = |n: &str| words.clone().and_then(|w| match n { "\u{0}" => Some(b"library.csv".to_vec()), "library.csv" => Some(w), _ => None });
                // Some send every file as text, and one that isn't text as base64.
                let packed = |n: &str| [".docx", ".docm", ".psd", ".psb", ".xlsx"].iter().any(|e| n.to_ascii_lowercase().ends_with(e));
                let s = match a.get("data").or(a.get("text").filter(|_| text("name").is_ok_and(packed))).and_then(Json::str) {
                    Some(b) => crate::port::port_bytes(text("name")?, &lilavati_core::image::base64(b), &near)?,
                    None => crate::port::port(text("name")?, text("text")?, &near)?,
                };
                let first: String = s.lines().take(12).map(|l| l.chars().take(160).collect::<String>() + "\n").collect();
                self.write(&s);
                Ok(format!("{}\nThe script has {} lines and begins:\n{first}", self.result(), s.lines().count()))
            }
            "port" => self.port(a),
            "narrative" => {
                let (r, put) = crate::narrative::ask(a)?;
                if put {
                    let s = crate::narrative::put(&self.text(), a.get("library").and_then(Json::str).unwrap_or("library"), r.get("csv").and_then(Json::str).unwrap_or(""));
                    self.write(&s);
                    return Ok(format!("{}\n{}", self.result(), crate::narrative::told(&r)));
                }
                Ok(crate::narrative::told(&r))
            }
            "texts" => {
                let r = self.narrate(a)?;
                Ok(r.str().map_or_else(|| r.to_string(), String::from))
            }
            "tryout" => {
                if let Some(n) = a.get("run").and_then(Json::num) {
                    let p = self.person(n as usize)?;
                    self.send(p)?;
                    return Ok(self.result());
                }
                self.tryout(a).map(|t| t.told())
            }
            "edit_script" => {
                let mut t = self.text();
                // Some send the list as text.
                let sent = a.get("edits").and_then(Json::str).map(Json::parse).transpose()?;
                let edits = sent.as_ref().or(a.get("edits")).ok_or("edits is missing")?;
                let one = [edits.clone()];
                let edits = if edits.get("new").is_some() { &one[..] } else { edits.arr().ok_or("edits is a list of { old, new }")? };
                // Lines mean those of the script as it was before this call.
                let mut lines: Vec<(usize, usize, String)> = vec![];
                for (i, e) in edits.iter().enumerate() {
                    let n = |k: &str| e.get(k).and_then(Json::num).map(|v| v.max(0.0) as usize);
                    let (a, z) = match (n("from"), n("after")) { (Some(f), _) => (f.max(1) - 1, n("to").unwrap_or(f)), (None, Some(a)) => (a, a), _ => continue };
                    let all = t.lines().count();
                    if z > all || a > z { return Err(format!("edit {}: the script has {all} lines. Nothing was changed", i + 1)); }
                    if lines.iter().any(|l| a < l.1 && l.0 < z) { return Err(format!("edit {}: these lines are in another edit too. Nothing was changed", i + 1)); }
                    lines.push((a, z, e.get("new").and_then(Json::str).ok_or_else(|| format!("edit {}: new is missing", i + 1))?.into()));
                }
                lines.sort_by_key(|l| std::cmp::Reverse((l.0, l.1)));
                if !lines.is_empty() {
                    let mut all: Vec<String> = t.lines().map(String::from).collect();
                    for (a, z, new) in lines { all.splice(a..z, new.lines().map(String::from)); }
                    t = all.join("\n") + "\n";
                }
                for (i, e) in edits.iter().enumerate().filter(|(_, e)| e.get("from").is_none() && e.get("after").is_none()) {
                    let of = |k: &str| e.get(k).and_then(Json::str).ok_or_else(|| format!("edit {}: {k} is missing", i + 1));
                    let (old, new) = (of("old")?, of("new")?);
                    let n = if old.is_empty() { 0 } else { t.matches(old).count() };
                    if n == 0 {
                        return Err(format!("edit {}: the old text isn't there. Nothing was changed. {}", i + 1, near(&t, old)));
                    }
                    if n > 1 && e.get("all").and_then(Json::bool) != Some(true) {
                        let at: Vec<String> = t.match_indices(old).take(8).map(|(p, _)| (t[..p].matches('\n').count() + 1).to_string()).collect();
                        return Err(format!("edit {}: the old text is there {n} times, on lines {}. Nothing was changed. Take more of the text around it, or give all = true.", i + 1, at.join(", ")));
                    }
                    t = t.replace(old, new);
                }
                self.write(&t);
                Ok(self.result())
            }
            "check" => Ok(self.result()),
            "customize" => {
                self.customize(text("name")?, a.get("value").unwrap_or(&Json::Null))?;
                Ok(self.result())
            }
            "payload" => {
                self.send(a.get("value").cloned().ok_or("value is missing")?)?;
                Ok(self.result())
            }
            "look" => {
                let d = &self.ed.doc;
                let mut s = format!("{}\npages: {} of {} x {}\n", d.title, d.page.count, d.page.w, d.page.h);
                s += &self.profile();
                for x in d.data.settings.iter() {
                    s += &format!("setting {} ({}): {}\n", x.name, x.label, x.value.to_string().chars().take(60).collect::<String>());
                }
                for p in self.parts.arr().unwrap_or(&[]) {
                    let of = |k: &str| p.get(k).and_then(Json::str).unwrap_or("");
                    let props: Vec<&str> = p.get("props").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(|x| x.get("name").and_then(Json::str)).collect();
                    s += &format!("component {}{{ {} }}{}\n", of("name"), props.join(", "), if of("from").is_empty() { String::new() } else { format!(" from {}", of("from")) });
                }
                // Cards and lines behind the words say nothing by themselves.
                for n in d.nodes().iter().filter(|n| n.kind.name() != "rect").take(400) {
                    let j = n.to_json(&[]);
                    let words = ["text", "title", "html", "data", "input", "src"].iter().find_map(|k| j.get(k).and_then(Json::str).filter(|s| !s.is_empty())).unwrap_or("");
                    s += &format!("{} at {:.0},{:.0} size {:.0}x{:.0}{}: {}\n", n.kind.name(), n.x, n.y, n.w, n.h, self.line(n.id), words.chars().take(70).collect::<String>().replace('\n', " "));
                }
                Ok(s)
            }
            _ => Err(format!("there is no tool {name}")),
        }
    }
}
