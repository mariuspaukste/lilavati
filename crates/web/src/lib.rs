//! The editor behind a small C-style interface, so the page needs no
//! generated glue: numbers in, bytes out through one shared buffer.
use lilavati_core::data::Table;
use lilavati_core::editor::View;
use lilavati_core::font::FILES;
use lilavati_core::interact::Tool;
use lilavati_core::json::Json;
use lilavati_core::model::*;
use lilavati_core::render::List;
use lilavati_script::Desk;

pub struct App {
    pub desk: Desk,
    list: List,
    /// The last reply.
    pub out: Vec<u8>,
}

impl Default for App {
    fn default() -> Self {
        App { desk: Desk::default(), list: List::default(), out: vec![] }
    }
}

const TOOLS: [Tool; 6] = [Tool::Select, Tool::Hand, Tool::Rect, Tool::Ellipse, Tool::Line, Tool::Pen];

impl App {
    /// Pointer, view and mode changes. Returns flags: 1 repaint the scene,
    /// 2 repaint the overlay, 4 start editing the selected text.
    pub fn input(&mut self, kind: u32, a: f32, b: f32, c: f32) -> u32 {
        self.desk.ed.doc.page.begin();
        let e = &mut self.desk.ed;
        match kind {
            0 => e.pointer_down([a, b], c as u32),
            1 => e.pointer_move([a, b], c as u32),
            2 => e.pointer_up([a, b], c as u32),
            3 => e.pointer_cancel(),
            4 => e.pan(a, b),
            5 => e.zoom_at([a, b], c),
            6 => e.resize_view(a, b, c),
            7 => e.set_tool(TOOLS[(a as usize).min(5)]),
            8 => e.set_viewing(a != 0.0),
            9 => e.fit(a as u32, b, c != 0.0),
            10 => e.set_editing(a as u32),
            12 => e.go_to(a as u32, b, c != 0.0),
            13 => e.set_whole(a != 0.0),
            14 => e.show_element(a as u32),
            11 => e.set_view(View { x: a, y: b, zoom: c, ..e.view() }),
            _ => {}
        }
        // A script that looks at inputs runs again when one is moved or tapped.
        if matches!(kind, 1 | 2) && self.desk.behind() {
            let flowed = self.desk.ed.unflow();
            self.desk.follow();
            if flowed {
                self.desk.ed.reflow();
            }
        }
        let e = &mut self.desk.ed;
        let (scene, over) = e.needs_paint();
        scene as u32 | (over as u32) << 1 | (e.take_edit_request() as u32) << 2
    }

    /// Fill `out` with a display list: 0 scene, 1 overlay, 2 a page at a scale, 3 a sheet of the PDF.
    pub fn paint(&mut self, which: u32, page: u32, scale: f32) {
        self.desk.ed.doc.page.begin();
        match which {
            0 => self.desk.ed.paint(&mut self.list),
            1 => self.desk.ed.paint_overlay(&mut self.list),
            3 => self.desk.ed.paint_sheet(page, scale, &mut self.list),
            _ => self.desk.ed.paint_page(page, scale, &mut self.list),
        }
        self.out.clear();
        self.out.extend(self.list.words.iter().flat_map(|w| w.to_le_bytes()));
    }

    /// Text in, text out. The first byte of the reply is 1 for success.
    /// Commands starting with @ are for the page; the rest are editor commands.
    pub fn exec(&mut self, name: &str, raw: &[u8]) {
        self.desk.ed.doc.page.begin();
        let arg = &*String::from_utf8_lossy(if matches!(name, "@unpack" | "@compare") { &[] } else { raw });
        // The phone layout is only for looking at. Everything else works on the
        // document itself, and the layout is made again from the result.
        let flowed = !matches!(name, "@live" | "@charts" | "@drawn" | "@measured" | "@playing" | "@view" | "@boxes" | "@tip" | "@state" | "@asset" | "@font" | "@tools" | "@guide" | "@sketch" | "@compare" | "@names" | "@value" | "@tidy" | "@beside" | "@shot" | "@styles" | "@restyle" | "@restyled" | "@stopped") && self.desk.ed.unflow();
        let r = if name == "@unpack" { self.desk.unpack(raw).map(|_| vec![]) } else if name == "@compare" { compared(raw) } else { self.answer(name, arg) };
        if flowed {
            self.desk.ed.reflow();
        }
        self.out.clear();
        self.out.push(r.is_ok() as u8);
        self.out.extend(match r {
            Ok(b) => b,
            Err(e) => e.into_bytes(),
        });
    }

