//! Puts what a script made in its place: below each other, beside each other, and
//! on pages. Which rows and lines stay together is told in docs/BREAKS.md.
use lilavati_core::art::line_tops;
use lilavati_core::editor::Editor;
use lilavati_core::json::Json;
use lilavati_core::model::{Flowing, Kind, Node, Paging, TableView};
use std::collections::HashMap;
use std::rc::Rc;

/// The document with everything in its place, on the screen or on paper.
pub(crate) fn arranged(ed: &mut Editor, mut j: Json, t: &Json, paper: bool, lines: &mut Vec<(u32, u32)>) -> Json {
    // Heights are known once everything has been drawn.
    let mut place = Place { ed, paper, at: HashMap::new(), parts: vec![], dx: 0.0, shift: HashMap::new(), rules: vec![] };
    let (count, tall) = place.pages(t);
    let (at, mut parts, shift, rules) = (place.at, place.parts, place.shift, place.rules);
    // Copies are made of an element that has been moved already.
    parts.iter_mut().for_each(|p| p.dx -= shift.get(&p.of).unwrap_or(&0.0));
    if let Json::Obj(o) = &mut j {
        for (k, v) in o.iter_mut() {
            match (&**k, v) {
                ("nodes", Json::Arr(a)) => {
                    for n in a.iter_mut() {
                    if let (Some(id), Json::Obj(o)) = (n.get("id").and_then(Json::num), &mut *n) {
                        if let Some((y, h)) = at.get(&(id as u32)) {
                            o.retain(|(k, _)| k != "y" && k != "h");
                            o.push(("y".into(), Json::from(*y)));
                            o.push(("h".into(), Json::from(*h)));
                        }
                        if let Some(dx) = shift.get(&(id as u32)).filter(|d| **d != 0.0) {
                            o.iter_mut().filter(|(k, _)| k == "x").for_each(|(_, v)| *v = Json::from(v.num().unwrap_or(0.0) as f32 + dx));
                        }
                    }
                    }
                    for (i, (x, y)) in rules.iter().enumerate() {
                        a.push(Json::obj().with("id", (1u32 << 27) + i as u32).with("kind", "rect").with("x", *x).with("y", *y).with("w", 90.0f32).with("h", 0.8f32).with("fill", "#9aa0aa"));
                    }
                    divided(a, &parts, lines);
                    // Lists of contents say on which page each heading is.
                    let on = |id: u32| at.get(&id).map(|p| ((p.0 + 1.0) / ed.doc.page.stride()) as u32 + 1);
                    for n in a.iter_mut() {
                        let Json::Obj(o) = n else { continue };
                        for (k, v) in o.iter_mut() {
                            let Json::Str(s) = v else { continue };
                            if k == "link" {
                                if let Some(p) = s.strip_prefix('#').and_then(|s| s.parse().ok()).and_then(|n: u32| n.checked_sub(1_000_000)).and_then(|id| Some((on(id)?, id))) {
                                    *v = Json::from(format!("#{}:{}", p.0, p.1));
                                }
                            } else if k == "text" && s.contains("](#1") {
                                // Links in the middle of words lead to an element too.
                                let mut out = String::new();
                                let mut rest = &**s;
                                while let Some((a, b)) = rest.split_once("](#1") {
                                    let n = b.find(')').unwrap_or(0);
                                    out += a;
                                    match b[..n].parse::<u32>().ok().filter(|_| n == 6).and_then(|id| Some((on(id)?, id))) {
                                        Some((p, id)) => out += &format!("](#{p}:{id}"),
                                        None => { out += "](#1"; out += &b[..n]; }
                                    }
                                    rest = &b[n..];
                                }
                                *v = Json::from(out + rest);
                            } else if k == "text" {
                                if let Some(p) = s.strip_prefix('\u{e000}').and_then(|n| n.parse().ok()).and_then(on) {
                                    *v = Json::from(p.to_string());
                                }
                            }
                        }
                    }
                }
                ("page", Json::Obj(p)) => {
                    p.retain(|(k, _)| k != "count" && (k != "h" || tall.is_none()));
                    p.push(("count".into(), Json::from(count)));
                    if let Some(h) = tall {
                        p.push(("h".into(), Json::from(h)));
                    }
                }
                _ => {}
            }
        }
    }
    j
}

