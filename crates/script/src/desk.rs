//! A document as people work on it: its text, and what the text makes. The
//! text is what is kept. Files that are plain data can be changed by hand in
//! the page as well, and then the text follows.
use crate::build::{begin, Mistake};
use crate::format::{ident, plain};
use lilavati_core::data::{Cell, Table, SETTINGS};
use lilavati_core::editor::Editor;
use lilavati_core::json::Json;
use lilavati_core::model::{Kind, CONTROLS};
use std::rc::Rc;

pub struct Desk {
    pub ed: Editor,
    /// A script that makes the document. Without one, the document speaks for itself.
    pub(crate) script: Option<String>,
    /// What a program sent, instead of the script's own example.
    pub(crate) payload: Rc<Json>,
    /// Tables that came from outside, instead of the script's own.
    pub(crate) tables: Vec<Rc<Table>>,
    /// Names that the script could use the last time it worked.
    pub known: Vec<String>,
    /// Which line made each element.
    pub lines: Vec<(u32, u32)>,
    /// Components the script can use: name, line, options.
    pub parts: Json,
    /// Elements that people put in themselves: [id, slot, which], and those they saved.
    pub placed: Json,
    /// Tables of texts: name, line, csv, and the document they are from.
    pub texts: Json,
    /// Which of them were said: [name, row].
    pub told: Json,
    trial: Option<Box<crate::trial::Trial>>,
    asked: bool,
    begun: Vec<(Rc<str>, Cell)>,
    seen: (Vec<(String, Cell)>, Vec<(Rc<str>, Cell)>),
    pub mistake: Option<Mistake>,
    /// A report on its way here from another system.
    pub moving: Option<Box<crate::port::mover::Moving>>,
    /// The fonts that came with it.
    pub fonts: Vec<(String, Vec<u8>)>,
}

impl Default for Desk {
    fn default() -> Desk {
        Desk { ed: crate::editor(), script: None, payload: Rc::new(Json::Null), tables: vec![], known: vec![], lines: vec![], parts: Json::Arr(vec![]), placed: Json::Null, texts: Json::Null, told: Json::Null, trial: None, asked: false, begun: vec![], seen: (vec![], vec![]), mistake: None, moving: None, fonts: vec![] }
    }
}

