//! PDF export: which pages there are and what goes on each. The parts:
//! `draw` (what stands on a page), `tags` (what it means), `font`, `file`
//! (everything together), `objects` (how a file is written).
mod draw;
mod file;
mod font;
mod objects;
pub mod read;
pub use read::{sketch, trace, typeface};
mod tags;

use draw::words;
use tags::Tag;
use crate::grid::table;
use crate::art::{number_pages, repeat, Env, Ink, Mark, Prim};
use crate::editor::Editor;
use crate::props::{element_link, input_link, page_link};
use crate::data::Cell;
use crate::model::*;
use std::collections::BTreeMap;
use std::fmt::Write;

/// CSS pixels to PDF points.
const PT: f32 = 0.75;

pub struct Pdf {
    pub bytes: Vec<u8>,
    pub pages: usize,
    /// Characters the built-in fonts don't have. They print as empty boxes.
    pub missing: Vec<char>,
}

/// An area that leads somewhere, and what stands there.
struct Link {
    at: [f32; 4],
    to: String,
    says: String,
}
/// Content of a finished page, its links, and its height.
type Sheet = (String, Vec<Link>, f32);

/// A heading, for the list of contents beside the pages.
struct Head {
    level: u8,
    text: String,
    page: usize,
    y: f32,
}

#[derive(Default)]
struct Ctx {
    tags: Vec<Tag>,
    heads: Vec<Head>,
    /// Marked parts on the page that is being drawn.
    marked: u32,
    /// How deep the last heading was.
    level: u8,
    /// Glyphs used per font file, with the character each stands for.
    used: BTreeMap<usize, BTreeMap<u16, char>>,
    missing: Vec<char>,
    alphas: Vec<u8>,
    /// Changing colors, and how much shows through if that changes too.
    shades: Vec<(String, Option<String>)>,
    images: Vec<u32>,
    /// The next text gets a space at its end, which nobody sees, so that words
    /// don't run together when they are read or copied.
    space: bool,
}

impl Editor {
    /// Which texts are headings, and how deep. A script says so. In others,
    /// short bold lines that are larger than most text are taken for headings.
    pub fn headings(&self) -> Vec<(Id, u8)> {
        let own = self.wide.as_ref().unwrap_or(&self.doc);
        if let Some(h) = &own.heads {
            return h.to_vec();
        }
        let texts = || self.doc.nodes.iter().filter_map(|n| if let Kind::Text(t) = &n.kind { Some((n, t)) } else { None }).filter(|(n, _)| n.shown && !n.every);
        // The size that most letters have.
        let mut sizes: BTreeMap<u32, usize> = BTreeMap::new();
        texts().for_each(|(_, t)| *sizes.entry((t.size * 10.0) as u32).or_default() += t.text.len());
        let body = sizes.iter().max_by_key(|s| s.1).map_or(0.0, |s| *s.0 as f32 / 10.0);
        let is = |n: &Node, t: &Text| t.face.bold && t.size > body * 1.12 && n.h < t.size * t.leading * 2.5 && { let (l, d) = t.text.chars().fold((0, 0), |(l, d), c| (l + c.is_alphabetic() as u32, d + c.is_ascii_digit() as u32)); l > 2 && l > d };
        let mut steps: Vec<u32> = texts().filter(|(n, t)| is(n, t)).map(|(_, t)| (t.size * 10.0) as u32).collect();
        steps.sort_by(|a, b| b.cmp(a));
        steps.dedup();
        texts().filter(|(n, t)| is(n, t)).map(|(n, t)| (n.id, steps.iter().position(|s| *s == (t.size * 10.0) as u32).unwrap_or(0).min(5) as u8 + 1)).collect()
    }
    /// Draw everything as it should be on paper. Returns what to go back to.
    pub(crate) fn to_paper(&mut self) -> (Vec<Node>, Rect) {
        self.trade();
        let was = (self.doc.nodes.clone(), self.dirty);
        self.doc.data.paper = true;
        self.refresh();
        was
    }
    /// The layout for the screen and the one for paper change places.
    fn trade(&mut self) {
        if let Some(s) = &mut self.sheet {
            std::mem::swap(&mut self.doc, s);
            self.doc.data = s.data.clone();
            (self.doc.title, self.doc.assets, self.doc.heads) = (s.title.clone(), s.assets.clone(), s.heads.clone());
            self.doc.components = s.components.clone();
        }
    }
    pub(crate) fn to_screen(&mut self, (nodes, dirty): (Vec<Node>, Rect)) {
        self.trade();
        self.doc.data.paper = false;
        self.refresh();
        // Some elements take the size of their stand-in on paper.
        for (i, n) in nodes.into_iter().enumerate().filter(|_| self.sheet.is_none()) {
            if n != self.doc.nodes[i] {
                self.doc.replace(i, n);
            }
        }
        self.dirty = dirty;
    }

