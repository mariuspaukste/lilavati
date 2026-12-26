//! The commands that the page, Lua, MCP and Claude share.
use crate::data::{Cell, Setting, Table};
use crate::editor::{Editor, Op};
use crate::lang::{self, Lang};
use crate::json::Json;
use crate::model::*;
use crate::props::*;
use std::rc::Rc;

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
input: control select|toggle|slider|text with input = its name, read in Lua as input.<name>; column makes a select filter that data column. \
custom: code is Lua that draws with rect{}, ellipse{}, path{}, text{} inside w by h; text{w=} shortens long words; end with return <height> if the data decides how tall it gets. \
html: html = everyday HTML and CSS (text, lists, tables, boxes, display:flex, <style> with plain selectors) is drawn by the editor, takes the height it needs and is identical in the PDF; {{ }} and {% %} work inside and values are escaped. HTML with <script>, <canvas>, <video>, external images, grid, animation and so on runs in a sandboxed frame of w by h on the web and gets a stand-in in the PDF: a picture of its canvas, or what can be drawn. paper = HTML used in the PDF instead. In scripts: lila.set(name, value) sets an input, lila.on(f) hears inputs, lila.still(canvas) gives the picture for the PDF. video: video = https address (YouTube, Vimeo or a file), title, src = poster image; paper shows the poster and a QR code. Prefer Lua custom widgets for drawings, since they are sharp in both; they also have qr{ text=, x=, y=, w= }. The Lua value paper is true while drawing the PDF. Any element: on = screen or paper shows it in only one of them. Dates are text like 2026-12-24; Lua has today() days(a,b) adddays addmonths datefmt(d) in the document's language, or with 'short', 'month' or a pattern such as 'D MMM YYYY'; fmt(n, 2) and money(n, 'EUR') likewise. One template in several languages: tr{en='Total', lt='Iš viso'}, or tr('total') with a data table named words whose first column is the key and the others are named after languages; plural(n, 'diena', 'dienos', 'dienų'); lang is the current code. filter.<column> is the active filter, so show = filter.region reveals detail after a chart is tapped. a link of input.tab=costs makes a button or tab that sets an input (input.a=1&b=2 sets two). With md = true, text has **bold**, *italic*, [link](https://...), [link](#2), [colored]{#c5352b}, # headings, - bullets. Text can hold Lua blocks: {% for _, r in ipairs(rows(sales)) do %}- {{ r.city }}\n{% end %}, and {% if x then %}..{% else %}..{% end %}. component: use = its name; each = Lua list of rows repeats it with every row as props, in columns with gap between; heights add up. every = true shows an element on all pages, for menus and footers. link may contain {{ }}. Any element: show = Lua condition such as input.region == 'North'; link; rot (degrees); opacity; repeat = also draw on continuation pages. Returns the new id.";

