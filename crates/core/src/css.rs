//! The part of CSS that is drawn: plain selectors, colors and lengths.
use crate::dom::El;
use crate::model::Color;

/// One step of a selector: tag, id and classes.
#[derive(Default, Clone)]
pub(crate) struct Step {
    tag: String,
    id: String,
    classes: Vec<String>,
}
pub(crate) struct Rule {
    pub steps: Vec<Step>,
    pub weight: (usize, usize, usize),
    pub body: Vec<(String, String)>,
}
pub(crate) static ANY: Step = Step { tag: String::new(), id: String::new(), classes: vec![] };
impl Step {
    pub fn fits(&self, e: &El) -> bool {
        (self.tag.is_empty() || self.tag == e.tag)
            && (self.id.is_empty() || e.get("id") == Some(&self.id))
            && self.classes.iter().all(|c| e.get("class").is_some_and(|k| k.split_whitespace().any(|x| x == c)))
    }
}
pub(crate) fn declarations(s: &str) -> Vec<(String, String)> {
    s.split(';').filter_map(|d| d.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().trim_end_matches("!important").trim().to_string())).collect()
}
/// Plain selectors only. Returns whether anything had to be left out.
pub(crate) fn rules(css: &str, to: &mut Vec<Rule>) -> bool {
    let mut css = css.to_string();
    while let Some(i) = css.find("/*") {
        let e = css[i..].find("*/").map_or(css.len(), |e| i + e + 2);
        css.replace_range(i..e, "");
    }
    let mut left = false;
    let mut rest = &*css;
    while let Some((sel, r)) = rest.split_once('{') {
        if sel.trim_start().starts_with('@') {
            // Skip a whole nested block.
            left = true;
            let mut depth = 1;
            let end = r.char_indices().find(|c| {
                depth += (c.1 == '{') as i32 - (c.1 == '}') as i32;
                depth == 0
            });
            rest = end.map_or("", |e| &r[e.0 + 1..]);
            continue;
        }
        let (body, r) = r.split_once('}').unwrap_or((r, ""));
        rest = r;
        let body = declarations(body);
        for sel in sel.split(',') {
            if sel.contains([':', '>', '+', '~', '[', '*']) {
                left = true;
                continue;
            }
            let steps: Vec<Step> = sel
                .split_whitespace()
                .map(|p| {
                    let mut s = Step::default();
                    let mut cuts: Vec<usize> = p.char_indices().filter(|c| ".#".contains(c.1)).map(|c| c.0).collect();
                    cuts.push(p.len());
                    s.tag = p[..cuts[0]].to_ascii_lowercase();
                    for w in cuts.windows(2) {
                        let name = p[w[0] + 1..w[1]].to_string();
                        if p[w[0]..].starts_with('#') { s.id = name } else { s.classes.push(name) }
                    }
                    s
                })
                .collect();
            let n = |f: fn(&Step) -> usize| steps.iter().map(f).sum();
            let weight = (n(|s| !s.id.is_empty() as usize), n(|s| s.classes.len()), n(|s| !s.tag.is_empty() as usize));
            to.push(Rule { steps, weight, body: body.clone() });
        }
    }
    left
}

pub(crate) fn color(s: &str) -> Option<Color> {
    let s = s.trim().to_ascii_lowercase();
    if let Ok(c) = Color::parse(&s) {
        return Some(c);
    }
    if let Some(a) = s.strip_prefix("rgba(").or(s.strip_prefix("rgb(")) {
        let v: Vec<f32> = a.trim_end_matches(')').split([',', ' ', '/']).filter(|p| !p.is_empty()).map(|p| if let Some(x) = p.strip_suffix('%') { x.parse::<f32>().map(|n| n / 100.0) } else { p.parse() }.unwrap_or(0.0)).collect();
        let [r, g, b] = v[..].first_chunk::<3>()?.map(|c| c.clamp(0.0, 255.0) as u32);
        return Some(Color(r << 24 | g << 16 | b << 8 | (v.get(3).unwrap_or(&1.0).clamp(0.0, 1.0) * 255.0).round() as u32));
    }
    const NAMES: [(&str, u32); 26] = [
        ("black", 0), ("white", 0xffffff), ("red", 0xff0000), ("green", 0x008000), ("blue", 0x0000ff), ("gray", 0x808080), ("grey", 0x808080), ("silver", 0xc0c0c0), ("orange", 0xffa500),
        ("yellow", 0xffff00), ("purple", 0x800080), ("teal", 0x008080), ("navy", 0x000080), ("maroon", 0x800000), ("olive", 0x808000), ("lime", 0x00ff00), ("aqua", 0x00ffff), ("cyan", 0x00ffff),
        ("pink", 0xffc0cb), ("brown", 0xa52a2a), ("gold", 0xffd700), ("tomato", 0xff6347), ("crimson", 0xdc143c), ("lightgray", 0xd3d3d3), ("lightgrey", 0xd3d3d3), ("whitesmoke", 0xf5f5f5),
    ];
    NAMES.iter().find(|n| n.0 == s).map(|n| Color(n.1 << 8 | 0xFF))
}
/// "1px solid #ccc" as a width and a color.
pub(crate) fn edge(v: &str, size: f32, ink: Color) -> (f32, Color) {
    let (mut w, mut c) = (1.0, ink);
    for p in v.split_whitespace() {
        if ["none", "0", "0px", "hidden"].contains(&p) {
            return (0.0, c);
        }
        w = length(p, size, 0.0).unwrap_or(w);
        c = color(p).unwrap_or(c);
    }
    (w, c)
}
/// A length in pixels. Percentages are of `whole`.
pub(crate) fn length(s: &str, em: f32, whole: f32) -> Option<f32> {
    let s = s.trim();
    let n = s.find(|c: char| c.is_ascii_alphabetic() || c == '%').unwrap_or(s.len());
    let v: f32 = s[..n].parse().ok().filter(|v: &f32| v.is_finite() && v.abs() < 1e5)?;
    Some(match &s[n..] {
        "" | "px" => v,
        "em" => v * em,
        "rem" => v * 16.0,
        "pt" => v / 0.75,
        "cm" => v * 96.0 / 2.54,
        "mm" => v * 96.0 / 25.4,
        "%" => v / 100.0 * whole,
        _ => return None,
    })
}