    pub fn pdf(&mut self) -> Pdf {
        let screen = self.to_paper();
        let mut cx = Ctx::default();
        let mut pages = vec![];
        self.print(&mut cx, &mut pages);
        let pdf = self.write_pdf(cx, pages);
        self.to_screen(screen);
        pdf
    }

    /// The document once for each value of a column, filtered to it: one
    /// statement per customer, one report per region.
    pub fn pdf_each(&mut self, column: &str) -> Result<Pdf, String> {
        let mut values: Vec<Cell> = vec![];
        for t in self.doc.data.tables.iter() {
            if let Some(c) = t.col(column) {
                for v in t.columns[c].distinct() {
                    if v != Cell::Str("".into()) && !values.contains(&v) {
                        values.push(v);
                    }
                }
            }
        }
        if values.is_empty() || values.len() > 1000 {
            return Err(format!("\"{column}\" has {} values to make copies for", values.len()));
        }
        let before = self.doc.data.filter(column).cloned();
        let screen = self.to_paper();
        let mut cx = Ctx::default();
        let mut pages = vec![];
        for v in values {
            self.set_filter(column, Some(v));
            self.refresh();
            self.print(&mut cx, &mut pages);
        }
        let pdf = self.write_pdf(cx, pages);
        self.set_filter(column, before);
        self.to_screen(screen);
        Ok(pdf)
    }

    fn print(&mut self, cx: &mut Ctx, pages: &mut Vec<Sheet>) {
        if self.spread(5000 - pages.len().min(4999)) {
            let total = self.doc.page.count;
            self.print_as(cx, pages, total);
            self.unflow();
            return;
        }
        let counted = self.doc.nodes.iter().any(|n| n.art.iter().any(|m| matches!(&m.prim, Prim::Text { s, .. } if s.contains("{pages}"))));
        // Long tables add pages, so the total is only known after a first run.
        let total = if counted && self.doc.nodes.iter().any(|n| matches!(n.kind, Kind::Table(_) | Kind::Component(_))) {
            let mut trial = vec![];
            self.print_as(&mut Ctx::default(), &mut trial, 1);
            trial.len() as u32
        } else {
            self.doc.page.count
        };
        self.print_as(cx, pages, total);
    }

