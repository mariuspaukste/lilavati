//! The still version of web content. Everyday HTML and CSS is laid out here,
//! so it looks the same on the page and in a PDF. Anything else sets
//! `foreign`: the web page then runs the real thing in a frame, and paper gets
//! the best stand-in we can draw. `tests/html.mjs` holds it against Chrome.
mod boxes;
mod stand;
mod style;
mod table;

use crate::art::{label, place, Ink, Mark, Prim};
use crate::css::{length, rules, Rule};
use crate::dom::{parse, El, Item, BLOCKS};
use crate::font::Face;
use crate::image::{base64, size};
use crate::lang::Lang;
use crate::model::*;
use crate::rich::{set_lines, Bit, Column, Look, Skin, Tall, Thing};
use std::collections::HashMap;
use std::rc::Rc;
use style::{Place, Role, Shape, Show, Style, White};

pub use stand::qr;
pub(crate) use stand::{film, note};

/// Boxes of one page that are laid out at most, measuring included.
const MAX: u32 = 400_000;
/// Room without end, for finding out how wide something would like to be.
const ENDLESS: f32 = 1e5;

struct Page<'a> {
    assets: &'a mut Vec<Rc<str>>,
    paper: Option<Rc<Lang>>,
    lang: String,
    rules: Vec<Rule>,
    foreign: bool,
    paging: Paging,
    /// Above zero while measuring, and inside of what is side by side.
    quiet: u32,
    /// Measuring: nothing is moved to the middle or to the right.
    loose: bool,
    work: u32,
    skins: usize,
    /// How wide things want to be, and boxes in rows that were laid out
    /// before. Without them boxes inside boxes take twice as long each time.
    sizes: HashMap<(*const El, u32, bool), f32>,
    done: HashMap<Key, Done>,
    /// What has a place of its own, until the box that it is placed in is known.
    apart: Vec<Apart<'a>>,
    /// Where the content of the box begins that is laid out now.
    here: [f32; 2],
}
struct Apart<'a> { e: &'a El, st: Style, path: Vec<&'a El>, at: [f32; 2] }
type Key = (*const El, [u32; 5], bool);
type Done = (Rc<Vec<Mark>>, Took);

/// What HTML looks like without a browser.
pub(crate) struct Still {
    pub art: Vec<Mark>,
    pub height: f32,
    /// Whether a browser would show more than this.
    pub foreign: bool,
    pub paging: Rc<Paging>,
}

/// Margins that meet: the largest above zero and the largest below count.
#[derive(Clone, Copy, Default, Debug)]
struct Gap(f32, f32);
impl Gap {
    fn of(v: f32) -> Gap {
        Gap(v.max(0.0), v.min(0.0))
    }
    fn and(self, o: Gap) -> Gap {
        Gap(self.0.max(o.0), self.1.min(o.1))
    }
    fn size(self) -> f32 {
        self.0 + self.1
    }
}
/// What something took: its height, the margin that is still open below it,
/// and how far right it reaches.
#[derive(Clone, Copy, Default)]
struct Took {
    h: f32,
    below: Gap,
    right: f32,
}
/// Where a box goes. With `h` it is that tall, whatever is in it.
#[derive(Clone, Copy)]
struct Spot {
    x: f32,
    y: f32,
    w: f32,
    h: Option<f32>,
}

/// Lays out a page, or remembers it: a long one is asked for again by each
/// sheet of paper that a part of it stands on.
/// How tall HTML is at a width, as a page draws it.
pub fn high(html: &str, w: f32, paper: Option<Rc<Lang>>) -> f32 { still(html, w, Color(0xff), paper, &mut vec![]).height }
pub(crate) fn still(html: &str, w: f32, ink: Color, paper: Option<Rc<Lang>>, assets: &mut Vec<Rc<str>>) -> Rc<Still> {
    type Known = (String, f32, Color, Option<Rc<Lang>>, Rc<Still>, u32);
    thread_local!(static LAST: std::cell::RefCell<Vec<Known>> = const { std::cell::RefCell::new(vec![]) });
    let same = |a: &Option<Rc<Lang>>, b: &Option<Rc<Lang>>| match (a, b) { (Some(a), Some(b)) => Rc::ptr_eq(a, b) || a.code == b.code, (None, None) => true, _ => false };
    let known = LAST.with_borrow(|l| l.iter().find(|k| k.1 == w && k.2 == ink && k.0 == html && k.5 == crate::fonts::rev() && same(&k.3, &paper)).map(|k| k.4.clone()));
    if let Some(s) = known {
        return s;
    }
    let had = assets.len();
    let s = Rc::new(laid_out(html, w, ink, paper.clone(), assets));
    // Pictures have numbers that mean something else in another document.
    if assets.len() == had && !s.art.iter().any(|m| matches!(m.prim, Prim::Image { .. })) {
        LAST.with_borrow_mut(|l| {
            l.truncate(23);
            l.insert(0, (html.into(), w, ink, paper, s.clone(), crate::fonts::rev()));
        });
    }
    s
}
fn laid_out(html: &str, w: f32, ink: Color, paper: Option<Rc<Lang>>, assets: &mut Vec<Rc<str>>) -> Still {
    let root = parse(html);
    let lang = root.els().find(|e| e.tag == "html").and_then(|e| e.get("lang")).unwrap_or("en").to_string();
    let mut p = Page { assets, paper, lang, rules: vec![], foreign: false, paging: Paging::default(), quiet: 0, loose: false, work: 0, skins: 0, sizes: HashMap::new(), done: HashMap::new(), apart: vec![], here: [0.0; 2] };
    p.collect(&root, w);
    p.rules.sort_by_key(|r| r.weight);
    let base = Style {
        look: Look::new(Face::default(), 16.0, ink), align: 0, tall: Tall::Times(1.4), white: White { spaces: false, ends: false, wraps: true },
        caps: 0, wrap: if crate::fonts::like() > 0 { crate::rich::Wrap::Plain } else { Default::default() }, mark: "disc".into(), lines: [2, 2], vars: Rc::new(vec![]), hyphens: false, joint: None, spacing: None, under: false, hollow: false, rtl: false,
    };
    let (base, _) = p.style(&El { tag: "html".into(), ..El::default() }, &base, w, &[]);
    // Without a body of its own, what is said about the body holds for all of it.
    let whole = root.els().any(|e| e.tag == "body" || e.tag == "html");
    let base = if whole { base } else { p.style(&El { tag: "body".into(), ..El::default() }, &base, w, &[]).0 };
    let mut art = vec![];
    // Margins vanish at the edges of the page.
    let took = p.fill(&root, &base, Spot { x: 0.0, y: 0.0, w, h: None }, [true, true], &mut art, &mut vec![&root]);
    p.placed(0, [0.0, 0.0, w, took.h], 0, &mut art);
    Still { art, height: took.h, foreign: p.foreign, paging: Rc::new(p.paging) }
}