impl Desk {
    pub fn scripted(&self) -> bool {
        self.script.is_some()
    }
    /// The text of the document.
    pub fn text(&self) -> String {
        self.script.clone().unwrap_or_else(|| crate::save(&self.ed))
    }
    /// Open another document. If it has a mistake, nothing changes.
    pub fn open(&mut self, src: &str) -> Result<(), String> {
        if let Some(j) = plain(src)? {
            self.ed.load(&j)?;
            self.ed.sheet = None;
            self.script = None;
        } else {
            let mut data = lilavati_core::data::Data { today: self.ed.doc.data.today, reader: self.ed.doc.data.reader.clone(), library: self.ed.doc.data.library.clone(), ..Default::default() };
            let mut begun = vec![];
            let mut b = begin(src, &mut data, &mut begun).map_err(|m| said(&m))?;
            self.ed.load(&b.ed.save())?;
            self.ed.sheet = b.ed.sheet.take();
            self.ed.doc.groups = b.ed.doc.groups.clone();
            self.ed.doc.heads = b.ed.doc.heads.clone();
            self.begun = begun;
            self.start(&b.starts);
            self.ed.notes = b.ed.notes.clone();
            self.ed.gaps = b.ed.gaps.clone();
            (self.lines, self.asked, self.parts, self.placed, self.texts, self.told) = (b.lines, b.asked, b.parts, b.placed, b.texts, b.told);
            self.known = b.known;
            self.script = Some(src.into());
        }
        self.payload = Rc::new(Json::Null);
        self.tables.clear();
        self.mistake = None;
        self.seen = self.now();
        if self.script.is_some() {
            self.settle(&[]);
            // It ran without what its inputs start with, and may ask for that.
            if self.asked && !self.ed.doc.data.inputs.is_empty() {
                self.once();
                self.mistake = None;
            }
        }
        Ok(())
    }
    /// Open a document that is being worked on, also with a mistake in it.
    pub fn resume(&mut self, src: &str) {
        if self.open(src).is_err() {
            let _ = self.open("return { nodes = {} }");
            self.write(src);
        }
    }
    pub fn unpack(&mut self, b: &[u8]) -> Result<(), String> {
        self.ed.unpack(b)?;
        self.ed.sheet = None;
        (self.script, self.mistake, self.payload) = (None, None, Rc::new(Json::Null));
        Ok(())
    }
    /// The text changed. It is kept in any case; with a mistake in it, the
    /// document stays as it was.
    pub fn write(&mut self, src: &str) -> bool {
        self.mistake = None;
        match plain(src) {
            Ok(Some(j)) => match crate::adopt(&mut self.ed, &j) {
                Ok(()) => {
                    self.script = None;
                    return true;
                }
                Err(what) => self.mistake = Some(Mistake { line: 0, what }),
            },
            Err(what) => self.mistake = Some(Mistake { line: 0, what }),
            Ok(None) => {}
        }
        self.script = Some(src.into());
        self.mistake.is_none() && self.run()
    }
    fn now(&self) -> (Vec<(String, Cell)>, Vec<(Rc<str>, Cell)>) {
        (self.ed.doc.data.filters.clone(), self.ed.doc.data.inputs.clone())
    }
    fn start(&mut self, with: &[(Rc<str>, Cell)]) {
        for (n, v) in with {
            let _ = self.ed.exec("input", &Json::obj().with("name", &**n).with("value", v.to_json()));
        }
    }
    /// The lists to choose from, with their names.
    fn lists(&self) -> Vec<(Rc<str>, Rc<[String]>)> {
        self.ed.doc.nodes().iter().filter_map(|n| match &n.kind {
            Kind::Input(i) if CONTROLS[i.ty as usize] == "select" && !i.options.is_empty() && i.column.is_empty() => Some((i.name.clone(), i.options.clone())),
            _ => None,
        }).collect()
    }
    /// A list starts with its first choice. When the choices are others than
    /// before, such as in another language, the one in the same place is taken.
    fn settle(&mut self, before: &[(Rc<str>, Rc<[String]>)]) {
        let mut set = vec![];
        for (name, now) in self.lists() {
            let has = self.ed.doc.data.input(&name).map(|v| v.to_string());
            if has.as_ref().is_some_and(|h| now.contains(h)) {
                continue;
            }
            let old = before.iter().find(|b| b.0 == name && b.1.len() == now.len());
            let at = old.and_then(|o| o.1.iter().position(|v| Some(v) == has.as_ref())).unwrap_or(0);
            set.push((name, Cell::Str(now[at].as_str().into())));
        }
        self.start(&set);
    }
    fn run(&mut self) -> bool {
        let given = self.ed.doc.data.inputs.clone();
        if !self.once() {
            return false;
        }
        // What it starts with is only known now, and the script may ask for it.
        if self.asked && self.ed.doc.data.inputs != given {
            return self.once();
        }
        true
    }
    fn once(&mut self) -> bool {
        let before = self.lists();
        let Some(src) = &self.script else { return true };
        let mut data = self.ed.doc.data.clone();
        data.payload = self.payload.clone();
        data.tables = self.tables.clone().into();
        match begin(src, &mut data, &mut self.begun) {
            Ok(b) => {
                let title = b.ed.doc.title.clone();
                self.ed.notes = b.ed.notes.clone();
                self.ed.gaps = b.ed.gaps.clone();
                self.parts = b.parts;
                self.known = b.known;
                self.placed = b.placed;
                (self.texts, self.told) = (b.texts, b.told);
                self.ed.adopt(b.ed);
                self.start(&b.starts);
                self.settle(&before);
                self.ed.doc.title = title;
                // The text has its own way back.
                self.ed.forget();
                (self.lines, self.asked, self.mistake) = (b.lines, b.asked, None);
                self.seen = self.now();
                true
            }
            Err(m) => {
                self.mistake = Some(m);
                false
            }
        }
    }
    /// Someone tapped or typed in the document. A script that looks at that
    /// runs again.
    pub fn follow(&mut self) -> bool {
        self.behind() && self.run()
    }
    /// The script looked at inputs that have changed since.
    pub fn behind(&self) -> bool {
        self.script.is_some() && self.asked && (self.seen.0 != self.ed.doc.data.filters || self.seen.1 != self.ed.doc.data.inputs)
    }
    /// Rows from outside, such as a file or an address, for the table of that name.
    pub fn give(&mut self, t: Table) -> Result<(), String> {
        if self.script.is_none() {
            return if self.ed.doc.data.table(&t.name).is_some() { self.ed.reload(&t.name.clone(), t) } else { self.ed.exec("data", &t.to_json()).map(|_| ()) };
        }
        self.tables.retain(|o| o.name != t.name);
        self.tables.push(Rc::new(t));
        if self.run() { Ok(()) } else { Err(self.mistake.as_ref().map_or(String::new(), said)) }
    }
    /// The language of whoever looks.
    pub fn read_by(&mut self, code: &str) {
        if *self.ed.doc.data.reader != *code {
            self.ed.set_reader(code);
            self.run();
        }
    }
    /// Another document that shares its parts, or why it can't be had.
    /// The answer to a query comes the same way, as CSV.
    pub fn share(&mut self, name: &str, text: Result<Rc<str>, String>) {
        let mut all = (*self.ed.doc.data.library).clone();
        if all.iter().any(|d| *d.0 == *name && d.1 == text) {
            return;
        }
        all.retain(|d| *d.0 != *name);
        all.push((name.into(), text));
        self.ed.doc.data.library = Rc::new(all);
        self.run();
    }
    /// Fetch what `src` uses, and what that uses in turn. `find` gives the text
    /// of a document by the name that stands in use("…").
    pub fn gather(&mut self, src: &str, find: impl Fn(&str) -> Result<String, String>) {
        for _ in 0..8 {
            let needs = self.needs(src);
            if needs.is_empty() {
                return;
            }
            for n in needs {
                let t = find(&n).and_then(|t| if shares(&t) || n.starts_with(QUERY) { Ok(t) } else { Err(format!("\"{n}\" doesn't share its components. Put library() at its top")) });
                self.share(&n, t.map(Into::into));
            }
        }
    }
    /// Documents whose parts `src` uses and that haven't been given yet, also
    /// by way of those that have.
    pub fn needs(&self, src: &str) -> Vec<String> {
        let (mut todo, mut seen, mut out) = (uses(src), vec![], vec![]);
        while let Some(n) = todo.pop().filter(|_| seen.len() < 40) {
            if seen.contains(&n) {
                continue;
            }
            match self.ed.doc.data.library.iter().find(|d| *d.0 == *n) {
                Some((k, Ok(t))) => if !k.starts_with(QUERY) { todo.extend(uses(t)) },
                Some(_) => {}
                None => out.push(n.clone()),
            }
            seen.push(n);
        }
        out
    }
    /// A browser says how tall web content is. Whether things moved because of it.
    pub fn measured(&mut self, id: u32, h: f32) -> bool {
        let news = self.ed.measured(id, h) && (self.script.is_none() || self.run());
        self.ed.reflow();
        news
    }
    /// An input or a filter, the way a reader sets it.
    pub fn choose(&mut self, what: &str, a: &Json) -> Result<(), String> {
        self.ed.exec(what, a)?;
        self.follow();
        Ok(())
    }
    pub fn send(&mut self, payload: Json) -> Result<(), String> {
        if self.script.is_none() {
            return self.ed.exec("payload", &Json::obj().with("value", payload)).map(|_| ());
        }
        self.payload = Rc::new(lilavati_core::data::tidy(&payload, 0)?);
        if self.run() { Ok(()) } else { Err(self.mistake.as_ref().map_or(String::new(), said)) }
    }
    /// A table of texts by name, or the only one: its name, its CSV, and the document it is from if that is another.
    pub fn sheet(&self, name: &str) -> Result<(String, String, Option<String>), String> {
        let all = self.texts.arr().unwrap_or(&[]);
        let of = |t: &Json, k: &str| t.get(k).and_then(Json::str).map(String::from);
        let names = || all.iter().filter_map(|t| of(t, "name")).collect::<Vec<_>>().join(", ");
        let t = if name.is_empty() && all.len() == 1 { all.first() } else { all.iter().find(|t| t.get("name").and_then(Json::str) == Some(name)) };
        let t = t.ok_or_else(|| if all.is_empty() { "this document has no texts(…)".into() } else if name.is_empty() { format!("which texts? There are {}", names()) } else { format!("there are no texts called {name}. There are {}", names()) })?;
        Ok((of(t, "name").unwrap_or_default(), of(t, "csv").unwrap_or_default(), of(t, "from")))
    }
    /// The same, read, with its names for bands.
    pub fn library(&self, name: &str) -> Result<(String, crate::texts::Texts, Option<String>), String> {
        let (name, csv, from) = self.sheet(name)?;
        let bands = self.texts.arr().and_then(|a| a.iter().find(|t| t.get("name").and_then(Json::str) == Some(&name))).and_then(|t| t.get("bands")).cloned().unwrap_or(Json::Null);
        Ok((name, crate::texts::Texts::with(&csv, &bands)?, from))
    }
    /// What the document is filled with at the moment.
    pub fn sent(&self) -> Json {
        if *self.payload == Json::Null { (*self.ed.doc.data.payload).clone() } else { (*self.payload).clone() }
    }
    /// The same document once more, to try something out.
    pub fn twin(&self) -> Result<Desk, String> {
        let mut d = Desk::default();
        d.ed.set_today(self.ed.doc.data.today);
        (d.ed.doc.data.library, d.ed.doc.data.charts, d.tables) = (self.ed.doc.data.library.clone(), self.ed.doc.data.charts.clone(), self.tables.clone());
        d.open(&self.text())?;
        Ok(d)
    }
    /// Lay the report out for made-up people: { pairs, vary, most, count, more, person }.
    pub fn tryout(&mut self, j: &Json) -> Result<&crate::trial::Trial, String> {
        let n = |k: &str| j.get(k).and_then(Json::num).map(|n| n.max(0.0) as usize);
        if j.get("more").and_then(Json::bool) != Some(true) || self.trial.is_none() {
            let vary: Vec<String> = j.get("vary").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::str).map(String::from).collect();
            self.trial = Some(Box::new(crate::trial::Trial::new(self, j.get("pairs").and_then(Json::bool) == Some(true), &vary, n("most").unwrap_or(200))?));
        }
        let t = self.trial.as_mut().unwrap();
        t.go(n("count").unwrap_or(40));
        Ok(t)
    }
    /// The payload of one of those people.
    pub fn person(&self, run: usize) -> Result<Json, String> {
        let t = self.trial.as_ref().ok_or("try the report out first")?;
        if run >= t.runs() { return Err(format!("there are {} runs", t.runs())); }
        Ok(t.person(run))
    }
    /// Put another CSV in the place of a table of texts, in the script itself.
    pub fn retext(&mut self, name: &str, csv: &str) -> Result<(), String> {
        let (name, old, from) = self.sheet(name)?;
        if let Some(f) = from {
            return Err(format!("the texts {name} are in the document \"{f}\". Change them there"));
        }
        crate::texts::Texts::read(csv)?;
        let src = self.script.clone().unwrap_or_default();
        let old = old.trim_end_matches('\n');
        if src.matches(old).count() != 1 {
            return Err(format!("the texts {name} aren't written in the script as they are, so change them where they come from"));
        }
        // The brackets around them must not be closed by what is inside.
        let at = src.find(old).unwrap_or(0);
        let head = src[..at].trim_end_matches(['\n', '\r']);
        let level = head.rfind('[').map(|i| head[..i].len() - head[..i].trim_end_matches('=').len());
        if !head.ends_with('[') || csv.contains(&format!("]{}]", "=".repeat(level.unwrap_or(0)))) {
            return Err("write the texts between [==[ and ]==], so that they can be changed here".into());
        }
        let new = src.replacen(old, csv.trim_end_matches('\n'), 1);
        if self.write(&new) { return Ok(()); }
        let e = self.mistake.as_ref().map_or(String::new(), said);
        self.write(&src);
        Err(e)
    }
    /// The same texts as a document of their own that others `use`, and this
    /// script with the one line that does so in their place.
    pub fn lend(&self, name: &str, to: &str) -> Result<(String, String), String> {
        let (name, csv, from) = self.sheet(name)?;
        if let Some(f) = from { return Err(format!("the texts {name} are in the document \"{f}\" already")); }
        let src = self.text();
        let csv = csv.trim_end_matches('\n');
        let odd = || format!("the texts {name} aren't written in the script as they are, so they can't be moved");
        if csv.is_empty() || src.matches(csv).count() != 1 { return Err(odd()); }
        let at = src.find(csv).ok_or_else(odd)?;
        let a = src[..at].trim_end().rfind('\n').map_or(0, |i| i + 1);
        // Behind it: the bracket that closes the text, and what else the call is given.
        let (mut z, mut depth, mut quote) = (at + csv.len(), 0i32, None::<char>);
        let call = src[a..at].contains('(');
        let close = src[z..].find(']').and_then(|i| { let s = &src[z + i + 1..]; s.find(']').filter(|k| s[..*k].bytes().all(|b| b == b'=')).map(|k| z + i + k + 2) }).ok_or_else(odd)?;
        z = close;
        if call {
            let end = src[close..].char_indices().find(|(_, c)| {
                match (quote, c) { (Some(q), c) => { if q == *c { quote = None } } (None, '"' | '\'') => quote = Some(*c), (None, '(' | '{') => depth += 1, (None, ')' | '}') => { depth -= 1; return depth < 0; } _ => {} }
                false
            }).ok_or_else(odd)?;
            z = close + end.0 + 1;
        }
        let langs: Vec<String> = self.library(&name)?.1.languages().iter().map(|l| quoted(l)).collect();
        let part = &src[a..z];
        if !part.trim_start().starts_with("texts") && !part.trim_start().starts_with("words") { return Err(odd()); }
        let lib = format!("-- Texts for several reports. Each brings them in with use({}).\nlibrary()\npage{{ size = \"A4\", title = {}, langs = {{ {} }} }}\nheading({})\ntext(\"Open **Texts** in the menu to read, translate and try them. All reports that use them follow.\")\n\n{part}\n", quoted(to), quoted(to), langs.join(", "), quoted(to));
        let line = format!("use({})", quoted(to));
        // One line does for all that come from there.
        let new = if src.contains(&line) { String::new() } else { line };
        Ok((lib, format!("{}{new}{}", &src[..a], &src[z..])))
    }
    /// What the page and Claude do with texts: { do, name, … }.
    pub fn narrate(&mut self, j: &Json) -> Result<Json, String> {
        let of = |k: &str| j.get(k).and_then(Json::str).unwrap_or("");
        let (name, mut t, from) = self.library(of("name"))?;
        Ok(match of("do") {
            "find" => {
                let facts = j.get("facts").cloned().unwrap_or(Json::obj());
                let ids = t.ids();
                let lang = if of("language").is_empty() { t.languages()[0].to_string() } else { of("language").to_string() };
                let (all, _) = t.told(&lang, &|k| facts.get(k).filter(|v| **v != Json::Null).map(|v| v.str().map_or_else(|| v.to_string(), String::from)));
                let best = all.first().map_or(0.0, |f| f.1);
                all.into_iter().map(|(i, w)| Json::obj().with("best", w == best).with("id", &*ids[i]).with("row", i).with("text", t.text(i, of("language")).0)).collect::<Vec<_>>().into()
            }
            "csv" => t.csv().into(),
            "todo" => t.todo(of("to"))?.into(),
            "check" => { let ids = t.ids(); t.doubts().iter().map(|d| Json::from(d.told(&t, &ids))).collect::<Vec<_>>().into() }
            "xliff" => t.xliff(&name, j.get("from").and_then(Json::str).unwrap_or(t.languages()[0]), of("to"))?.into(),
            "take" => {
                let told = t.take(of("file"))?;
                self.retext(&name, &t.csv())?;
                told
            }
            // As a document of their own, for other reports too.
            "lend" => {
                let (library, script) = self.lend(&name, of("to"))?;
                if j.get("put").and_then(Json::bool) == Some(true) && !self.write(&script) { return Err(self.mistake.as_ref().map_or(String::new(), said)); }
                Json::obj().with("library", library)
            }
            // An empty column for one more language.
            "language" => {
                let to = of("to").trim().to_string();
                if t.cols.iter().any(|c| c.eq_ignore_ascii_case(&to)) { return Err(format!("{to} is there already")); }
                if !lilavati_core::lang::known(&to) && !lilavati_core::lang::maybe(&to) { return Err(format!("\"{to}\" is no code of a language. They look like lt, de or pt-BR")); }
                t.cols.push(to.clone());
                t.rows.iter_mut().for_each(|r| r.push(String::new()));
                self.retext(&name, &t.csv())?;
                let own = self.told.get("langs").and_then(Json::arr).unwrap_or(&[]).iter().any(|l| l.str() == Some(&to));
                Json::obj().with("offered", own)
            }
            // One cell, or a row that is new or goes.
            "set" => {
                let n = |k: &str| j.get(k).and_then(Json::num).map(|n| n as usize);
                let (row, cols) = (n("row").ok_or("row is missing")?, t.cols.len());
                if j.get("remove").and_then(Json::bool) == Some(true) {
                    if row < t.rows.len() { t.rows.remove(row); }
                } else {
                    let col = n("col").filter(|c| *c < cols).ok_or("there is no such column")?;
                    if row >= t.rows.len() { t.rows.push(vec![String::new(); cols]); }
                    let last = t.rows.len() - 1;
                    t.rows[row.min(last)][col] = of("value").into();
                }
                self.retext(&name, &t.csv())?;
                Json::Null
            }
            _ => t.report().with("bands", self.texts.arr().and_then(|a| a.iter().find(|x| x.get("name").and_then(Json::str) == Some(&name))).and_then(|x| x.get("bands")).cloned().unwrap_or(Json::obj())).with("name", &*name).with("from", from.map_or(Json::Null, Json::from)),
        })
    }
    /// A picture of a component by itself, with these values or its own sample ones.
    pub fn sketch(&self, name: &str, props: &Json) -> Result<Vec<u8>, String> {
        const THIS: &str = "this document";
        let part = self.parts.arr().and_then(|a| a.iter().find(|p| p.get("name").and_then(Json::str) == Some(name))).ok_or_else(|| format!("there is no component {name}"))?;
        let mut all: Vec<(String, Json)> = vec![];
        for from in [part.get("sample").unwrap_or(&Json::Null), props] {
            if let Json::Obj(o) = from {
                for (k, v) in o {
                    all.retain(|a| a.0 != *k);
                    all.push((k.clone(), v.clone()));
                }
            }
        }
        let mut d = Desk { payload: if *self.payload == Json::Null { self.ed.doc.data.payload.clone() } else { self.payload.clone() }, ..Desk::default() };
        d.ed.set_today(self.ed.doc.data.today);
        d.ed.doc.data.library = self.ed.doc.data.library.clone();
        d.ed.doc.data.charts = self.ed.doc.data.charts.clone();
        d.share(THIS, Ok(self.script.clone().unwrap_or_default().into()));
        let w = part.get("w").and_then(Json::num).unwrap_or(360.0).clamp(80.0, 1200.0);
        if !d.write(&format!("page{{ w = {}, h = 40, margin = 12, flow = \"taller\" }}\nuse({})\n{name}({})\n", w + 24.0, quoted(THIS), literal(&Json::Obj(all)))) {
            return Err(d.mistake.as_ref().map_or(String::new(), said));
        }
        Ok(d.ed.shot(lilavati_core::picture::View::Page, 0, 2.0 * (w as f32 + 24.0), 0.0, 1200.0).png)
    }
    /// Change a setting, the way people do who don't see the script. It is
    /// noted in one line of its own at the top.
    pub fn customize(&mut self, name: &str, value: &Json) -> Result<(), String> {
        let Some(src) = self.script.clone() else {
            return self.ed.exec("setting", &Json::obj().with("name", name).with("value", value.clone())).map(|_| ());
        };
        if name != "saved" && !self.ed.doc.data.settings.iter().any(|s| &*s.name == name && SETTINGS[s.ty as usize] != "panel") {
            return Err(format!("there is no setting \"{name}\""));
        }
        const HEAD: &str = "customized{";
        let old = src.lines().find(|l| l.starts_with(HEAD));
        let mut all = match old.map(|l| crate::literal::values(&format!("return {}", &l[HEAD.len() - 1..]), true)) {
            Some(Some(Json::Obj(o))) => o,
            Some(_) => return Err("the line customized{ } in the script isn't plain values any more".into()),
            None => vec![],
        };
        all.retain(|(k, _)| k != name);
        // Null goes back to what the script says.
        if *value != Json::Null {
            all.push((name.into(), value.clone()));
        }
        let line = if all.is_empty() { String::new() } else {
            let parts: Vec<String> = all.iter().map(|(k, v)| format!("{} = {}", if ident(k) { k.clone() } else { format!("[{}]", quoted(k)) }, literal(v))).collect();
            format!("{HEAD} {} }}", parts.join(", "))
        };
        let new = match old {
            Some(o) if line.is_empty() => src.replacen(&format!("{o}\n"), "", 1),
            Some(o) => src.replacen(o, &line, 1),
            None if line.is_empty() => src.clone(),
            None => format!("{line}\n{src}"),
        };
        if self.write(&new) {
            return Ok(());
        }
        let e = self.mistake.as_ref().map_or(String::new(), said);
        self.write(&src);
        Err(e)
    }
    /// Bring in what someone else made of `base` meanwhile.
    pub fn join(&mut self, base: &str, theirs: &str) -> Result<Vec<String>, String> {
        let (t, clashes) = join(base, &self.text(), theirs)?;
        self.write(&t);
        Ok(clashes)
    }
}