    fn print_as(&mut self, cx: &mut Ctx, pages: &mut Vec<Sheet>, total: u32) {
        let heads = self.headings();
        // Where they are, for links to them.
        let mut spots: Vec<(Id, usize, f32)> = vec![];
        let mut page = self.doc.page;
        let tall = page.h;
        let start = pages.len();
        // Finished page that each document page begins at, for links between them.
        let mut begins = vec![];
        for i in 0..page.count {
            begins.push(pages.len());
            page.h = tall;
            let area = page.rect(i);
            let nodes: Vec<Node> = self
                .doc
                .nodes
                .iter()
                .zip(&self.doc.bounds)
                .filter(|(n, b)| n.shown && (page.runs(n, i) || !n.every && b.hits(&area)))
                .map(|(n, _)| {
                    let mut n = n.clone();
                    if n.every {
                        n.y += (i as f32 - page.at(n.center()[1]) as f32) * page.stride();
                    }
                    n
                })
                .collect();
            let whose = page;
            page.h = self.heights.get(i as usize).map_or(tall, |h| h + 16.0);
            // Where each long table continues.
            let mut next: Vec<(Id, usize)> = vec![];
            let mut first = true;
            loop {
                let mut o = String::new();
                let mut links = vec![];
                cx.marked = 0;
                if page.color.visible() {
                    let ink = Ink { fill: page.color, ..Ink::default() };
                    let _ = writeln!(o, "/Artifact BMC\nq {PT} 0 0 {PT} 0 0 cm");
                    cx.prim(&mut o, &Prim::Rect { x: 0.0, y: 0.0, w: page.w, h: page.h, r: 0.0, ink }, 1.0);
                    o.push_str("Q\nEMC\n");
                }
                let mut more = vec![];
                for n in &nodes {
                    let from = next.iter().find(|(id, _)| *id == n.id).map(|x| x.1);
                    if !first && from.is_none() && !n.repeat {
                        continue;
                    }
                    let mut part: Option<Vec<Mark>> = None;
                    // Continued parts use the whole page, below any repeated header.
                    let mut n: std::borrow::Cow<Node> = std::borrow::Cow::Borrowed(n);
                    if !first && from.is_some() && n.rot == 0.0 {
                        let top = nodes
                            .iter()
                            .filter(|r| r.repeat && r.frame().y1 <= n.y)
                            .map(|r| r.frame().y1 + 16.0)
                            .fold(area.y0 + 48.0, f32::max)
                            .min(n.y);
                        let c = n.to_mut();
                        c.h += c.y - top;
                        c.y = top;
                    }
                    if let (Kind::Table(t), true) = (&n.kind, whose.at(n.center()[1]) == i) {
                        if first || from.is_some() {
                            if let Ok((mut m, rest)) = table(t, n.w, n.h, &self.doc.data, &mut *self.script, from.unwrap_or(0)) {
                                crate::art::tint(&mut m, n.fill);
                                part = Some(m);
                                more.extend(rest.filter(|_| pages.len() < 5000 && !t.clip).map(|r| (n.id, r)));
                            }
                        }
                    }
                    if let (Kind::Component(c), true) = (&n.kind, whose.at(n.y) == i && (first || from.is_some())) {
                        if !c.each.is_empty() {
                            // Copies that don't fit go on to the next page.
                            let room = area.y1 - 48.0 - n.y;
                            let mut assets = self.doc.assets.clone();
                            let mut env = Env { data: &self.doc.data, script: &mut *self.script, assets: &mut assets, components: &self.doc.components, depth: 0 };
                            let fits = n.h <= area.y1 - n.y && from.is_none();
                            if let Ok((m, _, rest)) = repeat(c, n.w, if fits { f32::MAX } else { room }, &mut env, from.unwrap_or(0)) {
                                part = Some(m);
                                more.extend(rest.filter(|_| pages.len() < 5000).map(|r| (n.id, r)));
                            }
                        }
                    }
                    let (s, c) = n.rot.to_radians().sin_cos();
                    let p = n.to_world([0.0, 0.0]);
                    // Flip: documents count down from the top, PDF counts up from the bottom.
                    let _ = writeln!(
                        o, "q {:.4} {:.4} {:.4} {:.4} {:.3} {:.3} cm",
                        c * PT, -s * PT, -s * PT, -c * PT, p[0] * PT, (page.h - (p[1] - area.y0)) * PT
                    );
                    let now = pages.len();
                    let art: Vec<Prim> = part.as_deref().unwrap_or(&n.art[..]).iter().map(|m| number_pages(&m.prim, (now - start) as u32 + 1, total).unwrap_or_else(|| m.prim.clone())).collect();
                    // Readers go by levels, so none may be left out.
                    let head = heads.iter().find(|h| h.0 == n.id).filter(|_| !n.every && !n.repeat && !words(&art).is_empty()).map(|h| h.1.min(cx.level + 1));
                    cx.level = head.unwrap_or(cx.level);
                    if let (Some(level), true) = (head, first) {
                        let text = words(&art);
                        if !text.is_empty() {
                            spots.push((n.id, now, (page.h - (n.y - area.y0) + 8.0) * PT));
                            cx.heads.push(Head { level, text, page: now, y: (page.h - (n.y - area.y0) + 8.0) * PT });
                        }
                    }
                    let cells = match &n.kind {
                        Kind::Table(t) => crate::grid::cells(t, n.w, n.h, &self.doc.data, &mut *self.script, from.unwrap_or(0)),
                        _ => vec![],
                    };
                    let before = cx.tags.len();
                    cx.node(&mut o, &n, &art, head, now, &cells);
                    o.push_str("Q\n");
                    let says = words(&art);
                    let mut link = |f: Rect, to: &str, whole: bool| {
                        if !to.is_empty() && input_link(to).is_none() {
                            // What is on every page isn't read out, but where it leads is.
                            if cx.tags.len() == before {
                                cx.tags.push(Tag::new("P", now, vec![]));
                            }
                            let home = cx.tags.last_mut().unwrap();
                            home.link(links.len(), now, [(f.x0 + f.x1) / 2.0 - n.x, (f.y0 + f.y1) / 2.0 - n.y], whole && home.role != "Figure");
                            let y = |v: f32| (page.h - (v - area.y0)) * PT;
                            links.push(Link { at: [f.x0 * PT, y(f.y1), f.x1 * PT, y(f.y0)], to: to.to_string(), says: says.chars().take(200).collect() });
                        }
                    };
                    link(n.frame(), &n.href, true);
                    for t in part.as_deref().unwrap_or(&n.art).iter().filter_map(|m| m.tip.as_ref()) {
                        let a = t.area;
                        link(Rect { x0: a.x0 + n.x, y0: a.y0 + n.y, x1: a.x1 + n.x, y1: a.y1 + n.y }, &t.link, false);
                    }
                }
                pages.push((o, links, page.h));
                first = false;
                next = more;
                if next.is_empty() {
                    break;
                }
            }
        }
        for l in pages[start..].iter_mut().flat_map(|p| &mut p.1) {
            if let Some(n) = page_link(&l.to) {
                if let Some(s) = element_link(&l.to).and_then(|id| spots.iter().find(|s| s.0 == id)) {
                    l.to = format!("#{}@{:.1}", s.1, s.2);
                    continue;
                }
                l.to = format!("#{}", begins.get(n as usize).unwrap_or(&start));
            }
        }
    }
}
