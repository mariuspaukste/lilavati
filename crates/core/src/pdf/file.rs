//! The finished file: pages, pictures, links, bookmarks and what it says about itself.
use super::font::write_font;
use super::objects::*;
use super::tags::Places;
use super::{Ctx, Head, Pdf, Sheet, PT};
use crate::crypt::Lock;
use crate::editor::Editor;
use crate::image::{base64, decode, Picture};
use crate::json::Json;
use std::collections::BTreeMap;
use std::fmt::Write;

impl Editor {
    pub(super) fn write_pdf(&self, cx: Ctx, pages: Vec<Sheet>) -> Pdf {
        let page = self.doc.page;
        let mut out = Out::default();
        out.buf.extend_from_slice(b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n");
        let of = |k: &str| self.doc.file.get(k).and_then(Json::str).map(str::trim).filter(|s| !s.is_empty());
        let may = |k: &str| self.doc.file.get(k) != Some(&Json::Bool(false));
        let files: Vec<(&str, &Json)> = self.doc.file.get("attach").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(|f| Some((f.get("name")?.str()?, f))).collect();
        if of("password").is_some() || !may("print") || !may("copy") {
            let seed: Vec<u8> = pages.iter().flat_map(|p| p.0.bytes()).chain(self.doc.title.bytes()).collect();
            out.lock = Some(Lock::new(of("password").unwrap_or(""), may("print"), may("copy"), &seed));
        }
        let (cat, tree, info, res) = (out.id(), out.id(), out.id(), out.id());
        let mut fonts = String::new();
        for (&i, used) in &cx.used {
            let id = write_font(&mut out, i, used);
            let _ = write!(fonts, "/F{i} {id} 0 R ");
        }
        let mut images = String::new();
        // Colors for four inks look different on every press, so such a file isn't for archives.
        let mut lasting = out.lock.is_none();
        for a in &cx.images {
            let src = self.doc.assets.get(*a as usize).map_or("", |s| &**s);
            let pic = decode(&base64(src.split_once(',').map_or("", |s| s.1)));
            let id = out.id();
            let _ = write!(images, "/I{a} {id} 0 R ");
            let head = |w: u32, h: u32, cs: &str| format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/{cs}/BitsPerComponent 8");
            match pic {
                Some(Picture::Jpeg { w, h, channels, data }) => {
                    let cs = match channels {
                        1 => "DeviceGray",
                        4 => {
                            lasting = false;
                            "DeviceCMYK"
                        }
                        _ => "DeviceRGB",
                    };
                    out.stream(id, &format!("{}/Filter/DCTDecode", head(w, h, cs)), &data);
                }
                Some(Picture::Raw { w, h, rgb, alpha }) => {
                    let mut d = head(w, h, "DeviceRGB");
                    if let Some(a) = alpha {
                        let m = out.id();
                        out.stream(m, &head(w, h, "DeviceGray"), &a);
                        let _ = write!(d, "/SMask {m} 0 R");
                    }
                    out.stream(id, &d, &rgb);
                }
                None => out.stream(id, &head(1, 1, "DeviceGray"), &[0xEE]),
            }
        }
        let gs: String = cx.alphas.iter().map(|a| format!("/A{a}<</ca {0:.3}/CA {0:.3}>>", *a as f32 / 255.0)).collect();
        let (mut gs, mut shades) = (gs, String::new());
        for (i, (color, see)) in cx.shades.iter().enumerate() {
            let id = out.id();
            out.obj(id, color);
            let _ = write!(shades, "/S{i} {id} 0 R ");
            if let Some(see) = see {
                // A picture in gray of how much shows.
                let m = out.id();
                out.stream(m, &format!("/Type/XObject/Subtype/Form/BBox[-30000 -30000 30000 30000]/Group<</S/Transparency/CS/DeviceGray>>/Resources<</Shading<</S {see}>>>>"), b"/S sh");
                let _ = write!(gs, "/M{i}<</ca 1/SMask<</S/Luminosity/G {m} 0 R>>>>");
            }
        }
        out.obj(res, &format!("<</Font<<{fonts}>>/XObject<<{images}>>/ExtGState<<{gs}>>{}>>", if shades.is_empty() { String::new() } else { format!("/Shading<<{shades}>>") }));
        let mut kids = String::new();
        let ids: Vec<usize> = pages.iter().map(|_| out.id()).collect();
        let notes: Vec<Vec<usize>> = pages.iter().map(|p| p.1.iter().map(|_| out.id()).collect()).collect();
        // The tree of tags numbers pages first, then links.
        let mut key = pages.len();
        for (k, ((body, links, h), &id)) in pages.iter().zip(&ids).enumerate() {
            let content = out.id();
            let _ = write!(kids, "{id} 0 R ");
            out.stream(content, "", format!("1 j 1 J\n{body}").as_bytes());
            for (l, &note) in links.iter().zip(&notes[k]) {
                let (n, y) = l.to.strip_prefix('#').map_or(("", None), |u| u.split_once('@').map_or((u, None), |(n, y)| (n, Some(y))));
                let to = match n.parse::<usize>().ok().and_then(|n| ids.get(n)) {
                    Some(p) if y.is_some() => format!("/Dest[{p} 0 R/XYZ 0 {} null]", y.unwrap_or("0")),
                    Some(p) => format!("/Dest[{p} 0 R/Fit]"),
                    None => format!("/A<</S/URI/URI{}>>", uri_string(&l.to)),
                };
                let [x0, y0, x1, y1] = l.at;
                let says = text_string(if l.says.is_empty() { &l.to } else { &l.says });
                out.obj(note, &format!("<</Type/Annot/Subtype/Link/F 4/Border[0 0 0]/Rect[{x0:.2} {y0:.2} {x1:.2} {y1:.2}]/Contents{says}/StructParent {key}{to}>>"));
                key += 1;
            }
            let notes = if links.is_empty() { String::new() } else { format!("/Annots[{}]", notes[k].iter().map(|n| format!("{n} 0 R ")).collect::<String>()) };
            // A4 isn't a whole number of pixels.
            let (w, h) = match (page.w, *h) { (794.0, 1123.0) => (595.28, 841.89), (1123.0, 794.0) => (841.89, 595.28), (w, h) => (w * PT, h * PT) };
            out.obj(id, &format!("<</Type/Page/Parent {tree} 0 R/MediaBox[0 0 {w:.2} {h:.2}]/Resources {res} 0 R/Contents {content} 0 R/StructParents {k}/Tabs/S{notes}>>"));
        }
        out.obj(tree, &format!("<</Type/Pages/Kids[{kids}]/Count {}>>", pages.len()));
        // Said twice: the old way and as XML.
        let title = if self.doc.title.trim().is_empty() { "Untitled" } else { &self.doc.title };
        let day = Some(crate::date::iso(self.doc.data.today)).filter(|_| self.doc.data.today > 0);
        let made = day.as_ref().map_or(String::new(), |d| format!("/CreationDate(D:{}000000Z)", d.replace('-', "")));
        let more: String = [("Author", "author"), ("Subject", "subject"), ("Keywords", "keywords")].iter().filter_map(|(k, n)| of(n).map(|v| format!("/{k}{}", text_string(v)))).collect();
        out.obj(info, &format!("<</Title{}{more}/Producer(Lilavati){made}>>", text_string(title)));
        let (about, colors) = (out.id(), out.id());
        out.plain(about, "/Type/Metadata/Subtype/XML", crate::archive::describe(title, &["author", "subject", "keywords"].map(|k| of(k).unwrap_or("")), day.as_deref(), lasting.then_some(if files.is_empty() { 2 } else { 3 })).as_bytes());
        out.stream(colors, "/N 3", &crate::archive::srgb());

        // What is what, for screen readers and for copying text in order.
        let (root, doc) = (out.id(), out.id());
        let mut places = Places { pages: &ids, links: &notes, owner: vec![vec![]; ids.len()], linked: BTreeMap::new() };
        let kids: String = cx.tags.iter().map(|t| format!("{} 0 R ", places.write(&mut out, t, doc))).collect();
        out.obj(doc, &format!("<</S/Document/P {root} 0 R/K[{kids}]>>"));
        let mut nums: String = places.owner.iter().enumerate().map(|(i, o)| format!("{i} [{}] ", o.iter().map(|k| format!("{k} 0 R ")).collect::<String>())).collect();
        for (i, note) in notes.iter().flatten().enumerate() {
            if let Some(tag) = places.linked.get(note) {
                let _ = write!(nums, "{} {tag} 0 R ", pages.len() + i);
            }
        }
        out.obj(root, &format!("<</Type/StructTreeRoot/K {doc} 0 R/ParentTree<</Nums[{nums}]>>/ParentTreeNextKey {key}>>"));

        let marks = if cx.heads.len() > 1 { bookmarks(&mut out, &cx.heads, &ids) } else { None };
        let marks = marks.map_or(String::new(), |b| format!("/Outlines {b} 0 R{}", if pages.len() > 2 { "/PageMode/UseOutlines" } else { "" }));
        // Files that travel along, such as the answers that a report was made from.
        let mut names: Vec<(String, usize)> = vec![];
        for (name, f) in &files {
            let kind = f.get("kind").and_then(Json::str).unwrap_or("application/octet-stream");
            let text = f.get("text").and_then(Json::str).unwrap_or("");
            let body = match text.strip_prefix("data:").and_then(|t| t.split_once(";base64,")) { Some((_, b)) => base64(b), None => text.as_bytes().to_vec() };
            let (data, id) = (out.id(), out.id());
            let kind: String = kind.bytes().map(|b| if b.is_ascii_alphanumeric() || b == b'-' || b == b'.' { (b as char).to_string() } else { format!("#{b:02X}") }).collect();
            out.stream(data, &format!("/Type/EmbeddedFile/Subtype/{kind}/Params<</Size {}{}>>", body.len(), day.as_ref().map_or(String::new(), |d| format!("/ModDate(D:{}000000Z)", d.replace('-', "")))), &body);
            let about = f.get("about").and_then(Json::str).map_or(String::new(), |a| format!("/Desc{}", text_string(a)));
            out.obj(id, &format!("<</Type/Filespec/F{0}/UF{0}{about}/AFRelationship/Data/EF<</F {data} 0 R/UF {data} 0 R>>>>", text_string(name)));
            names.push((text_string(name), id));
        }
        names.sort();
        let files = if names.is_empty() { String::new() } else {
            format!("/AF[{}]/Names<</EmbeddedFiles<</Names[{}]>>>>", names.iter().map(|n| format!("{} 0 R ", n.1)).collect::<String>(), names.iter().map(|n| format!("{} {} 0 R ", n.0, n.1)).collect::<String>())
        };
        let marks = marks + &files;
        out.obj(cat, &format!("<</Type/Catalog/Pages {tree} 0 R/Lang({})/ViewerPreferences<</DisplayDocTitle true>>/MarkInfo<</Marked true>>/StructTreeRoot {root} 0 R/Metadata {about} 0 R/OutputIntents[<</Type/OutputIntent/S/GTS_PDFA1/OutputConditionIdentifier(sRGB)/Info(sRGB)/DestOutputProfile {colors} 0 R>>]{marks}>>", self.doc.data.lang().code));
        // The same content always gets the same name.
        let name = [0xcbf2_9ce4_8422_2325u64, 0x9e37_79b9_7f4a_7c15].map(|s| out.buf.iter().fold(s, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3)));
        let name = format!("<{:016X}{:016X}>", name[0], name[1]);
        // What says how it is shut must stand open.
        let lock = out.lock.take().map_or(String::new(), |l| { let id = out.id(); out.obj(id, l.dict()); format!("/Encrypt {id} 0 R") });
        let xref = out.buf.len();
        let mut t = format!("xref\n0 {}\n0000000000 65535 f \n", out.at.len() + 1);
        for a in &out.at {
            let _ = write!(t, "{a:010} 00000 n \n");
        }
        let _ = write!(t, "trailer\n<</Size {}/Root {cat} 0 R/Info {info} 0 R{lock}/ID[{name}{name}]>>\nstartxref\n{xref}\n%%EOF\n", out.at.len() + 1);
        out.buf.extend(t.bytes());
        Pdf { bytes: out.buf, pages: pages.len(), missing: cx.missing }
    }
}