/// Two versions of one document together: element by element if they are plain
/// data, and otherwise line by line.
pub fn join(base: &str, ours: &str, theirs: &str) -> Result<(String, Vec<String>), String> {
    use lilavati_core::merge::merge;
    if let (Ok(Some(b)), Ok(Some(o)), Ok(Some(t))) = (if base.trim().is_empty() { Ok(Some(Json::obj())) } else { plain(base) }, plain(ours), plain(theirs)) {
        let (j, c) = merge(&b, &o, &t);
        return Ok((crate::text(&j), c));
    }
    let (t, lost) = lilavati_core::weave::weave(base, ours, theirs);
    Ok((t, lost.iter().map(|l| l.trim().to_string()).collect()))
}
pub fn said(m: &Mistake) -> String {
    if m.line > 0 { format!("line {}: {}", m.line, m.what) } else { m.what.clone() }
}
/// On one line, whatever is in it.
/// A value as a script has it.
fn literal(v: &Json) -> String {
    match v {
        Json::Str(s) => quoted(s),
        Json::Null => "nil".into(),
        Json::Arr(a) => format!("{{ {} }}", a.iter().map(literal).collect::<Vec<_>>().join(", ")),
        Json::Obj(o) => {
            // Numbered things come first, as people write them.
            let one = |(k, v): &(String, Json)| if k == "1" { literal(v) } else { format!("{} = {}", if ident(k) { k.clone() } else { format!("[{}]", quoted(k)) }, literal(v)) };
            let (first, rest): (Vec<_>, Vec<_>) = o.iter().partition(|(k, _)| k == "1");
            format!("{{ {} }}", first.into_iter().chain(rest).map(one).collect::<Vec<_>>().join(", "))
        }
        v => v.to_string(),
    }
}
fn quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => { o.push('\\'); o.push(c) }
            '\n' => o += "\\n",
            '\r' => o += "\\r",
            c if c.is_control() => o += &format!("\\{:03}", c as u32),
            c => o.push(c),
        }
    }
    o + "\""
}

