//! Saving and opening documents.
use crate::data::{Cell, Setting, Table};
use crate::editor::{Editor, FULL};
use crate::interact::Drag;
use crate::json::Json;
use crate::model::*;
use crate::props::plain;
use std::rc::Rc;

/// Version of the document format. Raise it when old files need changing on
/// opening, and never change what `blank` gives without that: files leave out
/// values that match it. Files name the oldest version that reads them, so new
/// abilities don't shut out programs that never meet them:
/// 2 is the first public one, 3 keeps pictures apart.
const FORMAT: u32 = 3;

/// Put back what this version didn't know.
fn kept(n: &Node, j: Json) -> Json {
    let Some(e) = &n.extra else { return j };
    let (Json::Obj(e), Json::Obj(mut o)) = (&**e, j) else { return Json::Null };
    if e.iter().any(|(k, _)| k == "kind") {
        // All of it is as it was in the file, except where it stands.
        let place = ["id", "x", "y", "w", "h"];
        let mut all: Vec<_> = o.into_iter().filter(|(k, _)| place.contains(&&**k)).collect();
        all.splice(1..1, e.iter().filter(|(k, _)| !place.contains(&&**k)).cloned());
        return Json::Obj(all);
    }
    o.retain(|(k, _)| e.iter().all(|(x, _)| x != k));
    o.extend(e.iter().cloned());
    Json::Obj(o)
}
/// Short names for pictures, made from what they show.
fn apart(j: &mut Json, to: &mut Vec<(String, Json)>) {
    match j {
        Json::Str(s) if s.len() > 200 && s.starts_with("data:image/") => {
            let h = s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
            let name = format!("p{h:016x}");
            if !to.iter().any(|(k, _)| *k == name) {
                to.push((name.clone(), Json::Str(std::mem::take(s))));
            }
            *s = format!("pic:{name}");
        }
        Json::Arr(a) => a.iter_mut().for_each(|v| apart(v, to)),
        Json::Obj(o) => o.iter_mut().for_each(|(_, v)| apart(v, to)),
        _ => {}
    }
}
fn together(j: &mut Json, from: &Json) {
    match j {
        Json::Str(s) => if let Some(p) = s.strip_prefix("pic:").and_then(|k| from.get(k)) {
            *j = p.clone();
        },
        Json::Arr(a) => a.iter_mut().for_each(|v| together(v, from)),
        Json::Obj(o) => o.iter_mut().filter(|(k, _)| k != "pictures").for_each(|(_, v)| together(v, from)),
        _ => {}
    }
}

impl Editor {
    /// The document as one small binary file.
    pub fn pack(&self) -> Vec<u8> {
        crate::pack::pack(&self.outline(), &self.doc.data.tables)
    }
    pub fn unpack(&mut self, b: &[u8]) -> Result<(), String> {
        let (j, tables) = crate::pack::unpack(b)?;
        self.load_with(&j, tables)
    }
    /// Everything needed to rebuild the document.
    pub fn save(&self) -> Json {
        let mut j = self.outline();
        if let Json::Obj(o) = &mut j {
            let at = o.iter().position(|(k, _)| k == "filters").unwrap_or(o.len());
            o.insert(at, ("data".into(), self.doc.data.tables.iter().map(|t| t.to_json()).collect::<Vec<_>>().into()));
        }
        j
    }
    /// Leave out what is the same in a new element of this kind.
    fn slim(&self, n: &Node, j: Json) -> Json {
        let (Json::Obj(o), Json::Obj(d)) = (j, plain(&n.kind).to_json(&[])) else { return Json::Null };
        const ALWAYS: [&str; 11] = ["id", "kind", "x", "y", "w", "h", "text", "data", "xcol", "ycols", "input"];
        Json::Obj(o.into_iter().filter(|kv| ALWAYS.contains(&&*kv.0) || !d.contains(kv)).collect())
    }
    /// An element as the file has it. Heights that follow from the content are
    /// left out: they would change with every new row or payload.
    pub(crate) fn written(&self, n: &Node) -> Json {
        let mut j = self.slim(n, self.describe(n));
        let grown = match &n.kind {
            Kind::Text(_) => true,
            Kind::Html(_) => n.is_drawn(),
            Kind::Component(c) => !c.each.is_empty(),
            Kind::Custom { code } => crate::art::sizes_itself(code),
            _ => false,
        };
        if let (true, Json::Obj(o)) = (grown, &mut j) {
            o.retain(|(k, _)| k != "h");
        }
        kept(n, j)
    }
    /// The document without the rows of its tables.
    pub(crate) fn outline(&self) -> Json {
        let mut j = self.lines();
        let mut pictures = vec![];
        apart(&mut j, &mut pictures);
        if let (false, Json::Obj(o)) = (pictures.is_empty(), &mut j) {
            o[0].1 = Json::from(3u32);
            // By name, so that two people adding pictures rarely meet.
            pictures.sort_by(|a: &(String, Json), b| a.0.cmp(&b.0));
            o.push(("pictures".into(), Json::Obj(pictures)));
        }
        if let Json::Obj(o) = &mut j {
            o.extend(self.doc.extra.iter().cloned());
        }
        j
    }
    fn lines(&self) -> Json {
        let p = &self.doc.page;
        let j = Json::obj()
            .with("lilavati", 2u32)
            .with("title", &*self.doc.title)
            .with("page", Json::obj().with("w", p.w).with("h", p.h).with("color", p.color.css()).with("count", p.count).with("single", p.single).with("fixed", p.fixed).with("flow", FLOWS[p.flow as usize]).with_some("font", (p.font > 0).then(|| crate::fonts::name(p.font))).with_some("kerning", (!p.kerning).then_some(false)).with_some("like", (p.like > 0).then(|| crate::fonts::LIKES[p.like as usize])));
        let j = if self.doc.data.lang.is_empty() { j } else { j.with("lang", &*self.doc.data.lang) };
        let own = &self.doc.data.languages;
        let j = if own.is_empty() { j } else { j.with("languages", own.iter().map(|l| l.given.clone()).collect::<Vec<_>>()) };
        let j = if *self.doc.file == Json::Null { j } else { j.with("pdf", (*self.doc.file).clone()) };
        let j = if *self.doc.data.payload == Json::Null { j } else { j.with("payload", (*self.doc.data.payload).clone()) };
        j.with("filters", self.filters())
            .with("settings", self.doc.data.settings.iter().map(Setting::to_json).collect::<Vec<_>>())
            .with("components", self.doc.components.iter().map(|c| {
                Json::obj().with("name", &*c.name).with("w", c.w).with("h", c.h)
                    .with("settings", c.settings.iter().map(Setting::to_json).collect::<Vec<_>>())
                    .with("nodes", c.nodes.iter().map(|n| kept(n, self.slim(n, n.to_json(&self.doc.assets)))).collect::<Vec<_>>())
            }).collect::<Vec<_>>())
            .with("nodes", self.doc.nodes.iter().map(|n| self.written(n)).collect::<Vec<_>>())
    }

