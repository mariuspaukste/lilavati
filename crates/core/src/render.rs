//! Display lists: flat arrays of 32-bit words that a page can draw without
//! calling back. Numbers are f32 bits; counts, colors and codes are u32.
use crate::art::{number_pages, Ink, Prim};
use crate::editor::{Editor, FULL};
use crate::interact::{line_ends, Drag, HANDLES};
use crate::json::Json;
use crate::model::*;

pub const END: u32 = 0;
/// x y w h in device pixels: clip to this and clear it.
pub const CLIP: u32 = 1;
/// a b c d e f, opacity: transform for what follows.
pub const NODE: u32 = 2;
/// x y w h r, ink
pub const RECT: u32 = 3;
/// x y w h, ink
pub const ELLIPSE: u32 = 4;
/// n closed, n points, ink
pub const PATH: u32 = 5;
/// x y size face align color bytes, UTF-8 padded to words
pub const TEXT: u32 = 6;
/// x y w h asset
pub const IMAGE: u32 = 7;
/// x y w h color: a page with its shadow
pub const PAGE: u32 = 8;
/// four corners
pub const BOX: u32 = 9;
/// x y shape angle
pub const HANDLE: u32 = 10;
/// x y x y
pub const GUIDE: u32 = 11;
/// x y w h
pub const MARQUEE: u32 = 12;
/// Nothing outside these boxes shows from here on: a count, then x, y, w, h of each.
const TRIM: u32 = 13;
/// A matrix for what follows, until `BACK`.
const TURN: u32 = 14;
const BACK: u32 = 15;
/// Around or along, two points, stops, outline.
const SHADE: u32 = 16;

#[derive(Default)]
pub struct List {
    pub words: Vec<u32>,
}

impl List {
    fn op(&mut self, op: u32, f: &[f32]) {
        self.words.push(op);
        self.words.extend(f.iter().map(|v| v.to_bits()));
    }
    fn ink(&mut self, i: &Ink) {
        let w = if i.stroke.visible() { i.width } else { 0.0 };
        self.words.extend([i.fill.0, i.stroke.0, w.to_bits(), i.dash.to_bits()]);
    }
    pub fn prim(&mut self, p: &Prim) {
        match p {
            Prim::Rect { x, y, w, h, r, ink } => {
                self.op(RECT, &[*x, *y, *w, *h, r.min(w / 2.0).min(h / 2.0).max(0.0)]);
                self.ink(ink);
            }
            Prim::Ellipse { x, y, w, h, ink } => {
                self.op(ELLIPSE, &[*x, *y, *w, *h]);
                self.ink(ink);
            }
            Prim::Path { pts, closed, ink } => {
                self.words.extend([PATH, pts.len() as u32, *closed as u32]);
                self.words.extend(pts.iter().flatten().map(|v| v.to_bits()));
                self.ink(ink);
            }
            Prim::Text { x, y, s, size, face, color, align } => {
                self.op(TEXT, &[*x, *y, *size]);
                let f = face.file() as u32 | ((face.slant() != 0.0) as u32) << 8 | (crate::fonts::kerning() as u32) << 9;
                self.words.extend([f, *align as u32, color.0, s.len() as u32]);
                for c in s.as_bytes().chunks(4) {
                    let mut b = [0; 4];
                    b[..c.len()].copy_from_slice(c);
                    self.words.push(u32::from_le_bytes(b));
                }
            }
            // The page turns, and the words are level on it.
            Prim::Turned { at, turn, s, size, face, color } => {
                let (sin, cos) = turn.sin_cos();
                self.op(TURN, &[cos, sin, -sin, cos, at[0], at[1]]);
                self.prim(&Prim::Text { x: 0.0, y: 0.0, s: s.clone(), size: *size, face: *face, color: *color, align: 0 });
                self.op(BACK, &[]);
            }
            Prim::Shade { pts, by } => {
                self.op(SHADE, &[by.from[0], by.from[1], by.to[0], by.to[1]]);
                self.words.extend([by.round as u32, by.stops.len() as u32]);
                by.stops.iter().for_each(|s| self.words.extend([s.0.to_bits(), s.1 .0]));
                self.words.push(pts.len() as u32);
                self.words.extend(pts.iter().flatten().map(|v| v.to_bits()));
            }
            Prim::Image { x, y, w, h, asset } => {
                self.op(IMAGE, &[*x, *y, *w, *h]);
                self.words.push(*asset);
            }
        }
    }
    fn node(&mut self, n: &Node, zoom: f32, ox: f32, oy: f32, opacity: f32, pages: (u32, u32)) {
        let (s, c) = n.rot.to_radians().sin_cos();
        let o = n.to_world([0.0, 0.0]);
        self.op(NODE, &[c * zoom, s * zoom, -s * zoom, c * zoom, o[0] * zoom + ox, o[1] * zoom + oy, opacity]);
        for m in n.art.iter() {
            match number_pages(&m.prim, pages.0, pages.1) {
                Some(p) => self.prim(&p),
                None => self.prim(&m.prim),
            }
        }
    }
}

