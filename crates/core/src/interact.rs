//! Pointer handling: select, move with snapping, resize, rotate, draw.
use crate::art::Tip;
use crate::editor::{Editor, View};
use crate::json::Json;
use crate::model::*;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Select,
    Hand,
    Rect,
    Ellipse,
    Line,
    Pen,
}

pub(crate) enum Drag {
    None,
    Pan([f32; 2], View),
    /// Pressed on a node but not moved yet; `was` tells a tap on a selected node.
    Press { at: [f32; 2], hit: Id, was: bool, px: [f32; 2] },
    Move { at: [f32; 2], nodes: Vec<Node>, frame: Rect, xs: Vec<f32>, ys: Vec<f32> },
    Resize { h: usize, node: Node },
    End { which: usize, node: Node },
    Rotate { node: Node },
    Marquee { at: [f32; 2], to: [f32; 2] },
    Shape { at: [f32; 2], id: Id },
    Pen { id: Id, pts: Vec<[f32; 2]> },
}

pub const SHIFT: u32 = 1;
pub const TOUCH: u32 = 2;
pub const ALT: u32 = 4;

/// Resize handles, clockwise from the top left, as fractions of the box.
pub(crate) const HANDLES: [[f32; 2]; 8] =
    [[0.0, 0.0], [0.5, 0.0], [1.0, 0.0], [1.0, 0.5], [1.0, 1.0], [0.5, 1.0], [0.0, 1.0], [0.0, 0.5]];

fn is_line(n: &Node) -> bool {
    matches!(&n.kind, Kind::Path { pts, .. } if pts.len() == 2)
}

