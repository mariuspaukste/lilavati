//! Export as one plain web page: text stays text, links stay links, and no
//! script or WASM is needed. Holds the wide layout and the phone one, and the
//! browser shows whichever fits.
use crate::art::{number_pages, Ink, Prim};
use crate::editor::Editor;

use crate::model::*;
use crate::props::{element_link, input_link, page_link};
use std::fmt::Write;

/// Text made safe to put inside HTML.
pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 32 && c != '\n' && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}
/// What `frame.html` gives live content, for pages without the editor.
const FRAME: &str = "<meta charset=\"utf-8\"><style>body{margin:0;font:16px/1.4 Arial,sans-serif}table{border-collapse:collapse}</style><script>window.lila={set(){},still(){},on(f){f({})}}</script>";
/// Two decimals are plenty, and "10" is shorter than "10.00".
fn n(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}
fn paint(o: &mut String, name: &str, c: Color) {
    if !c.visible() {
        let _ = write!(o, " {name}=\"none\"");
        return;
    }
    let _ = write!(o, " {name}=\"#{:06x}\"", c.0 >> 8);
    if c.0 & 255 != 255 {
        let _ = write!(o, " {name}-opacity=\"{}\"", n((c.0 & 255) as f32 / 255.0));
    }
}
fn ink(o: &mut String, i: &Ink) {
    paint(o, "fill", i.fill);
    if i.stroke.visible() && i.width > 0.0 {
        paint(o, "stroke", i.stroke);
        let _ = write!(o, " stroke-width=\"{}\"", n(i.width));
        if i.dash > 0.0 {
            let _ = write!(o, " stroke-dasharray=\"{}\"", n(i.dash));
        }
    }
}

impl Editor {
    /// The document, if it is nothing but one web page from edge to edge.
    fn whole_page(&self) -> Option<&str> {
        let mut shown = self.doc.nodes.iter().filter(|n| n.shown && n.on != 2);
        let (n, None) = (shown.next()?, shown.next()) else { return None };
        match &n.kind {
            Kind::Html(t) if t.live == 3 && !t.run.is_empty() && n.x < 1.0 && n.w > self.doc.page.w - 2.0 => Some(&t.run),
            _ => None,
        }
    }
    /// Web content as the phone layout of an exported page has it: what a
    /// browser should measure first.
    pub fn on_phone(&mut self) -> crate::json::Json {
        use crate::json::Json;
        let was = (self.view, self.scale, self.viewing, self.current);
        let flowed = self.unflow();
        self.viewing = true;
        self.scale = 1.0;
        self.view.w = 390.0;
        self.reflow();
        let list: Vec<Json> = self.doc.nodes.iter().filter_map(|n| match &n.kind {
            Kind::Html(t) if t.live == 3 && !t.run.is_empty() && self.doc.data.tall.exact(&t.run, n.w).is_none() => Some(Json::obj().with("id", n.id).with("w", n.w).with("html", &*t.run).with("color", n.fill.css())),
            _ => None,
        }).collect();
        self.unflow();
        (self.view, self.scale, self.viewing, self.current) = was;
        if flowed {
            self.reflow();
        }
        Json::Arr(list)
    }
    pub fn html(&mut self) -> String {
        if let Some(page) = self.whole_page() {
            return format!(
                "<!DOCTYPE html>\n<html lang=\"{}\">\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<title>{}</title>\n<meta name=\"generator\" content=\"Lilavati\">\n{}\n{page}\n</html>\n",
                self.doc.data.lang().code, esc(&self.doc.title), FRAME.replace("<meta charset=\"utf-8\">", "")
            );
        }
        let single = self.doc.page.single && self.doc.page.count > 1;
        let (wide, phone) = (self.part("page"), self.part("phone"));
        let color = self.doc.page.color;
        let mut css = format!(
            "body{{margin:0;background:{}}}svg{{display:block;width:100%;height:auto;margin:0 auto}}.wide svg{{max-width:{}px}}text{{white-space:pre;font-kerning:{}}}a:hover{{opacity:.8}}",
            if color.visible() { color.css() } else { "#fff".into() },
            n(self.doc.page.w * if single { 1.25 } else { 1.0 }),
            if crate::fonts::kerning() { "normal" } else { "none" }
        );
        if !phone.is_empty() {
            css += ".phone{display:none}@media(max-width:699px){.wide{display:none}.phone{display:block}}";
        }
        if single {
            // The address picks the page; without one, the first is shown.
            css += "section{display:none}section:target,main:not(:has(:target)) section:first-of-type{display:block}";
        }
        if wide.contains("lilamath") || phone.contains("lilamath") {
            // Formulas need shapes that computers don't have.
            css += &format!("@font-face{{font-family:lilamath;src:url(data:font/ttf;base64,{})}}", crate::image::to_base64(crate::font::FILES[6]));
        }
        for (name, files) in crate::fonts::list() {
            // The page has to look the same where nobody has this font.
            if !wide.contains(&format!("'{name}',Arial")) && !phone.contains(&format!("'{name}',Arial")) { continue; }
            for (file, bold, italic) in files {
                css += &format!("@font-face{{font-family:'{name}';font-weight:{};font-style:{};src:url(data:font/ttf;base64,{})}}", if bold { 700 } else { 400 }, if italic { "italic" } else { "normal" }, crate::image::to_base64(crate::font::of_file(file).data));
            }
        }
        format!(
            "<!DOCTYPE html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<title>{}</title>\n<meta name=\"generator\" content=\"Lilavati\">\n<style>{css}</style>\n</head>\n<body>\n{wide}{phone}</body>\n</html>\n",
            self.doc.data.lang().code,
            esc(&self.doc.title)
        )
    }