    /// Replace the document. On error the current one is kept.
    pub fn load(&mut self, j: &Json) -> Result<(), String> {
        self.load_with(j, vec![])
    }
    fn load_with(&mut self, j: &Json, tables: Vec<Table>) -> Result<(), String> {
        if j.get("lilavati").and_then(Json::num).is_some_and(|v| v > FORMAT as f64) {
            return Err("this document was made by a newer version of Lilavati".into());
        }
        if !matches!(j, Json::Obj(_)) || j.get("nodes").or(j.get("page")).or(j.get("data")).is_none() {
            return Err("this isn't a Lilavati document".into());
        }
        let whole;
        let j = if let Some(p) = j.get("pictures") {
            let mut k = j.clone();
            together(&mut k, p);
            whole = k;
            &whole
        } else {
            j
        };
        self.notes.clear();
        let old = std::mem::take(&mut self.doc);
        let rev = old.data.rev;
        self.doc.data.rev = rev + 1;
        self.doc.data.today = old.data.today;
        self.doc.data.tall = old.data.tall.clone();
        self.doc.data.reader = old.data.reader.clone();
        self.doc.data.library = old.data.library.clone();
        self.doc.block = old.block;
        self.lenient = true;
        let r = self.fill(j, tables);
        self.lenient = false;
        self.open = None;
        if r.is_err() {
            self.doc = old;
            self.doc.data.rev = rev + 2;
            self.refresh();
            return r;
        }
        self.undo.clear();
        self.redo.clear();
        self.sel.clear();
        self.drag = Drag::None;
        self.editing = 0;
        self.current = 0;
        self.rev += 1;
        self.mark(FULL);
        Ok(())
    }

    fn fill(&mut self, j: &Json, tables: Vec<Table>) -> Result<(), String> {
        const KNOWN: [&str; 13] = ["lilavati", "title", "pdf", "lang", "languages", "page", "settings", "components", "data", "nodes", "filters", "payload", "pictures"];
        if let Json::Obj(o) = j {
            self.doc.extra = o.iter().filter(|(k, _)| !KNOWN.contains(&&**k)).cloned().collect();
            let names: Vec<String> = self.doc.extra.iter().map(|(k, _)| format!("the document has \"{k}\", which this version doesn't know")).collect();
            self.notes.extend(names);
        }
        if let Some(t) = j.get("title").and_then(Json::str) {
            self.doc.title = t.into();
        }
        self.doc.file = std::rc::Rc::new(j.get("pdf").cloned().unwrap_or(Json::Null));
        if let Some(p) = j.get("page") {
            self.run("page", p)?;
        }
        for l in j.get("languages").and_then(Json::arr).unwrap_or(&[]) {
            self.run("language", l)?;
        }
        if let Some(l) = j.get("lang") {
            self.run("page", &Json::obj().with("lang", l.clone()))?;
        }
        for s in j.get("settings").and_then(Json::arr).unwrap_or(&[]) {
            self.run("setting", s)?;
        }
        for c in j.get("components").and_then(Json::arr).unwrap_or(&[]) {
            self.run("component", c)?;
        }
        if !tables.is_empty() {
            self.doc.data.tables = tables.into_iter().map(Rc::new).collect();
        }
        if let Some(p) = j.get("payload") {
            self.run("payload", &Json::obj().with("value", p.clone()))?;
        }
        for t in j.get("data").and_then(Json::arr).unwrap_or(&[]) {
            // A computed table may need ones further down; it reports trouble where it's used.
            let r = self.run("data", t);
            if t.get("lua").is_none() {
                r?;
            }
        }
        for (i, n) in j.get("nodes").and_then(Json::arr).unwrap_or(&[]).iter().enumerate() {
            // Keep ids, so links between files, scripts and Claude's notes stay valid.
            if let Some(id) = n.get("id").and_then(Json::num).map(|v| v as Id) {
                if id > 0 && id < 1 << 30 && self.doc.pos(id).is_none() {
                    self.doc.next = id;
                }
            }
            while self.doc.pos(self.doc.next).is_some() {
                self.doc.next += 1;
            }
            self.add(n).map_err(|e| format!("element {}: {e}", i + 1))?;
        }
        self.doc.renumber();
        if let Some(Json::Obj(f)) = j.get("filters") {
            for (c, v) in f {
                self.set_filter(c, Some(Cell::from_json(v)));
            }
        }
        self.refresh();
        Ok(())
    }
}