/// Give each part of a divided element its own copy of it.
fn divided(nodes: &mut Vec<Json>, parts: &[Part], lines: &mut Vec<(u32, u32)>) {
    let mut spare = 1 << 28;
    let mut out = Vec::with_capacity(nodes.len() + parts.len());
    for n in nodes.drain(..) {
        let id = n.get("id").and_then(Json::num).unwrap_or(-1.0);
        let mut own = parts.iter().filter(|p| p.of as f64 == id).peekable();
        if own.peek().is_none() {
            out.push(n);
            continue;
        }
        let line = lines.iter().find(|l| l.0 as f64 == id).map(|l| l.1);
        for p in own {
            let Json::Obj(mut o) = n.clone() else { continue };
            o.retain(|(k, _)| !["y", "h", "cut"].contains(&&**k));
            if p.dx != 0.0 {
                o.iter_mut().filter(|(k, _)| k == "x").for_each(|(_, v)| *v = Json::from(v.num().unwrap_or(0.0) as f32 + p.dx));
            }
            o.push(("y".into(), Json::from(p.y)));
            o.push(("h".into(), Json::from(p.h)));
            o.push(("cut".into(), Json::Arr(p.cut.map(Json::from).to_vec())));
            if p.lines != [0; 2] {
                o.push(("lines".into(), Json::Arr(p.lines.map(|n| Json::from(n as f32)).to_vec())));
            }
            if p.cut[0] > 0.0 || p.lines[0] > 0 {
                spare += 1;
                o.retain(|(k, _)| k != "id");
                o.push(("id".into(), Json::from(spare)));
                lines.extend(line.map(|l| (spare, l)));
            }
            out.push(Json::Obj(o));
        }
    }
    *nodes = out;
}

/// Room between the text and the notes at the foot of a page.
const FOOT: f32 = 18.0;

struct Place<'a> {
    ed: &'a mut Editor,
    paper: bool,
    /// Where each element goes: y and height.
    at: HashMap<u32, (f32, f32)>,
    parts: Vec<Part>,
    /// How far right the column is that is being filled, and what is in others than the first.
    dx: f32,
    shift: HashMap<u32, f32>,
    /// Lines above notes.
    rules: Vec<(f32, f32)>,
}
/// Where the next thing goes: page, column, how far down; where columns begin
/// there and how far they reached; the notes for its foot and their height.
struct Spot {
    n: u32,
    c: usize,
    y: f32,
    top: f32,
    low: f32,
    /// Whether this page began because the last one was full.
    full: bool,
    feet: Vec<usize>,
    foot: f32,
}
fn num(j: &Json, k: &str) -> Option<f32> {
    j.get(k).and_then(Json::num).map(|v| v as f32)
}
fn items(j: &Json) -> &[Json] {
    j.get("items").and_then(Json::arr).unwrap_or(&[])
}