    fn answer(&mut self, name: &str, arg: &str) -> Result<Vec<u8>, String> {
        let text = |s: String| Ok(s.into_bytes());
        match name {
            "@resume" => {
                self.desk.resume(arg);
                Ok(vec![])
            }
            "@guide" => text(lilavati_script::guide::GUIDE.into()),
            // A picture of an example, made aside from the open document.
            "@sketch" => {
                let mut d = lilavati_script::Desk::default();
                d.ed.set_today(self.desk.ed.doc.data.today);
                d.ed.doc.data.charts = self.desk.ed.doc.data.charts.clone();
                d.open(&lilavati_script::guide::staged(arg, 460.0))?;
                Ok(d.ed.shot(lilavati_core::picture::View::Page, 0, 920.0, 0.0, 1600.0).png)
            }
            // The first page of a document that isn't open, small.
            "@cover" => {
                let mut d = lilavati_script::Desk::default();
                d.ed.set_today(self.desk.ed.doc.data.today);
                d.ed.doc.data.library = self.desk.ed.doc.data.library.clone();
                d.ed.doc.data.charts = self.desk.ed.doc.data.charts.clone();
                d.open(arg)?;
                Ok(d.ed.shot(lilavati_core::picture::View::Page, 0, 360.0, 0.0, 460.0).png)
            }
            // Which pages look otherwise in two versions of the open document: { old, now }.
            "@beside" => {
                let j = Json::parse(arg)?;
                let mut both = vec![];
                for k in ["old", "now"] { both.push(self.desk.aside(j.get(k).and_then(Json::str).ok_or("old and now are missing")?)); }
                // One that had stopped has no pages, and the other is shown by itself.
                let count: Vec<u32> = both.iter().map(|d| d.as_ref().map_or(0, |d| d.ed.doc.page.count)).collect();
                let why = both.iter().map(|d| d.as_ref().err().map_or(Json::Null, |e| Json::from(&**e))).collect::<Vec<_>>();
                // Small pictures, row by row: how much of the page each row is, and what is in it.
                let mut small = |n: usize, p: u32| -> Option<(f32, u32, Vec<u8>)> {
                    if p >= count[n] { return None; }
                    let s = both[n].as_mut().ok()?.ed.shot(lilavati_core::picture::View::Page, p, 220.0, 0.0, 3000.0);
                    match lilavati_core::image::decode(&s.png) { Some(lilavati_core::image::Picture::Raw { w, h, rgb, .. }) => Some((s.to / h as f32, w, rgb)), _ => None }
                };
                let mut pages = vec![];
                for p in 0..count[0].max(count[1]).min(60) {
                    // From a little above the first difference on, as much as there is room for.
                    let (top, high) = match (small(0, p), small(1, p)) {
                        (Some((k, w, a)), Some((_, _, b))) => {
                            let row = w as usize * 3;
                            let n = a.len().max(b.len()) / row;
                            let off = |i: &usize| a.get(i * row..(i + 1) * row) != b.get(i * row..(i + 1) * row);
                            let Some(first) = (0..n).find(off) else { continue };
                            let last = (0..n).rev().find(off).unwrap_or(first);
                            let top = (first as f32 * k - 50.0).max(0.0);
                            (top, (last as f32 * k + 50.0 - top).clamp(220.0, 620.0))
                        }
                        _ => (0.0, 620.0),
                    };
                    pages.push(Json::obj().with("page", p).with("top", top).with("high", high));
                }
                self.desk.ed.doc.page.begin();
                text(Json::obj().with("old", count[0]).with("now", count[1]).with("pages", pages).with("why", why).to_string())
            }
            // A page of another version, or a part of it: { script, page, w, top, high }.
            "@shot" => {
                let j = Json::parse(arg)?;
                let n = |k: &str, d: f64| j.get(k).and_then(Json::num).unwrap_or(d) as f32;
                let (mut d, w) = (self.desk.aside(j.get("script").and_then(Json::str).ok_or("script is missing")?)?, n("w", 800.0).clamp(50.0, 2000.0));
                let k = w / d.ed.doc.page.w;
                let s = d.ed.shot(lilavati_core::picture::View::Page, n("page", 0.0) as u32, w, n("top", 0.0), n("high", 2600.0 / k as f64) * k);
                self.desk.ed.doc.page.begin();
                Ok(s.png)
            }
            // A PDF for one person, made aside: { payload, language, settings }. What is open stays as it is.
            "@filled" => {
                let j = Json::parse(arg)?;
                let mut d = lilavati_script::Desk::default();
                let own = &self.desk.ed.doc.data;
                let (library, charts, today) = (own.library.clone(), own.charts.clone(), own.today);
                d.ed.set_today(today);
                d.ed.doc.data.library = library;
                d.ed.doc.data.charts = charts.clone();
                d.open(&self.desk.text())?;
                d.ed.doc.data.charts = charts;
                if let Some(l) = j.get("language").and_then(Json::str) { d.read_by(l); }
                if let Some(Json::Obj(o)) = j.get("settings") { for (k, v) in o { d.customize(k, v)?; } }
                if let Some(p) = j.get("payload") { d.send(p.clone())?; }
                if let Some(m) = &d.mistake { return Err(if m.line > 0 { format!("line {}: {}", m.line, m.what) } else { m.what.to_string() }); }
                Ok(d.ed.pdf().bytes)
            }
            // The tools that Claude has, for asking on the page itself.
            "@desk" => text(Json::Arr(lilavati_script::desk_tools()).to_string()),
            "@tool" => {
                let j = Json::parse(arg)?;
                text(self.desk.tool(j.get("name").and_then(Json::str).unwrap_or(""), j.get("input").unwrap_or(&Json::obj()))?)
            }
            "@load" => self.desk.open(arg).map(|_| vec![]),
            "@block" => {
                self.desk.ed.set_block(arg.parse().unwrap_or(0));
                Ok(vec![])
            }
            // Another state of this document, from someone else who has it open.
            "@adopt" => {
                self.desk.write(arg);
                Ok(vec![])
            },
            "@join" => {
                let j = Json::parse(arg)?;
                let of = |k: &str| j.get(k).and_then(Json::str).ok_or_else(|| format!("{k} is missing"));
                let c = self.desk.join(of("base")?, of("theirs")?)?;
                text(Json::from(c.into_iter().map(Json::from).collect::<Vec<_>>()).to_string())
            }
            // The same without touching the document that is open.
            "@merge" => {
                let j = Json::parse(arg)?;
                let of = |k: &str| j.get(k).and_then(Json::str).ok_or_else(|| format!("{k} is missing"));
                text(lilavati_script::join_texts(of("base")?, of("ours")?, of("theirs")?)?.0)
            }
            "@mcp" => {
                let desk = &mut self.desk;
                text(lilavati_mcp::handle(arg, "", lilavati_mcp::tools, |n, a| lilavati_mcp::call(desk, n, a)).map_or(String::new(), |j| j.to_string()))
            }
            // For the editor: names with their places, what belongs together, and tips.
            "@names" => text(self.desk.names().to_string()),
            // What a name holds: { name, line, col, path, script }.
            "@value" => text(self.desk.value(&Json::parse(arg)?).to_string()),
            // The same script with its lines in order.
            "@tidy" => text(lilavati_script::tidy(arg)?),
            "@save" => text(self.desk.text()),
            // The script as it is being typed. Says what is wrong with it, if anything.
            // Another tool's document as a script: { name, text, beside: { "a.png": base64 } }
            "@port" => {
                let j = Json::parse(arg)?;
                let of = |k: &str| j.get(k).and_then(Json::str).ok_or("name and text are missing");
                let near = |n: &str| j.get("beside")?.get(n.rsplit('/').next()?)?.str().map(lilavati_core::image::base64);
                // The names of all files that came along, for one that looks for spreadsheets.
                let near = |n: &str| if n == "\u{0}" { let Some(Json::Obj(o)) = j.get("beside") else { return None }; Some(o.iter().map(|o| &*o.0).collect::<Vec<_>>().join("\n").into_bytes()) } else { near(n) };
                match j.get("data").and_then(Json::str) {
                    Some(b) => text(lilavati_script::port::port_bytes(of("name")?, &lilavati_core::image::base64(b), &near)?),
                    None => text(lilavati_script::port::port(of("name")?, of("text")?, &near)?),
                }
            }
            "@narrative" => {
                let a = Json::parse(arg)?;
                let (r, put) = lilavati_script::narrative::ask(&a)?;
                if put {
                    let s = lilavati_script::narrative::put(&self.desk.text(), a.get("library").and_then(Json::str).unwrap_or("library"), r.get("csv").and_then(Json::str).unwrap_or(""));
                    self.desk.write(&s);
                }
                text(r.to_string())
            }
            "@write" => {
                self.desk.write(arg);
                text(self.told().to_string())
            }
            // The elements that the script made, as a document without a script.
            "@flat" => text(lilavati_script::save(&self.desk.ed)),
            // How tall web content turned out: [id, height].
            "@measured" => {
                let j = Json::parse(arg)?;
                let at = |i: usize| j.arr().and_then(|a| a.get(i)).and_then(Json::num).unwrap_or(0.0);
                text(self.desk.measured(at(0) as u32, at(1) as f32).to_string())
            }
            "@customize" => {
                let j = Json::parse(arg)?;
                self.desk.customize(j.get("name").and_then(Json::str).unwrap_or(""), j.get("value").unwrap_or(&Json::Null)).map(|_| vec![])
            }
            "@today" => {
                self.desk.ed.set_today(lilavati_core::date::parse(arg).unwrap_or(0));
                Ok(vec![])
            }
            // Charts for a library that only the host can run, and what it drew.
            "@charts" if arg == "?" => text(self.desk.ed.doc.data.charts.borrow().waiting().to_string()),
            "@charts" => text(self.desk.ed.charts().to_string()),
            "@drawn" => {
                self.desk.ed.drawn(&Json::parse(arg)?);
                Ok(vec![])
            }
            "@live" => text(self.desk.ed.live().to_string()),
            "@view" => {
                let v = self.desk.ed.view();
                text(format!("{} {} {}", v.x, v.y, v.zoom))
            }
            "@playing" => {
                self.desk.ed.set_live(Json::parse(arg)?.arr().unwrap_or(&[]).iter().filter_map(Json::num).map(|n| n as u32).collect());
                Ok(vec![])
            }
            "@shots" => {
                let Json::Obj(o) = Json::parse(arg)? else { return Err("shots must be an object".into()) };
                let ok = |s: &&str| s.starts_with("data:image/png;base64,") || s.starts_with("data:image/jpeg;base64,");
                self.desk.ed.set_shots(o.iter().filter_map(|(k, v)| {
                    let of = |i: usize| v.arr().and_then(|a| a.get(i)).and_then(Json::str);
                    Some((k.parse().ok()?, of(0).filter(ok)?.into(), of(1).filter(|s| s.starts_with("<svg")).unwrap_or("").into()))
                }).collect());
                Ok(vec![])
            }
            // Texts chosen by data: look through them, try them, give them to translators and take them back.
            "@tryout" => { let a = Json::parse(arg)?; text(if let Some(n) = a.get("run").and_then(Json::num) { self.desk.person(n as usize)?.to_string() } else { self.desk.tryout(&a)?.report().to_string() }) }
            "@texts" => text(self.desk.narrate(&Json::parse(arg)?)?.to_string()),
            "@parts" => text(self.desk.parts.to_string()),
            // A picture of a component by itself: { name, props }.
            "@part" => {
                let j = Json::parse(arg)?;
                self.desk.sketch(j.get("name").and_then(Json::str).unwrap_or(""), j.get("props").unwrap_or(&Json::Null))
            }
            "@reader" => {
                self.desk.read_by(arg);
                Ok(vec![])
            }
            // Documents that a script uses and that aren't here yet.
            "@needs" => text(Json::from(self.desk.needs(arg).into_iter().map(Json::from).collect::<Vec<_>>()).to_string()),
            "@shares" => text(lilavati_script::shares(arg).to_string()),
            // One of them: its name with its text, or with why it can't be had.
            "@share" => {
                let j = Json::parse(arg)?;
                let of = |k: &str| j.get(k).and_then(Json::str);
                self.desk.share(of("name").ok_or("name is missing")?, of("text").map(Into::into).ok_or_else(|| of("why").unwrap_or("it can't be had").to_string()));
                text(self.told().to_string())
            }
            "@phone" => text(self.desk.ed.on_phone().to_string()),
            // Heights at other widths: [[id, width, height, html], ...].
            "@heights" => {
                let j = Json::parse(arg)?;
                let tall = std::rc::Rc::make_mut(&mut self.desk.ed.doc.data.tall);
                for x in j.arr().unwrap_or(&[]) {
                    if let Some([Json::Num(id), Json::Num(w), Json::Num(h), Json::Str(html)]) = x.arr() {
                        if (1.0..=50_000.0).contains(h) {
                            tall.learn(*id as u32, html, *w as f32, *h as f32);
                        }
                    }
                }
                Ok(vec![])
            }
            "@sheets" => text(self.desk.ed.sheets().to_string()),
            "@layer" => text(self.desk.ed.part(arg)),
            "@html" => text(self.desk.ed.html()),
            "@pack" => Ok(self.desk.ed.pack()),
            "@lua" if self.desk.scripted() => Err("The script makes this document, so change it there".into()),
            "@lua" => text(lilavati_script::run(&mut self.desk.ed, arg)?),
            "@tools" => text(Json::Arr(lilavati_script::tools()).to_string()),
            "@state" => text(self.state().to_string()),
            // Only what stopped the script, for those who ask often: { line, what } or null.
            "@stopped" => text(self.desk.mistake.as_ref().map_or(Json::Null, |m| Json::obj().with("line", m.line).with("what", &*m.what)).to_string()),
            "@asset" => text(arg.parse().ok().and_then(|i: usize| self.desk.ed.doc.assets.get(i)).map(|s| s.to_string()).unwrap_or_default()),
            "@font" => { let i: usize = arg.parse().map_err(|_| "no such font")?; Ok(FILES.get(i).copied().or_else(|| lilavati_core::fonts::get(i).map(|f| f.data)).ok_or("no such font")?.to_vec()) }
            // All fonts that were brought in, and names without a file that documents ask for.
            "@fonts" => text(Json::Arr(lilavati_core::fonts::list().into_iter().map(|(n, files)| Json::obj().with("name", n).with("own", n == lilavati_core::fonts::DEVANAGARI).with("files", files.into_iter().map(|(i, b, s)| Json::obj().with("file", i as f32).with("bold", b).with("italic", s)).collect::<Vec<_>>())).collect::<Vec<_>>()).to_string()),
            // { data: base64, name: if it should be known by another }
            "@addfont" => {
                let j = Json::parse(arg)?;
                let a = lilavati_core::fonts::add(&lilavati_core::image::base64(j.get("data").and_then(Json::str).ok_or("no data")?), j.get("name").and_then(Json::str))?;
                text(Json::obj().with("name", a.family.as_str()).with("bold", a.bold).with("italic", a.italic).to_string())
            }
            // Styles by name, and the script in another one.
            "@styles" => text(Json::from(lilavati_script::styles().iter().map(|s| Json::obj().with("name", s.0).with("about", s.1)).collect::<Vec<_>>()).to_string()),
            "@restyled" => { let j = Json::parse(arg)?; let of = |k: &str| j.get(k).and_then(Json::str).ok_or("script and style are missing"); text(lilavati_script::restyle(of("script")?, of("style")?)?) }
            "@restyle" => text(lilavati_script::restyle(&self.desk.text(), arg)?),
            "@ported" => text(self.desk.ported().to_string()),
            "@dropfont" => { lilavati_core::fonts::remove(arg); Ok(vec![]) }
            "@data" => {
                let j = Json::parse(arg)?;
                let name = j.get("name").and_then(Json::str).ok_or("no name")?;
                let t = match (j.get("csv").and_then(Json::str), j.get("rows")) {
                    (Some(c), _) => Table::from_csv(name, c)?,
                    (_, Some(r)) => Table::from_json(name, None, r)?,
                    _ => return Err("no rows".into()),
                };
                self.desk.give(t).map(|_| vec![])
            }
            "@pdf" => {
                let p = if arg.is_empty() { self.desk.ed.pdf() } else { self.desk.ed.pdf_each(arg)? };
                let missing: String = p.missing.iter().take(20).collect();
                let head = Json::obj().with("pages", p.pages).with("missing", missing).to_string();
                let mut out = (head.len() as u32).to_le_bytes().to_vec();
                out.extend(head.bytes());
                out.extend(p.bytes);
                Ok(out)
            }
            // Where elements are on what is shown now: x, y, width, height.
            "@boxes" => {
                let ids = Json::parse(arg)?;
                let d = &self.desk.ed.doc;
                let of = |j: &Json| d.node(j.num()? as u32).filter(|n| n.shown).map(|n| Json::from(vec![Json::from(n.x), Json::from(n.y), Json::from(n.w), Json::from(n.h)]));
                text(Json::from(ids.arr().unwrap_or(&[]).iter().filter_map(of).collect::<Vec<_>>()).to_string())
            }
            "@tip" => {
                let j = Json::parse(arg)?;
                let at = |i: usize| j.arr().and_then(|a| a.get(i)).and_then(Json::num).unwrap_or(-1.0) as f32;
                let p = [at(0), at(1)];
                let mut o = Json::obj();
                if let Some((_, t)) = self.desk.ed.tip_at(p) {
                    o = o.with("text", &*t.text);
                    if !t.link.is_empty() {
                        o = o.with("link", &*t.link);
                    }
                    if let Some((c, v)) = &t.pick {
                        let on = self.desk.ed.doc.data.filter(c) == Some(v);
                        o = o.with("column", &**c).with("value", v.to_json()).with("on", on);
                    }
                }
                if let Some(n) = self.desk.ed.component_at(p) {
                    o = o.with("component", n);
                }
                if let Some((id, l)) = self.desk.ed.top_at(p).and_then(|n| self.desk.lines.iter().find(|l| l.0 == n)) {
                    o = o.with("line", *l).with("on_id", *id);
                }
                if let Some(n) = self.desk.ed.node_at(p) {
                    if o.get("link").is_none() {
                        o = o.with("link", &*n.href);
                    }
                    if let Kind::Input(i) = &n.kind {
                        let c = lilavati_core::art::choices(i, &self.desk.ed.doc.data);
                        let v = self.desk.ed.doc.data.input(&i.name).map_or(Json::Null, |v| v.to_json());
                        o = o
                            .with("input", n.to_json(&[]))
                            .with("value", v)
                            .with("choices", c.iter().map(|c| c.to_json()).collect::<Vec<_>>());
                    }
                }
                text(o.to_string())
            }
            _ => {
                let a = if arg.is_empty() { Json::obj() } else { Json::parse(arg)? };
                if self.desk.scripted() {
                    match name {
                        "setting" if a.get("remove").is_none() => {
                            let n = a.get("name").and_then(Json::str).unwrap_or("");
                            return self.desk.customize(n, a.get("value").unwrap_or(&Json::Null)).map(|_| b"null".to_vec());
                        }
                        "payload" if a.get("value").is_some() => return self.desk.send(a.get("value").unwrap().clone()).map(|_| b"null".to_vec()),
                        "input" | "filter" => {
                            let r = lilavati_script::call_tool(&mut self.desk.ed, name, &a)?;
                            self.desk.follow();
                            return text(r.to_string());
                        }
                        "list" | "get" | "check" | "language" | "payload" => {}
                        _ => return Err("The script makes this document, so change it there".into()),
                    }
                }
                text(lilavati_script::call_tool(&mut self.desk.ed, name, &a)?.to_string())
            }
        }
    }