impl Editor {
    pub fn needs_paint(&self) -> (bool, bool) {
        (!self.dirty.is_empty(), self.overlay_dirty)
    }

    /// Paint what changed since the last call.
    pub fn paint(&mut self, out: &mut List) {
        out.words.clear();
        let d = std::mem::replace(&mut self.dirty, Rect::EMPTY);
        let v = self.view;
        if d.is_empty() {
            out.words.push(END);
            return;
        }
        // Whole pixels, with a margin for antialiased edges.
        let (a, b) = if d == FULL || d.x0 == f32::MIN {
            ([0.0, 0.0], [v.w, v.h])
        } else {
            let (a, b) = (v.to_px([d.x0, d.y0]), v.to_px([d.x1, d.y1]));
            (
                [(a[0] - 2.0).floor().clamp(0.0, v.w), (a[1] - 2.0).floor().clamp(0.0, v.h)],
                [(b[0] + 2.0).ceil().clamp(0.0, v.w), (b[1] + 2.0).ceil().clamp(0.0, v.h)],
            )
        };
        if b[0] <= a[0] || b[1] <= a[1] {
            out.words.push(END);
            return;
        }
        out.op(CLIP, &[a[0], a[1], b[0] - a[0], b[1] - a[1]]);
        let area = Rect::new(v.to_doc(a), v.to_doc(b));
        let page = self.doc.page;
        let mut sheets: Vec<u32> = vec![];
        for i in 0..page.count {
            let mut r = page.rect(i);
            if self.viewing && page.single && i != self.current {
                continue;
            }
            if let Some(h) = self.heights.get(i as usize) {
                r.y1 = r.y0 + (h + 16.0).max(v.h / v.zoom);
            }
            if r.grow(12.0 / v.zoom).hits(&area) {
                let p = v.to_px([r.x0, r.y0]);
                sheets.extend([p[0], p[1], page.w * v.zoom, (r.y1 - r.y0) * v.zoom].map(f32::to_bits));
                out.op(PAGE, &[p[0], p[1], page.w * v.zoom, (r.y1 - r.y0) * v.zoom]);
                out.words.push(page.color.0);
            }
        }
        if self.viewing {
            out.words.extend([TRIM, sheets.len() as u32 / 4]);
            out.words.extend(sheets);
        }
        for (n, b) in self.doc.nodes.iter().zip(&self.doc.bounds) {
            if n.every && page.count > 1 && n.id != self.editing && (n.shown || !self.viewing) {
                let own = page.at(n.center()[1]);
                for i in (own..page.count).filter(|i| !self.viewing || !page.single || *i == self.current) {
                    let dy = (i as f32 - own as f32) * page.stride();
                    if (Rect { y0: b.y0 + dy, y1: b.y1 + dy, ..*b }).hits(&area) {
                        out.node(n, v.zoom, v.x, v.y + dy * v.zoom, n.opacity * if n.shown { 1.0 } else { 0.25 }, (i + 1, page.count));
                    }
                }
                continue;
            }
            if !b.hits(&area) || n.id == self.editing || !self.on_show(n) || self.live.contains(&n.id) {
                continue;
            }
            // Hidden elements stay faintly visible while editing, or they'd be lost.
            let opacity = if n.shown {
                n.opacity
            } else if self.viewing {
                continue;
            } else {
                n.opacity * 0.25
            };
            if (b.x1 - b.x0).max(b.y1 - b.y0) * v.zoom < 0.4 {
                continue;
            }
            out.node(n, v.zoom, v.x, v.y, opacity, (page.at(n.center()[1]) + 1, page.count));
        }
        out.words.push(END);
    }