impl Editor {
    pub fn view(&self) -> View {
        self.view
    }
    pub fn set_view(&mut self, v: View) {
        let mut v = View { zoom: v.zoom.clamp(0.02, 64.0), ..v };
        if self.viewing {
            // Readers scroll within the document instead of losing it.
            let p = self.doc.page;
            let (first, last) = if p.single { (self.current, self.current) } else { (0, p.count - 1) };
            let (a, mut b) = (p.rect(first), p.rect(last));
            if let Some(h) = self.heights.get(last as usize) {
                b.y1 = b.y0 + h + 16.0;
            }
            let hold = |at: f32, lo: f32, hi: f32, size: f32, pad: f32| {
                let (lo, hi) = (lo * v.zoom - pad, hi * v.zoom + pad);
                if hi - lo <= size { (size - hi - lo) / 2.0 } else { at.clamp(size - hi, -lo) }
            };
            let pad = if !self.starts.is_empty() { 0.0 } else { 12.0 * self.scale };
            v.x = hold(v.x, a.x0, a.x1, v.w, pad);
            v.y = if p.fixed && p.single {
                hold(v.y, a.y0, b.y1, v.h, 0.0)
            } else if (b.y1 - a.y0) * v.zoom + 2.0 * pad <= v.h { pad - a.y0 * v.zoom } else { hold(v.y, a.y0, b.y1, v.h, pad) };
        }
        if v != self.view && v.x.is_finite() && v.y.is_finite() {
            self.view = v;
            self.mark(crate::editor::FULL);
        }
    }
    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.set_view(View { x: self.view.x + dx, y: self.view.y + dy, ..self.view });
    }
    pub fn zoom_at(&mut self, p: [f32; 2], by: f32) {
        let v = self.view;
        let z = (v.zoom * by).clamp(0.02, 64.0);
        let k = z / v.zoom;
        self.set_view(View { x: p[0] - (p[0] - v.x) * k, y: p[1] - (p[1] - v.y) * k, zoom: z, ..v });
    }
    /// Fit a page, or its width when `width` is set.
    pub fn fit(&mut self, page: u32, pad: f32, width: bool) {
        let (v, r) = (self.view, self.doc.page.rect(page));
        let zw = (v.w - 2.0 * pad) / (r.x1 - r.x0);
        let zoom = (if width { zw } else { zw.min((v.h - 2.0 * pad) / (r.y1 - r.y0)) }).max(0.02);
        let x = (v.w - (r.x1 - r.x0) * zoom) / 2.0;
        let y = if width { pad } else { (v.h - (r.y1 - r.y0) * zoom) / 2.0 };
        self.set_view(View { x, y: y - r.y0 * zoom, zoom, ..v });
    }
    pub fn set_tool(&mut self, t: Tool) {
        self.tool = t;
    }
    pub fn tool(&self) -> Tool {
        self.tool
    }
    pub fn set_viewing(&mut self, on: bool) {
        if !on {
            self.unflow();
        }
        self.viewing = on;
        self.current = 0;
        self.reflow();
        self.select(vec![]);
        self.tool = Tool::Select;
        self.mark(crate::editor::FULL);
    }
    /// A point on any page as it lies on the page of an element shown on all of them.
    fn on_own_page(&self, n: &Node, p: [f32; 2]) -> [f32; 2] {
        let page = self.doc.page;
        let by = page.at(p[1]) as f32 - page.at(n.center()[1]) as f32;
        [p[0], p[1] - by * page.stride()]
    }
    fn under(&self, n: &Node, p: [f32; 2]) -> bool {
        n.shown && self.on_show(n) && (!n.every || self.doc.page.runs(n, self.doc.page.at(p[1]))) && n.hit(if n.every { self.on_own_page(n, p) } else { p }, 0.0)
    }
    /// Whether a node belongs to what's on show.
    pub(crate) fn on_show(&self, n: &Node) -> bool {
        !self.viewing || !self.doc.page.single || if n.every { self.doc.page.runs(n, self.current) } else { self.doc.page.at(n.center()[1]) == self.current }
    }
    /// Show a page: go to it, or switch to it when pages are shown one at a time.
    /// `whole` fits all of the page on the screen instead of its width.
    pub fn go_to(&mut self, page: u32, pad: f32, whole: bool) {
        if let (true, false, Some(y)) = (self.wide.is_some(), self.doc.page.single, self.starts.get(page as usize)) {
            let zoom = self.scale;
            return self.set_view(View { x: 0.0, y: -y * zoom, zoom, ..self.view });
        }
        self.current = page.min(self.doc.page.count - 1);
        self.mark(crate::editor::FULL);
        self.fit(self.current, pad, !whole);
    }
    /// Bring an element to the top of the window.
    pub fn show_element(&mut self, id: Id) {
        let Some(y) = self.doc.node(id).map(|n| n.y - 12.0) else { return };
        if !self.doc.page.single {
            self.set_view(View { y: -y * self.view.zoom, ..self.view });
        }
    }
    pub fn current(&self) -> u32 {
        self.current
    }
    pub fn set_editing(&mut self, id: Id) {
        for i in [self.editing, id] {
            if let Some(n) = self.doc.node(i) {
                let b = n.bounds();
                self.mark(b);
            }
        }
        self.editing = id;
    }

    /// Hover target under a point: its text and what a tap filters by.
    pub fn tip_at(&self, px: [f32; 2]) -> Option<(Id, Rc<Tip>)> {
        let p = self.view.to_doc(px);
        let r = Rect::new(p, p);
        for i in (0..self.doc.nodes.len()).rev() {
            let n = &self.doc.nodes[i];
            let (p, r) = match n.every {
                true => (self.on_own_page(n, p), self.doc.bounds[i]),
                false => (p, r),
            };
            if !n.shown || !self.on_show(n) || !self.doc.bounds[i].hits(&r) || !n.hit(p, 0.0) {
                continue;
            }
            let l = n.to_local(p);
            let l = Rect::new(l, l);
            let mut best: Option<(f32, &Rc<Tip>)> = None;
            for t in n.art.iter().filter_map(|m| m.tip.as_ref()).filter(|t| t.area.hits(&l)) {
                let c = t.area.center();
                let d = (c[0] - l.x0).powi(2) + (c[1] - l.y0).powi(2);
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, t));
                }
            }
            return best.map(|(_, t)| (n.id, t.clone()));
        }
        None
    }
    pub fn component_at(&self, px: [f32; 2]) -> Option<Id> {
        let p = self.view.to_doc(px);
        self.doc.nodes.iter().rev().find(|n| self.under(n, p) && matches!(n.kind, Kind::Component(_))).map(|n| n.id)
    }
    /// What is on top at this place, of any kind.
    pub fn top_at(&self, px: [f32; 2]) -> Option<Id> {
        let p = self.view.to_doc(px);
        self.doc.nodes.iter().rev().find(|n| self.under(n, p)).map(|n| n.id)
    }
    /// The visible node a tap in viewing mode lands on.
    pub fn node_at(&self, px: [f32; 2]) -> Option<&Node> {
        let p = self.view.to_doc(px);
        self.doc.nodes.iter().rev().find(|n| self.under(n, p) && (matches!(n.kind, Kind::Input(_)) || !n.href.is_empty()))
    }

    fn group_of(&self, id: Id) -> Vec<Id> {
        match self.doc.node(id).map_or(0, |n| n.group) {
            0 => vec![id],
            g => self.doc.nodes.iter().filter(|n| n.group == g).map(|n| n.id).collect(),
        }
    }
    pub fn pointer_down(&mut self, px: [f32; 2], mods: u32) {
        self.commit();
        let touch = mods & TOUCH != 0;
        let p = self.view.to_doc(px);
        let reach = if touch { 22.0 } else { 9.0 } * self.dpr();
        if self.tool == Tool::Hand || self.viewing {
            self.drag = Drag::Pan(px, self.view);
            return;
        }
        let kind = match self.tool {
            Tool::Rect => Some("rect"),
            Tool::Ellipse => Some("ellipse"),
            Tool::Line => Some("line"),
            Tool::Pen => Some("path"),
            _ => None,
        };
        if let Some(kind) = kind {
            let a = Json::obj().with("kind", kind).with("x", p[0]).with("y", p[1]).with("w", 0.0).with("h", 0.0);
            let Ok(Json::Num(id)) = self.run("add", &a) else { return };
            let id = id as Id;
            self.select(vec![]);
            self.drag = if kind == "path" { Drag::Pen { id, pts: vec![p] } } else { Drag::Shape { at: p, id } };
            return;
        }
        if let [id] = self.sel[..] {
            if let Some(n) = self.doc.node(id).cloned() {
                let near = |q: [f32; 2]| {
                    let q = self.view.to_px(q);
                    ((q[0] - px[0]).powi(2) + (q[1] - px[1]).powi(2)).sqrt()
                };
                if is_line(&n) {
                    let ends = line_ends(&n);
                    let which = if near(ends[0]) < near(ends[1]) { 0 } else { 1 };
                    if near(ends[which]) < reach {
                        self.drag = Drag::End { which, node: n };
                        return;
                    }
                } else {
                    if near(self.rotate_knob(&n)) < reach {
                        self.drag = Drag::Rotate { node: n };
                        return;
                    }
                    let d = |i: usize| near(n.to_world([HANDLES[i][0] * n.w, HANDLES[i][1] * n.h]));
                    let hit = self.handles(&n).min_by(|a, b| d(*a).total_cmp(&d(*b))).filter(|i| d(*i) < reach);
                    // Fingers cover small boxes: keep their middle free for moving.
                    let inner = (n.w.min(n.h) * self.view.zoom * 0.3).max(8.0 * self.dpr());
                    if let Some(h) = hit.filter(|h| d(*h) < inner || !n.hit(p, 0.0)) {
                        self.drag = Drag::Resize { h, node: n };
                        return;
                    }
                }
            }
        }
        let tol = if touch { 10.0 } else { 4.0 } * self.dpr() / self.view.zoom;
        match self.doc.hit(p, tol) {
            Some(hit) => {
                let was = self.sel.contains(&hit);
                let group = if mods & ALT != 0 { vec![hit] } else { self.group_of(hit) };
                if mods & SHIFT != 0 {
                    let mut s = self.sel.clone();
                    if was { s.retain(|i| !group.contains(i)) } else { s.extend(&group) }
                    self.select(s);
                    self.drag = Drag::None;
                    return;
                }
                if !was {
                    self.select(group);
                }
                self.drag = Drag::Press { at: p, hit, was, px };
            }
            None if touch => {
                self.drag = Drag::Pan(px, self.view);
            }
            None => {
                if mods & SHIFT == 0 {
                    self.select(vec![]);
                }
                self.drag = Drag::Marquee { at: p, to: p };
            }
        }
    }

    pub fn pointer_move(&mut self, px: [f32; 2], mods: u32) {
        let p = self.view.to_doc(px);
        let shift = mods & SHIFT != 0;
        match std::mem::replace(&mut self.drag, Drag::None) {
            Drag::None => {}
            Drag::Pan(from, v) => {
                self.set_view(View { x: v.x + px[0] - from[0], y: v.y + px[1] - from[1], ..self.view });
                self.drag = Drag::Pan(from, v);
            }
            Drag::Press { at, hit, was, px: from } => {
                let slop = if mods & TOUCH != 0 { 8.0 } else { 3.0 } * self.dpr();
                if (px[0] - from[0]).abs().max((px[1] - from[1]).abs()) < slop {
                    self.drag = Drag::Press { at, hit, was, px: from };
                    return;
                }
                let nodes: Vec<Node> = self.sel.iter().filter_map(|i| self.doc.node(*i).cloned()).collect();
                let frame = nodes.iter().fold(Rect::EMPTY, |r, n| r.union(&n.frame()));
                // Locked elements, picked from the list, stay put.
                if nodes.iter().any(|n| n.locked) {
                    return;
                }
                let (xs, ys) = self.snap_lines();
                self.drag = Drag::Move { at, nodes, frame, xs, ys };
                self.pointer_move(px, mods);
            }
            Drag::Move { at, nodes, frame, xs, ys } => {
                let (mut dx, mut dy) = (p[0] - at[0], p[1] - at[1]);
                if shift {
                    if dx.abs() > dy.abs() { dy = 0.0 } else { dx = 0.0 }
                }
                let tol = 6.0 * self.dpr() / self.view.zoom;
                let c = frame.center();
                let sx = snap(&xs, [frame.x0 + dx, c[0] + dx, frame.x1 + dx], tol);
                let sy = snap(&ys, [frame.y0 + dy, c[1] + dy, frame.y1 + dy], tol);
                self.guides.clear();
                if let Some((d, x)) = sx {
                    dx += d;
                    self.guides.push([x, f32::NEG_INFINITY, x, f32::INFINITY]);
                }
                if let Some((d, y)) = sy {
                    dy += d;
                    self.guides.push([f32::NEG_INFINITY, y, f32::INFINITY, y]);
                }
                for n in &nodes {
                    // Take art from the live node: data may have changed meanwhile.
                    if let Some(mut m) = self.doc.node(n.id).cloned() {
                        m.x = n.x + dx;
                        m.y = n.y + dy;
                        self.update(m);
                    }
                }
                self.overlay_dirty = true;
                self.drag = Drag::Move { at, nodes, frame, xs, ys };
            }
            Drag::Resize { h, node } => {
                self.resize(&node, h, p, shift);
                self.drag = Drag::Resize { h, node };
            }
            Drag::End { which, node } => {
                let mut ends = line_ends(&node);
                ends[which] = if shift { snap_angle(ends[1 - which], p) } else { p };
                self.set_line(node.id, ends);
                self.drag = Drag::End { which, node };
            }
            Drag::Rotate { node } => {
                let c = node.center();
                let deg = (p[1] - c[1]).atan2(p[0] - c[0]).to_degrees() + 90.0;
                let unit = if shift { 15.0 } else { 1.0 };
                let mut deg = (deg / unit).round() * unit;
                let near = (deg / 90.0).round() * 90.0;
                if (deg - near).abs() < 4.0 {
                    deg = near;
                }
                let mut n = node.clone();
                n.rot = deg.rem_euclid(360.0);
                self.update(n);
                self.drag = Drag::Rotate { node };
            }
            Drag::Marquee { at, .. } => {
                let r = Rect::new(at, p);
                let ids = (0..self.doc.nodes.len()).filter(|i| !self.doc.nodes[*i].locked && r.contains(&self.doc.bounds[*i])).map(|i| self.doc.nodes[i].id).collect();
                self.select(ids);
                self.overlay_dirty = true;
                self.drag = Drag::Marquee { at, to: p };
            }
            Drag::Shape { at, id } => {
                let n = self.doc.node(id).cloned();
                if let Some(mut n) = n {
                    if is_line(&n) {
                        self.set_line(id, [at, if shift { snap_angle(at, p) } else { p }]);
                    } else {
                        let mut q = p;
                        if shift {
                            let s = (p[0] - at[0]).abs().max((p[1] - at[1]).abs());
                            q = [at[0] + s.copysign(p[0] - at[0]), at[1] + s.copysign(p[1] - at[1])];
                        }
                        let r = Rect::new(at, q);
                        (n.x, n.y, n.w, n.h) = (r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0);
                        self.update(n);
                    }
                    self.drag = Drag::Shape { at, id };
                }
            }
            Drag::Pen { id, mut pts } => {
                let last = pts[pts.len() - 1];
                let gap = 1.5 * self.dpr() / self.view.zoom;
                if (p[0] - last[0]).hypot(p[1] - last[1]) >= gap {
                    pts.push(p);
                    self.set_points(id, &pts);
                }
                self.drag = Drag::Pen { id, pts };
            }
        }
    }

    pub fn pointer_up(&mut self, px: [f32; 2], _mods: u32) {
        self.guides.clear();
        self.overlay_dirty = true;
        match std::mem::replace(&mut self.drag, Drag::None) {
            Drag::Press { hit, was, .. } => {
                // A second tap on a text box starts typing in it.
                let text = self.doc.node(hit).is_some_and(|n| matches!(n.kind, Kind::Text(_)));
                self.ask_edit = was && text && self.sel.len() == 1;
                if !self.sel.contains(&hit) || self.group_of(hit).len() < self.sel.len() {
                    self.select(self.group_of(hit));
                }
            }
            Drag::Pan(from, _) => {
                let still = (px[0] - from[0]).hypot(px[1] - from[1]) < 6.0 * self.dpr();
                if still && self.tool != Tool::Hand {
                    self.select(vec![]);
                }
            }
            Drag::Shape { at, id } => {
                if let Some(mut n) = self.doc.node(id).cloned() {
                    // A plain click still gives a usable shape.
                    if n.w.max(n.h) * self.view.zoom < 5.0 * self.dpr() {
                        if is_line(&n) {
                            self.set_line(id, [at, [at[0] + 160.0, at[1]]]);
                        } else {
                            (n.x, n.y, n.w, n.h) = (at[0] - 60.0, at[1] - 60.0, 120.0, 120.0);
                            self.update(n);
                        }
                    }
                }
                self.select(vec![id]);
                self.tool = Tool::Select;
            }
            Drag::Pen { id, pts } => {
                let eps = 0.6 * self.dpr() / self.view.zoom;
                let slim = simplify(&pts, eps);
                if slim.len() < 2 {
                    self.rollback();
                } else {
                    self.set_points(id, &slim);
                }
            }
            _ => {}
        }
        self.commit();
    }

    /// Drop whatever drag is going on, e.g. when a second finger lands.
    pub fn pointer_cancel(&mut self) {
        self.drag = Drag::None;
        self.guides.clear();
        self.overlay_dirty = true;
        self.rollback();
    }

    /// Device pixels per CSS pixel.
    pub(crate) fn dpr(&self) -> f32 {
        self.scale
    }
    pub fn resize_view(&mut self, w: f32, h: f32, scale: f32) {
        self.unflow();
        self.scale = scale.clamp(0.5, 8.0);
        self.view.w = w;
        self.view.h = h;
        self.reflow();
        self.mark(crate::editor::FULL);
    }

    pub(crate) fn rotate_knob(&self, n: &Node) -> [f32; 2] {
        let off = 28.0 * self.dpr() / self.view.zoom;
        n.to_world([n.w / 2.0, -off])
    }
    /// Text boxes grow with their text, so they have no top or bottom handles.
    pub(crate) fn handles(&self, n: &Node) -> impl Iterator<Item = usize> {
        let text = matches!(n.kind, Kind::Text(_));
        (0..8).filter(move |i| !(text && (*i == 1 || *i == 5)))
    }

    fn resize(&mut self, from: &Node, h: usize, p: [f32; 2], shift: bool) {
        let [fx, fy] = HANDLES[h];
        let l = from.to_local(p);
        let min = 4.0;
        let mut w = if fx == 0.5 { from.w } else { ((l[0] - from.w * (1.0 - fx)) * (fx * 2.0 - 1.0)).max(min) };
        let mut ht = if fy == 0.5 { from.h } else { ((l[1] - from.h * (1.0 - fy)) * (fy * 2.0 - 1.0)).max(min) };
        let corner = fx != 0.5 && fy != 0.5;
        let mut n = from.clone();
        let image = matches!(n.kind, Kind::Image { .. });
        let text = matches!(n.kind, Kind::Text(_));
        if corner && (shift || image || text) && from.w > 0.0 && from.h > 0.0 {
            let k = (w / from.w).max(ht / from.h);
            (w, ht) = (from.w * k, from.h * k);
            if let Kind::Text(t) = &mut n.kind {
                t.size = (t.size * k * 10.0).round() / 10.0;
                // Follow the rounded size, so lines keep breaking where they did.
                w = from.w * t.size / if let Kind::Text(f) = &from.kind { f.size } else { 1.0 };
            }
        }
        (n.w, n.h) = (w, ht);
        let id = n.id;
        // Text decides its own height, so lay it out before pinning the far corner.
        self.draw(&mut n);
        let fixed = [1.0 - fx, 1.0 - fy];
        let want = from.to_world([fixed[0] * from.w, fixed[1] * from.h]);
        let got = n.to_world([fixed[0] * n.w, fixed[1] * n.h]);
        n.x += want[0] - got[0];
        n.y += want[1] - got[1];
        if self.doc.node(id).is_some() {
            self.update(n);
        }
    }

    fn set_line(&mut self, id: Id, e: [[f32; 2]; 2]) {
        let Some(mut n) = self.doc.node(id).cloned() else { return };
        let r = Rect::new(e[0], e[1]);
        (n.x, n.y, n.w, n.h, n.rot) = (r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0, 0.0);
        let f = |q: [f32; 2]| [(q[0] > r.x0) as u8 as f32, (q[1] > r.y0) as u8 as f32];
        n.kind = Kind::Path { pts: [f(e[0]), f(e[1])].into(), closed: false };
        self.update(n);
    }

    fn set_points(&mut self, id: Id, pts: &[[f32; 2]]) {
        let Some(mut n) = self.doc.node(id).cloned() else { return };
        let r = pts.iter().fold(Rect::EMPTY, |r, p| r.union(&Rect::new(*p, *p)));
        let (w, h) = (r.x1 - r.x0, r.y1 - r.y0);
        let f = |v: f32, o: f32, s: f32| if s > 0.0 { (v - o) / s } else { 0.0 };
        (n.x, n.y, n.w, n.h) = (r.x0, r.y0, w, h);
        n.kind = Kind::Path { pts: pts.iter().map(|p| [f(p[0], r.x0, w), f(p[1], r.y0, h)]).collect(), closed: false };
        self.update(n);
    }

    /// Edges and centers worth snapping to: the pages, and nodes in view.
    fn snap_lines(&self) -> (Vec<f32>, Vec<f32>) {
        let (mut xs, mut ys) = (vec![], vec![]);
        let mut add = |r: &Rect| {
            let c = r.center();
            xs.extend([r.x0, c[0], r.x1]);
            ys.extend([r.y0, c[1], r.y1]);
        };
        let v = self.visible();
        for i in 0..self.doc.page.count {
            let r = self.doc.page.rect(i);
            if r.hits(&v) {
                add(&r);
            }
        }
        for (n, b) in self.doc.nodes.iter().zip(&self.doc.bounds) {
            if b.hits(&v) && !self.sel.contains(&n.id) {
                add(&n.frame());
            }
        }
        for l in [&mut xs, &mut ys] {
            l.sort_unstable_by(f32::total_cmp);
            l.dedup();
        }
        (xs, ys)
    }
    pub(crate) fn visible(&self) -> Rect {
        Rect::new(self.view.to_doc([0.0, 0.0]), self.view.to_doc([self.view.w, self.view.h]))
    }
}