/// The text of an SVG that stands in an address.
fn drawing(src: &str) -> Option<String> {
    let (kind, data) = src.strip_prefix("data:image/svg+xml")?.split_once(',')?;
    if kind.contains("base64") {
        return String::from_utf8(base64(data)).ok();
    }
    let (b, mut out, mut i) = (data.as_bytes(), vec![], 0);
    while i < b.len() {
        match data.get(i + 1..i + 3).filter(|_| b[i] == b'%').and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(c) => { out.push(c); i += 3; }
            None => { out.push(b[i]); i += 1; }
        }
    }
    String::from_utf8(out).ok()
}
pub(crate) fn shift(m: &mut [Mark], dx: f32, dy: f32) {
    if dx != 0.0 || dy != 0.0 {
        let mut n = crate::props::blank("rect").unwrap();
        (n.x, n.y) = (dx, dy);
        m.iter_mut().for_each(|m| *m = place(m, &n));
    }
}

/// What browsers put in a line like a letter, unless it is told to be a block.
const THINGS: [&str; 6] = ["img", "svg", "button", "input", "select", "textarea"];
/// What gets a place of its own.
const FILMS: [&str; 8] = ["video", "audio", "iframe", "canvas", "object", "embed", "progress", "meter"];

impl<'a> Page<'a> {
    fn collect(&mut self, e: &El, w: f32) {
        for k in e.els() {
            if k.tag == "style" {
                let media = k.get("media").map_or(String::new(), |m| format!("@media {m} {{"));
                self.foreign |= rules(&(media + &k.text()), w, self.paper.is_some(), &mut self.rules);
            } else {
                self.collect(k, w);
            }
        }
    }

    /// The margin above a box, with those of what is inside that reach out of it.
    fn above(&mut self, e: &'a El, st: &Style, b: &Shape, w: f32, path: &mut Vec<&'a El>) -> Gap {
        let mut gap = Gap::of(b.margin[0]);
        if !b.open()[0] || solid(e) || b.role == Role::Table || e.tag == "hr" || path.len() > 60 {
            return gap;
        }
        path.push(e);
        for k in &e.kids {
            match k {
                Item::Text(t) if t.trim_matches(|c: char| c.is_ascii_whitespace()).is_empty() => {}
                Item::Text(_) => break,
                Item::El(k) => {
                    let (s, b) = self.style(k, st, w, path);
                    if b.show == Show::None || b.place == Place::Apart {
                        continue;
                    }
                    if b.within || b.show == Show::Inline && !self.holds_blocks(k) {
                        break;
                    }
                    gap = gap.and(self.above(k, &s, &b, w, path));
                    // Of an empty one, the margin below joins too.
                    if !hollow(k, &b) {
                        break;
                    }
                    gap = gap.and(Gap::of(b.margin[2]));
                }
            }
        }
        path.pop();
        gap
    }