pub const PROPS: &str = r##""html":{"type":"string"},"paper":{"type":"string"},"live":{"enum":["auto","always","never"]},"video":{"type":"string"},"on":{"enum":["both","screen","paper"]},"x":{"type":"number"},"y":{"type":"number"},"w":{"type":"number"},"h":{"type":"number"},"rot":{"type":"number"},"fill":{"type":"string"},"stroke":{"type":"string"},"stroke_w":{"type":"number"},"opacity":{"type":"number"},"show":{"type":"string"},"link":{"type":"string"},"repeat":{"type":"boolean"},"radius":{"type":"number"},"points":{"type":"array","description":"[x,y] pairs as fractions of the box","items":{"type":"array","items":{"type":"number"}}},"closed":{"type":"boolean"},"text":{"type":"string"},"size":{"type":"number","description":"font size"},"font":{"enum":["sans","serif","mono"]},"bold":{"type":"boolean"},"italic":{"type":"boolean"},"align":{"enum":["left","center","right"]},"src":{"type":"string","description":"data:image URL"},"md":{"type":"boolean","description":"read **bold**, *italic*, `code`, # headings, - bullets"},"type":{"enum":["bar","hbar","line","area","pie","stacked","scatter","radar"]},"by":{"type":"string","description":"split into one series per value of this column"},"sort":{"enum":["none","value","label"]},"limit":{"type":"integer"},"colors":{"type":"array","items":{"type":"string"},"description":"chart: series colors, #rrggbb"},"goal":{"type":"number","description":"reference line"},"unit":{"type":"string","description":"after numbers, e.g. \" €\""},"names":{"type":"array","items":{"type":"string"},"description":"chart: what to call each value column; may hold {{ }}, like title, unit, heads and labels"},"heads":{"type":"array","items":{"type":"string"},"description":"table headings"},"style":{"type":"string","description":"Lua per table cell; sees value, col, row; returns nil, text, or {text=,color=,fill=,bold=,bar=0..1,align=,cols=,rows=}"},"data":{"type":"string"},"xcol":{"type":"string"},"ycols":{"type":"array","items":{"type":"string"}},"agg":{"enum":["sum","avg","count","min","max"]},"title":{"type":"string"},"cols":{"type":"array","items":{"type":"string"}},"total":{"type":"boolean"},"merge":{"type":"array","items":{"type":"string"},"description":"table: columns where equal values below each other become one cell; \"*\" for all with words"},"groups":{"type":"array","items":{"type":"string"},"description":"table: a name above each column; equal names side by side become one cell"},"wrap":{"type":"boolean","description":"table: long words go on in another line; true unless said otherwise"},"sort":{"type":"boolean","description":"table: tapping a heading sorts by it; true unless said otherwise"},"borders":{"type":"boolean","description":"table: lines around every cell"},"repeat_head":{"type":"boolean","description":"table: headings come again on each page"},"clip":{"type":"boolean","description":"show only the rows that fit; no extra PDF pages"},"code":{"type":"string"},"control":{"enum":["select","toggle","slider","text"]},"input":{"type":"string","description":"name of an input in Lua"},"name":{"type":"string","description":"label for the author"},"bind":{"type":"object","description":"property = Lua expression, e.g. {\"fill\":\"setting.accent\"}"},"locked":{"type":"boolean"},"dash":{"type":"number"},"shadow":{"type":"number"},"leading":{"type":"number"},"wrap":{"enum":["plain","pretty","balance"],"description":"pretty: no short word alone on the last line; balance: lines about as wide, for headings"},"use":{"type":"string"},"each":{"type":"string","description":"Lua list of rows, e.g. rows(products)"},"only":{"type":"string","description":"component: a column; each copy then sees only the rows where it equals prop.<column>, for one panel per region"},"top":{"type":"number","description":"chart: the axis reaches at least this value, so panels can share a scale"},"columns":{"type":"integer"},"gap":{"type":"number"},"every":{"type":"boolean"},"props":{"type":"object"},"label":{"type":"string"},"options":{"type":"array","items":{"type":"string"}},"column":{"type":"string"},"min":{"type":"number"},"max":{"type":"number"},"value":{}"##;

const IDS: &str = r#""ids":{"type":"array","items":{"type":"integer"},"description":"defaults to the selection"}"#;