    /// The mistake in the script, or null.
    fn told(&self) -> Json {
        self.desk.mistake.as_ref().map_or(Json::Null, |m| Json::obj().with("line", m.line).with("what", &*m.what))
    }

    /// What the page's own controls show.
    fn state(&self) -> Json {
        let e = &self.desk.ed;
        let (undo, redo) = e.can_undo();
        let v = e.view();
        let nodes: Vec<Json> = e
            .selection()
            .iter()
            .take(1)
            .filter_map(|i| e.doc.node(*i))
            .map(|n| n.to_json(&[]).with("shown", n.shown))
            .collect();
        let p = e.doc.page;
        let tables: Vec<Json> = e
            .doc
            .data
            .tables
            .iter()
            .map(|t| Json::obj().with("name", &*t.name).with("rows", t.len).with("lua", &*t.code).with("error", &*t.error).with("url", &*t.url).with("every", t.every).with("cols", t.cols.iter().map(|c| Json::from(&**c)).collect::<Vec<_>>()).with("numbers", t.cols.iter().zip(&t.columns).filter(|(_, c)| t.len > 0 && c.num(0).is_some()).map(|(n, _)| Json::from(&**n)).collect::<Vec<_>>()).with("first", if t.len > 0 { t.columns.iter().map(|c| c.get(0).to_json()).collect::<Vec<_>>() } else { vec![] }))
            .collect();
        let filters: Vec<Json> = e.doc.data.filters.iter().map(|(c, v)| Json::obj().with("column", &**c).with("value", v.to_json())).collect();
        Json::obj()
            .with("undo", undo)
            .with("redo", redo)
            .with("rev", e.rev as f64)
            .with("tool", TOOLS.iter().position(|t| *t == e.tool()).unwrap_or(0))
            .with("count", e.selection().len())
            .with("ids", e.selection().iter().map(|i| Json::from(*i)).collect::<Vec<_>>())
            .with("total", e.doc.nodes().len())
            .with("nodes", nodes)
            .with("view", Json::obj().with("x", v.x).with("y", v.y).with("zoom", v.zoom))
            .with("byHand", false)
            .with("script", self.desk.scripted())
            .with("placed", self.desk.placed.clone())
            .with("texts", self.desk.texts.arr().unwrap_or(&[]).iter().map(|t| Json::obj().with("name", t.get("name").cloned().unwrap_or(Json::Null)).with("line", t.get("line").cloned().unwrap_or(Json::Null))).collect::<Vec<_>>())
            .with("speaks", self.desk.told.get("langs").cloned().filter(|_| !e.doc.data.inputs.iter().any(|i| &*i.0 == "language")).unwrap_or(Json::Arr(vec![])))
            .with("speaking", &*e.doc.data.lang().code)
            .with("mistake", self.told())
            .with("lines", self.desk.lines.iter().map(|(i, l)| Json::from(vec![Json::from(*i), Json::from(*l)])).collect::<Vec<_>>())
            .with("notes", e.notes.iter().map(|n| Json::from(&**n)).collect::<Vec<_>>())
            .with("payload", outline(&e.doc.data.payload))
            .with("settings", e.doc.data.settings.iter().map(|s| s.to_json()).collect::<Vec<_>>())
            .with("components", e.doc.components.iter().map(|c| Json::obj().with("name", &*c.name).with("w", c.w).with("h", c.h).with("settings", c.settings.iter().map(|s| s.to_json()).collect::<Vec<_>>())).collect::<Vec<_>>())
            .with("title", &*e.doc.title)
            .with("page", Json::obj().with("w", p.w).with("h", p.h).with("color", p.color.css()).with("count", p.count).with("single", p.single).with("fixed", p.fixed).with("flow", lilavati_core::model::FLOWS[p.flow as usize]).with("current", e.current()).with("lang", &*e.doc.data.lang))
            .with("langs", lilavati_core::lang::built_in().iter().filter(|b| e.doc.data.languages.iter().all(|l| l.code != b.code)).chain(e.doc.data.languages.iter()).map(|l| Json::from(vec![Json::from(&*l.code), Json::from(&*l.name)])).collect::<Vec<_>>())
            .with("tables", tables)
            .with("filters", filters)
    }
}