    /// Only the drawing of it, as SVG: the "page", as on a "phone" if that is
    /// another one, or the sheets of "paper".
    pub fn part(&mut self, what: &str) -> String {
        if what == "paper" {
            return self.on_paper(|e| e.layer("wide"));
        }
        let was = (self.view, self.scale, self.viewing, self.current);
        let flowed = self.unflow();
        let mut o = String::new();
        if what == "phone" {
            // Borrow the phone layout for a moment.
            (self.viewing, self.scale, self.view.w) = (true, 1.0, 390.0);
            self.reflow();
            if self.wide.is_some() {
                o = self.layer("phone");
            }
        } else {
            self.spread(300);
            o = self.layer("wide");
        }
        self.unflow();
        (self.view, self.scale, self.viewing, self.current) = was;
        if flowed {
            self.reflow();
        }
        o
    }

    fn layer(&self, class: &str) -> String {
        let page = self.doc.page;
        let mut o = format!("<main class=\"{class}\">\n");
        for i in 0..page.count {
            let r = page.rect(i);
            let h = self.heights.get(i as usize).map_or(page.h, |h| h + 16.0);
            let _ = writeln!(o, "<section id=\"{}{}\"><svg viewBox=\"0 0 {} {}\" role=\"group\">", if class == "phone" { "m" } else { "p" }, i + 1, n(page.w), n(h));
            if page.color.visible() {
                let _ = writeln!(o, "<rect width=\"100%\" height=\"100%\" fill=\"{}\"/>", page.color.css());
            }
            for (node, b) in self.doc.nodes.iter().zip(&self.doc.bounds) {
                if !node.shown || !(page.runs(node, i) || !node.every && b.hits(&r)) {
                    continue;
                }
                let top = if node.every { page.rect(page.at(node.center()[1])).y0 } else { r.y0 };
                self.element(&mut o, node, top, i, class);
            }
            // Joined pages keep a place for links to jump to.
            for (k, y) in self.starts.iter().enumerate().skip(1).filter(|_| self.wide.is_some() && !page.single) {
                let _ = writeln!(o, "<rect id=\"m{}\" y=\"{}\" width=\"1\" height=\"1\" fill=\"none\"/>", k + 1, n(*y));
            }
            o.push_str("</svg></section>\n");
        }
        o + "</main>\n"
    }