    /// Selection, handles and guides, drawn on their own layer.
    pub fn paint_overlay(&mut self, out: &mut List) {
        self.overlay_dirty = false;
        out.words.clear();
        let v = self.view;
        out.op(CLIP, &[0.0, 0.0, v.w, v.h]);
        for id in &self.sel {
            if let Some(n) = self.doc.node(*id) {
                let c = n.corners().map(|p| v.to_px(p));
                out.op(BOX, &[c[0][0], c[0][1], c[1][0], c[1][1], c[2][0], c[2][1], c[3][0], c[3][1]]);
            }
        }
        if let ([id], false) = (&self.sel[..], matches!(self.drag, Drag::Move { .. })) {
            if let Some(n) = self.doc.node(*id).filter(|_| self.editing == 0) {
                let mut handle = |p: [f32; 2], shape: u32| {
                    let p = v.to_px(p);
                    out.op(HANDLE, &p);
                    out.words.extend([shape, n.rot.to_bits()]);
                };
                if matches!(&n.kind, Kind::Path { pts, .. } if pts.len() == 2) {
                    for p in line_ends(n) {
                        handle(p, 1);
                    }
                } else {
                    let small = n.w.min(n.h) * v.zoom < 36.0 * self.dpr();
                    for i in self.handles(n).filter(|i| !small || i % 2 == 0) {
                        handle(n.to_world([HANDLES[i][0] * n.w, HANDLES[i][1] * n.h]), 0);
                    }
                    handle(self.rotate_knob(n), 2);
                }
            }
        }
        for g in &self.guides {
            let (a, b) = (v.to_px([g[0], g[1]]), v.to_px([g[2], g[3]]));
            out.op(GUIDE, &[a[0].clamp(0.0, v.w), a[1].clamp(0.0, v.h), b[0].clamp(0.0, v.w), b[1].clamp(0.0, v.h)]);
        }
        if let Drag::Marquee { at, to } = &self.drag {
            let r = Rect::new(v.to_px(*at), v.to_px(*to));
            out.op(MARQUEE, &[r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0]);
        }
        out.words.push(END);
    }

    /// One page at a given scale, for picture export.
    pub fn paint_page(&self, page: u32, scale: f32, out: &mut List) {
        out.words.clear();
        let r = self.doc.page.rect(page.min(self.doc.page.count - 1));
        out.op(CLIP, &[0.0, 0.0, self.doc.page.w * scale, self.doc.page.h * scale]);
        out.op(PAGE, &[0.0, 0.0, self.doc.page.w * scale, self.doc.page.h * scale]);
        out.words.push(self.doc.page.color.0);
        for (n, b) in self.doc.nodes.iter().zip(&self.doc.bounds) {
            if n.shown && (self.doc.page.runs(n, page) || !n.every && b.hits(&r)) {
                let own = if n.every { self.doc.page.rect(self.doc.page.at(n.center()[1])).y0 } else { r.y0 };
                out.node(n, scale, 0.0, -own * scale, n.opacity, (page + 1, self.doc.page.count));
            }
        }
        out.words.push(END);
    }

