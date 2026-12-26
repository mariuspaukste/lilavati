//! Taking over another state of the same document as one step that can be
//! undone, such as what someone else, or Claude, made of it meanwhile.
use crate::editor::{Editor, Op};
use crate::model::*;
use std::rc::Rc;

impl Editor {
    /// Number new elements from the `n`th block on, so that people who add at
    /// the same time never pick the same number. 0 goes back to counting on.
    pub fn set_block(&mut self, n: u32) {
        self.doc.block = if n == 0 { 0 } else { 1 + (n - 1) % 65_000 * BLOCK };
        self.doc.renumber();
    }
    /// Become what `other` holds. Only what differs is touched, so the
    /// selection, the view and the undo steps stay.
    pub fn adopt(&mut self, mut other: Editor) {
        self.unflow();
        self.commit();
        // Pictures are numbered in each document. Use our numbers.
        let theirs = std::mem::take(&mut other.doc.assets);
        let known: Vec<u32> = theirs.iter().map(|a| {
            self.doc.assets.iter().position(|o| o == a).unwrap_or_else(|| {
                self.doc.assets.push(a.clone());
                self.doc.assets.len() - 1
            }) as u32
        }).collect();
        let renumber = |n: &mut Node| match &mut n.kind {
            Kind::Image { asset } | Kind::Video { poster: asset, .. } => *asset = known.get(*asset as usize).copied().unwrap_or(*asset),
            _ => {}
        };
        for i in 0..other.doc.nodes.len() {
            renumber(&mut other.doc.nodes[i]);
        }
        if let Some(s) = &mut other.sheet {
            s.nodes.iter_mut().for_each(renumber);
        }
        if other.doc.components.iter().any(|c| c.nodes.iter().any(|n| matches!(n.kind, Kind::Image { .. } | Kind::Video { .. }))) {
            other.doc.components = other.doc.components.iter().map(|c| {
                let mut c = (**c).clone();
                c.nodes.iter_mut().for_each(renumber);
                Rc::new(c)
            }).collect();
        }
        other.doc.assets = self.doc.assets.clone();
        self.sheet = other.sheet.take();

        let (a, b) = (self.outline(), other.outline());
        let differs = |k: &str| a.get(k) != b.get(k);
        let d = &other.doc.data;
        if differs("title") {
            self.doc.title = other.doc.title.clone();
            self.rev += 1;
        }
        if differs("page") {
            self.apply(Op::Page(other.doc.page));
        }
        if differs("languages") {
            self.apply(Op::Languages(d.languages.clone()));
        }
        if differs("lang") {
            self.apply(Op::Lang(d.lang.clone()));
        }
        if differs("settings") {
            self.apply(Op::Settings(d.settings.clone()));
        }
        if differs("payload") {
            self.apply(Op::Payload(d.payload.clone()));
        }
        if differs("components") {
            self.apply(Op::Components(other.doc.components.clone()));
        }
        // Computed rows follow from the rest.
        let same = |x: &crate::data::Table, y: &crate::data::Table| x.name == y.name && x.code == y.code && x.url == y.url && x.every == y.every && (!x.code.is_empty() || x.cols == y.cols && x.columns == y.columns);
        if self.doc.data.tables.len() != d.tables.len() || self.doc.data.tables.iter().zip(d.tables.iter()).any(|(x, y)| !same(x, y)) {
            self.apply(Op::Tables(d.tables.clone()));
        }
        self.doc.extra = other.doc.extra.clone();
        self.doc.groups = other.doc.groups.clone();
        self.doc.heads = other.doc.heads.clone();
        self.doc.scripted = other.doc.scripted;

        let gone: Vec<Id> = self.doc.nodes.iter().map(|n| n.id).filter(|id| other.doc.pos(*id).is_none()).collect();
        for id in gone {
            self.apply(Op::Del(id));
        }
        // With other letters nothing looks as it did, even where the script says the same.
        let fresh = std::mem::replace(&mut self.letters, crate::fonts::rev()) != crate::fonts::rev();
        for (i, n) in other.doc.nodes.iter().enumerate() {
            let old = self.doc.node(n.id);
            if fresh || old.is_none_or(|o| self.written(o) != other.written(n)) {
                let new = old.is_none();
                let mut n = n.clone();
                // Drawn anew, since the drawing holds numbers of pictures.
                self.draw(&mut n);
                self.apply(if new { Op::Put(i.min(self.doc.nodes.len()), n) } else { Op::Swap(n) });
            }
            if self.doc.pos(n.id) != Some(i) {
                self.apply(Op::Order(n.id, i));
            }
        }
        let doc = &self.doc;
        self.sel.retain(|id| doc.pos(*id).is_some());
        self.refresh();
        self.commit();
    }
}