/// Names that a script gives to use("…").
pub fn uses(src: &str) -> Vec<String> {
    let mut out = vec![];
    for l in src.lines() {
        let l = l.trim_start();
        let Some(r) = l.strip_prefix("use") else { continue };
        let r = r.trim_start().trim_start_matches('(').trim_start();
        let Some(q) = r.chars().next().filter(|c| matches!(c, '"' | '\'')) else { continue };
        if let Some((n, _)) = r[1..].split_once(q) {
            out.push(n.to_string());
        }
    }
    // What a server answers to a query of its owner: data("sales", { query = "Sales by month" }).
    for (i, _) in src.match_indices("query") {
        if src[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') { continue; }
        let Some(r) = src[i + 5..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        let Some(q) = r.chars().next().filter(|c| matches!(c, '"' | '\'')) else { continue };
        if let Some((n, _)) = r[1..].split_once(q).filter(|n| !n.0.contains('\n')) {
            out.push(format!("{QUERY}{n}"));
        }
    }
    out
}
/// What is before the name of a query among the names of documents.
pub const QUERY: &str = "query:";
/// Whether a document lets others use its parts.
pub fn shares(src: &str) -> bool {
    src.lines().any(|l| l.trim_start().strip_prefix("library").is_some_and(|r| r.trim_start().starts_with(['(', '{', '"', '\''])))
}
