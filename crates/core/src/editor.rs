//! The editor: state, undo, and the commands that the page, Lua and MCP share.
use crate::art::{build, choices, NoScript, Script};
use crate::data::{Cell, Table};
use crate::font::{Face, FONTS};
use crate::interact::{Drag, Tool};
use crate::json::Json;
use crate::model::*;
use std::collections::HashSet;
use std::rc::Rc;

pub(crate) enum Op {
    Put(usize, Node),
    Del(Id),
    Swap(Node),
    Order(Id, usize),
    Page(Page),
    Tables(Rc<[Rc<Table>]>),
}

#[derive(Default)]
pub(crate) struct Step {
    ops: Vec<Op>,
    /// Nodes whose state from before the step is already in `ops`.
    seen: HashSet<Id>,
}

/// Maps the document to the canvas, in device pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
    pub w: f32,
    pub h: f32,
}

impl View {
    pub fn to_doc(&self, p: [f32; 2]) -> [f32; 2] {
        [(p[0] - self.x) / self.zoom, (p[1] - self.y) / self.zoom]
    }
    pub fn to_px(&self, p: [f32; 2]) -> [f32; 2] {
        [p[0] * self.zoom + self.x, p[1] * self.zoom + self.y]
    }
}

pub struct Editor {
    pub doc: Doc,
    pub(crate) sel: Vec<Id>,
    pub(crate) view: View,
    pub(crate) script: Box<dyn Script>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    open: Option<Step>,
    /// Area of the document to repaint. Full when it covers everything.
    pub(crate) dirty: Rect,
    pub(crate) overlay_dirty: bool,
    /// Counts document changes, for autosave.
    pub rev: u64,
    pub(crate) tool: Tool,
    pub(crate) drag: Drag,
    pub(crate) guides: Vec<[f32; 4]>,
    /// The text node being typed into, which the page draws itself.
    pub(crate) editing: Id,
    /// Reading mode: controls work, charts respond, nothing can be moved.
    pub viewing: bool,
    pub(crate) ask_edit: bool,
    pub(crate) scale: f32,
    /// The real document while a phone layout stands in for it.
    pub(crate) wide: Option<Doc>,
    /// Height of each page of the phone layout.
    pub(crate) heights: Vec<f32>,
    /// Where each page begins in the phone layout.
    pub(crate) starts: Vec<f32>,
    /// The page on show when pages are viewed one at a time.
    pub(crate) current: u32,
}

pub(crate) const FULL: Rect = Rect { x0: f32::MIN, y0: f32::MIN, x1: f32::MAX, y1: f32::MAX };
const LIMIT: f64 = 1e6;
const MAX_NODES: usize = 200_000;

pub struct Command {
    pub name: &'static str,
    pub help: &'static str,
    /// JSON Schema of the properties object.
    pub props: &'static str,
}

const NODE_HELP: &str = "Add one element. kind: rect, ellipse, line, path, text, image, chart, table, custom, input. \
x,y is the top left in px; pages are stacked down with a 40px gap (see page). Colors are #rrggbb, #rrggbbaa or none. \
text: {{ lua }} shows live values, e.g. {{ sum(sales.amount) }}; fill is its color; height follows the text. \
chart: type bar|hbar|stacked|line|area|pie|scatter, data = table name, xcol, ycols, agg. table: data, cols, total; long tables continue on extra PDF pages. \
input: control select|toggle|slider|text with a name, read in Lua as input.<name>; column makes a select filter that data column. \
custom: code is Lua that draws with rect{}, ellipse{}, path{}, text{} inside w by h. \
Any element: show = Lua condition such as input.region == 'North'; link; rot (degrees); opacity; repeat = also draw on continuation pages. Returns the new id.";

pub const PROPS: &str = r##""x":{"type":"number"},"y":{"type":"number"},"w":{"type":"number"},"h":{"type":"number"},"rot":{"type":"number"},"fill":{"type":"string"},"stroke":{"type":"string"},"stroke_w":{"type":"number"},"opacity":{"type":"number"},"show":{"type":"string"},"link":{"type":"string"},"repeat":{"type":"boolean"},"radius":{"type":"number"},"points":{"type":"array","description":"[x,y] pairs as fractions of the box","items":{"type":"array","items":{"type":"number"}}},"closed":{"type":"boolean"},"text":{"type":"string"},"size":{"type":"number","description":"font size"},"font":{"enum":["sans","serif","mono"]},"bold":{"type":"boolean"},"italic":{"type":"boolean"},"align":{"enum":["left","center","right"]},"src":{"type":"string","description":"data:image URL"},"md":{"type":"boolean","description":"read **bold**, *italic*, `code`, # headings, - bullets"},"type":{"enum":["bar","hbar","line","area","pie","stacked","scatter"]},"by":{"type":"string","description":"split into one series per value of this column"},"sort":{"enum":["none","value","label"]},"limit":{"type":"integer"},"goal":{"type":"number","description":"reference line"},"unit":{"type":"string","description":"after numbers, e.g. \" €\""},"heads":{"type":"array","items":{"type":"string"},"description":"table headings"},"style":{"type":"string","description":"Lua per table cell; sees value, col, row; returns nil, text, or {text=,color=,fill=,bold=,bar=0..1}"},"data":{"type":"string"},"xcol":{"type":"string"},"ycols":{"type":"array","items":{"type":"string"}},"agg":{"enum":["sum","avg","count","min","max"]},"title":{"type":"string"},"cols":{"type":"array","items":{"type":"string"}},"total":{"type":"boolean"},"clip":{"type":"boolean","description":"show only the rows that fit; no extra PDF pages"},"code":{"type":"string"},"control":{"enum":["select","toggle","slider","text"]},"name":{"type":"string"},"label":{"type":"string"},"options":{"type":"array","items":{"type":"string"}},"column":{"type":"string"},"min":{"type":"number"},"max":{"type":"number"},"value":{}"##;