pub const COMMANDS: &[Command] = &[
    Command { name: "add", help: NODE_HELP, props: r#""kind":{"enum":["rect","ellipse","line","path","text","image","chart","table","custom","input","component","html","video"]},$PROPS"# },
    Command { name: "set", help: "Change properties of elements. Takes ids plus any property that add takes.", props: "$IDS,$PROPS" },
    Command { name: "delete", help: "Delete elements.", props: "$IDS" },
    Command { name: "duplicate", help: "Copy elements, offset by dx, dy. Returns the new ids.", props: r#"$IDS,"dx":{"type":"number"},"dy":{"type":"number"}"# },
    Command { name: "order", help: "Restack elements.", props: r#"$IDS,"to":{"enum":["front","back","up","down"]}"# },
    Command { name: "align", help: "Align elements with each other, or one element with its page.", props: r#"$IDS,"to":{"enum":["left","center","right","top","middle","bottom"]}"# },
    Command { name: "get", help: "All properties of one element.", props: r#""id":{"type":"integer"}"# },
    Command { name: "list", help: "Pages, data tables, inputs and every element, back to front.", props: "" },
    Command { name: "check", help: "Look the document over on the page, on a phone and on paper, and list words that overlap, are covered, cut off, tiny, faint or missing from the PDF fonts. Use it after building or changing something; an empty list is good.", props: "" },
    Command { name: "select", help: "Select elements on the canvas.", props: "$IDS" },
    Command { name: "page", help: "Set the size of all pages, their color, how many there are, and the document title. A4 is 794 x 1123.", props: r#""w":{"type":"number"},"h":{"type":"number"},"color":{"type":"string"},"count":{"type":"integer"},"title":{"type":"string"},"lang":{"type":"string","description":"language for numbers, dates, sorting and built-in words: en, en-US, lt, lv, et, pl, de, fr, es, it, pt, pt-BR, nl, sv, nb, da, fi, cs, uk, ru. Or places to look, first match wins: payload.language or input.language or lt"},"single":{"type":"boolean","description":"when viewing, show one page at a time, like a website"},"font":{"type":"string","description":"the font where none is named: sans, serif, mono, or one that was brought in"},"fixed":{"type":"boolean","description":"on phones keep the layout instead of rearranging it into one column"},"flow":{"enum":["off","pages","taller"],"description":"when text, tables or repeated blocks outgrow their place, push what is below them down: on to new pages (best for reports) or by making the page taller (best for websites and dashboards). Shows when viewing and exporting"}"# },
    Command { name: "data", help: "Add or replace a data table from csv text (1 234,50 €, $1,234.50 and 24.12.2026 are understood; notes in the reply say how), from rows (objects, or arrays plus cols), or computed: lua code that returns a list of row objects made from other tables, e.g. return pivot(sales, 'region', 'month', 'amount'). It recomputes when data, filters or inputs change. url makes the page reload CSV or JSON from that address, every so many seconds. remove=true deletes it.", props: r#""name":{"type":"string"},"lua":{"type":"string"},"url":{"type":"string"},"every":{"type":"integer"},"csv":{"type":"string"},"cols":{"type":"array","items":{"type":"string"}},"rows":{"type":"array"},"remove":{"type":"boolean"}"# },
    Command { name: "payload", help: "Fill the document from one JSON value of any shape, such as an order with its lines or a candidate with scores. Expressions read payload.customer.name; a missing field is nil and never an error. Conditions: show = \"not payload.paid\", {% if payload.total > 1000 then %}. Repeat: {% for _, r in ipairs(payload.items) do %} or a component with each = \"payload.items\". Highest and lowest: top(payload.skills, 3, \"score\"), bottom(payload.skills, 5, \"score\"), without(list, other). For charts, make a computed table: return payload.items. Without value it returns the current payload; remove=true clears it.", props: r#""value":{},"remove":{"type":"boolean"}"# },
    Command { name: "language", help: "Change how a language writes things in this document, or add one. Give only what differs. With just a code, returns the whole configuration of that language. Dates use YYYY MMMM MMM MM D dddd and so on. money places {-} {sign} {n}. plural is Lua that says which form goes with n: n == 1 and 1 or 2. letters are pairs such as \"cč sš\": letters of their own in the alphabet, and the one before; \"i=y\" sorts y as i. Then choose it with page lang.", props: r#""code":{"type":"string"},"name":{"type":"string"},"like":{"type":"string","description":"code of the language that fills in the rest"},"decimal":{"type":"string"},"group":{"type":"string","description":"between thousands"},"group_from":{"type":"number","description":"group numbers from here on"},"months":{"description":"12 names, as a list or with spaces between"},"months_with_day":{"description":"when a day stands beside"},"months_short":{},"weekdays":{"description":"7 names from Monday"},"weekdays_short":{},"long":{"type":"string","description":"usual date"},"short":{"type":"string","description":"date in digits"},"month":{"type":"string","description":"month with year"},"thousand":{"type":"string"},"million":{"type":"string"},"billion":{"type":"string"},"money":{"type":"string"},"currencies":{"type":"object","description":"signs by code, such as EUR"},"whole":{"description":"currencies without cents"},"plural":{"type":"string"},"letters":{},"words":{"type":"object","description":"all, total, none, more ({} is the number), goal, other, scan"},"remove":{"type":"boolean"}"# },
    Command { name: "filter", help: "Show only rows where a column has this value, in every table that has the column. Leave out value to clear it.", props: r#""column":{"type":"string"},"value":{}"# },
    Command { name: "input", help: "Set the current value of an input.", props: r#""name":{"type":"string"},"value":{}"# },
    Command { name: "setting", help: "Expose a value for others to change without the full editor, such as a brand color. Link it with bind = {fill = 'setting.accent'} or read {{ setting.company }} in text. With only name and value it changes the value. remove=true deletes it.", props: r#""name":{"type":"string"},"label":{"type":"string"},"type":{"enum":["text","color","number","toggle","choice","image","long"]},"value":{},"options":{"type":"array","items":{"type":"string"}},"group":{"type":"string","description":"heading, e.g. Branding"},"remove":{"type":"boolean"}"# },
    Command { name: "component", help: "Turn elements (ids or the selection) into a reusable component, replaced by its first copy. Or define it with nodes (positions from its top left) and settings. Inside, expressions read prop.<setting>. own lists document settings that each copy gets for itself. Add copies with add kind=component use=<name> props={...}. The same name updates every copy.", props: r#""name":{"type":"string"},$IDS,"nodes":{"type":"array"},"settings":{"type":"array"},"own":{"type":"array","items":{"type":"string"}},"w":{"type":"number"},"h":{"type":"number"},"remove":{"type":"boolean"}"# },
    Command { name: "detach", help: "Turn component copies back into separate elements.", props: "$IDS" },
    Command { name: "group", help: "Make elements selectable as one, or with on=false undo that.", props: r#"$IDS,"on":{"type":"boolean"}"# },
    Command { name: "undo", help: "Undo the last step.", props: "" },
    Command { name: "redo", help: "Redo.", props: "" },
];

/// JSON Schema of a document in its JSON form, from the same descriptions.
pub fn schema() -> Json {
    let help = |name: &str| COMMANDS.iter().find(|c| c.name == name).unwrap();
    let of = |name: &str| Json::parse(&format!("{{{}}}", help(name).props.replace("$PROPS", PROPS).replace("$IDS", IDS))).expect("command schemas are valid JSON");
    let object = |props: Json, need: &[&str]| Json::obj().with("type", "object").with("required", need.iter().map(|n| Json::from(*n)).collect::<Vec<_>>()).with("properties", props);
    let list = |of: Json| Json::obj().with("type", "array").with("items", of);
    let refer = |to: &str| Json::obj().with("$ref", format!("#/$defs/{to}"));
    let mut element = of("add");
    if let Json::Obj(o) = &mut element {
        o.push(("id".into(), Json::obj().with("type", "integer")));
        o.push(("props".into(), Json::obj().with("type", "object")));
    }
    Json::obj()
        .with("$schema", "https://json-schema.org/draft/2020-12/schema")
        .with("title", "Lilavati document")
        .with("type", "object")
        .with("properties", Json::obj()
            .with("lilavati", Json::obj().with("type", "integer").with("description", "the oldest format version that can read this file"))
            .with("title", Json::obj().with("type", "string"))
            .with("lang", Json::obj().with("type", "string"))
            .with("languages", list(object(of("language"), &["code"])).with("description", help("language").help))
            .with("page", object(of("page"), &[]))
            .with("payload", Json::obj().with("description", help("payload").help))
            .with("data", list(object(of("data"), &["name"])))
            .with("filters", Json::obj().with("type", "object"))
            .with("settings", list(object(of("setting"), &["name"])))
            .with("components", list(refer("component")))
            .with("nodes", list(refer("element")))
            .with("pictures", Json::obj().with("type", "object").with("description", "data URLs by name; elsewhere pic:<name> stands for them")))
        .with("$defs", Json::obj()
            .with("element", object(element, &["kind"]).with("description", help("add").help))
            .with("component", object(Json::obj()
                .with("name", Json::obj().with("type", "string"))
                .with("w", Json::obj().with("type", "number"))
                .with("h", Json::obj().with("type", "number"))
                .with("settings", list(object(of("setting"), &["name"])))
                .with("nodes", list(refer("element"))), &["name"])))
}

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

fn rename(s: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find(from) {
        let after = &rest[i + from.len()..];
        let whole = !after.starts_with(|c: char| c.is_alphanumeric() || c == '_');
        out.push_str(&rest[..i]);
        out.push_str(if whole { to } else { from });
        rest = after;
    }
    out + rest
}

impl Editor {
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

    pub(crate) fn targets(&self, a: &Json) -> Result<Vec<Id>, String> {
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
                    patch(&mut n, a, &mut self.doc.assets)?;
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
                if let Some(v) = a.get("fixed") {
                    p.fixed = flag(v, "fixed")?;
                }
                if let Some(v) = a.get("like") {
                    let v = string(v, "like")?;
                    p.like = crate::fonts::LIKES.iter().position(|l| *l == v).ok_or("like is own, browser or office")? as u8;
                }
                if let Some(v) = a.get("kerning") {
                    p.kerning = flag(v, "kerning")?;
                }
                if let Some(v) = a.get("font") {
                    p.font = crate::fonts::number(&string(v, "font")?)?;
                }
                if let Some(v) = a.get("flow") {
                    p.flow = match string(v, "flow")? {
                        "pages" => Flowing::Pages,
                        "taller" => Flowing::Taller,
                        "off" => Flowing::Off,
                        _ => return Err("flow is off, pages or taller".into()),
                    };
                }
                if let Some(v) = a.get("title") {
                    self.doc.title = string(v, "title")?.chars().take(200).collect();
                    self.rev += 1;
                }
                if let Some(v) = a.get("lang") {
                    let l = string(v, "lang")?.trim();
                    for p in l.split(" of ").next().unwrap_or("").split(" or ").map(str::trim).filter(|p| !p.is_empty() && *p != "en") {
                        let place = p == "reader" || ["payload.", "input.", "setting."].iter().any(|k| p.strip_prefix(k).is_some_and(|n| !n.is_empty()));
                        if !place && lang::find(&self.doc.data.languages, p).is_none() {
                            let known: Vec<String> = lang::built_in().iter().chain(self.doc.data.languages.iter()).map(|l| l.code.clone()).collect();
                            let e = format!("lang can't be \"{p}\". Use {}, or a place to look, such as \"payload.language or lt\"", known.join(", "));
                            if !self.lenient {
                                return Err(e);
                            }
                            self.notes.push(e);
                        }
                    }
                    let l = if l == "en" { "" } else { l };
                    if l != &*self.doc.data.lang {
                        self.apply(Op::Lang(l.into()));
                        self.refresh();
                    }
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
                    let mut notes = vec![];
                    let mut new = match (a.get("lua"), a.get("csv"), a.get("rows")) {
                        (Some(l), _, _) => Table::computed(name, string(l, "lua")?),
                        (_, Some(c), _) => {
                            let (t, n) = crate::csv::read(name, string(c, "csv")?)?;
                            notes = n;
                            t
                        }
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
                    reply = Json::obj().with("columns", new.cols.join(", ")).with("rows", new.len);
                    if !notes.is_empty() {
                        reply = reply.with("notes", notes.join("; "));
                    }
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
                    reply = Json::obj().with("columns", t.cols.join(", ")).with("rows", t.len);
                }
                Ok(reply)
            }
            "payload" => {
                let new = match a.get("value") {
                    _ if a.get("remove").and_then(Json::bool) == Some(true) => Json::Null,
                    // Text is JSON that hasn't been read yet.
                    Some(Json::Str(s)) => Json::parse(s).map_err(|e| format!("the payload isn't valid JSON: {e}"))?,
                    Some(v) => v.clone(),
                    None => return Ok((*self.doc.data.payload).clone()),
                };
                if !matches!(new, Json::Obj(_) | Json::Arr(_) | Json::Null) {
                    return Err("the payload must be a JSON object or list".into());
                }
                self.apply(Op::Payload(Rc::new(crate::data::tidy(&new, 0)?)));
                self.refresh();
                Ok(Json::Null)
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
                // Links may set inputs that have no control, such as the open tab.
                if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
                    return Err("an input name can use letters, digits and _".into());
                }
                let column = column.unwrap_or_default();
                self.set_input(&name, v.clone());
                if !column.is_empty() {
                    self.set_filter(&column, Some(v));
                }
                self.refresh();
                Ok(Json::Null)
            }
            "setting" => {
                let name = string(a.get("name").ok_or("a setting needs a name")?, "name")?;
                let mut all = self.doc.data.settings.to_vec();
                let at = all.iter().position(|s| *s.name == *name);
                if a.get("remove").and_then(Json::bool) == Some(true) {
                    all.remove(at.ok_or_else(|| format!("no setting \"{name}\""))?);
                } else {
                    let new = Setting::from_json(a, at.map(|i| &all[i]))?;
                    match at {
                        Some(i) => all[i] = new,
                        None => all.push(new),
                    }
                }
                self.apply(Op::Settings(all.into()));
                self.refresh();
                Ok(Json::Null)
            }
            "language" => {
                let code = string(a.get("code").ok_or("which language? Give its code, such as lt")?, "code")?;
                let mut own = self.doc.data.languages.to_vec();
                let at = own.iter().position(|l| l.code.eq_ignore_ascii_case(code));
                if a.get("remove").and_then(Json::bool) == Some(true) {
                    own.remove(at.ok_or_else(|| format!("the document doesn't change \"{code}\""))?);
                } else if matches!(a, Json::Obj(o) if o.len() == 1) {
                    return Ok(lang::find(&own, code).ok_or_else(|| format!("no language \"{code}\""))?.all.clone());
                } else {
                    // Based on what comes along, or on another of the document's own.
                    let known: Vec<Rc<Lang>> = own.iter().filter(|l| !l.code.eq_ignore_ascii_case(code)).chain(lang::built_in().iter()).cloned().collect();
                    let known: Vec<Rc<Lang>> = lang::built_in().iter().take(1).cloned().chain(known).collect();
                    let new = Rc::new(Lang::new(a, &known)?);
                    match at {
                        Some(i) => own[i] = new,
                        None => own.push(new),
                    }
                }
                self.apply(Op::Languages(own.into()));
                self.refresh();
                Ok(Json::Null)
            }
            "component" => self.component(a),
            "detach" => {
                let mut out = vec![];
                for id in self.targets(a)? {
                    let at = self.doc.pos(id).unwrap();
                    let n = self.doc.nodes[at].clone();
                    let Kind::Component(c) = &n.kind else { continue };
                    if !c.each.is_empty() {
                        return Err("This block repeats for each row. Clear that first to take one copy apart".into());
                    }
                    let Some(comp) = self.doc.components.iter().find(|x| x.name == c.name).cloned() else { continue };
                    self.apply(Op::Del(id));
                    let (sx, sy) = (n.w / comp.w.max(1.0), n.h / comp.h.max(1.0));
                    let group = self.doc.next;
                    // Draw with this copy's values, so linked properties keep them.
                    self.doc.data.props = comp.settings.iter().map(|s| (s.name.clone(), c.props.iter().find(|p| p.0 == s.name).map_or(s.value.clone(), |p| p.1.clone()))).collect();
                    for (k, child) in comp.nodes.iter().enumerate() {
                        let mut m = child.clone();
                        m.id = self.doc.next;
                        m.group = group;
                        (m.x, m.y, m.w, m.h) = (n.x + m.x * sx, n.y + m.y * sy, m.w * sx, m.h * sy);
                        self.draw(&mut m);
                        out.push(m.id);
                        self.apply(Op::Put(at + k, m));
                    }
                    self.doc.data.props.clear();
                }
                self.select(out.clone());
                Ok(out.into_iter().map(Json::from).collect::<Vec<_>>().into())
            }
            "group" => {
                let on = a.get("on").and_then(Json::bool).unwrap_or(true);
                let group = if on { self.doc.next } else { 0 };
                self.doc.next += on as u32;
                for id in self.targets(a)? {
                    let mut n = self.doc.node(id).unwrap().clone();
                    n.group = group;
                    self.update(n);
                }
                Ok(Json::Null)
            }
            "check" => Ok(self.check().iter().map(|p| p.json()).collect::<Vec<_>>().into()),
            "undo" => Ok(self.undo().into()),
            "redo" => Ok(self.redo().into()),
            _ => Err(format!(
                "unknown command \"{name}\". Commands: {}",
                COMMANDS.iter().map(|c| c.name).collect::<Vec<_>>().join(", ")
            )),
        }
    }

    /// Define a component from elements, from a description, or remove one.
    pub(crate) fn component(&mut self, a: &Json) -> Result<Json, String> {
        let name = string(a.get("name").ok_or("a component needs a name")?, "name")?.trim().to_string();
        if name.is_empty() {
            return Err("a component needs a name".into());
        }
        let mut all = self.doc.components.to_vec();
        let at = all.iter().position(|c| *c.name == *name);
        if a.get("remove").and_then(Json::bool) == Some(true) {
            all.remove(at.ok_or_else(|| format!("no component \"{name}\""))?);
            self.apply(Op::Components(all.into()));
            self.refresh();
            return Ok(Json::Null);
        }
        let old = at.map(|i| all[i].clone());
        let mut settings = old.as_ref().map_or(vec![], |c| c.settings.clone());
        for s in a.get("settings").and_then(Json::arr).unwrap_or(&[]) {
            let name = s.get("name").and_then(Json::str).unwrap_or("");
            let k = settings.iter().position(|x| *x.name == *name);
            let new = Setting::from_json(s, k.map(|k| &settings[k]))?;
            match k {
                Some(k) => settings[k] = new,
                None => settings.push(new),
            }
        }
        let mut swap: Option<(Vec<Id>, Rect)> = None;
        let (mut nodes, mut w, mut h) = old.as_ref().map_or((vec![], 100.0, 100.0), |c| (c.nodes.clone(), c.w, c.h));
        if let Some(list) = a.get("nodes").and_then(Json::arr) {
            nodes = list.iter().map(|n| self.make(n)).collect::<Result<_, _>>()?;
            let r = nodes.iter().fold(Rect::EMPTY, |r, n| r.union(&n.frame()));
            (w, h) = if nodes.is_empty() { (100.0, 100.0) } else { (r.x1, r.y1) };
        } else if a.get("settings").is_none() || a.get("ids").is_some() {
            let mut ids = self.targets(a)?;
            if ids.is_empty() {
                return Err("select what the component is made of first".into());
            }
            ids.sort_by_key(|id| self.doc.pos(*id));
            nodes = ids.iter().map(|id| self.doc.node(*id).unwrap().clone()).collect();
            if nodes.iter().any(|n| matches!(&n.kind, Kind::Component(c) if *c.name == *name)) {
                return Err("a component can't contain itself".into());
            }
            let r = nodes.iter().fold(Rect::EMPTY, |r, n| r.union(&n.frame()));
            for n in &mut nodes {
                n.x -= r.x0;
                n.y -= r.y0;
                n.group = 0;
            }
            (w, h) = (r.x1 - r.x0, r.y1 - r.y0);
            swap = Some((ids, r));
        }
        if let Some(v) = a.get("w") {
            w = num(v, "w")?.max(1.0);
        }
        if let Some(v) = a.get("h") {
            h = num(v, "h")?.max(1.0);
        }
        // Document settings that each copy should have for itself.
        for own in a.get("own").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::str) {
            let s = self.doc.data.settings.iter().find(|s| *s.name == *own).ok_or_else(|| format!("no setting \"{own}\""))?.clone();
            settings.retain(|x| x.name != s.name);
            settings.push(s);
            let (from, to) = (format!("setting.{own}"), format!("prop.{own}"));
            for n in &mut nodes {
                n.bind = n.bind.iter().map(|(k, e)| (k.clone(), rename(e, &from, &to))).collect();
                n.show = rename(&n.show, &from, &to).into();
                match &mut n.kind {
                    Kind::Text(t) => t.text = rename(&t.text, &from, &to).into(),
                    Kind::Custom { code } => *code = rename(code, &from, &to).into(),
                    Kind::Html(t) => (t.html, t.paper) = (rename(&t.html, &from, &to).into(), rename(&t.paper, &from, &to).into()),
                    _ => {}
                }
            }
        }
        for (i, n) in nodes.iter_mut().enumerate() {
            n.id = i as u32 + 1;
        }
        let new = Rc::new(Component { name: name.as_str().into(), w, h, settings, nodes });
        match at {
            Some(i) => all[i] = new,
            None => all.push(new),
        }
        self.apply(Op::Components(all.into()));
        self.refresh();
        let mut reply = Json::Null;
        if let Some((ids, r)) = swap {
            let at = self.doc.pos(ids[0]).unwrap();
            for id in ids {
                self.apply(Op::Del(id));
            }
            let mut n = self.make(&Json::obj().with("kind", "component").with("use", name).with("x", r.x0).with("y", r.y0))?;
            self.draw(&mut n);
            reply = n.id.into();
            self.select(vec![n.id]);
            self.apply(Op::Put(at, n));
        }
        Ok(reply)
    }

    pub(crate) fn describe(&self, n: &Node) -> Json {
        let j = n.to_json(&self.doc.assets);
        match &n.kind {
            Kind::Input(i) => j.with("value", self.doc.data.input(&i.name).map_or(Json::Null, Cell::to_json)),
            _ => j,
        }
    }

    pub(crate) fn list(&self) -> Json {
        let p = &self.doc.page;
        let page = Json::obj().with("title", &*self.doc.title).with("w", p.w).with("h", p.h).with("color", p.color.css()).with("count", p.count).with("single", p.single).with("fixed", p.fixed).with("flow", FLOWS[p.flow as usize]).with_some("font", (p.font > 0).then(|| crate::fonts::name(p.font))).with_some("kerning", (!p.kerning).then_some(false)).with_some("like", (p.like > 0).then(|| crate::fonts::LIKES[p.like as usize]));
        let tables: Vec<Json> = self
            .doc
            .data
            .tables
            .iter()
            .map(|t| {
                let first = if t.len > 0 { Json::Arr(t.columns.iter().map(|c| c.get(0).to_json()).collect()) } else { Json::Null };
                Json::obj().with("name", &*t.name).with("cols", t.cols.join(", ")).with("rows", t.len).with("first_row", first)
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
        Json::obj().with("page", page).with("tables", tables).with("settings", self.doc.data.settings.iter().map(Setting::to_json).collect::<Vec<_>>()).with("components", self.doc.components.iter().map(|c| Json::obj().with("name", &*c.name).with("settings", c.settings.iter().map(Setting::to_json).collect::<Vec<_>>())).collect::<Vec<_>>()).with("filters", self.filters()).with("nodes", nodes)
    }
    pub(crate) fn filters(&self) -> Json {
        Json::Obj(self.doc.data.filters.iter().map(|(c, v)| (c.clone(), v.to_json())).collect())
    }
}