    /// A box with everything in it. Its margins are left to the caller.
    #[allow(clippy::too_many_arguments)]
    fn boxed(&mut self, e: &'a El, st: &Style, b: &Shape, at: Spot, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> Took {
        self.work += 1;
        if self.work > MAX {
            return Took::default();
        }
        let from = out.len();
        if b.role == Role::Table {
            let took = self.fitting(e, st, b, at, out, path);
            if b.opacity < 1.0 {
                faded(&mut out[from..], b.opacity);
            }
            return took;
        }
        let (edge, pad) = (b.border.map(|e| e.0), b.pad);
        let sides = b.sides();
        let high = at.h.or(b.high());
        let inside = Spot { x: at.x + pad[3] + edge[3], y: at.y + pad[0] + edge[0], w: (at.w - sides[0]).max(1.0), h: high.map(|h| (h - sides[1]).max(0.0)) };
        let mark = self.apart.len();
        self.here = [inside.x, inside.y];
        path.push(e);
        let mut took = match &*e.tag {
            "hr" => Took { h: 1.0, ..Took::default() },
            _ if b.show == Show::Flex => self.flex(e, st, b, inside, out, path),
            _ if b.show == Show::Grid => self.grid(e, st, b, inside, out, path),
            _ => self.fill(e, st, inside, if at.h.is_some() { [b.open()[0], false] } else { b.open() }, out, path),
        };
        path.pop();
        took.h = high.unwrap_or(took.h + sides[1]).max(b.lowest());
        took.right = b.wide().map_or(took.right + pad[1] + edge[1], |w| at.x + w);
        let w = if self.loose { took.right - at.x } else { at.w };
        if b.place != Place::Flow {
            self.placed(mark, [at.x + edge[3], at.y + edge[0], w - edge[1] - edge[3], took.h - edge[0] - edge[2]], from, out);
        }
        self.frame(b, at.x, at.y, w, took.h, from, out);
        if e.tag == "hr" && edge == [0.0; 4] && !b.back.visible() {
            out.push(Prim::Rect { x: at.x, y: at.y, w: at.w, h: 1.0, r: 0.0, ink: Ink::fill(0xb8bc_c4ff) }.into());
        }
        if b.opacity < 1.0 {
            faded(&mut out[from..], b.opacity);
        }
        took
    }
    /// Something that isn't in the flow. `at` is where it would have been.
    fn aside(&mut self, e: &'a El, st: &Style, path: &[&'a El], at: [f32; 2]) {
        // What is laid out twice counts once.
        self.apart.retain(|a| !std::ptr::eq(a.e, e));
        self.apart.push(Apart { e, st: st.clone(), path: path.to_vec(), at });
    }
    /// CSS Positioned Layout: everything set aside since `mark` finds its place
    /// in this box, above what is in the flow, or below it (since `from`).
    fn placed(&mut self, mark: usize, [x, y, w, h]: [f32; 4], from: usize, out: &mut Vec<Mark>) {
        if self.apart.len() <= mark { return }
        let all = self.apart.split_off(mark);
        if self.loose { return }
        self.quiet += 1;
        let mut done: Vec<(i32, Vec<Mark>)> = vec![];
        for Apart { e, st, mut path, at } in all {
            let (s, mut b) = self.style(e, &st, w, &path);
            if b.show == Show::Inline { b.show = Show::Block }
            (b.within, b.closed) = (false, true);
            let of = |i: usize| b.from[i].map(|(v, share)| if share { v * if i % 2 == 0 { h } else { w } } else { v });
            let sides = [b.margin[1] + b.margin[3], b.margin[0] + b.margin[2]];
            let room = (w - of(3).unwrap_or(0.0) - of(1).unwrap_or(0.0) - sides[0]).max(1.0);
            let mut art = vec![];
            let high = b.high().or(b.high_share.map(|p| p * h)).or(of(0).zip(of(2)).map(|(a, c)| (h - a - c - sides[1]).max(0.0)));
            let (bw, bh) = if solid(e) {
                b.height = b.height.or(high);
                if b.width.is_none() && of(1).is_some() && of(3).is_some() { b.width = Some(room) }
                let [bw, bh] = self.solid(e, &s, &b, w, &mut art);
                (bw, bh)
            } else {
                let bw = b.wide().unwrap_or_else(|| if of(1).is_some() && of(3).is_some() { room } else { self.wants(e, &s, &b, room, &mut path).min(room) + 0.02 });
                let took = self.boxed(e, &s, &b, Spot { x: 0.0, y: 0.0, w: bw, h: high }, &mut art, &mut path);
                (bw, took.h)
            };
            // Between two edges, margins that are auto put it into the middle.
            let free = |a: f32, c: f32, all: f32, own: f32, i: usize| if b.auto[i] && b.auto[(i + 2) % 4] { ((all - a - c - own) / 2.0).max(0.0) } else { 0.0 };
            let left = match (of(3), of(1)) { (Some(l), r) => x + l + b.margin[3] + r.map_or(0.0, |r| free(l, r, w, bw, 3)), (None, Some(r)) => x + w - r - b.margin[1] - bw, _ => at[0] + b.margin[3] };
            let top = match (of(0), of(2)) { (Some(t), c) => y + t + b.margin[0] + c.map_or(0.0, |c| free(t, c, h, bh, 0)), (None, Some(c)) => y + h - c - b.margin[2] - bh, _ => at[1] + b.margin[0] };
            shift(&mut art, left, top);
            done.push((b.layer, art));
        }
        self.quiet -= 1;
        done.sort_by_key(|d| d.0);
        let (below, above): (Vec<_>, Vec<_>) = done.into_iter().partition(|d| d.0 < 0);
        out.splice(from..from, below.into_iter().flat_map(|d| d.1));
        out.extend(above.into_iter().flat_map(|d| d.1));
    }
    /// Background and borders go under what was drawn since `at`.
    fn frame(&self, b: &Shape, x: f32, y: f32, w: f32, h: f32, at: usize, out: &mut Vec<Mark>) {
        if self.loose {
            return;
        }
        let mut under: Vec<Mark> = vec![];
        let e = b.border;
        let even = e.iter().all(|x| *x == e[0]) && e[0].0 > 0.0;
        if b.back.visible() || even {
            let d = if even { e[0].0 / 2.0 } else { 0.0 };
            let ink = Ink { fill: b.back, stroke: if even { e[0].1 } else { Color(0) }, width: e[0].0, dash: 0.0 };
            under.push(Prim::Rect { x: x + d, y: y + d, w: w - 2.0 * d, h: h - 2.0 * d, r: b.radius, ink }.into());
        }
        if !even {
            let bars = [(x, y, w, e[0].0), (x + w - e[1].0, y, e[1].0, h), (x, y + h - e[2].0, w, e[2].0), (x, y, e[3].0, h)];
            for (s, (x, y, w, h)) in e.iter().zip(bars).filter(|(s, _)| s.0 > 0.0) {
                under.push(Prim::Rect { x, y, w, h, r: 0.0, ink: Ink::fill(s.1 .0) }.into());
            }
        }
        out.splice(at..at, under);
    }

    /// How wide something would like to be, and how narrow it can get, margins left out.
    fn wants(&mut self, e: &'a El, st: &Style, b: &Shape, room: f32, path: &mut Vec<&'a El>) -> f32 {
        if let Some(w) = b.wide() {
            return w;
        }
        let key = (e as *const El, room.to_bits(), b.width.is_some());
        if let Some(w) = self.sizes.get(&key) {
            return *w;
        }
        let kept = self.apart.len();
        let was = (self.loose, self.quiet, self.foreign);
        (self.loose, self.quiet) = (true, self.quiet + 1);
        let took = if solid(e) { Took { right: self.solid(e, st, b, room.min(600.0), &mut vec![])[0], ..Took::default() } } else { self.boxed(e, st, b, Spot { x: 0.0, y: 0.0, w: room, h: None }, &mut vec![], path) };
        (self.loose, self.quiet, self.foreign) = was;
        self.apart.truncate(kept);
        let w = b.bound(took.right.clamp(0.0, ENDLESS));
        self.sizes.insert(key, w);
        w
    }

    /// A table that can't be as narrow as the page gets smaller letters, down to
    /// a fifth of their size, as when a browser prints. Only then are words divided.
    fn fitting(&mut self, e: &'a El, st: &Style, b: &Shape, at: Spot, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> Took {
        if self.loose || b.steady || path.iter().any(|p| p.tag == "table") {
            return self.whole_table(e, st, b, at, out, path);
        }
        let least = self.narrowest(e, st, b, path);
        if least <= at.w + 1.0 {
            return self.whole_table(e, st, b, at, out, path);
        }
        let k = (at.w / least).max(0.2);
        let from = (out.len(), self.paging.must.len(), self.paging.can.len(), self.paging.no.len(), self.paging.heads.len(), self.paging.gaps.len());
        let took = self.whole_table(e, st, b, Spot { w: at.w / k, ..at }, out, path);
        smaller(&mut out[from.0..], k, [at.x, at.y]);
        let y = |v: &mut f32| *v = at.y + (*v - at.y) * k;
        self.paging.must[from.1..].iter_mut().chain(&mut self.paging.can[from.2..]).for_each(y);
        self.paging.no[from.3..].iter_mut().flatten().for_each(y);
        self.paging.gaps[from.5..].iter_mut().flatten().for_each(y);
        self.paging.heads[from.4..].iter_mut().for_each(|h| { y(&mut h[0]); y(&mut h[1]); h[2] *= k; });
        Took { h: took.h * k, right: at.x + (took.right - at.x) * k, ..took }
    }
    /// How narrow a table can be. A width doesn't make it narrower than its longest words.
    fn narrowest(&mut self, e: &'a El, st: &Style, b: &Shape, path: &mut Vec<&'a El>) -> f32 {
        self.wants(e, st, &Shape { width: None, share: None, ..b.clone() }, 1.0, path)
    }

    /// Everything inside `e`, from the top down. Where it is open, the margins
    /// at its top were taken by the caller, and those at its bottom are given back.
    fn fill(&mut self, e: &'a El, st: &Style, at: Spot, open: [bool; 2], out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> Took {
        let Spot { x, w, .. } = at;
        let mut f = Flow { col: Column { rtl: Some(st.rtl), hang: 0.0, x, width: w, align: if self.loose { 0 } else { st.align }, tall: st.tall, wrap: st.wrap }, y: at.y, gap: Gap::default(), first: open[0], right: x, stays: None, bits: vec![] };
        let mut nr = e.get("start").and_then(|s| s.parse::<i32>().ok()).unwrap_or(1);
        for k in &e.kids {
            let k = match k {
                Item::Text(t) => {
                    self.words(t, st, &mut f.bits);
                    continue;
                }
                Item::El(k) => k,
            };
            let (s, b) = self.style(k, st, w, path);
            if b.show == Show::None {
                continue;
            }
            if b.place == Place::Apart {
                self.aside(k, st, path, [x, f.y + if f.first { 0.0 } else { f.gap.size() }]);
                continue;
            }
            // Decided by its display, or by what is in it.
            let line = b.within || b.show == Show::Inline && !FILMS.contains(&&*k.tag) && !self.holds_blocks(k);
            if line {
                self.inline(k, &s, &b, w, &mut f.bits, path);
                continue;
            }
            self.flush(&mut f, st, out);
            let lead = self.above(k, &s, &b, w, path);
            let (was, gap) = (f.y, f.gap.and(lead));
            f.y += if f.first { 0.0 } else { gap.size() };
            f.gap = Gap::default();
            let start = f.y;
            self.begins(f.y, &mut f.stays, &b);
            // The space above it is dropped where a page ends.
            if self.quiet == 0 && start - was > 0.5 { self.paging.gaps.push([was, start]) }
            let drawn = out.len();
            let thing = solid(k);
            let room = w - b.margin[1] - b.margin[3];
            let bw = if thing || b.role == Role::Table && b.width.is_none() { self.wants(k, &s, &b, room, path).min(if thing || self.loose { ENDLESS } else { room }) } else { b.wide().unwrap_or_else(|| b.bound(room)).min(if self.loose || crate::fonts::like() > 0 && b.wide().is_some() { ENDLESS } else { room }) }.max(1.0);
            let bw = if b.role == Role::Table && b.width.is_some() && bw < room { bw.max(self.narrowest(k, &s, &b, path).min(room)) } else { bw };
            let free = if self.loose { 0.0 } else { (room - bw).max(0.0) };
            let bx = x + b.margin[3] + match (b.auto[3], b.auto[1]) { (true, true) => free / 2.0, (true, false) => free, _ => 0.0 };
            let took = if thing {
                let mut art = vec![];
                let [w, h] = self.solid(k, &s, &b, room, &mut art);
                shift(&mut art, bx, f.y);
                out.extend(art);
                Took { h, right: bx + w, below: Gap::default() }
            } else {
                if k.tag == "li" {
                    let mark = marker(&s.mark, nr);
                    nr = nr.saturating_add(1);
                    if let Some(mark) = mark {
                        let c = Column { rtl: Some(false), hang: 0.0, x: bx, width: bw, align: 0, tall: s.tall, wrap: Default::default() };
                        set_lines(vec![], &s.look, &c, f.y + b.pad[0] + b.border[0].0, Some(&mark), &self.lang, out);
                    }
                }
                let mut took = self.boxed(k, &s, &b, Spot { x: bx, y: f.y, w: bw, h: None }, out, path);
                if k.tag == "li" && took.h == 0.0 && marker(&s.mark, 1).is_some() {
                    // Its sign takes a line, with nothing beside it.
                    let (up, down) = s.tall.around(s.look.face, s.look.size);
                    took.h = up + down;
                }
                took
            };
            if b.place == Place::Moved { let [dx, dy] = moved(&b, w, at.h); shift(&mut out[drawn..], dx, dy) }
            f.y += took.h;
            f.right = f.right.max(took.right + b.margin[1]);
            f.gap = took.below.and(Gap::of(b.margin[2]));
            if took.h == 0.0 && b.open() == [true, true] {
                // Nothing in it, so the margins around it meet.
                f.y = was;
                f.gap = gap.and(f.gap);
            } else {
                f.first = false;
            }
            self.ends(start, f.y, &b, thing, &mut f.stays);
        }
        self.flush(&mut f, st, out);
        let mut below = f.gap;
        if !open[1] {
            f.y += if f.first { 0.0 } else { below.size() };
            below = Gap::default();
        }
        Took { h: f.y - at.y, below, right: f.right }
    }
    /// A block begins at `y`.
    fn begins(&mut self, y: f32, stays: &mut Option<f32>, b: &Shape) {
        if self.quiet > 0 {
            return;
        }
        if b.before == Some(true) {
            *stays = None;
            self.paging.must.push(y);
        }
        self.paging.can.push(y);
        if b.before == Some(false) {
            self.paging.no.push([y - 1.0, y + 1.0]);
        }
        if let Some(top) = stays.take() {
            self.paging.no.push([top, y + 1.0]);
        }
        // Not between the edge of a box and what is in it.
        let edge = b.pad[0] + b.border[0].0;
        if edge > 0.0 {
            self.paging.no.push([y, y + edge + 1.0]);
        }
    }
    fn ends(&mut self, start: f32, y: f32, b: &Shape, solid: bool, stays: &mut Option<f32>) {
        if self.quiet > 0 {
            return;
        }
        if solid || b.whole {
            self.paging.no.push([start, y]);
        }
        match b.after {
            Some(true) => self.paging.must.push(y),
            Some(false) => *stays = Some(start),
            None => {}
        }
    }
    /// Set the words so far as lines, and say where they may be divided.
    fn flush(&mut self, f: &mut Flow, st: &Style, out: &mut Vec<Mark>) {
        let mut bits = std::mem::take(&mut f.bits);
        // One break alone is an empty line.
        let bare = bits.iter().any(|b| matches!(b, Bit::Text(s, _) if s.contains('\n'))) && bits.iter().all(|b| matches!(b, Bit::Text(s, _) if s.trim_matches([' ', '\n']).is_empty()));
        if bare {
            if let Some(Bit::Text(s, _)) = bits.iter_mut().rev().find(|b| matches!(b, Bit::Text(s, _) if s.contains('\n'))) {
                *s = s.replacen('\n', "", 1);
            }
            bits.push(Bit::Text("\u{200b}".into(), st.look.clone()));
        }
        while let Some(Bit::Text(s, _)) = bits.last_mut() {
            // A line break at the end doesn't begin another line.
            let t = s.trim_end_matches(' ');
            let len = t.strip_suffix('\n').unwrap_or(t).len();
            s.truncate(len);
            if len > 0 {
                break;
            }
            bits.pop();
        }
        if bits.is_empty() {
            return;
        }
        f.y += if f.first { 0.0 } else { f.gap.size() };
        f.gap = Gap::default();
        f.first = false;
        let top = f.y;
        let line = { let (up, down) = st.tall.around(st.look.face, st.look.size); up + down };
        let tall = bits.iter().any(|b| matches!(b, Bit::Thing(t) if t.up + t.down > line * 1.5));
        let lines = set_lines(bits, &st.look, &f.col, top, None, &self.lang, out);
        (f.y, f.right) = (lines.end, f.right.max(lines.right));
        if self.quiet == 0 {
            self.paging.can.push(top);
            self.paging.no.push([top, if tall { f.y } else { (top + line * (st.lines[0] as f32 - 0.5)).min(f.y) }]);
            // Browsers would rather leave one line alone than take a heading along to the next page.
            let least = if crate::fonts::like() == 1 { top + line * (st.lines[0] as f32 + 0.5) } else { top };
            self.paging.no.push([(f.y - line * (st.lines[1] as f32 - 0.5)).max(least).min(f.y), f.y]);
            if let Some(from) = f.stays.take() {
                self.paging.no.push([from, top + 1.0]);
            }
        }
    }
    /// Inline elements with blocks inside act as blocks.
    fn holds_blocks(&self, e: &El) -> bool {
        e.els().any(|k| BLOCKS.contains(&&*k.tag) && !k.get("style").is_some_and(|s| s.contains("inline")) || FILMS.contains(&&*k.tag) || self.holds_blocks(k))
    }
    fn words(&self, t: &str, st: &Style, bits: &mut Vec<Bit>) {
        // Letters of no size aren't there, as before the first line of a mail.
        if st.look.size < 0.5 {
            return;
        }
        let t = match st.caps { 1 => t.to_uppercase(), 2 => t.to_lowercase(), 3 => capitals(t), _ => t.to_string() };
        let white = st.white;
        // Any space is one space, and none at the start of a line.
        let mut s = String::new();
        let mut gap = !white.spaces && match bits.last() { None => true, Some(Bit::Text(t, _)) => t.ends_with([' ', '\n']), _ => false };
        for c in t.replace("\r\n", "\n").replace('\r', "\n").chars() {
            if c == '\n' && white.ends {
                s.push('\n');
                gap = !white.spaces;
            } else if c.is_ascii_whitespace() {
                match (white.spaces, white.wraps) {
                    // A place to break stays where spaces stay.
                    (true, true) => s.push_str(if c == '\t' { "\u{a0}\u{a0}\u{a0}\u{a0}\u{200b}" } else { "\u{a0}\u{200b}" }),
                    (true, false) => s.push_str(if c == '\t' { "\u{a0}\u{a0}\u{a0}\u{a0}" } else { "\u{a0}" }),
                    _ if gap => continue,
                    (false, wraps) => {
                        s.push(if wraps { ' ' } else { '\u{a0}' });
                        gap = true;
                    }
                }
            } else {
                s.push(c);
                gap = false;
            }
        }
        if !s.is_empty() {
            if st.hyphens {
                s = crate::hyphen::soft(&s, &self.lang);
            }
            bits.push(Bit::Text(s, st.look.clone()));
        }
    }
    /// What stands in a line: words with styles, and boxes like letters.
    fn inline(&mut self, e: &'a El, st: &Style, b: &Shape, w: f32, bits: &mut Vec<Bit>, path: &mut Vec<&'a El>) {
        if e.tag == "br" {
            // Spaces before the end of a line don't count.
            if let Some(Bit::Text(s, _)) = bits.last_mut() {
                s.truncate(s.trim_end_matches(' ').len());
            }
            return bits.push(Bit::Text("\n".into(), st.look.clone()));
        }
        if e.tag == "wbr" {
            return bits.push(Bit::Text("\u{200b}".into(), st.look.clone()));
        }
        if solid(e) || b.within {
            return bits.push(Bit::Thing(Rc::new(self.thing(e, st, b, w, path))));
        }
        let mut st = st.clone();
        let line = b.border[0].0.max(b.border[2].0).max(b.border[1].0).max(b.border[3].0);
        if b.back.visible() || line > 0.0 {
            self.skins += 1;
            let ink = Ink { fill: b.back, stroke: if line > 0.0 { b.border.iter().find(|e| e.0 > 0.0).map_or(Color(0), |e| e.1) } else { Color(0) }, width: line, dash: 0.0 };
            st.look.skin = Some(Rc::new(Skin { id: self.skins, ink, radius: b.radius, room: [b.pad[0] + line / 2.0, b.pad[2] + line / 2.0] }));
        }
        let room = |bits: &mut Vec<Bit>, side: usize| {
            let bare = Look { skin: None, ..st.look.clone() };
            let all = [(b.margin[side], &bare), (b.pad[side] + b.border[side].0, &st.look)];
            let mut add = |(v, l): (f32, &Look)| if v != 0.0 { bits.push(Bit::Room(v, l.clone())) };
            if side == 3 { all.into_iter().for_each(&mut add) } else { all.into_iter().rev().for_each(&mut add) }
        };
        room(bits, 3);
        path.push(e);
        for k in &e.kids {
            match k {
                Item::Text(t) => self.words(t, &st, bits),
                Item::El(k) => {
                    let (mut s, kb) = self.style(k, &st, w, path);
                    if s.look.skin.is_none() {
                        s.look.skin = st.look.skin.clone();
                    }
                    if kb.place == Place::Apart {
                        let at = self.here;
                        self.aside(k, &st, path, at);
                    } else if kb.show != Show::None {
                        self.inline(k, &s, &kb, w, bits, path);
                    }
                }
            }
        }
        path.pop();
        room(bits, 1);
    }
    /// A box or a picture as something that stands in a line.
    fn thing(&mut self, e: &'a El, st: &Style, b: &Shape, w: f32, path: &mut Vec<&'a El>) -> Thing {
        let room = (w - b.margin[1] - b.margin[3]).max(1.0);
        let mut art = vec![];
        let [bw, h, foot] = if solid(e) {
            let [w, h] = self.solid(e, st, b, room, &mut art);
            // Words in a button stand on the line, a picture stands on it itself.
            [w, h, if e.tag == "img" || e.tag == "svg" { 0.0 } else { h / 2.0 - st.look.size * 0.35 }]
        } else {
            // As wide as it wants, but not wider than the room.
            let mut bw = b.wide().unwrap_or_else(|| self.wants(e, st, b, ENDLESS, path));
            if b.wide().is_none() && bw > room {
                bw = room;
            }
            if b.role == Role::Table {
                bw = bw.max(self.narrowest(e, st, b, path));
            }
            self.quiet += 1;
            let mut inner = b.clone();
            inner.closed = true;
            let took = self.boxed(e, st, &inner, Spot { x: 0.0, y: 0.0, w: bw + 0.02, h: None }, &mut art, path);
            self.quiet -= 1;
            // Its last line stands on the line.
            let line = |m: &Mark| if let Prim::Text { y, .. } = &m.prim { Some(*y) } else { None };
            // Of a table it is the first.
            let line = if b.role == Role::Table { art.iter().find_map(line) } else { art.iter().rev().find_map(line) }.filter(|_| !b.closed).unwrap_or(took.h);
            [bw, took.h, took.h - line]
        };
        let foot = match b.fall {
            Some(f) if f == 0.5 => h / 2.0 - st.look.size * 0.26,
            _ => foot,
        } + b.margin[2] - st.look.rise;
        shift(&mut art, b.margin[3], b.margin[0]);
        Thing { w: bw + b.margin[1] + b.margin[3], up: h + b.margin[0] + b.margin[2] - foot, down: foot, art }
    }

    /// Pictures, controls, and stand-ins for what only a browser can show,
    /// drawn from the corner on. Gives its size.
    fn solid(&mut self, e: &El, st: &Style, b: &Shape, room: f32, out: &mut Vec<Mark>) -> [f32; 2] {
        let ask = |k: &str| e.get(k).and_then(|v| length(v, 16.0, room));
        let (aw, ah) = (b.wide().or(ask("width")), b.high().or(ask("height")));
        let src = e.get("src").or_else(|| e.els().find(|s| s.tag == "source").and_then(|s| s.get("src"))).unwrap_or("");
        let most = b.most.unwrap_or(f32::MAX).min(room);
        match &*e.tag {
            "img" => {
                let data = src.split_once("base64,").filter(|_| src.starts_with("data:image/"));
                if let Some((iw, ih)) = data.and_then(|d| size(&base64(d.1))) {
                    let k = ih as f32 / iw as f32;
                    let w = aw.or(ah.map(|h| h / k)).unwrap_or(iw as f32).min(most);
                    let h = if aw.is_some_and(|a| a > most) { w * k } else { ah.unwrap_or(w * k) };
                    out.push(Prim::Image { x: 0.0, y: 0.0, w, h, asset: asset(self.assets, src) }.into());
                    return [w, h];
                }
                if let Some(s) = drawing(src) {
                    let page = parse(&s);
                    let v = page.els().find(|e| e.tag == "svg");
                    if let Some(v) = v {
                        let own = |k: &str| v.get(k).filter(|v| !v.ends_with('%')).and_then(|v| length(v, 16.0, room));
                        let b: Vec<f32> = v.get("viewbox").unwrap_or("").split([' ', ',']).filter_map(|v| v.parse().ok()).collect();
                        let k = match (own("width"), own("height"), &b[..]) { (_, _, [_, _, w, h]) if *w > 0.0 => h / w, (Some(w), Some(h), _) if w > 0.0 => h / w, _ => 0.5 };
                        let w = aw.or(ah.map(|h| h / k)).or(own("width")).unwrap_or(300.0).min(most);
                        let h = if aw.is_some_and(|a| a > most) { w * k } else { ah.unwrap_or(w * k) };
                        self.foreign |= !crate::svg::draw(v, 0.0, 0.0, w, h, Color(0xff), out);
                        return [w, h];
                    }
                }
                // The address isn't fetched here, so say what the picture shows.
                self.foreign = true;
                let (w, alt) = (aw.unwrap_or(240.0).min(most), e.get("alt").unwrap_or(""));
                let h = ah.unwrap_or(if alt.is_empty() { 0.0 } else { w * 0.6 });
                if h > 0.0 {
                    note(alt, 0.0, 0.0, w, h, src, out);
                }
                [w, h]
            }
            "video" | "audio" | "iframe" | "embed" | "object" => {
                let w = aw.unwrap_or(if e.tag == "audio" { 300.0 } else { 480.0 }).min(most);
                let h = if e.tag == "audio" { 90.0 } else { ah.map_or(w * 0.5625, |h| h * w / aw.unwrap_or(w).max(1.0)) };
                let poster = e.get("poster").filter(|p| p.starts_with("data:image/")).map(|p| asset(self.assets, p));
                out.extend(film(src, e.get("title").or(e.get("aria-label")).unwrap_or(""), poster, w, h, self.paper.clone(), self.assets));
                [w, h]
            }
            "input" | "select" | "textarea" | "button" => {
                let ty = e.get("type").unwrap_or("text");
                if ty == "hidden" {
                    return [0.0; 2];
                }
                let option = e.els().find(|o| o.get("selected").is_some()).or(e.els().next()).map(El::text);
                let s = if e.tag == "button" { e.text() } else { option.or(e.get("value").or(e.get("placeholder")).map(String::from)).unwrap_or_default() };
                let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
                let fs = st.look.size;
                let small = ty == "checkbox" || ty == "radio";
                let side = if b.pad[1] + b.pad[3] > 0.0 { b.pad[1] + b.pad[3] } else { fs * 2.0 };
                let w = if small { fs } else { aw.unwrap_or(if e.tag == "button" { st.look.face.width(&s, fs) + side } else { 220.0 }).min(most) };
                let h = if small { fs } else { ah.unwrap_or(if b.pad[0] + b.pad[2] > 0.0 { fs * 1.2 + b.pad[0] + b.pad[2] } else { fs * 2.1 }) };
                let plain = b.border.iter().all(|e| e.0 == 0.0);
                let ink = Ink { fill: b.back, stroke: if plain && !b.back.visible() { Color(0x8d94_a0ff) } else { b.border[0].1 }, width: if plain && b.back.visible() { 0.0 } else { b.border[0].0.max(1.0) }, dash: 0.0 };
                out.push(Prim::Rect { x: 0.0, y: 0.0, w, h, r: b.radius.max(if ty == "radio" { fs / 2.0 } else { 4.0 }), ink }.into());
                if !small {
                    let (tx, al) = if e.tag == "button" { (w / 2.0, 1) } else { (fs * 0.6, 0) };
                    out.push(label(tx, h / 2.0 + fs * 0.35, s, fs, st.look.face, st.look.color.0, al));
                }
                [w, h]
            }
            "svg" => {
                let v: Vec<f32> = e.get("viewbox").unwrap_or("").split([' ', ',']).filter_map(|v| v.parse().ok()).collect();
                let k = if v.len() == 4 && v[2] > 0.0 && v[3] > 0.0 { v[3] / v[2] } else { 0.5 };
                let w = aw.or(ah.map(|h| h / k)).unwrap_or(300.0).min(most);
                let h = if aw.is_some_and(|a| a > most) { w * k } else { ah.unwrap_or(w * k) };
                self.foreign |= !crate::svg::draw(e, 0.0, 0.0, w, h, st.look.color, out);
                [w, h]
            }
            // A drawing we can't run. What it says about itself, if anything.
            _ => {
                let alt = e.get("aria-label").unwrap_or("");
                if alt.is_empty() {
                    return [0.0; 2];
                }
                let w = aw.unwrap_or(300.0).min(most);
                let h = ah.unwrap_or(w * 0.5);
                note(alt, 0.0, 0.0, w, h, "", out);
                [w, h]
            }
        }
    }
}