    /// Each sheet of the PDF with its size.
    pub fn sheets(&mut self) -> Json {
        self.on_paper(|e| Json::from((0..e.doc.page.count as usize).map(|i| Json::Arr(vec![e.doc.page.w.into(), e.heights.get(i).map_or(e.doc.page.h, |h| h + 16.0).into()])).collect::<Vec<_>>()))
    }
    /// One of them, as it will be printed.
    pub fn paint_sheet(&mut self, page: u32, scale: f32, out: &mut List) {
        self.on_paper(|e| {
            let was = e.doc.page.h;
            e.doc.page.h = e.heights.get(page as usize).map_or(was, |h| h + 16.0);
            e.paint_page(page, scale, out);
            e.doc.page.h = was;
        });
    }
    /// Do something while the document is laid out for paper.
    pub(crate) fn on_paper<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let flowed = self.unflow();
        let screen = self.to_paper();
        self.spread(300);
        let r = f(self);
        self.unflow();
        self.to_screen(screen);
        if flowed {
            self.reflow();
        }
        r
    }

    /// The one color that lies behind an element, if it is that simple.
    fn behind(&self, n: &Node) -> Option<Color> {
        let b = n.frame();
        let mut back = Some(self.doc.page.color).filter(|c| c.0 & 255 == 255);
        if self.doc.page.color.0 & 255 == 0 {
            back = Some(Color(0xffff_ffff));
        }
        for o in self.doc.nodes.iter().take_while(|o| o.id != n.id).filter(|o| o.shown && o.frame().hits(&b)) {
            let r = o.frame();
            let holds = r.x0 <= b.x0 && r.y0 <= b.y0 && r.x1 >= b.x1 && r.y1 >= b.y1;
            back = match o.kind {
                Kind::Rect { .. } if holds && o.rot == 0.0 && o.opacity == 1.0 && o.fill.0 & 255 == 255 => Some(o.fill),
                Kind::Rect { .. } if holds && !o.fill.visible() => back,
                _ => None,
            };
        }
        back
    }
    /// Elements the page can bring to life, with where they are. While one
    /// runs, tell `set_live`, and its stand-in is no longer painted.
    pub fn live(&self) -> Json {
        let page = |n: &Node| !self.viewing || self.on_show(n);
        let list = self.doc.nodes.iter().filter(|n| n.shown && page(n)).filter_map(|n| {
            let j = Json::obj().with("id", n.id).with("x", n.x).with("y", n.y).with("w", n.w).with("h", n.h).with("rot", n.rot).with("opacity", n.opacity);
            match &n.kind {
                Kind::Html(t) if !t.chart.is_empty() => Some(j.with("chart", &*t.chart)),
                Kind::Html(t) if !t.run.is_empty() => Some(j.with("html", &*t.run).with("fit", t.live == 3).with("color", n.fill.css()).with("back", self.behind(n).map_or(Json::Null, |c| c.css().into()))),
                Kind::Video { src, title, .. } if !src.is_empty() => Some(j.with("video", &**src).with("title", &**title)),
                _ => None,
            }
        });
        let inputs = Json::Obj(self.doc.data.inputs.iter().map(|(k, v)| (k.to_string(), v.to_json())).collect());
        Json::obj().with("list", list.collect::<Vec<_>>()).with("inputs", inputs)
    }
    pub fn set_live(&mut self, ids: Vec<Id>) {
        if ids != self.live {
            self.live = ids;
            self.mark(crate::editor::FULL);
        }
    }
    /// Charts that a library should draw: [[what, width, height], ...].
    pub fn charts(&self) -> Json {
        let all = self.doc.data.charts.borrow_mut().wants();
        Json::from(all.into_iter().map(|(s, w, h)| Json::Arr(vec![(*s).into(), w.into(), h.into()])).collect::<Vec<_>>())
    }
    /// They are drawn: [[what, width, height, svg or null, why not], ...].
    pub fn drawn(&mut self, j: &Json) {
        for x in j.arr().unwrap_or(&[]) {
            if let Some([Json::Str(s), Json::Num(w), Json::Num(h), svg, why]) = x.arr() {
                let r = match svg.str().filter(|s| s.starts_with("<svg ")) {
                    Some(s) => Ok(s.replacen("<svg ", "<svg style=\"display:block\" ", 1).into()),
                    None => Err(why.str().unwrap_or("it can't be drawn").chars().take(300).collect()),
                };
                self.doc.data.charts.borrow_mut().learn(s, *w as u32, *h as u32, r);
            }
        }
        self.unflow();
        self.refresh();
        self.reflow();
        self.mark(crate::editor::FULL);
    }
    /// A browser says how tall web content is. Whether that is news.
    pub fn measured(&mut self, id: Id, h: f32) -> bool {
        let Some(n) = self.doc.node(id) else { return false };
        let Kind::Html(t) = &n.kind else { return false };
        if t.live != 3 || t.run.is_empty() || !(1.0..=50_000.0).contains(&h) {
            return false;
        }
        let (html, w, was) = (t.run.clone(), n.w, n.h);
        std::rc::Rc::make_mut(&mut self.doc.data.tall).learn(id, &html, w, h.ceil());
        if (was - h).abs() <= 1.0 {
            return false;
        }
        self.unflow();
        self.refresh();
        self.reflow();
        // The page itself may be shorter now.
        self.mark(crate::editor::FULL);
        true
    }
    /// Pictures of running elements, used in the next PDFs.
    pub fn set_shots(&mut self, shots: Vec<(Id, std::rc::Rc<str>, std::rc::Rc<str>)>) {
        self.doc.data.shots = std::rc::Rc::new(shots);
    }

    pub fn take_edit_request(&mut self) -> bool {
        std::mem::take(&mut self.ask_edit)
    }
}