const IDS: &str = r#""ids":{"type":"array","items":{"type":"integer"},"description":"defaults to the selection"}"#;

pub const COMMANDS: &[Command] = &[
    Command { name: "add", help: NODE_HELP, props: r#""kind":{"enum":["rect","ellipse","line","path","text","image","chart","table","custom","input"]},$PROPS"# },
    Command { name: "set", help: "Change properties of elements. Takes ids plus any property that add takes.", props: "$IDS,$PROPS" },
    Command { name: "delete", help: "Delete elements.", props: "$IDS" },
    Command { name: "duplicate", help: "Copy elements, offset by dx, dy. Returns the new ids.", props: r#"$IDS,"dx":{"type":"number"},"dy":{"type":"number"}"# },
    Command { name: "order", help: "Restack elements.", props: r#"$IDS,"to":{"enum":["front","back","up","down"]}"# },
    Command { name: "align", help: "Align elements with each other, or one element with its page.", props: r#"$IDS,"to":{"enum":["left","center","right","top","middle","bottom"]}"# },
    Command { name: "get", help: "All properties of one element.", props: r#""id":{"type":"integer"}"# },
    Command { name: "list", help: "Pages, data tables, inputs and every element, back to front.", props: "" },
    Command { name: "select", help: "Select elements on the canvas.", props: "$IDS" },
    Command { name: "page", help: "Set the size of all pages, their color, how many there are, and the document title. A4 is 794 x 1123.", props: r#""w":{"type":"number"},"h":{"type":"number"},"color":{"type":"string"},"count":{"type":"integer"},"title":{"type":"string"},"single":{"type":"boolean","description":"when viewing, show one page at a time, like a website"}"# },
    Command { name: "data", help: "Add or replace a data table from csv text, from rows (objects, or arrays plus cols), or computed: lua code that returns a list of row objects made from other tables, e.g. return pivot(sales, 'region', 'month', 'amount'). It recomputes when data, filters or inputs change. url makes the page reload CSV or JSON from that address, every so many seconds. remove=true deletes it.", props: r#""name":{"type":"string"},"lua":{"type":"string"},"url":{"type":"string"},"every":{"type":"integer"},"csv":{"type":"string"},"cols":{"type":"array","items":{"type":"string"}},"rows":{"type":"array"},"remove":{"type":"boolean"}"# },
    Command { name: "filter", help: "Show only rows where a column has this value, in every table that has the column. Leave out value to clear it.", props: r#""column":{"type":"string"},"value":{}"# },
    Command { name: "input", help: "Set the current value of an input.", props: r#""name":{"type":"string"},"value":{}"# },
    Command { name: "undo", help: "Undo the last step.", props: "" },
    Command { name: "redo", help: "Redo.", props: "" },
];

/// The commands as tool definitions for Claude and other MCP clients.
pub fn tools() -> Vec<Json> {
    COMMANDS
        .iter()
        .map(|c| {
            let props = c.props.replace("$PROPS", PROPS).replace("$IDS", IDS);
            let schema = format!(r#"{{"type":"object","properties":{{{props}}}}}"#);
            Json::obj()
                .with("name", c.name)
                .with("description", c.help)
                .with("input_schema", Json::parse(&schema).expect("command schemas are valid JSON"))
        })
        .collect()
}

fn num(v: &Json, k: &str) -> Result<f32, String> {
    match v.num() {
        Some(n) if n.abs() <= LIMIT => Ok(n as f32),
        _ => Err(format!("{k} must be a number")),
    }
}
fn string<'a>(v: &'a Json, k: &str) -> Result<&'a str, String> {
    v.str().ok_or_else(|| format!("{k} must be text"))
}
fn flag(v: &Json, k: &str) -> Result<bool, String> {
    v.bool().ok_or_else(|| format!("{k} must be true or false"))
}
fn pick(v: &Json, k: &str, of: &[&str]) -> Result<u8, String> {
    let s = string(v, k)?;
    of.iter().position(|o| *o == s).map(|i| i as u8).ok_or_else(|| format!("{k} must be one of {}", of.join(", ")))
}
fn strings(v: &Json, k: &str) -> Result<Rc<[String]>, String> {
    if *v == Json::obj() {
        return Ok(Rc::new([]));
    }
    v.arr().ok_or_else(|| format!("{k} must be a list"))?.iter().map(|s| Ok(Cell::from_json(s).to_string())).collect()
}
/// "#2" leads to page 2. Returns it counted from 0.
pub fn page_link(s: &str) -> Option<u32> {
    s.strip_prefix('#')?.parse::<u32>().ok()?.checked_sub(1)
}
/// Links are opened by browsers and PDF readers, so only allow harmless kinds.
pub fn safe_link(s: &str) -> bool {
    let l = s.trim().to_ascii_lowercase();
    s.is_empty() || page_link(s).is_some() || ["https://", "http://", "mailto:", "tel:"].iter().any(|p| l.starts_with(p))
}

impl Default for Editor {
    fn default() -> Self {
        Editor::new(Box::new(NoScript))
    }
}

impl Editor {
    pub fn new(script: Box<dyn Script>) -> Editor {
        Editor {
            doc: Doc::default(),
            sel: vec![],
            view: View { x: 0.0, y: 0.0, zoom: 1.0, w: 800.0, h: 600.0 },
            script,
            undo: vec![],
            redo: vec![],
            open: None,
            dirty: FULL,
            overlay_dirty: true,
            rev: 0,
            tool: Tool::Select,
            drag: Drag::None,
            guides: vec![],
            editing: 0,
            viewing: false,
            ask_edit: false,
            scale: 1.0,
            wide: None,
            heights: vec![],
            starts: vec![],
            current: 0,
        }
    }

    pub fn selection(&self) -> &[Id] {
        &self.sel
    }
    pub fn select(&mut self, ids: Vec<Id>) {
        if ids != self.sel {
            self.sel = ids;
            self.overlay_dirty = true;
        }
    }
    pub(crate) fn mark(&mut self, r: Rect) {
        self.dirty = self.dirty.union(&r);
        self.overlay_dirty = true;
    }

    // ---- changes and undo

    fn raw(&mut self, op: Op) -> Op {
        match op {
            Op::Put(at, n) => {
                let id = n.id;
                self.mark(n.bounds());
                self.doc.insert(at, n);
                Op::Del(id)
            }
            Op::Del(id) => {
                let at = self.doc.pos(id).expect("undo steps only name live nodes");
                self.mark(self.doc.bounds[at]);
                Op::Put(at, self.doc.remove(at))
            }
            Op::Swap(n) => {
                let at = self.doc.pos(n.id).expect("undo steps only name live nodes");
                self.mark(self.doc.bounds[at]);
                self.mark(n.bounds());
                Op::Swap(self.doc.replace(at, n))
            }
            Op::Order(id, to) => {
                let at = self.doc.pos(id).expect("undo steps only name live nodes");
                self.mark(self.doc.bounds[at]);
                self.doc.shift(at, to);
                Op::Order(id, at)
            }
            Op::Page(p) => {
                self.mark(FULL);
                Op::Page(std::mem::replace(&mut self.doc.page, p))
            }
            Op::Tables(t) => {
                self.doc.data.rev += 1;
                Op::Tables(std::mem::replace(&mut self.doc.data.tables, t))
            }
        }
    }

    pub(crate) fn apply(&mut self, op: Op) {
        let known = match &op {
            Op::Swap(n) => Some((n.id, true)),
            Op::Put(_, n) => Some((n.id, false)),
            _ => None,
        };
        let back = self.raw(op);
        self.rev += 1;
        let step = self.open.get_or_insert_with(Step::default);
        // A drag swaps the same node many times; only its first state matters.
        if let Some((id, swap)) = known {
            if !step.seen.insert(id) && swap {
                return;
            }
        }
        step.ops.push(back);
    }

    /// Replace a node, refreshing whatever is derived from it.
    pub(crate) fn update(&mut self, mut n: Node) {
        let Some(old) = self.doc.node(n.id) else { return };
        if !old.same_art(&n) {
            build(&mut n, &self.doc.data, &mut *self.script);
        }
        if self.doc.node(n.id) != Some(&n) {
            self.apply(Op::Swap(n));
        }
    }

    /// End the current undo step.
    pub fn commit(&mut self) {
        if let Some(s) = self.open.take().filter(|s| !s.ops.is_empty()) {
            self.redo.clear();
            self.undo.push(s);
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        }
    }
    pub fn rollback(&mut self) {
        if let Some(s) = self.open.take() {
            self.play(s);
        }
    }
    fn play(&mut self, s: Step) -> Step {
        let rev = self.doc.data.rev;
        let ops = s.ops.into_iter().rev().map(|op| self.raw(op)).collect();
        self.rev += 1;
        if rev != self.doc.data.rev {
            self.refresh();
        }
        let doc = &self.doc;
        self.sel.retain(|id| doc.pos(*id).is_some());
        Step { ops, seen: HashSet::new() }
    }
    pub fn undo(&mut self) -> bool {
        self.commit();
        let Some(s) = self.undo.pop() else { return false };
        let back = self.play(s);
        self.redo.push(back);
        true
    }
    pub fn redo(&mut self) -> bool {
        self.commit();
        let Some(s) = self.redo.pop() else { return false };
        let back = self.play(s);
        self.undo.push(back);
        true
    }
    pub fn can_undo(&self) -> (bool, bool) {
        (!self.undo.is_empty() || self.open.is_some(), !self.redo.is_empty())
    }

    /// Redraw everything that reads data, after data, a filter or an input changed.
    pub(crate) fn refresh(&mut self) {
        self.doc.data.rev += 1;
        self.compute();
        for i in 0..self.doc.nodes.len() {
            if !self.doc.nodes[i].is_live() {
                continue;
            }
            let mut n = self.doc.nodes[i].clone();
            build(&mut n, &self.doc.data, &mut *self.script);
            if n != self.doc.nodes[i] {
                self.mark(self.doc.bounds[i]);
                self.mark(n.bounds());
                self.doc.replace(i, n);
            }
        }
    }

    /// Recompute scripted tables, in order, so later ones can build on earlier ones.
    fn compute(&mut self) {
        for i in 0..self.doc.data.tables.len() {
            let t = self.doc.data.tables[i].clone();
            if t.code.is_empty() {
                continue;
            }
            let new = match self.script.table(&t.name, &t.code, &self.doc.data) {
                Ok(n) => {
                    // Nothing found: keep the columns, so charts stay valid.
                    let cols = if n.rows.is_empty() && n.cols.is_empty() { t.cols.clone() } else { n.cols.clone() };
                    Table { code: t.code.clone(), cols, ..n }
                }
                Err(e) => Table { error: e.into(), ..Table::computed(&t.name, &t.code) },
            };
            if new != *t {
                let mut all = self.doc.data.tables.to_vec();
                all[i] = Rc::new(new);
                self.doc.data.tables = all.into();
                self.doc.data.rev += 1;
            }
        }
    }

    // ---- commands

    /// Run a command as one undo step. A failed command changes nothing.
    pub fn exec(&mut self, name: &str, a: &Json) -> Result<Json, String> {
        self.commit();
        let r = self.run(name, a);
        if r.is_ok() {
            self.commit()
        } else {
            self.rollback()
        }
        r
    }

    fn targets(&self, a: &Json) -> Result<Vec<Id>, String> {
        let one = |j: &Json| -> Result<Id, String> {
            let id = j.num().ok_or("ids must be numbers")? as Id;
            self.doc.pos(id).map(|_| id).ok_or_else(|| format!("no element {id}"))
        };
        match (a.get("ids"), a.get("id")) {
            (Some(Json::Arr(l)), _) => l.iter().map(one).collect(),
            (Some(Json::Obj(o)), _) if o.is_empty() => Ok(vec![]),
            (Some(j), _) | (None, Some(j)) => Ok(vec![one(j)?]),
            _ => Ok(self.sel.clone()),
        }
    }

    /// Like `exec`, but joins the undo step that is already open.
    pub fn run(&mut self, name: &str, a: &Json) -> Result<Json, String> {
        match name {
            "add" => Ok(self.add(a)?.into()),
            "set" => {
                let ids = self.targets(a)?;
                // Check every change before making any.
                let mut out = vec![];
                for id in &ids {
                    let mut n = self.doc.node(*id).unwrap().clone();
                    self.patch(&mut n, a)?;
                    out.push(n);
                }
                for n in out {
                    self.update(n);
                }
                if let Some(v) = a.get("value") {
                    for id in ids {
                        self.default_input(id, Some(v));
                    }
                }
                Ok(Json::Null)
            }
            "delete" => {
                let mut at: Vec<usize> = self.targets(a)?.iter().filter_map(|id| self.doc.pos(*id)).collect();
                at.sort_unstable_by(|a, b| b.cmp(a));
                at.dedup();
                for i in at {
                    self.apply(Op::Del(self.doc.nodes[i].id));
                }
                let doc = &self.doc;
                self.sel.retain(|id| doc.pos(*id).is_some());
                Ok(Json::Null)
            }
            "duplicate" => {
                let d = |k| a.get(k).map_or(Ok(16.0), |v| num(v, k));
                let (dx, dy) = (d("dx")?, d("dy")?);
                let mut at: Vec<usize> = self.targets(a)?.iter().filter_map(|id| self.doc.pos(*id)).collect();
                at.sort_unstable();
                let mut ids = vec![];
                for i in at {
                    let mut n = self.doc.nodes[i].clone();
                    n.id = self.doc.next;
                    n.x += dx;
                    n.y += dy;
                    ids.push(n.id);
                    self.apply(Op::Put(self.doc.nodes.len(), n));
                }
                self.select(ids.clone());
                Ok(ids.into_iter().map(Json::from).collect::<Vec<_>>().into())
            }
            "order" => {
                let to = pick(a.get("to").unwrap_or(&Json::Null), "to", &["front", "back", "up", "down"])?;
                let mut ids = self.targets(a)?;
                ids.sort_by_key(|id| self.doc.pos(*id));
                // Move the far ones first, so a group keeps its own order.
                if to == 1 || to == 2 {
                    ids.reverse();
                }
                let top = self.doc.nodes.len().saturating_sub(1);
                for (k, id) in ids.into_iter().enumerate() {
                    let at = self.doc.pos(id).unwrap();
                    let dest = match to {
                        0 => top,
                        1 => 0,
                        2 => (at + 1).min(top - k),
                        _ => at.saturating_sub(1).max(k),
                    };
                    if dest != at {
                        self.apply(Op::Order(id, dest));
                    }
                }
                Ok(Json::Null)
            }
            "align" => {
                let to = pick(a.get("to").unwrap_or(&Json::Null), "to", &["left", "center", "right", "top", "middle", "bottom"])?;
                let ids = self.targets(a)?;
                let frames: Vec<Rect> = ids.iter().map(|id| self.doc.node(*id).unwrap().frame()).collect();
                let all = match &frames[..] {
                    [one] => self.doc.page.rect(self.doc.page.at(one.center()[1])),
                    f => f.iter().fold(Rect::EMPTY, |r, f| r.union(f)),
                };
                for (id, f) in ids.iter().zip(&frames) {
                    let mut n = self.doc.node(*id).unwrap().clone();
                    match to {
                        0 => n.x += all.x0 - f.x0,
                        1 => n.x += all.center()[0] - f.center()[0],
                        2 => n.x += all.x1 - f.x1,
                        3 => n.y += all.y0 - f.y0,
                        4 => n.y += all.center()[1] - f.center()[1],
                        _ => n.y += all.y1 - f.y1,
                    }
                    self.update(n);
                }
                Ok(Json::Null)
            }
            "get" => {
                let id = self.targets(a)?;
                let n = id.first().and_then(|i| self.doc.node(*i)).ok_or("nothing selected")?;
                Ok(self.describe(n))
            }
            "list" => Ok(self.list()),
            "select" => {
                let ids = self.targets(a)?;
                self.select(ids);
                Ok(Json::Null)
            }
            "page" => {
                let mut p = self.doc.page;
                if let Some(v) = a.get("w") {
                    p.w = num(v, "w")?.clamp(16.0, 14_000.0);
                }
                if let Some(v) = a.get("h") {
                    p.h = num(v, "h")?.clamp(16.0, 14_000.0);
                }
                if let Some(v) = a.get("color") {
                    p.color = Color::parse(string(v, "color")?)?;
                }
                if let Some(v) = a.get("count") {
                    p.count = num(v, "count")?.clamp(1.0, 500.0) as u32;
                }
                if let Some(v) = a.get("single") {
                    p.single = flag(v, "single")?;
                }
                if let Some(v) = a.get("title") {
                    self.doc.title = string(v, "title")?.chars().take(200).collect();
                    self.rev += 1;
                }
                if p != self.doc.page {
                    self.apply(Op::Page(p));
                }
                Ok(Json::Null)
            }
            "data" => {
                let name = string(a.get("name").ok_or("data needs a name")?, "name")?;
                let mut t: Vec<Rc<Table>> = self.doc.data.tables.to_vec();
                let at = t.iter().position(|t| &*t.name == name);
                let mut reply = Json::Null;
                if a.get("remove").and_then(Json::bool) == Some(true) {
                    t.remove(at.ok_or_else(|| format!("no table \"{name}\""))?);
                } else {
                    let mut new = match (a.get("lua"), a.get("csv"), a.get("rows")) {
                        (Some(l), _, _) => Table::computed(name, string(l, "lua")?),
                        (_, Some(c), _) => Table::from_csv(name, string(c, "csv")?)?,
                        (_, _, Some(r)) => Table::from_json(name, a.get("cols"), r)?,
                        _ if a.get("url").is_some() => at.map(|i| (*t[i]).clone()).unwrap_or_else(|| Table::computed(name, "")),
                        _ => return Err("data needs csv, rows, lua or url".into()),
                    };
                    // New rows for a table keep where it loads them from.
                    if let (Some(i), None, true) = (at, a.get("url"), new.code.is_empty()) {
                        (new.url, new.every) = (t[i].url.clone(), t[i].every);
                    }
                    if let Some(u) = a.get("url") {
                        let u = string(u, "url")?;
                        if !u.is_empty() && !u.starts_with("https://") && u.contains(':') {
                            return Err("url must start with https://, or be a path next to the page".into());
                        }
                        new.url = u.into();
                        new.every = a.get("every").map_or(Ok(0.0), |v| num(v, "every"))?.max(0.0) as u32;
                    }
                    reply = Json::obj().with("columns", new.cols.join(", ")).with("rows", new.rows.len());
                    match at {
                        Some(i) => t[i] = Rc::new(new),
                        None => t.push(Rc::new(new)),
                    }
                }
                self.apply(Op::Tables(t.into()));
                self.refresh();
                if let Some(t) = self.doc.data.table(name).filter(|t| !t.code.is_empty()) {
                    if !t.error.is_empty() {
                        return Err(format!("{name}: {}", t.error));
                    }
                    reply = Json::obj().with("columns", t.cols.join(", ")).with("rows", t.rows.len());
                }
                Ok(reply)
            }
            "filter" => {
                let col = string(a.get("column").ok_or("filter needs a column")?, "column")?;
                self.set_filter(col, a.get("value").map(Cell::from_json));
                self.refresh();
                Ok(Json::Null)
            }
            "input" => {
                let name = string(a.get("name").ok_or("input needs a name")?, "name")?.to_string();
                let v = Cell::from_json(a.get("value").unwrap_or(&Json::Null));
                let column = self.doc.nodes.iter().find_map(|n| match &n.kind {
                    Kind::Input(i) if *i.name == *name => Some(i.column.clone()),
                    _ => None,
                });
                let column = column.ok_or_else(|| format!("no input named \"{name}\""))?;
                self.set_input(&name, v.clone());
                if !column.is_empty() {
                    self.set_filter(&column, Some(v));
                }
                self.refresh();
                Ok(Json::Null)
            }
            "undo" => Ok(self.undo().into()),
            "redo" => Ok(self.redo().into()),
            _ => Err(format!(
                "unknown command \"{name}\". Commands: {}",
                COMMANDS.iter().map(|c| c.name).collect::<Vec<_>>().join(", ")
            )),
        }
    }

    pub(crate) fn set_filter(&mut self, col: &str, v: Option<Cell>) {
        let v = v.filter(|v| *v != Cell::Str("".into()));
        let d = &mut self.doc.data;
        d.filters.retain(|(c, _)| c != col);
        d.filters.extend(v.clone().map(|v| (col.to_string(), v)));
        // Keep controls that filter this column in step.
        let names: Vec<Rc<str>> = self
            .doc
            .nodes
            .iter()
            .filter_map(|n| match &n.kind {
                Kind::Input(i) if i.column == col => Some(i.name.clone()),
                _ => None,
            })
            .collect();
        for n in names {
            self.set_input(&n, v.clone().unwrap_or(Cell::Str("".into())));
        }
        self.rev += 1;
    }
    fn set_input(&mut self, name: &str, v: Cell) {
        let inputs = &mut self.doc.data.inputs;
        match inputs.iter_mut().find(|(n, _)| &**n == name) {
            Some(slot) => slot.1 = v,
            None => inputs.push((name.into(), v)),
        }
        self.rev += 1;
    }
    /// Give a new input its first value.
    fn default_input(&mut self, id: Id, v: Option<&Json>) {
        let Some(Kind::Input(i)) = self.doc.node(id).map(|n| n.kind.clone()) else { return };
        let v = match v {
            Some(v) => Cell::from_json(v),
            None if self.doc.data.input(&i.name).is_some() => return,
            None => match CONTROLS[i.ty as usize] {
                "toggle" => Cell::Bool(false),
                "slider" => Cell::Num(i.min as f64),
                "select" if i.column.is_empty() => choices(&i, &self.doc.data).into_iter().next().unwrap_or(Cell::Str("".into())),
                _ => Cell::Str("".into()),
            },
        };
        self.set_input(&i.name, v.clone());
        if !i.column.is_empty() {
            self.set_filter(&i.column, Some(v));
        }
        self.refresh();
    }

    fn add(&mut self, a: &Json) -> Result<Id, String> {
        if self.doc.nodes.len() >= MAX_NODES {
            return Err("the document is full".into());
        }
        let kind = string(a.get("kind").ok_or("add needs a kind")?, "kind")?;
        let blue = Color(0x257d_e0ff);
        let none = Color(0);
        let ink = Color(0x1919_19ff);
        let (kind, w, h, fill, stroke, sw) = match kind {
            "rect" => (Kind::Rect { radius: 0.0 }, 160.0, 100.0, blue, none, 1.0),
            "ellipse" => (Kind::Ellipse, 120.0, 120.0, blue, none, 1.0),
            "line" => (Kind::Path { pts: [[0.0, 0.0], [1.0, 1.0]].into(), closed: false }, 200.0, 0.0, none, ink, 2.0),
            "path" => (Kind::Path { pts: [[0.0, 0.0], [1.0, 1.0]].into(), closed: false }, 100.0, 100.0, none, ink, 3.0),
            "text" => (Kind::Text(Text { text: "Text".into(), size: 24.0, face: Face::default(), align: 0, md: false }), 240.0, 31.0, ink, none, 0.0),
            "image" => (Kind::Image { asset: u32::MAX }, 200.0, 200.0, none, none, 0.0),
            "chart" => {
                // Something sensible from the first table, so a dropped chart isn't blank.
                let t = self.doc.data.tables.first();
                let numeric = |t: &Table, i: usize| t.rows.first().is_some_and(|r| r[i].num().is_some());
                let (x, y) = t.map_or((String::new(), vec![]), |t| {
                    let x = (0..t.cols.len()).find(|i| !numeric(t, *i)).unwrap_or(0);
                    let y = (0..t.cols.len()).find(|i| *i != x && numeric(t, *i));
                    (t.cols[x].clone(), y.map(|i| t.cols[i].clone()).into_iter().collect())
                });
                let c = Chart { ty: 0, data: t.map_or("".into(), |t| t.name.clone()), x, y: y.into(), agg: 0, by: String::new(), sort: 0, limit: 0, goal: None, unit: String::new(), title: String::new(), size: 12.0 };
                (Kind::Chart(c), 360.0, 240.0, none, none, 0.0)
            }
            "table" => {
                let data = self.doc.data.tables.first().map_or("".into(), |t| t.name.clone());
                (Kind::Table(TableView { data, cols: Rc::new([]), heads: Rc::new([]), size: 12.0, total: false, clip: false, style: "".into() }), 480.0, 300.0, none, none, 0.0)
            }
            "custom" => (Kind::Custom { code: "rect{ x=0, y=0, w=w, h=h, r=8, fill='#e8f0fb' }\ntext{ x=w/2, y=h/2+6, text='Custom', size=16, align='center' }".into() }, 240.0, 140.0, none, none, 0.0),
            "input" => {
                let i = Input { ty: 0, name: format!("input{}", self.doc.next).into(), label: String::new(), options: Rc::new([]), column: String::new(), min: 0.0, max: 100.0, size: 13.0 };
                (Kind::Input(i), 180.0, 52.0, none, none, 0.0)
            }
            k => return Err(format!("unknown kind \"{k}\"")),
        };
        let mut n = Node {
            id: self.doc.next, x: 0.0, y: 0.0, w, h, rot: 0.0, fill, stroke, stroke_w: sw, opacity: 1.0,
            link: "".into(), show: "".into(), repeat: false, kind, art: Rc::new([]), shown: true,
        };
        self.patch(&mut n, a)?;
        if matches!(n.kind, Kind::Image { asset: u32::MAX }) {
            return Err("an image needs src".into());
        }
        build(&mut n, &self.doc.data, &mut *self.script);
        let id = n.id;
        let is_input = matches!(n.kind, Kind::Input(_));
        self.apply(Op::Put(self.doc.nodes.len(), n));
        if is_input {
            self.default_input(id, a.get("value"));
        }
        Ok(id)
    }

    fn patch(&mut self, n: &mut Node, a: &Json) -> Result<(), String> {
        let Json::Obj(o) = a else { return Err("properties must be an object".into()) };
        for (k, v) in o {
            let k = k.as_str();
            match k {
                "id" | "ids" | "kind" | "value" => {}
                "x" => n.x = num(v, k)?,
                "y" => n.y = num(v, k)?,
                "w" => n.w = num(v, k)?.max(0.0),
                "h" => n.h = num(v, k)?.max(0.0),
                "rot" => n.rot = num(v, k)?.rem_euclid(360.0),
                "fill" => n.fill = Color::parse(string(v, k)?)?,
                "stroke" => n.stroke = Color::parse(string(v, k)?)?,
                "stroke_w" => n.stroke_w = num(v, k)?.clamp(0.0, 1000.0),
                "opacity" => n.opacity = num(v, k)?.clamp(0.0, 1.0),
                "show" => n.show = string(v, k)?.into(),
                "repeat" => n.repeat = flag(v, k)?,
                "link" => {
                    let s = string(v, k)?;
                    if !safe_link(s) {
                        return Err("link must start with https://, http://, mailto: or tel:, or be a page such as #2".into());
                    }
                    n.link = s.into();
                }
                _ => match (&mut n.kind, k) {
                    (Kind::Rect { radius }, "radius") => *radius = num(v, k)?.max(0.0),
                    (Kind::Path { pts, .. }, "points") => {
                        let p: Vec<[f32; 2]> = v
                            .arr()
                            .ok_or("points must be a list")?
                            .iter()
                            .map(|p| match p.arr() {
                                Some([x, y]) => Ok([num(x, k)?, num(y, k)?]),
                                _ => Err("each point must be [x, y]".to_string()),
                            })
                            .collect::<Result<_, _>>()?;
                        if p.len() < 2 {
                            return Err("a path needs at least two points".into());
                        }
                        *pts = p.into();
                    }
                    (Kind::Path { closed, .. }, "closed") => *closed = flag(v, k)?,
                    (Kind::Text(t), "text") => t.text = string(v, k)?.replace('\r', "").replace('\t', "    ").into(),
                    (Kind::Text(t), "font") => t.face.font = pick(v, k, &FONTS)?,
                    (Kind::Text(t), "bold") => t.face.bold = flag(v, k)?,
                    (Kind::Text(t), "italic") => t.face.italic = flag(v, k)?,
                    (Kind::Text(t), "md") => t.md = flag(v, k)?,
                    (Kind::Text(t), "align") => t.align = pick(v, k, &["left", "center", "right"])?,
                    (
                        Kind::Text(Text { size, .. }) | Kind::Chart(Chart { size, .. }) | Kind::Table(TableView { size, .. }) | Kind::Input(Input { size, .. }),
                        "size",
                    ) => *size = num(v, k)?.clamp(1.0, 2000.0),
                    (Kind::Image { asset }, "src") => {
                        let s = string(v, k)?;
                        if !["data:image/png;base64,", "data:image/jpeg;base64,"].iter().any(|p| s.starts_with(p)) {
                            return Err("src must be a PNG or JPEG data URL".into());
                        }
                        *asset = self.doc.asset(s);
                    }
                    (Kind::Chart(c), "type") => c.ty = pick(v, k, &CHARTS)?,
                    (Kind::Chart(c), "xcol") => c.x = string(v, k)?.into(),
                    (Kind::Chart(c), "ycols") => c.y = strings(v, k)?,
                    (Kind::Chart(c), "agg") => c.agg = pick(v, k, &AGGS)?,
                    (Kind::Chart(c), "title") => c.title = string(v, k)?.into(),
                    (Kind::Chart(Chart { data, .. }) | Kind::Table(TableView { data, .. }), "data") => *data = string(v, k)?.into(),
                    (Kind::Table(t), "cols") => t.cols = strings(v, k)?,
                    (Kind::Table(t), "heads") => t.heads = strings(v, k)?,
                    (Kind::Table(t), "total") => t.total = flag(v, k)?,
                    (Kind::Table(t), "clip") => t.clip = flag(v, k)?,
                    (Kind::Table(t), "style") => t.style = string(v, k)?.into(),
                    (Kind::Chart(c), "by") => c.by = string(v, k)?.into(),
                    (Kind::Chart(c), "sort") => c.sort = pick(v, k, &SORTS)?,
                    (Kind::Chart(c), "limit") => c.limit = num(v, k)?.max(0.0) as u32,
                    (Kind::Chart(c), "goal") => c.goal = if matches!(v, Json::Null) || v.str() == Some("") { None } else { Some(num(v, k)?) },
                    (Kind::Chart(c), "unit") => c.unit = string(v, k)?.into(),
                    (Kind::Custom { code }, "code") => *code = string(v, k)?.into(),
                    (Kind::Input(i), "control") => i.ty = pick(v, k, &CONTROLS)?,
                    (Kind::Input(i), "name") => {
                        let s = string(v, k)?;
                        let ok = !s.is_empty() && !s.as_bytes()[0].is_ascii_digit() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
                        if !ok {
                            return Err("an input name can use letters, digits and _".into());
                        }
                        i.name = s.into();
                    }
                    (Kind::Input(i), "label") => i.label = string(v, k)?.into(),
                    (Kind::Input(i), "options") => i.options = strings(v, k)?,
                    (Kind::Input(i), "column") => i.column = string(v, k)?.into(),
                    (Kind::Input(i), "min") => i.min = num(v, k)?,
                    (Kind::Input(i), "max") => i.max = num(v, k)?,
                    (kind, _) => return Err(format!("{} has no property \"{k}\"", kind.name())),
                },
            }
        }
        Ok(())
    }

    /// Replace a table's rows with freshly loaded ones, without an undo step.
    pub fn reload(&mut self, name: &str, new: Table) -> Result<(), String> {
        let at = self.doc.data.tables.iter().position(|t| &*t.name == name).ok_or_else(|| format!("no table \"{name}\""))?;
        let old = &self.doc.data.tables[at];
        let new = Table { url: old.url.clone(), every: old.every, ..new };
        if new != **old {
            let mut all = self.doc.data.tables.to_vec();
            all[at] = Rc::new(new);
            self.doc.data.tables = all.into();
            self.refresh();
        }
        Ok(())
    }

    fn describe(&self, n: &Node) -> Json {
        let j = n.to_json(&self.doc.assets);
        match &n.kind {
            Kind::Input(i) => j.with("value", self.doc.data.input(&i.name).map_or(Json::Null, Cell::to_json)),
            _ => j,
        }
    }

    fn list(&self) -> Json {
        let p = &self.doc.page;
        let page = Json::obj().with("title", &*self.doc.title).with("w", p.w).with("h", p.h).with("color", p.color.css()).with("count", p.count).with("single", p.single);
        let tables: Vec<Json> = self
            .doc
            .data
            .tables
            .iter()
            .map(|t| {
                let first = t.rows.first().map_or(Json::Null, |r| Json::Arr(r.iter().map(Cell::to_json).collect()));
                Json::obj().with("name", &*t.name).with("cols", t.cols.join(", ")).with("rows", t.rows.len()).with("first_row", first)
            })
            .collect();
        let nodes: Vec<Json> = self
            .doc
            .nodes
            .iter()
            .map(|n| {
                let mut j = self.describe(n);
                if let Json::Obj(o) = &mut j {
                    // Image bytes are of no use in a listing.
                    o.retain(|(k, _)| k != "src");
                }
                j
            })
            .collect();
        Json::obj().with("page", page).with("tables", tables).with("filters", self.filters()).with("nodes", nodes)
    }
    fn filters(&self) -> Json {
        Json::Obj(self.doc.data.filters.iter().map(|(c, v)| (c.clone(), v.to_json())).collect())
    }

    // ---- files

    /// Everything needed to rebuild the document.
    pub fn save(&self) -> Json {
        let p = &self.doc.page;
        Json::obj()
            .with("lilavati", 1u32)
            .with("title", &*self.doc.title)
            .with("page", Json::obj().with("w", p.w).with("h", p.h).with("color", p.color.css()).with("count", p.count).with("single", p.single))
            .with("data", self.doc.data.tables.iter().map(|t| t.to_json()).collect::<Vec<_>>())
            .with("filters", self.filters())
            .with("nodes", self.doc.nodes.iter().map(|n| self.describe(n)).collect::<Vec<_>>())
    }

    /// Replace the document. On error the current one is kept.
    pub fn load(&mut self, j: &Json) -> Result<(), String> {
        if !matches!(j, Json::Obj(_)) || j.get("nodes").or(j.get("page")).or(j.get("data")).is_none() {
            return Err("this isn't a Lilavati document".into());
        }
        let old = std::mem::take(&mut self.doc);
        let rev = old.data.rev;
        self.doc.data.rev = rev + 1;
        let r = self.fill(j);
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

    fn fill(&mut self, j: &Json) -> Result<(), String> {
        if let Some(t) = j.get("title").and_then(Json::str) {
            self.doc.title = t.into();
        }
        if let Some(p) = j.get("page") {
            self.run("page", p)?;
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