pub(crate) fn line_ends(n: &Node) -> [[f32; 2]; 2] {
    match &n.kind {
        Kind::Path { pts, .. } => [0, pts.len() - 1].map(|i| n.to_world([pts[i][0] * n.w, pts[i][1] * n.h])),
        _ => [n.center(); 2],
    }
}

fn snap_angle(from: [f32; 2], p: [f32; 2]) -> [f32; 2] {
    let (dx, dy) = (p[0] - from[0], p[1] - from[1]);
    let a = (dy.atan2(dx).to_degrees() / 15.0).round() * 15.0;
    let v = rotate([dx.hypot(dy), 0.0], a);
    [from[0] + v[0], from[1] + v[1]]
}

/// Smallest shift that puts one of `at` on a line, and that line.
fn snap(lines: &[f32], at: [f32; 3], tol: f32) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32)> = None;
    for a in at {
        let i = lines.partition_point(|l| *l < a);
        for l in lines[i.saturating_sub(1)..].iter().take(2) {
            let d = l - a;
            if d.abs() <= tol && best.is_none_or(|b| d.abs() < b.0.abs()) {
                best = Some((d, *l));
            }
        }
    }
    best
}

/// Ramer-Douglas-Peucker without recursion.
fn simplify(p: &[[f32; 2]], eps: f32) -> Vec<[f32; 2]> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let mut keep = vec![false; p.len()];
    keep[0] = true;
    keep[p.len() - 1] = true;
    let mut todo = vec![(0, p.len() - 1)];
    while let Some((a, b)) = todo.pop() {
        let (dx, dy) = (p[b][0] - p[a][0], p[b][1] - p[a][1]);
        let len = dx.hypot(dy);
        let (mut far, mut at) = (eps, 0);
        for i in a + 1..b {
            let (ex, ey) = (p[i][0] - p[a][0], p[i][1] - p[a][1]);
            let d = if len > 1e-6 { (ex * dy - ey * dx).abs() / len } else { ex.hypot(ey) };
            if d > far {
                (far, at) = (d, i);
            }
        }
        if at > 0 {
            keep[at] = true;
            todo.extend([(a, at), (at, b)]);
        }
    }
    p.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}
