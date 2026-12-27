//! Element properties: reading, checking and default values.
use crate::data::Cell;
use crate::editor::{Editor, Op};
use crate::font::Face;
use crate::json::Json;
use crate::model::*;
use std::rc::Rc;

const LIMIT: f64 = 1e6;
const MAX_NODES: usize = 200_000;

pub(crate) fn num(v: &Json, k: &str) -> Result<f32, String> {
    match v.num() {
        Some(n) if n.abs() <= LIMIT => Ok(n as f32),
        _ => Err(format!("{k} must be a number")),
    }
}
pub(crate) fn string<'a>(v: &'a Json, k: &str) -> Result<&'a str, String> {
    v.str().ok_or_else(|| format!("{k} must be text"))
}
pub(crate) fn flag(v: &Json, k: &str) -> Result<bool, String> {
    v.bool().ok_or_else(|| format!("{k} must be true or false"))
}
pub(crate) fn pick(v: &Json, k: &str, of: &[&str]) -> Result<u8, String> {
    let s = string(v, k)?;
    of.iter().position(|o| *o == s).map(|i| i as u8).ok_or_else(|| format!("{k} must be one of {}", of.join(", ")))
}
pub(crate) fn strings(v: &Json, k: &str) -> Result<Rc<[String]>, String> {
    if *v == Json::obj() {
        return Ok(Rc::new([]));
    }
    v.arr().ok_or_else(|| format!("{k} must be a list"))?.iter().map(|s| Ok(Cell::from_json(s).to_string())).collect()
}
/// "input.tab=costs" sets an input when tapped. Returns its name and value.
pub fn input_link(s: &str) -> Option<(&str, &str)> {
    let (name, v) = s.strip_prefix("input.")?.split_once('=')?;
    (!name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')).then_some((name, v))
}
/// "#2" leads to page 2. Returns it counted from 0.
pub fn page_link(s: &str) -> Option<u32> {
    let s = s.strip_prefix('#')?;
    let (page, of) = s.split_once(':').unwrap_or((s, "0"));
    of.parse::<Id>().ok()?;
    page.parse::<u32>().ok()?.checked_sub(1)
}
/// The element on that page that a link such as #2:17 means.
pub fn element_link(s: &str) -> Option<Id> {
    page_link(s)?;
    s.split_once(':')?.1.parse().ok()
}
/// Links are opened by browsers and PDF readers, so only allow harmless kinds.
pub fn safe_link(s: &str) -> bool {
    let l = s.trim().to_ascii_lowercase();
    s.is_empty() || page_link(s).is_some() || input_link(s).is_some() || ["https://", "http://", "mailto:", "tel:"].iter().any(|p| l.starts_with(p))
}

/// Change a node's properties. Nothing is drawn yet.
pub(crate) fn patch(n: &mut Node, a: &Json, assets: &mut Vec<Rc<str>>) -> Result<(), String> {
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
            "name" => n.name = string(v, k)?.chars().take(80).collect::<String>().into(),
            "on" => n.on = pick(v, k, &PLACES)?,
            "every" => n.every = flag(v, k)?,
            "locked" => n.locked = flag(v, k)?,
            "group" => n.group = num(v, k)?.max(0.0) as u32,
            "dash" => n.dash = num(v, k)?.clamp(0.0, 1000.0),
            "shadow" => n.shadow = num(v, k)?.clamp(0.0, 200.0),
            "bind" => {
                let Json::Obj(o) = v else { return Err("bind must be a table of property = expression".into()) };
                let mut b = n.bind.to_vec();
                for (k, e) in o {
                    b.retain(|(p, _)| p != k);
                    let e = Cell::from_json(e).to_string();
                    if !e.is_empty() {
                        b.push((k.clone(), e));
                    }
                }
                n.bind = b.into();
            }
            "repeat" => n.repeat = flag(v, k)?,
            "link" => {
                let s = string(v, k)?;
                if !safe_link(s) && !s.contains("{{") {
                    return Err("link must start with https://, http://, mailto: or tel:, be a page such as #2, or set an input such as input.tab=costs".into());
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
                (Kind::Text(t), "font") => t.face.font = crate::fonts::number(&string(v, k)?)?,
                (Kind::Text(t), "bold") => t.face.bold = flag(v, k)?,
                (Kind::Text(t), "italic") => t.face.italic = flag(v, k)?,
                (Kind::Text(t), "indent") => t.indent = v.num().ok_or("indent is a number")?.clamp(0.0, 1000.0) as f32,
                (Kind::Text(t), "wrap") => t.wrap = [crate::rich::Wrap::Plain, crate::rich::Wrap::Pretty, crate::rich::Wrap::Balance][pick(v, k, &WRAPS)? as usize],
                (Kind::Text(t), "leading") => t.leading = num(v, k)?.clamp(0.5, 5.0),
                (Kind::Component(c), "each") => c.each = string(v, k)?.into(),
                (Kind::Component(c), "columns") => c.columns = num(v, k)?.clamp(1.0, 50.0) as u32,
                (Kind::Component(c), "only") => c.only = string(v, k)?.into(),
                (Kind::Component(c), "gap") => c.gap = num(v, k)?.clamp(0.0, 1000.0),
                (Kind::Component(c), "use") => c.name = string(v, k)?.into(),
                (Kind::Component(c), "props") => {
                    let Json::Obj(o) = v else { return Err("props must be a table".into()) };
                    for (k, v) in o {
                        c.props.retain(|(p, _)| **p != **k);
                        // null goes back to the component's own value
                        if *v != Json::Null {
                            c.props.push((k.as_str().into(), Cell::from_json(v)));
                        }
                    }
                }
                (Kind::Text(t), "md") => t.md = flag(v, k)?,
                (Kind::Text(t), "align") => t.align = pick(v, k, &["left", "center", "right", "justify"])?,
                (
                    Kind::Text(Text { size, .. }) | Kind::Chart(Chart { size, .. }) | Kind::Table(TableView { size, .. }) | Kind::Input(Input { size, .. }),
                    "size",
                ) => *size = num(v, k)?.clamp(1.0, 2000.0),
                (Kind::Video { poster, .. }, "src") if v.str() == Some("") => *poster = u32::MAX,
                (Kind::Image { asset: number } | Kind::Video { poster: number, .. }, "src") => {
                    let s = string(v, k)?;
                    if !["data:image/png;base64,", "data:image/jpeg;base64,"].iter().any(|p| s.starts_with(p)) {
                        return Err("src must be a PNG or JPEG data URL".into());
                    }
                    *number = asset(assets, s);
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
                (Kind::Table(t), "merge") => t.merge = strings(v, k)?,
                (Kind::Table(t), "groups") => t.groups = strings(v, k)?,
                (Kind::Table(t), "wrap") => t.wrap = flag(v, k)?,
                (Kind::Table(t), "sort") => t.sort = flag(v, k)?,
                (Kind::Table(t), "borders") => t.borders = flag(v, k)?,
                (Kind::Table(t), "zebra") => t.zebra = Color::parse(string(v, k)?)?,
                (Kind::Table(t), "head_fill") => t.head = Color::parse(string(v, k)?)?,
                (Kind::Table(t), "repeat_head") => t.again = flag(v, k)?,
                (Kind::Table(t), "lines") => t.lines = [0, 1].map(|i| v.arr().and_then(|a| a.get(i)).and_then(Json::num).unwrap_or(0.0).clamp(0.0, 1e6) as u32),
                (Kind::Table(TableView { cut, .. }) | Kind::Text(Text { cut, .. }) | Kind::Html(Web { cut, .. }), "cut") => {
                    let at = |i: usize| v.arr().and_then(|a| a.get(i)).and_then(Json::num).unwrap_or(0.0).max(0.0) as f32;
                    *cut = [at(0), at(1)];
                }
                (Kind::Chart(c), "by") => c.by = string(v, k)?.into(),
                (Kind::Chart(c), "sort") => c.sort = pick(v, k, &SORTS)?,
                (Kind::Chart(c), "limit") => c.limit = num(v, k)?.max(0.0) as u32,
                (Kind::Chart(c), "top") => c.top = if matches!(v, Json::Null) || v.str() == Some("") { None } else { Some(num(v, k)?) },
                (Kind::Chart(c), "goal") => c.goal = if matches!(v, Json::Null) || v.str() == Some("") { None } else { Some(num(v, k)?) },
                (Kind::Chart(c), "colors") => c.colors = v.str().map_or_else(|| strings(v, k), |s| Ok(s.split([' ', ',']).map(String::from).collect()))?.iter().filter(|s| !s.is_empty()).map(|s| Color::parse(s)).collect::<Result<_, _>>()?,
                (Kind::Chart(c), "names") => c.names = strings(v, k)?,
                (Kind::Chart(c), "unit") => c.unit = string(v, k)?.into(),
                (Kind::Html(t), "html") => t.html = string(v, k)?.into(),
                (Kind::Html(t), "paper") => t.paper = string(v, k)?.into(),
                (Kind::Html(t), "live") => t.live = pick(v, k, &LIVES)?,
                (Kind::Video { src, .. }, "video") => {
                    let s = string(v, k)?;
                    if !s.is_empty() && !s.starts_with("https://") {
                        return Err("video must be an https:// address".into());
                    }
                    *src = s.into();
                }
                (Kind::Video { title, .. }, "title") => *title = string(v, k)?.into(),
                (Kind::Custom { code }, "code") => *code = string(v, k)?.into(),
                (Kind::Input(i), "control") => i.ty = pick(v, k, &CONTROLS)?,
                (Kind::Input(i), "input") => {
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
        // It has a value we know now.
        if let Some(e) = n.extra.as_ref().filter(|e| e.get(k).is_some() && e.get("kind").is_none()) {
            let Json::Obj(e) = &**e else { continue };
            let left: Vec<_> = e.iter().filter(|(x, _)| x != k).cloned().collect();
            n.extra = (!left.is_empty()).then(|| Rc::new(Json::Obj(left)));
        }
    }
    Ok(())
}

pub(crate) fn plain(k: &Kind) -> Node {
    blank(k.name()).expect("every kind has a blank element")
}
/// A new element of a kind, before anything is set.
pub(crate) fn blank(kind: &str) -> Option<Node> {
    let (blue, ink, none) = (Color(0x257d_e0ff), Color(0x1919_19ff), Color(0));
    let line = || Kind::Path { pts: [[0.0, 0.0], [1.0, 1.0]].into(), closed: false };
    let (kind, w, h, fill, stroke, stroke_w) = match kind {
        "rect" => (Kind::Rect { radius: 0.0 }, 160.0, 100.0, blue, none, 1.0),
        "ellipse" => (Kind::Ellipse, 120.0, 120.0, blue, none, 1.0),
        "line" => (line(), 200.0, 0.0, none, ink, 2.0),
        "path" => (line(), 100.0, 100.0, none, ink, 3.0),
        "text" => {
            let t = Text { text: "Text".into(), size: 24.0, face: Face::default(), align: 0, md: false, leading: crate::font::LINE_HEIGHT, wrap: crate::rich::Wrap::Pretty, indent: 0.0, cut: [0.0; 2] };
            (Kind::Text(t), 240.0, 31.0, ink, none, 0.0)
        }
        "image" => (Kind::Image { asset: u32::MAX }, 200.0, 200.0, none, none, 0.0),
        "chart" => {
            let c = Chart { ty: 0, data: "".into(), x: String::new(), y: Rc::new([]), agg: 0, by: String::new(), sort: 0, limit: 0, goal: None, top: None, unit: String::new(), names: Rc::new([]), colors: Rc::new([]), title: String::new(), size: 12.0 };
            (Kind::Chart(c), 360.0, 240.0, none, none, 0.0)
        }
        "table" => {
            let t = TableView { data: "".into(), cols: Rc::new([]), heads: Rc::new([]), size: 12.0, total: false, clip: false, style: "".into(), merge: Rc::new([]), groups: Rc::new([]), wrap: true, sort: true, borders: false, zebra: Color(0), head: Color(0), again: true, cut: [0.0; 2], lines: [0; 2] };
            (Kind::Table(t), 480.0, 300.0, none, none, 0.0)
        }
        "custom" => {
            let code = "rect{ x=0, y=0, w=w, h=h, r=8, fill='#e8f0fb' }\ntext{ x=w/2, y=h/2+6, text='Custom', size=16, align='center' }";
            (Kind::Custom { code: code.into() }, 240.0, 140.0, none, none, 0.0)
        }
        "html" => {
            let html = "<h3>Web content</h3>\n<p>Everyday HTML looks the <b>same on paper</b>. Scripts and videos run here and get a stand-in in the PDF.</p>";
            (Kind::Html(Web { html: html.into(), paper: "".into(), live: 0, run: "".into(), chart: "".into(), cut: [0.0; 2], paging: Default::default() }), 360.0, 200.0, ink, none, 0.0)
        }
        "video" => (Kind::Video { src: "".into(), poster: u32::MAX, title: "".into() }, 480.0, 270.0, none, none, 0.0),
        "input" => {
            let i = Input { ty: 0, name: "".into(), label: String::new(), options: Rc::new([]), column: String::new(), min: 0.0, max: 100.0, size: 13.0 };
            (Kind::Input(i), 180.0, 52.0, none, none, 0.0)
        }
        "component" => (Kind::Component(Instance { name: "".into(), props: vec![], each: "".into(), only: "".into(), columns: 1, gap: 16.0 }), 100.0, 100.0, none, none, 0.0),
        _ => return None,
    };
    Some(Node {
        id: 0, x: 0.0, y: 0.0, w, h, rot: 0.0, fill, stroke, stroke_w, opacity: 1.0, link: "".into(), show: "".into(), bind: Rc::new([]),
        href: "".into(), every: false, on: 0, name: "".into(), locked: false, group: 0, dash: 0.0, shadow: 0.0, repeat: false, kind, extra: None, art: Rc::new([]), shown: true,
    })
}

impl Editor {
    /// A node from its description, not yet part of the document.
    pub(crate) fn make(&mut self, a: &Json) -> Result<Node, String> {
        // Inputs used to keep their Lua name under "name".
        if let (Some("input"), None, Some(n), Json::Obj(o)) = (a.get("kind").and_then(Json::str), a.get("input"), a.get("name"), a) {
            let mut o = o.clone();
            o.push(("input".into(), n.clone()));
            o.retain(|(k, _)| k != "name");
            return self.make(&Json::Obj(o));
        }
        if self.doc.nodes.len() >= MAX_NODES {
            return Err("the document is full".into());
        }
        if self.lenient {
            return Ok(self.make_what_we_can(a));
        }
        let kind = string(a.get("kind").ok_or("add needs a kind")?, "kind")?;
        let mut n = blank(kind).ok_or_else(|| format!("unknown kind \"{kind}\""))?;
        n.id = self.doc.next;
        match &mut n.kind {
            Kind::Chart(c) => {
                // Something sensible from the first table, so a dropped chart isn't blank.
                if let Some(t) = self.doc.data.tables.first() {
                    let numeric = |i: usize| t.len > 0 && t.columns[i].num(0).is_some();
                    let x = (0..t.cols.len()).find(|i| !numeric(*i)).unwrap_or(0);
                    let y = (0..t.cols.len()).find(|i| *i != x && numeric(*i));
                    c.data = t.name.clone();
                    c.x = t.cols.get(x).cloned().unwrap_or_default();
                    c.y = y.map(|i| t.cols[i].clone()).into_iter().collect();
                }
            }
            Kind::Table(v) => v.data = self.doc.data.tables.first().map_or("".into(), |t| t.name.clone()),
            Kind::Input(i) => i.name = format!("input{}", n.id).into(),
            Kind::Component(c) => {
                let name = string(a.get("use").ok_or("a component element needs use = its name")?, "use")?;
                let size = self.doc.components.iter().find(|c| *c.name == *name).map(|c| (c.w, c.h));
                (n.w, n.h) = size.ok_or_else(|| format!("no component \"{name}\""))?;
                c.name = name.into();
            }
            _ => {}
        }
        patch(&mut n, a, &mut self.doc.assets)?;
        if matches!(n.kind, Kind::Image { asset: u32::MAX }) {
            return Err("an image needs src".into());
        }
        Ok(n)
    }
    /// From a file, one odd property shouldn't cost the whole document. What
    /// can't be read is kept aside, noted, and written back when saving.
    fn make_what_we_can(&mut self, a: &Json) -> Node {
        self.lenient = false;
        let n = self.make(a).unwrap_or_else(|why| {
            let what = format!("{} {}", a.get("kind").and_then(Json::str).unwrap_or("element"), a.get("id").and_then(Json::num).unwrap_or(self.doc.next as f64));
            // Without the parts that fail one by one.
            let mut odd = vec![];
            if let (Json::Obj(o), Some(mut try_on)) = (a, a.get("kind").and_then(Json::str).and_then(blank)) {
                let mut good = vec![];
                for kv in o {
                    let one = Json::Obj(vec![kv.clone()]);
                    match patch(&mut try_on, &one, &mut vec![]) {
                        Ok(()) => good.push(kv.clone()),
                        Err(e) => {
                            self.notes.push(format!("{what}: {e}"));
                            odd.push(kv.clone());
                        }
                    }
                }
                if !odd.is_empty() {
                    if let Ok(mut n) = self.make(&Json::Obj(good)) {
                        n.extra = Some(Rc::new(Json::Obj(odd)));
                        return n;
                    }
                }
            }
            if odd.is_empty() {
                self.notes.push(format!("{what}: {why}"));
            }
            let mut n = blank("custom").unwrap();
            n.id = self.doc.next;
            n.kind = Kind::Custom { code: "".into() };
            n.name = format!("Not shown: {what}").into();
            for (k, to) in [("x", 0), ("y", 1), ("w", 2), ("h", 3)] {
                if let Some(v) = a.get(k).and_then(Json::num).filter(|v| v.abs() < 1e6) {
                    *[&mut n.x, &mut n.y, &mut n.w, &mut n.h][to] = v as f32;
                }
            }
            let Json::Obj(o) = a else { return n };
            let mut o = o.clone();
            if a.get("kind").is_none() {
                o.push(("kind".into(), "".into()));
            }
            n.extra = Some(Rc::new(Json::Obj(o)));
            n
        });
        self.lenient = true;
        n
    }
    pub(crate) fn add(&mut self, a: &Json) -> Result<Id, String> {
        let mut n = self.make(a)?;
        self.draw(&mut n);
        let id = n.id;
        let is_input = matches!(n.kind, Kind::Input(_));
        self.apply(Op::Put(self.doc.nodes.len(), n));
        if is_input {
            self.default_input(id, a.get("value"));
        }
        Ok(id)
    }
}