    fn element(&self, o: &mut String, node: &Node, top: f32, page: u32, class: &str) {
        let at = |to: &str| -> Option<String> {
            if to.is_empty() || input_link(to).is_some() {
                return None;
            }
            let kind = if class == "phone" { "m" } else { "p" };
            Some(match page_link(to) {
                Some(_) if element_link(to).is_some_and(|id| self.doc.node(id).is_some()) => format!("#{kind}e{}", element_link(to).unwrap_or(0)),
                Some(p) => format!("#{}{}", if class == "phone" { "m" } else { "p" }, p + 1),
                None => to.into(),
            })
        };
        let open = |o: &mut String, to: &str| {
            let away = !to.starts_with('#');
            let _ = write!(o, "<a href=\"{}\"{}>", esc(to), if away { " target=\"_blank\" rel=\"noopener\"" } else { "" });
        };
        let whole = at(&node.href);
        if let Some(to) = &whole {
            open(o, to);
        }
        if self.wide.as_ref().unwrap_or(&self.doc).heads.as_ref().is_some_and(|h| h.iter().any(|h| h.0 == node.id)) {
            let _ = write!(o, "<g id=\"{}e{}\"></g>", if class == "phone" { "m" } else { "p" }, node.id);
        }
        let _ = write!(o, "<g transform=\"translate({} {})", n(node.x), n(node.y - top));
        if node.rot != 0.0 {
            let _ = write!(o, " rotate({} {} {})", n(node.rot), n(node.w / 2.0), n(node.h / 2.0));
        }
        o.push('"');
        if node.opacity < 1.0 {
            let _ = write!(o, " opacity=\"{}\"", n(node.opacity));
        }
        o.push_str(">\n");
        if let Kind::Html(t) = &node.kind {
            if !t.run.is_empty() {
                // The browser runs it, kept apart from the page around it.
                let _ = writeln!(
                    o,
                    "<foreignObject width=\"{}\" height=\"{}\"><iframe title=\"Web content\" loading=\"lazy\" sandbox=\"allow-scripts allow-popups allow-forms\" style=\"border:0;width:100%;height:100%\" srcdoc=\"{}\"></iframe></foreignObject></g>",
                    n(node.w), n(node.h), esc(&format!("<!DOCTYPE html>{FRAME}<body style=\"color:{}\">{}", node.fill.css(), t.run))
                );
                return;
            }
        }
        for m in node.art.iter() {
            let tip = m.tip.as_ref();
            let p = number_pages(&m.prim, page + 1, self.doc.page.count);
            let link = tip.filter(|_| whole.is_none()).and_then(|t| at(&t.link));
            shape(o, p.as_ref().unwrap_or(&m.prim), tip.map_or("", |t| &t.text), &self.doc.assets);
            if let (Some(to), Some(t)) = (link, tip) {
                // A clear plate over the area, since the link covers several shapes.
                open(o, &to);
                let _ = writeln!(o, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#000\" fill-opacity=\"0\"/></a>", n(t.area.x0), n(t.area.y0), n(t.area.x1 - t.area.x0), n(t.area.y1 - t.area.y0));
            }
        }
        o.push_str("</g>");
        o.push_str(if whole.is_some() { "</a>\n" } else { "\n" });
    }
}

fn shape(o: &mut String, p: &Prim, tip: &str, assets: &[std::rc::Rc<str>]) {
    let name = match p {
        Prim::Rect { x, y, w, h, r, ink: i } => {
            let _ = write!(o, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"", n(*x), n(*y), n(*w), n(*h));
            if *r > 0.0 {
                let _ = write!(o, " rx=\"{}\"", n(r.min(w / 2.0).min(h / 2.0)));
            }
            ink(o, i);
            "rect"
        }
        Prim::Ellipse { x, y, w, h, ink: i } => {
            let _ = write!(o, "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"", n(x + w / 2.0), n(y + h / 2.0), n(w / 2.0), n(h / 2.0));
            ink(o, i);
            "ellipse"
        }
        Prim::Path { pts, closed, ink: i } => {
            o.push_str("<path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"");
            for (k, p) in pts.iter().enumerate() {
                let _ = write!(o, "{}{} {}", if k == 0 { "M" } else { "L" }, n(p[0]), n(p[1]));
            }
            o.push_str(if *closed { "Z\"" } else { "\"" });
            ink(o, i);
            "path"
        }
        Prim::Text { x, y, s, size, face, color, align } => {
            // Lila's fonts have the widths of these, so lines keep their length.
            let family = ["Arial,'Liberation Sans',sans-serif", "'Times New Roman','Liberation Serif',serif", "'Courier New','Liberation Mono',monospace", "lilamath,serif"].get(face.named().font as usize).map_or_else(|| format!("'{}',Arial,sans-serif", crate::fonts::name(face.named().font)), |s| s.to_string());
            let _ = write!(o, "<text x=\"{}\" y=\"{}\" font-size=\"{}\" font-family=\"{family}\"", n(*x), n(*y), n(*size));
            if face.bold {
                o.push_str(" font-weight=\"700\"");
            }
            if face.italic {
                o.push_str(" font-style=\"italic\"");
            }
            if *align > 0 {
                let _ = write!(o, " text-anchor=\"{}\"", ["", "middle", "end"][*align as usize]);
            }
            paint(o, "fill", *color);
            let _ = writeln!(o, ">{}</text>", esc(s));
            return;
        }
        Prim::Turned { at, turn, s, size, face, color } => {
            let _ = write!(o, "<g transform=\"translate({} {}) rotate({})\">", n(at[0]), n(at[1]), n(turn.to_degrees()));
            shape(o, &Prim::Text { x: 0.0, y: 0.0, s: s.clone(), size: *size, face: *face, color: *color, align: 0 }, tip, assets);
            o.push_str("</g>");
            return;
        }
        Prim::Shade { pts, by } => {
            let kind = if by.round { "radialGradient" } else { "linearGradient" };
            let mut g = if by.round { format!(" cx=\"{}\" cy=\"{}\" r=\"{}\">", n(by.from[0]), n(by.from[1]), n(by.long())) } else { format!(" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">", n(by.from[0]), n(by.from[1]), n(by.to[0]), n(by.to[1])) };
            for (t, c) in &by.stops {
                let _ = write!(g, "<stop offset=\"{t:.4}\" stop-color=\"#{:06x}\" stop-opacity=\"{}\"/>", c.0 >> 8, n((c.0 & 255) as f32 / 255.0));
            }
            // The same colors have the same name, wherever they are.
            let id = { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); (kind, &g).hash(&mut h); h.finish() };
            let _ = write!(o, "<{kind} id=\"g{id:x}\" gradientUnits=\"userSpaceOnUse\"{g}</{kind}><path fill=\"url(#g{id:x})\" d=\"");
            for (k, p) in pts.iter().enumerate() {
                let _ = write!(o, "{}{} {}", if k == 0 { "M" } else { "L" }, n(p[0]), n(p[1]));
            }
            o.push_str("Z\"");
            "path"
        }
        Prim::Image { x, y, w, h, asset } => {
            let src = assets.get(*asset as usize).map_or("", |s| &**s);
            let _ = write!(o, "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" href=\"{}\"", n(*x), n(*y), n(*w), n(*h), esc(src));
            "image"
        }
    };
    if tip.is_empty() {
        o.push_str("/>\n");
    } else {
        let _ = writeln!(o, "><title>{}</title></{name}>", esc(tip));
    }
}