impl Place<'_> {
    fn natural(&mut self, id: u32, asked: Option<f32>) -> f32 {
        let Some(n) = self.ed.doc.node(id) else { return 0.0 };
        match (&n.kind, asked) {
            (Kind::Text(_), _) => n.h,
            (_, Some(h)) => h,
            (Kind::Table(t), _) => {
                let (t, w) = (t.clone(), n.w);
                self.ed.table_height(&t, w)
            }
            (Kind::Chart(_), _) => 260.0,
            (Kind::Image { asset }, _) => self.ed.doc.assets.get(*asset as usize).and_then(|a| lilavati_core::image::size(&lilavati_core::image::base64(a.split_once(",")?.1))).map_or(200.0, |(w, h)| n.w * h as f32 / w.max(1) as f32),
            (Kind::Html(_), _) => n.h,
            (Kind::Video { .. }, _) => n.w * 9.0 / 16.0,
            _ => n.h,
        }
    }
    /// Whether it isn't there at all: only for the screen, or only for paper.
    fn hidden(&self, t: &Json) -> bool {
        let own = || num(t, "n").and_then(|n| self.ed.doc.node(n as u32)).is_some_and(|n| n.on != 0 && (n.on == 2) != self.paper);
        match t.get("k").and_then(Json::str) {
            Some("row" | "column") => !items(t).is_empty() && items(t).iter().all(|c| self.hidden(c)),
            Some("node" | "card") => own(),
            _ => false,
        }
    }
    /// Put something at `y` and say how tall it is.
    fn put(&mut self, t: &Json, y: f32) -> f32 {
        let id = num(t, "n").unwrap_or(0.0) as u32;
        match t.get("k").and_then(Json::str) {
            Some("space") => num(t, "h").unwrap_or(0.0),
            Some("column") => self.stack(t, y),
            Some("card") => {
                let pad = num(t, "pad").unwrap_or(0.0);
                let h = (self.stack(t, y + pad) + 2.0 * pad).max(num(t, "h").unwrap_or(0.0));
                self.at.insert(id, (y, h));
                self.shift.insert(id, self.dx);
                h
            }
            Some("row") => {
                let hs: Vec<f32> = items(t).iter().map(|i| { let h = self.put(i, y); if self.hidden(i) { 0.0 } else { h } }).collect();
                let tall = hs.iter().copied().fold(0.0, f32::max);
                let align = t.get("align").and_then(Json::str).unwrap_or("top");
                for (i, h) in items(t).iter().zip(hs) {
                    if i.get("k").and_then(Json::str) == Some("card") {
                        // Cards side by side end on one line.
                        self.at.insert(num(i, "n").unwrap_or(0.0) as u32, (y, tall));
                    } else if align != "top" {
                        self.put(i, y + (tall - h) * if align == "bottom" { 1.0 } else { 0.5 });
                    }
                }
                tall
            }
            Some("node") => {
                let h = self.natural(id, num(t, "h"));
                self.at.insert(id, (y, h));
                self.shift.insert(id, self.dx);
                h
            }
            _ => 0.0,
        }
    }
    fn stack(&mut self, t: &Json, y: f32) -> f32 {
        let gap = num(t, "gap").unwrap_or(0.0);
        let mut at = y;
        let mut some = false;
        for c in items(t) {
            if self.hidden(c) {
                self.put(c, at);
                continue;
            }
            if some {
                at += gap + num(c, "before").unwrap_or(0.0);
            }
            some = true;
            at += self.put(c, at);
        }
        at - y
    }
    fn node(&self, t: &Json) -> Option<&Node> {
        is(t, "node").then(|| self.ed.doc.node(num(t, "n").unwrap_or(0.0) as u32)).flatten()
    }
    /// Everything on the page in order, with the space above it. Columns that
    /// may be divided, or are taller than a page, are taken apart.
    fn steps<'t>(&mut self, t: &'t Json, gap: f32, room: f32, to: &mut Vec<Step<'t>>) {
        for (i, c) in items(t).iter().enumerate() {
            let above = if i > 0 { num(t, "gap").unwrap_or(0.0) } else { gap } + num(c, "before").unwrap_or(0.0);
            if self.hidden(c) {
                // It stands somewhere, but takes no room and has no wishes.
                to.push(Step { t: c, gap: 0.0, h: 0.0, new: Side::No, stick: None, after: Side::No, keep: true, feet: None });
                continue;
            }
            let h = self.put(c, 0.0);
            let from = to.len();
            let keep = c.get("keep").and_then(Json::bool);
            if is(c, "column") && !items(c).is_empty() && (keep == Some(false) || h > room) {
                self.steps(c, above, room, to);
            } else {
                // A small table or piece of HTML looks better whole.
                let (mut small, mut new, mut after) = (false, Side::No, Side::No);
                match self.node(c).map(|n| &n.kind) {
                    Some(Kind::Table(_)) => small = h < room / 3.0,
                    Some(Kind::Html(w)) => {
                        let must = &w.paging.must;
                        small = h < room / 3.0 && !must.iter().any(|y| *y > 1.0 && *y < h - 1.0);
                        new = if must.iter().any(|y| *y <= 1.0) { Side::Any } else { new };
                        after = if must.iter().any(|y| *y >= h - 1.0) { Side::Any } else { after };
                    }
                    _ => {}
                }
                to.push(Step { t: c, gap: above, h, new, stick: None, after, keep: keep.unwrap_or(small), feet: None });
            }
            if let (Some(first), Some(new)) = (to.get_mut(from), asks(c)) {
                first.new = Side::of(new);
            }
            if let Some(last) = to.last_mut() {
                last.feet = c.get("feet").and_then(Json::arr).or(last.feet);
                last.stick = c.get("stay").and_then(Json::bool).or(last.stick);
                if let Some(a) = c.get("after") {
                    last.after = Side::of(a);
                }
            }
        }
    }
    /// Where a text or HTML may end on one page and go on, on the next.
    fn breaks(&mut self, s: &Step) -> Breaks {
        let mut out = Breaks::default();
        let least = |k: &str| num(s.t, k).unwrap_or(2.0).max(1.0) as usize;
        if !s.keep && self.node(s.t).is_some_and(|n| n.rot == 0.0 && matches!(&n.kind, Kind::Text(t) if t.md)) {
            let id = num(s.t, "n").unwrap_or(0.0) as u32;
            [out.good, out.any] = self.ed.text_stops(id, least("orphans"), least("widows"));
            return out;
        }
        let Some(n) = self.node(s.t).filter(|n| !s.keep && n.rot == 0.0) else { return out };
        match &n.kind {
            Kind::Text(_) => {
                let all = line_tops(&n.art, true);
                let lines = all.len() + 1;
                let good = line_tops(&n.art, false);
                out.good = all.iter().enumerate().filter(|(i, y)| i + 1 >= least("orphans") && lines - i > least("widows") && good.contains(y)).map(|(_, y)| *y).collect();
                out.any = all;
            }
            Kind::Html(h) if n.is_drawn() && h.paper.is_empty() => {
                let p = &h.paging;
                let mut all: Vec<f32> = line_tops(&n.art, true).into_iter().chain(p.can.iter().copied()).filter(|y| *y > 1.0 && *y < s.h - 1.0).collect();
                all.sort_by(f32::total_cmp);
                out.good = all.iter().copied().filter(|y| p.good(*y)).collect();
                out.any = all;
                out.must = p.must.iter().copied().filter(|y| *y > 1.0 && *y < s.h - 1.0).collect();
                out.must.sort_by(f32::total_cmp);
                out.paging = h.paging.clone();
            }
            _ => {}
        }
        if !out.any.is_empty() || matches!(n.kind, Kind::Html(_)) {
            out.lines = n.art.iter().filter_map(|m| if let lilavati_core::art::Prim::Text { y, size, .. } = &m.prim { Some([y - size * 0.3, y + size * 0.2]) } else { None }).collect();
        }
        out
    }
    fn table(&self, s: &Step) -> Option<TableView> {
        match self.node(s.t).map(|n| &n.kind) {
            Some(Kind::Table(t)) if !t.clip && !s.keep => Some(t.clone()),
            _ => None,
        }
    }
    /// The least of it that can stand at the bottom of a page.
    fn least(&mut self, s: &Step) -> f32 {
        if let Some(t) = self.table(s) {
            let w = self.node(s.t).map_or(0.0, |n| n.w);
            return s.h.min(self.ed.table_begins(&t, w));
        }
        let b = self.breaks(s);
        b.good.iter().chain(b.must.first()).copied().fold(s.h, f32::min)
    }
    /// Fill pages from top to bottom. Gives their number, and the height of a
    /// page that is as tall as its content.
    ///
    /// The rules are those of word processors and of CSS: something may begin
    /// a new page, stay with what follows, or stay in one piece. A text leaves
    /// at least two lines on each side. When not all of it is possible, what
    /// follows is let go first, then the wish to stay in one piece.
    fn pages(&mut self, t: &Json) -> (u32, Option<f32>) {
        let (count, tall, used) = self.fill(t, 1.0);
        let few = |used: f32| used < 0.2;
        if t.get("snug").and_then(Json::bool) != Some(true) || count < 2 || !few(used) {
            return (count, tall);
        }
        // A last page with a few lines only: a little less space may save it.
        for k in [0.9, 0.8, 0.7, 0.6] {
            self.clear();
            let (n, tall, _) = self.fill(t, k);
            if n < count {
                return (n, tall);
            }
        }
        self.clear();
        let (count, tall, _) = self.fill(t, 1.0);
        (count, tall)
    }
    fn clear(&mut self) {
        (self.at, self.shift) = Default::default();
        self.parts.clear();
        self.rules.clear();
        self.dx = 0.0;
    }
    /// With spaces so many times as large. Also says how much of the last page is used.
    fn fill(&mut self, t: &Json, spaces: f32) -> (u32, Option<f32>, f32) {
        let page = self.ed.doc.page;
        // The one above, and those beside and below if they differ.
        let margin = num(t, "margin").unwrap_or(0.0);
        let (below, sides) = (num(t, "below").unwrap_or(margin), num(t, "sides").unwrap_or(2.0 * margin));
        let paged = page.flow == Flowing::Pages;
        let (end, room) = (page.h - below, page.h - margin - below);
        let mut steps = vec![];
        self.steps(t, 0.0, if paged { room } else { f32::MAX }, &mut steps);
        for s in steps.iter_mut() {
            // What can't be on one page has to be divided.
            s.keep &= s.h <= room;
            s.gap *= spaces;
        }
        // A short note below a heading belongs to it.
        for i in 1..steps.len() {
            let short = steps[i].h < 50.0 && self.node(steps[i].t).is_some_and(|n| matches!(n.kind, Kind::Text(_)));
            if steps[i].stick.is_none() {
                let near = i > 1 && steps[i - 1].stick == Some(true) && steps[i - 2].stick == Some(true) && !is_head(&steps[i - 1], self);
                steps[i].stick = Some(short && steps[i - 1].stick == Some(true) && !near && steps.get(i + 1).is_some_and(|n| n.stick != Some(true)));
            }
        }
        let feet = t.get("feet").and_then(Json::arr).unwrap_or(&[]);
        let cols = num(t, "columns").unwrap_or(1.0).max(1.0) as usize;
        let apart = num(t, "apart").unwrap_or(24.0);
        let stride = (page.w - sides + apart) / cols as f32;
        let gap = num(t, "gap").unwrap_or(0.0);
        let mut at = Spot { n: 0, c: 0, y: margin, top: margin, low: margin, full: false, feet: vec![], foot: 0.0 };
        let mut tall = 0.0f32;
        for i in 0..steps.len() {
            let s = steps[i];
            let new = if is(s.t, "break") { Side::of(s.t.get("side").unwrap_or(&Json::Bool(true))) } else if i > 0 && steps[i - 1].after != Side::No { steps[i - 1].after } else { s.new };
            // Nothing comes before the first page, except for the side it is on.
            if new != Side::No && (i > 0 || new != Side::Any) {
                tall = tall.max(at.y);
                if at.y > at.top || at.c > 0 || at.top > margin || at.full || is(s.t, "break") {
                    self.feet(&mut at, feet, end, stride);
                    at = Spot { n: at.n + 1, c: 0, y: margin, top: margin, low: margin, full: false, feet: at.feet, foot: 0.0 };
                }
                if new == Side::Right && at.n % 2 == 1 || new == Side::Left && at.n % 2 == 0 {
                    at.n += 1;
                }
                at.full = false;
            }
            if is(s.t, "break") {
                continue;
            }
            if self.hidden(s.t) {
                self.dx = at.c as f32 * stride;
                self.set(s.t, page.rect(at.n).y0 + at.y);
                continue;
            }
            if is(s.t, "space") {
                // Space between things is lost where a page ends.
                if !at.full || at.y > at.top {
                    at.y += if at.y > at.top { s.gap } else { 0.0 } + s.h;
                }
                continue;
            }
            // Something as wide as the page goes below all columns.
            let wide = cols > 1 && s.t.get("wide").is_some();
            if wide && (at.c > 0 || at.y > at.top) {
                at.y = at.y.max(at.low);
                at.c = 0;
            }
            if at.y > at.top || wide && at.top > margin {
                at.y += s.gap;
            }
            let notes: Vec<usize> = s.feet.map_or(vec![], |f| f.iter().filter_map(|n| Some(n.num()? as usize - 1)).collect());
            if !paged {
                self.set(s.t, page.rect(at.n).y0 + at.y);
                at.y += s.h;
                at.feet.extend(notes);
                continue;
            }
            let below: f32 = notes.iter().filter_map(|f| feet.get(*f)).map(|f| self.put(f, 0.0) + 3.0).sum::<f32>() + if at.foot == 0.0 && !notes.is_empty() { FOOT } else { 0.0 };
            let limit = |at: &Spot| end - at.foot;
            let fits = at.y + self.together(&steps, i, room) + below.min(room / 3.0) <= limit(&at) + 0.5;
            if (at.y > at.top || wide && at.top > margin) && !fits {
                self.next(&mut at, feet, end, cols, margin, stride);
            }
            self.dx = at.c as f32 * stride;
            let breaks = self.breaks(&s);
            if at.y + s.h + below.min(room / 3.0) <= limit(&at) + 0.5 && breaks.must.is_empty() {
                self.set(s.t, page.rect(at.n).y0 + at.y);
                at.y += s.h;
                if !notes.is_empty() {
                    at.foot += below;
                    at.feet.extend(notes);
                }
                if wide {
                    (at.top, at.low) = (at.y + gap, at.y + gap);
                    at.y = at.top;
                }
                continue;
            }
            // It goes on, on the next page.
            let table = self.table(&s);
            let id = num(s.t, "n").unwrap_or(0.0) as u32;
            let (w, mut from, mut skip) = (self.ed.doc.node(id).map_or(0.0, |n| n.w), 0.0f32, 0u32);
            let mut parts: Vec<Part> = vec![];
            loop {
                let left = limit(&at) - at.y;
                let mut lines = [skip, 0];
                let (to, h, more) = if let Some(t) = &table {
                    let part = TableView { cut: [from, 0.0], lines, ..t.clone() };
                    let (to, rest, h) = self.ed.table_ends(&part, w, left);
                    // Part of a row stands here, and it goes on with the same one.
                    skip = rest as u32;
                    lines[1] = skip;
                    (to.map_or(0.0, |t| t as f32), h, to.is_some())
                } else {
                    let extra = breaks.paging.head(from).map_or(0.0, |h| h[2]);
                    let to = breaks.next(from, left - extra, s.h);
                    (to, (if to > 0.0 { breaks.paging.end(to).max(from + 1.0) } else { s.h }) - from + extra, to > 0.0)
                };
                parts.push(Part { of: id, cut: [from, if lines[1] > 0 { to + 1.0 } else { to }], lines, y: page.rect(at.n).y0 + at.y, h, dx: self.dx });
                at.y += h;
                if !more {
                    break;
                }
                from = to;
                self.next(&mut at, feet, end, cols, margin, stride);
                self.dx = at.c as f32 * stride;
            }
            if !notes.is_empty() {
                // Where its last lines are, or on the page after that.
                at.feet.extend(notes);
                at.foot = if at.y + below <= end - at.foot { at.foot + below } else { at.foot };
            }
            if parts.len() > 1 {
                self.at.insert(id, (parts[0].y, parts[0].h));
                self.shift.insert(id, parts[0].dx);
                self.parts.extend(parts);
            } else {
                self.set(s.t, parts[0].y);
            }
        }
        if paged {
            while !at.feet.is_empty() {
                let left = at.feet.len();
                self.feet(&mut at, feet, end, stride);
                if at.feet.len() == left {
                    at.feet.clear();
                } else if !at.feet.is_empty() {
                    at = Spot { n: at.n + 1, c: 0, y: margin, top: margin, low: margin, full: true, feet: at.feet, foot: 0.0 };
                }
            }
        } else if !at.feet.is_empty() {
            at.y += 20.0;
            for f in std::mem::take(&mut at.feet) {
                let Some(f) = feet.get(f) else { continue };
                at.y += self.put(f, page.rect(at.n).y0 + at.y) + 3.0;
            }
        }
        let used = if at.c > 0 { 1.0 } else { (at.y.max(at.low) - margin) / room };
        let tall = tall.max(at.y) + below;
        (at.n + 1, (!paged && page.flow == Flowing::Taller).then_some(tall.max(page.h * 0.4)), used)
    }
    /// On to the next column or page.
    fn next(&mut self, at: &mut Spot, feet: &[Json], end: f32, cols: usize, margin: f32, stride: f32) {
        self.feet(at, feet, end, stride);
        at.low = at.low.max(at.y);
        if at.c + 1 < cols {
            at.c += 1;
            at.y = at.top;
        } else {
            (at.n, at.c, at.y, at.top, at.low) = (at.n + 1, 0, margin, margin, margin);
        }
        (at.full, at.foot) = (true, 0.0);
    }
    /// Put the notes at the foot of this page. Those that don't fit wait.
    fn feet(&mut self, at: &mut Spot, feet: &[Json], end: f32, stride: f32) {
        if at.feet.is_empty() {
            return;
        }
        self.dx = at.c as f32 * stride;
        let top = self.ed.doc.page.rect(at.n).y0;
        let all: Vec<(usize, f32)> = at.feet.iter().filter(|f| **f < feet.len()).map(|f| (*f, self.put(&feet[*f], 0.0) + 3.0)).collect();
        let (mut sum, mut n) = (FOOT, 0);
        for (_, h) in &all {
            if at.y + sum + h > end + 0.5 && (n > 0 || at.y > at.top) {
                break;
            }
            sum += h;
            n += 1;
        }
        let mut y = end - sum + FOOT;
        for (k, (f, h)) in all.iter().take(n).enumerate() {
            self.put(&feet[*f], top + y);
            if k == 0 {
                // A short line above the first.
                self.rules.push((num(&feet[*f], "x").unwrap_or(0.0) + self.dx, top + y - FOOT * 0.45));
            }
            y += h;
        }
        at.feet = all[n..].iter().map(|f| f.0).collect();
    }
    fn set(&mut self, t: &Json, y: f32) {
        self.put(t, y);
    }
    /// How much has to fit for step `i` to begin here: itself, and what it stays with.
    fn together(&mut self, steps: &[Step], i: usize, room: f32) -> f32 {
        let least = self.least(&steps[i]);
        let mut sum = 0.0;
        for (k, s) in steps.iter().enumerate().skip(i) {
            sum += if k > i { s.gap } else { 0.0 };
            let ends = steps.get(k + 1).is_none_or(|n| is(n.t, "break") || n.new != Side::No) || s.after != Side::No;
            if s.stick != Some(true) || ends {
                sum += if k == i { least } else { self.least(s) };
                return if sum > room { least } else { sum };
            }
            sum += s.h;
            if sum > room {
                return least;
            }
        }
        sum
    }
}
/// Whether it begins a page, or what comes first in it does.
fn asks(c: &Json) -> Option<&Json> {
    c.get("newpage").or_else(|| items(c).first().filter(|_| is(c, "column")).and_then(asks))
}
fn is(c: &Json, k: &str) -> bool {
    c.get("k").and_then(Json::str) == Some(k)
}
fn is_head(s: &Step, p: &Place) -> bool {
    s.h > 0.0 && p.node(s.t).is_some_and(|n| matches!(&n.kind, Kind::Text(t) if t.face.bold))
}

