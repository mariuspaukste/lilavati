//! The editor: its state, undo, and keeping derived parts up to date.
use crate::art::{build, choices, Env, NoScript, Script};
use crate::data::{Cell, Setting, Table};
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
    Settings(Rc<[Setting]>),
    Payload(Rc<Json>),
    Lang(Rc<str>),
    Languages(crate::lang::Langs),
    Components(Rc<[Rc<Component>]>),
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
    /// The document came from a program with loops or functions of its own.
    pub by_hand: bool,
    /// What a file holds that couldn't be read, from opening it.
    pub gaps: Vec<String>,
    pub notes: Vec<String>,
    /// Take from an element what can be read, instead of refusing it.
    pub(crate) lenient: bool,
    pub doc: Doc,
    /// The same document laid out for paper, where some things are only for one of the two.
    /// The letters that everything was drawn with, see `fonts::rev`.
    pub(crate) letters: u32,
    pub sheet: Option<Box<Doc>>,
    pub(crate) sel: Vec<Id>,
    pub(crate) view: View,
    pub(crate) script: Box<dyn Script>,
    pub(crate) undo: Vec<Step>,
    pub(crate) redo: Vec<Step>,
    pub(crate) open: Option<Step>,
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
    /// Never rearrange for a narrow view.
    pub(crate) whole: bool,
    /// Height of each page of the phone layout.
    pub(crate) heights: Vec<f32>,
    /// Where each page begins in the phone layout.
    pub(crate) starts: Vec<f32>,
    /// The page on show when pages are viewed one at a time.
    pub(crate) current: u32,
    /// Elements running in the page above the canvas.
    pub(crate) live: Vec<Id>,
}

pub(crate) const FULL: Rect = Rect { x0: f32::MIN, y0: f32::MIN, x1: f32::MAX, y1: f32::MAX };

impl Default for Editor {
    fn default() -> Self {
        Editor::new(Box::new(NoScript))
    }
}

impl Editor {
    pub fn new(script: Box<dyn Script>) -> Editor {
        Editor {
            by_hand: false,
            notes: vec![],
            gaps: vec![],
            lenient: false,
            doc: Doc::default(),
            letters: 0, sheet: None,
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
            whole: false,
            heights: vec![],
            starts: vec![],
            current: 0,
            live: vec![],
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
    /// Tell scripts what day it is, as days since 1970.
    /// The language of whoever looks, such as "lt" or "en-GB".
    pub fn set_reader(&mut self, code: &str) {
        if *self.doc.data.reader != *code {
            self.doc.data.reader = code.into();
            self.refresh();
        }
    }
    pub fn set_today(&mut self, days: i64) {
        if self.doc.data.today != days {
            self.doc.data.today = days;
            self.refresh();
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
                self.mark(if n.every { FULL } else { n.bounds() });
                self.doc.insert(at, n);
                Op::Del(id)
            }
            Op::Del(id) => {
                let at = self.doc.pos(id).expect("undo steps only name live nodes");
                self.mark(if self.doc.nodes[at].every { FULL } else { self.doc.bounds[at] });
                Op::Put(at, self.doc.remove(at))
            }
            Op::Swap(n) => {
                let at = self.doc.pos(n.id).expect("undo steps only name live nodes");
                // Elements on every page change every page.
                let all = n.every || self.doc.nodes[at].every;
                self.mark(if all { FULL } else { self.doc.bounds[at] });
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
                crate::fonts::of_page(&p);
                self.mark(FULL);
                Op::Page(std::mem::replace(&mut self.doc.page, p))
            }
            Op::Tables(t) => {
                self.doc.data.rev += 1;
                Op::Tables(std::mem::replace(&mut self.doc.data.tables, t))
            }
            Op::Settings(s) => {
                self.doc.data.rev += 1;
                Op::Settings(std::mem::replace(&mut self.doc.data.settings, s))
            }
            Op::Payload(p) => {
                self.doc.data.rev += 1;
                Op::Payload(std::mem::replace(&mut self.doc.data.payload, p))
            }
            Op::Lang(l) => {
                self.doc.data.rev += 1;
                Op::Lang(std::mem::replace(&mut self.doc.data.lang, l))
            }
            Op::Languages(l) => {
                self.doc.data.rev += 1;
                Op::Languages(std::mem::replace(&mut self.doc.data.languages, l))
            }
            Op::Components(c) => {
                self.doc.data.rev += 1;
                Op::Components(std::mem::replace(&mut self.doc.components, c))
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

    /// Recompute what a node paints.
    pub(crate) fn draw(&mut self, n: &mut Node) {
        let Doc { data, assets, components, .. } = &mut self.doc;
        build(n, &mut Env { data, script: &mut *self.script, assets, components, depth: 0 });
    }

    /// Replace a node, refreshing whatever is derived from it.
    pub(crate) fn update(&mut self, mut n: Node) {
        let Some(old) = self.doc.node(n.id) else { return };
        // What is linked keeps following its link, also when it was moved.
        let held = old != &n && n.bind.iter().any(|(k, _)| matches!(&**k, "x" | "y" | "rot" | "opacity"));
        if held || !old.same_art(&n) {
            self.draw(&mut n);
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
    /// No way back from here.
    pub fn forget(&mut self) {
        self.commit();
        self.undo.clear();
        self.redo.clear();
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
            self.draw(&mut n);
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
                    let cols = if n.len == 0 && n.cols.is_empty() { t.cols.clone() } else { n.cols.clone() };
                    let columns = if n.columns.len() < cols.len() { cols.iter().map(|_| crate::column::Column::Text { words: vec![], codes: vec![] }).collect() } else { n.columns.clone() };
                    Table { code: t.code.clone(), cols, columns, ..n }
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
    pub(crate) fn set_input(&mut self, name: &str, v: Cell) {
        let inputs = &mut self.doc.data.inputs;
        match inputs.iter_mut().find(|(n, _)| &**n == name) {
            Some(slot) => slot.1 = v,
            None => inputs.push((name.into(), v)),
        }
        self.rev += 1;
    }
    /// Give a new input its first value.
    pub(crate) fn default_input(&mut self, id: Id, v: Option<&Json>) {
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

}

impl Editor {
    /// The row that a page with room for `h` ends before, if the table is longer.
    pub fn table_ends(&mut self, v: &TableView, w: f32, h: f32) -> (Option<usize>, usize, f32) {
        crate::grid::ends(v, w, h, &self.doc.data, &mut *self.script).unwrap_or((None, 0, h))
    }
    /// How tall a table is, and how tall with only its first rows.
    pub fn table_height(&mut self, v: &TableView, w: f32) -> f32 {
        crate::grid::table_height(v, w, &self.doc.data, &mut *self.script, 0)
    }
    /// Where a text may end on one page and go on, on the next: the places that
    /// keep the rules, and all of them.
    pub fn text_stops(&mut self, id: u32, orphans: usize, widows: usize) -> [Vec<f32>; 2] {
        let Some((t, w)) = self.doc.node(id).and_then(|n| match &n.kind { Kind::Text(t) => Some((t.clone(), n.w)), _ => None }) else { return Default::default() };
        let s = crate::art::expand(&t.text, &self.doc.data, &mut *self.script, false);
        crate::rich::stops(&s, &t, w, &self.doc.data.lang().code, orphans, widows)
    }
    pub fn table_begins(&mut self, v: &TableView, w: f32) -> f32 {
        let v = &TableView { lines: [v.lines[0], DIVIDE], ..v.clone() };
        crate::grid::begins(v, w, &self.doc.data, &mut *self.script, 3)
    }
}
