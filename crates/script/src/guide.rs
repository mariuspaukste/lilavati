//! The reference of scripts. Everything that explains the vocabulary reads
//! it: Claude's help, the documentation in the editor, and its suggestions.
pub const GUIDE: &str = include_str!("guide.md");

/// A word of the vocabulary, or a topic.
pub struct Entry<'a> {
    pub chapter: &'a str,
    pub id: &'a str,
    pub title: &'a str,
    /// All below its title, as it is written.
    pub body: &'a str,
}
impl<'a> Entry<'a> {
    /// Its first paragraph.
    fn first(&self) -> &'a str {
        self.body.lines().find(|l| !l.is_empty() && !l.starts_with(['>', '-', '+', '`'])).unwrap_or("")
    }
    /// The names of its options, with their kinds.
    fn options(&self) -> String {
        let own = self.body.lines().filter_map(|l| {
            let (name, rest) = l.strip_prefix("- `")?.split_once("` (")?;
            Some(format!("{name} ({})", rest.split_once(") ")?.0))
        });
        let more = self.body.lines().filter_map(|l| l.strip_prefix("+ ")).flat_map(|l| l.split(", ")).map(|g| format!("+{g}"));
        own.chain(more).collect::<Vec<_>>().join(", ")
    }
    pub fn examples(&self) -> impl Iterator<Item = &'a str> {
        self.body.split("```lua\n").skip(1).filter_map(|s| s.split("\n```").next())
    }
}

pub fn entries() -> Vec<Entry<'static>> {
    let mut out = vec![];
    for part in GUIDE.split("\n# ") {
        let (chapter, rest) = part.trim_start_matches("# ").split_once('\n').unwrap_or((part, ""));
        for e in rest.split("\n## ").skip(1) {
            let (head, body) = e.split_once('\n').unwrap_or((e, ""));
            let (title, id) = head.split_once(" {").map_or((head, head), |(t, i)| (t, i.trim_end_matches('}')));
            out.push(Entry { chapter, id, title, body: body.trim() });
        }
    }
    out
}

/// What to know before writing: how it works, and each word in a line or two.
fn brief(all: &[Entry]) -> String {
    let mut s = String::from("Ask for help with a topic, such as \"table\", for its options in words and examples that work. +writing, +anywhere and +paper stand for the options told there.\n");
    let mut chapter = "";
    for e in all.iter().filter(|e| e.id != "samples") {
        if e.chapter != chapter {
            chapter = e.chapter;
            s += &format!("\n# {chapter}\n");
        }
        if e.id == "start" {
            s += &format!("{}\n", e.body);
            continue;
        }
        s += &format!("{}: {}", e.id, e.first());
        let options = e.options();
        if !options.is_empty() {
            s += &format!(" Options: {options}.");
        }
        s.push('\n');
    }
    s
}

/// Help on all, or on topics with commas between them.
pub fn help(topic: &str) -> Result<String, String> {
    let all = entries();
    if topic.trim().is_empty() {
        return Ok(brief(&all));
    }
    let mut out = vec![];
    for t in topic.split(',').map(|t| t.trim().trim_end_matches("()").to_lowercase()).filter(|t| !t.is_empty()) {
        let found: Vec<&Entry> = match all.iter().find(|e| e.id == t) {
            Some(e) => vec![e],
            // The words of a chapter, or those that speak of it.
            None if all.iter().any(|e| e.chapter.to_lowercase() == t) => all.iter().filter(|e| e.chapter.to_lowercase() == t).collect(),
            None => all.iter().filter(|e| e.title.to_lowercase().contains(&t) || e.body.to_lowercase().contains(&t)).take(4).collect(),
        };
        if found.is_empty() {
            return Err(format!("There is nothing about \"{t}\". Topics: {}", all.iter().map(|e| e.id).collect::<Vec<_>>().join(", ")));
        }
        out.extend(found.iter().map(|e| format!("## {}\n{}", e.title, e.body)));
    }
    Ok(out.join("\n\n"))
}

/// A document that shows an example: with the tables it asks for, on a page
/// as tall as it needs.
pub fn staged(example: &str, w: f32) -> String {
    let all = entries();
    let tables = all.iter().find(|e| e.id == "samples").and_then(|e| e.examples().next()).unwrap_or("");
    let own = if example.contains("theme{") { "" } else { "theme{ accent = \"#3b5bdb\" }\n" };
    format!("page{{ w = {w}, h = 60, margin = 14, gap = 12, flow = \"taller\" }}\n{own}{tables}\n{example}")
}
