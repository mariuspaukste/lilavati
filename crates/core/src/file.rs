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
/// values that match it.
const FORMAT: u32 = 2;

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
    /// The document without the rows of its tables.
    fn outline(&self) -> Json {
        let p = &self.doc.page;
        let j = Json::obj()
            .with("lilavati", FORMAT)
            .with("title", &*self.doc.title)
            .with("page", Json::obj().with("w", p.w).with("h", p.h).with("color", p.color.css()).with("count", p.count).with("single", p.single).with("fixed", p.fixed).with("flow", FLOWS[p.flow as usize]));
        let j = if *self.doc.data.payload == Json::Null { j } else { j.with("payload", (*self.doc.data.payload).clone()) };
        j.with("filters", self.filters())
            .with("settings", self.doc.data.settings.iter().map(Setting::to_json).collect::<Vec<_>>())
            .with("components", self.doc.components.iter().map(|c| {
                Json::obj().with("name", &*c.name).with("w", c.w).with("h", c.h)
                    .with("settings", c.settings.iter().map(Setting::to_json).collect::<Vec<_>>())
                    .with("nodes", c.nodes.iter().map(|n| self.slim(n, n.to_json(&self.doc.assets))).collect::<Vec<_>>())
            }).collect::<Vec<_>>())
            .with("nodes", self.doc.nodes.iter().map(|n| self.slim(n, self.describe(n))).collect::<Vec<_>>())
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
        let old = std::mem::take(&mut self.doc);
        let rev = old.data.rev;
        self.doc.data.rev = rev + 1;
        self.doc.data.today = old.data.today;
        let r = self.fill(j, tables);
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
        if let Some(t) = j.get("title").and_then(Json::str) {
            self.doc.title = t.into();
        }
        if let Some(p) = j.get("page") {
            self.run("page", p)?;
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
        self.doc.next = self.doc.nodes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        if let Some(Json::Obj(f)) = j.get("filters") {
            for (c, v) in f {
                self.set_filter(c, Some(Cell::from_json(v)));
            }
        }
        self.refresh();
        Ok(())
    }
}