#[cfg(target_arch = "wasm32")]
mod ffi {
    use super::App;
    use std::cell::RefCell;

    thread_local! {
        static APP: RefCell<App> = RefCell::new(App::default());
        static ARG: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }

    /// Make room for `n` bytes of argument and say where to put them.
    #[no_mangle]
    pub extern "C" fn arg(n: usize) -> *mut u8 {
        ARG.with_borrow_mut(|a| {
            a.clear();
            a.resize(n, 0);
            a.as_mut_ptr()
        })
    }
    #[no_mangle]
    pub extern "C" fn input(kind: u32, a: f32, b: f32, c: f32) -> u32 {
        APP.with_borrow_mut(|x| x.input(kind, a, b, c))
    }
    #[no_mangle]
    pub extern "C" fn paint(which: u32, page: u32, scale: f32) {
        APP.with_borrow_mut(|x| x.paint(which, page, scale))
    }
    /// The argument buffer holds the name (`split` bytes), then the argument.
    #[no_mangle]
    pub extern "C" fn exec(split: usize) {
        let a = ARG.take();
        let (n, v) = a.split_at(split.min(a.len()));
        APP.with_borrow_mut(|x| x.exec(&String::from_utf8_lossy(n), v))
    }
    #[no_mangle]
    pub extern "C" fn out() -> *const u8 {
        APP.with_borrow(|x| x.out.as_ptr())
    }
    #[no_mangle]
    pub extern "C" fn out_len() -> usize {
        APP.with_borrow(|x| x.out.len())
    }
}