/// Which page something begins on.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Side {
    No,
    Any,
    /// In a book, the first page is on the right.
    Left,
    Right,
}
impl Side {
    fn of(j: &Json) -> Side {
        match j.str() {
            Some("left") => Side::Left,
            Some("right") => Side::Right,
            None if j.bool() != Some(true) => Side::No,
            _ => Side::Any,
        }
    }
}
/// Something on its way to a page.
#[derive(Clone, Copy)]
struct Step<'t> {
    t: &'t Json,
    /// Space above, unless it begins the page.
    gap: f32,
    h: f32,
    new: Side,
    after: Side,
    /// Whether it goes along with the next.
    stick: Option<bool>,
    keep: bool,
    /// Numbers of its notes.
    feet: Option<&'t [Json]>,
}
/// Places in one element where a page can end.
#[derive(Default)]
struct Breaks {
    good: Vec<f32>,
    /// Those that are left when none of the good ones will do.
    any: Vec<f32>,
    must: Vec<f32>,
    paging: Rc<Paging>,
    /// Middle and foot of each line of words.
    lines: Vec<[f32; 2]>,
}
impl Breaks {
    /// Where a part that begins at `from` ends, if not at the end of it all.
    fn next(&self, from: f32, room: f32, h: f32) -> f32 {
        let must = self.must.iter().copied().find(|y| *y > from + 1.0).unwrap_or(h);
        if self.paging.end(must) - from <= room + 0.5 {
            return if must < h { must } else { 0.0 };
        }
        let last = |of: &[f32]| of.iter().rev().copied().find(|y| *y > from + 1.0 && self.paging.end(*y) - from <= room + 0.5);
        last(&self.good).or_else(|| last(&self.any)).unwrap_or_else(|| {
            // Lines stand side by side in different heights, as in the cells of a tall row.
            // Those that don't fit go on; those beside them stay.
            let end = from + room;
            let cut = self.lines.iter().filter(|l| l[0] < end && l[1] > end).map(|l| l[0] - 0.1).fold(end, f32::min);
            if cut > from + 8.0 && cut < h { cut } else { 0.0 }
        })
    }
}
/// Part of a text or table that goes over several pages.
struct Part {
    of: u32,
    cut: [f32; 2],
    /// Of a table, when a row is divided.
    lines: [u32; 2],
    y: f32,
    h: f32,
    dx: f32,
}