/// Headings as a tree beside the pages. Gives its object.
pub(super) fn bookmarks(out: &mut Out, heads: &[Head], pages: &[usize]) -> Option<usize> {
    let root = out.id();
    let ids: Vec<usize> = heads.iter().map(|_| out.id()).collect();
    // The nearest one before it that is higher up.
    let above: Vec<Option<usize>> = (0..heads.len()).map(|i| (0..i).rev().find(|j| heads[*j].level < heads[i].level)).collect();
    let kids = |p: Option<usize>| -> Vec<usize> { (0..heads.len()).filter(|i| above[*i] == p).collect() };
    let family = |k: &[usize]| if k.is_empty() { String::new() } else { format!("/First {} 0 R/Last {} 0 R", ids[k[0]], ids[k[k.len() - 1]]) };
    let top = kids(None);
    for (i, h) in heads.iter().enumerate() {
        let (row, own) = (kids(above[i]), kids(Some(i)));
        let at = row.iter().position(|k| *k == i)?;
        let mut s = format!("<</Title{}/Parent {} 0 R/Dest[{} 0 R/XYZ 0 {:.1} 0]", text_string(&h.text), above[i].map_or(root, |a| ids[a]), pages.get(h.page)?, h.y);
        if at > 0 {
            let _ = write!(s, "/Prev {} 0 R", ids[row[at - 1]]);
        }
        if at + 1 < row.len() {
            let _ = write!(s, "/Next {} 0 R", ids[row[at + 1]]);
        }
        let _ = write!(s, "{}/Count {}>>", family(&own), own.len());
        out.obj(ids[i], &s);
    }
    out.obj(root, &format!("<</Type/Outlines{}/Count {}>>", family(&top), heads.len()));
    Some(root)
}