/// Two PDFs: the length of a JSON, that JSON with the length of the old one and
/// with what may differ, the old one, the new one.
fn compared(raw: &[u8]) -> Result<Vec<u8>, String> {
    use lilavati_core::compare::{compare, told, May};
    let (n, rest) = raw.split_first_chunk::<4>().ok_or("nothing to compare")?;
    let (head, rest) = rest.split_at_checked(u32::from_le_bytes(*n) as usize).ok_or("nothing to compare")?;
    let j = Json::parse(&String::from_utf8_lossy(head))?;
    let (old, new) = rest.split_at_checked(j.get("old").and_then(Json::num).unwrap_or(0.0) as usize).ok_or("nothing to compare")?;
    let r = compare(old, new, &May::from(&j))?;
    let words = told(&r);
    Ok(r.with("told", words).to_string().into_bytes())
}

/// The fields of a payload for a menu: path, whether it's a list, and the keys
/// of a list's rows. Null without a payload.
fn outline(j: &Json) -> Json {
    fn walk(j: &Json, at: &str, depth: u32, out: &mut Vec<Json>) {
        let mut say = |is: &str, keys: Vec<Json>| if out.len() < 60 { out.push(vec![Json::from(at), is.into(), keys.into()].into()) };
        match j {
            Json::Arr(a) => say("list", if let Some(Json::Obj(o)) = a.first() { o.iter().map(|(k, _)| Json::from(&**k)).collect() } else { vec![] }),
            Json::Obj(o) if depth < 5 => {
                for (k, v) in o {
                    let plain = k.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') && !k.is_empty() && !k.as_bytes()[0].is_ascii_digit();
                    walk(v, &if plain { format!("{at}.{k}") } else { format!("{at}[{}]", Json::from(&**k)) }, depth + 1, out);
                }
            }
            Json::Obj(_) | Json::Null => {}
            _ => say("value", vec![]),
        }
    }
    let mut out = vec![];
    walk(j, "payload", 0, &mut out);
    if *j == Json::Null { Json::Null } else { out.into() }
}
