//! What is what, for screen readers and for copying text in order (PDF/UA).
use super::objects::*;
use std::collections::BTreeMap;
use std::fmt::Write;

/// A part of the document for those who have it read to them, and where on
/// which page it is drawn.
#[derive(Default)]
pub(super) struct Tag {
    pub(super) role: &'static str,
    pub(super) alt: String,
    pub(super) page: usize,
    pub(super) marks: Vec<u32>,
    pub(super) kids: Vec<Tag>,
    /// How many columns and rows a cell covers, and what a heading is for.
    pub(super) cell: [usize; 2],
    /// Where a cell is within its table.
    pub(super) at: [f32; 4],
    /// One of the page's links.
    pub(super) link: Option<usize>,
}
impl Tag {
    pub(super) fn new(role: &'static str, page: usize, marks: Vec<u32>) -> Tag {
        Tag { role, page, marks, ..Tag::default() }
    }
    /// Put a link into this, or into the cell at a point.
    pub(super) fn link(&mut self, n: usize, page: usize, at: [f32; 2], whole: bool) {
        let own = |t: &Tag| at[0] >= t.at[0] && at[0] < t.at[0] + t.at[2] && at[1] >= t.at[1] && at[1] < t.at[1] + t.at[3];
        if let Some(c) = self.kids.iter_mut().flat_map(|r| &mut r.kids).find(|c| own(c)) {
            return c.link(n, page, at, whole);
        }
        let marks = if whole { std::mem::take(&mut self.marks) } else { vec![] };
        self.kids.push(Tag { link: Some(n), ..Tag::new("Link", page, marks) });
    }
}

/// What tags refer to: pages and links by their objects.
pub(super) struct Places<'a> {
    pub(super) pages: &'a [usize],
    pub(super) links: &'a [Vec<usize>],
    /// The tags of each page's marks, and of each link.
    pub(super) owner: Vec<Vec<usize>>,
    pub(super) linked: BTreeMap<usize, usize>,
}
impl Places<'_> {
    /// Write a tag and what is in it. Gives its object.
    pub(super) fn write(&mut self, out: &mut Out, t: &Tag, parent: usize) -> usize {
        let id = out.id();
        let mut kids = String::new();
        for m in &t.marks {
            let _ = write!(kids, "{m} ");
            // Marks count up on each page, and that is where they are looked up.
            let all = &mut self.owner[t.page];
            all.resize(all.len().max(*m as usize + 1), id);
            all[*m as usize] = id;
        }
        for k in &t.kids {
            let k = self.write(out, k, id);
            let _ = write!(kids, "{k} 0 R ");
        }
        let page = self.pages[t.page];
        if let Some(n) = t.link {
            let note = self.links[t.page][n];
            let _ = write!(kids, "<</Type/OBJR/Obj {note} 0 R/Pg {page} 0 R>>");
            self.linked.insert(note, id);
        }
        let mut alt = if t.alt.is_empty() { String::new() } else { format!("/Alt{}", text_string(&t.alt)) };
        if t.cell[0] > 0 {
            let of = |k: &str, n: usize| if n > 1 { format!("/{k} {n}") } else { String::new() };
            let all = format!("{}{}{}", if t.role == "TH" { "/Scope/Column" } else { "" }, of("ColSpan", t.cell[0]), of("RowSpan", t.cell[1]));
            if !all.is_empty() {
                let _ = write!(alt, "/A<</O/Table{all}>>");
            }
        }
        out.obj(id, &format!("<</S/{}/P {parent} 0 R/Pg {page} 0 R/K[{kids}]{alt}>>", t.role));
        id
    }
}