/// What is being filled from the top down.
struct Flow {
    col: Column,
    y: f32,
    /// The margin that is still open above what comes next.
    gap: Gap,
    first: bool,
    right: f32,
    /// Top of what has to stay with the next one.
    stays: Option<f32>,
    bits: Vec<Bit>,
}

/// Make a drawing smaller, towards a corner.
fn smaller(art: &mut [Mark], k: f32, to: [f32; 2]) {
    let p = |q: &mut [f32; 2]| *q = [to[0] + (q[0] - to[0]) * k, to[1] + (q[1] - to[1]) * k];
    let ink = |i: &mut Ink| (i.width, i.dash) = (i.width * k, i.dash * k);
    for m in art {
        match &mut m.prim {
            Prim::Rect { x, y, w, h, r, ink: i } => { let mut q = [*x, *y]; p(&mut q); [*x, *y] = q; (*w, *h, *r) = (*w * k, *h * k, *r * k); ink(i); }
            Prim::Ellipse { x, y, w, h, ink: i } => { let mut q = [*x, *y]; p(&mut q); [*x, *y] = q; (*w, *h) = (*w * k, *h * k); ink(i); }
            Prim::Path { pts, ink: i, .. } => { *pts = pts.iter().map(|q| { let mut q = *q; p(&mut q); q }).collect(); ink(i); }
            Prim::Text { x, y, size, .. } => { let mut q = [*x, *y]; p(&mut q); [*x, *y] = q; *size *= k; }
            Prim::Turned { at, size, .. } => { p(at); *size *= k; }
            Prim::Shade { pts, by } => {
                *pts = pts.iter().map(|q| { let mut q = *q; p(&mut q); q }).collect();
                let mut s = (**by).clone();
                p(&mut s.from);
                p(&mut s.to);
                *by = Rc::new(s);
            }
            Prim::Image { x, y, w, h, .. } => { let mut q = [*x, *y]; p(&mut q); [*x, *y] = q; (*w, *h) = (*w * k, *h * k); }
        }
        if let Some(t) = &m.tip {
            let mut t = (**t).clone();
            let (mut a, mut z) = ([t.area.x0, t.area.y0], [t.area.x1, t.area.y1]);
            p(&mut a);
            p(&mut z);
            t.area = Rect { x0: a[0], y0: a[1], x1: z[0], y1: z[1] };
            m.tip = Some(Rc::new(t));
        }
    }
}
fn faded(art: &mut [Mark], opacity: f32) {
    let mut n = crate::props::blank("rect").unwrap();
    (n.x, n.y, n.opacity) = (0.0, 0.0, opacity);
    art.iter_mut().for_each(|m| *m = place(m, &n));
}
fn solid(e: &El) -> bool {
    THINGS.contains(&&*e.tag) || FILMS.contains(&&*e.tag)
}
/// How far a box is moved from its place, while others stay as if it weren't.
fn moved(b: &Shape, w: f32, h: Option<f32>) -> [f32; 2] {
    let of = |i: usize| b.from[i].and_then(|(v, share)| if !share { Some(v) } else if i % 2 == 1 { Some(v * w) } else { h.map(|h| h * v) });
    [of(3).or(of(1).map(|v| -v)).unwrap_or(0.0), of(0).or(of(2).map(|v| -v)).unwrap_or(0.0)]
}
/// Whether nothing at all is in a block, so that margins go right through it.
fn hollow(e: &El, b: &Shape) -> bool {
    b.open() == [true, true] && !solid(e) && e.tag != "hr" && b.role != Role::Table && e.kids.iter().all(|k| matches!(k, Item::Text(t) if t.trim().is_empty()))
}
fn capitals(s: &str) -> String {
    let mut up = true;
    s.chars().flat_map(|c| {
        let first = up;
        up = !c.is_alphanumeric() && c != '\'' && c != '’';
        if first { c.to_uppercase().collect::<Vec<_>>() } else { vec![c] }
    }).collect()
}
/// What stands before an entry of a list.
fn marker(kind: &str, n: i32) -> Option<String> {
    let letters = |mut n: i32| {
        let mut s = String::new();
        while n > 0 {
            s.insert(0, (b'a' + ((n - 1) % 26) as u8) as char);
            n = (n - 1) / 26;
        }
        s
    };
    let roman = |mut n: i32| {
        let mut s = String::new();
        for (v, r) in [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")] {
            while n >= v && s.len() < 40 {
                s.push_str(r);
                n -= v;
            }
        }
        s
    };
    Some(match kind {
        "none" => return None,
        "circle" => "◦".into(),
        "square" => "▪".into(),
        "decimal" => format!("{n}."),
        "decimal-leading-zero" => format!("{n:02}."),
        "lower-alpha" | "lower-latin" => letters(n) + ".",
        "upper-alpha" | "upper-latin" => letters(n).to_uppercase() + ".",
        "lower-roman" => roman(n) + ".",
        "upper-roman" => roman(n).to_uppercase() + ".",
        k if k.starts_with(['"', '\'']) => k.trim_matches(['"', '\'']).into(),
        _ => "•".into(),
    })
}
