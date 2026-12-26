//! The part of CSS that is drawn: selectors, media, variables, and values.
use crate::dom::El;
use crate::model::Color;

/// What a step asks of an element beside its tag, id and classes.
#[derive(Clone)]
enum Ask {
    Has(String),
    /// Name, how to compare (=, ~, |, ^, $, *) and with what.
    Is(String, char, String),
    /// Its number among its brothers and sisters: every a-th from b on,
    /// counted from the end, or only among those of the same tag.
    Nth { a: i32, b: i32, last: bool, same: bool },
    Not(Vec<Step>),
    Any(Vec<Step>),
    Empty,
    Root,
}
/// One step of a selector, and how it hangs on the one before it.
#[derive(Default, Clone)]
pub(crate) struct Step {
    tag: String,
    id: String,
    classes: Vec<String>,
    asks: Vec<Ask>,
    /// ' ' inside, '>' directly inside, '+' right after, '~' after.
    by: char,
}
pub(crate) struct Rule {
    steps: Vec<Step>,
    pub weight: [usize; 3],
    pub body: Vec<Said>,
}
/// A property, its value, and whether it is !important.
pub(crate) type Said = (String, String, bool);

impl Ask {
    fn fits(&self, e: &El, up: Option<&El>) -> bool {
        match self {
            Ask::Has(k) => e.get(k).is_some(),
            Ask::Is(k, how, v) => e.get(k).is_some_and(|x| match how {
                '~' => x.split_whitespace().any(|p| p == v),
                '|' => x == v || x.strip_prefix(&**v).is_some_and(|r| r.starts_with('-')),
                '^' => !v.is_empty() && x.starts_with(&**v),
                '$' => !v.is_empty() && x.ends_with(&**v),
                '*' => !v.is_empty() && x.contains(&**v),
                _ => x == v,
            }),
            Ask::Nth { a, b, last, same } => {
                let n = e.nth[*last as usize + 2 * *same as usize];
                if up.is_none() {
                    return false;
                }
                if *a == 0 { n == *b } else { (n - b) % a == 0 && (n - b) / a >= 0 }
            }
            Ask::Not(all) => !all.iter().any(|s| s.fits(e, up)),
            Ask::Any(all) => all.iter().any(|s| s.fits(e, up)),
            Ask::Empty => e.kids.is_empty(),
            Ask::Root => up.is_none(),
        }
    }
}
impl Step {
    fn fits(&self, e: &El, up: Option<&El>) -> bool {
        (self.tag.is_empty() || self.tag == e.tag)
            && (self.id.is_empty() || e.get("id") == Some(&self.id))
            && self.classes.iter().all(|c| e.get("class").is_some_and(|k| k.split_whitespace().any(|x| x == c)))
            && self.asks.iter().all(|a| a.fits(e, up))
    }
    fn weight(&self) -> [usize; 3] {
        let mut w = [!self.id.is_empty() as usize, self.classes.len(), !self.tag.is_empty() as usize];
        for a in &self.asks {
            let more = match a {
                Ask::Not(all) | Ask::Any(all) => all.iter().map(Step::weight).max().unwrap_or_default(),
                _ => [0, 1, 0],
            };
            w = [w[0] + more[0], w[1] + more[1], w[2] + more[2]];
        }
        w
    }
}
/// Whether the first steps lead to an element, given those it is in.
fn leads(steps: &[Step], e: &El, path: &[&El]) -> bool {
    let Some((s, before)) = steps.split_last() else { return true };
    let up = path.last().copied();
    if !s.fits(e, up) {
        return false;
    }
    if before.is_empty() {
        return true;
    }
    match s.by {
        '>' => path.split_last().is_some_and(|(up, path)| leads(before, up, path)),
        '+' | '~' => up.is_some_and(|up| {
            let near = if s.by == '+' { e.nth[0] - 1 } else { 1 };
            up.els().skip(near.max(1) as usize - 1).take((e.nth[0] - near.max(1)).max(0) as usize).any(|k| leads(before, k, path))
        }),
        _ => (0..path.len()).rev().any(|i| leads(before, path[i], &path[..i])),
    }
}
impl Rule {
    pub fn fits(&self, e: &El, path: &[&El]) -> bool {
        leads(&self.steps, e, path)
    }
}

/// Splits where a sign stands outside of brackets and quotes.
fn cut(s: &str, at: impl Fn(char) -> bool) -> Vec<&str> {
    let (mut out, mut from, mut deep, mut quote) = (vec![], 0, 0, None);
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (Some(q), _) => quote = Some(q).filter(|q| *q != c),
            (_, '"' | '\'') => quote = Some(c),
            _ if deep <= 0 && at(c) => {
                out.push(&s[from..i]);
                from = i + c.len_utf8();
            }
            (_, '(' | '[') => deep += 1,
            (_, ')' | ']') => deep -= 1,
            _ => {}
        }
    }
    out.push(&s[from..]);
    out
}
/// The parts of a value: "1px calc(2px + 3px)" has two.
pub(crate) fn parts(v: &str) -> Vec<&str> {
    cut(v, char::is_whitespace).into_iter().filter(|p| !p.is_empty()).collect()
}

pub(crate) fn declarations(s: &str) -> Vec<Said> {
    cut(s, |c| c == ';')
        .into_iter()
        .filter_map(|d| d.split_once(':'))
        .map(|(k, v)| {
            let (k, v) = (k.trim(), v.trim());
            let strong = v.rsplit_once('!').filter(|r| r.1.trim().eq_ignore_ascii_case("important"));
            (if k.starts_with("--") { k.into() } else { k.to_ascii_lowercase() }, strong.map_or(v, |s| s.0.trim()).to_string(), strong.is_some())
        })
        .collect()
}

/// "2n+1", "odd", "-n+3" or "4".
fn nth(s: &str) -> Option<(i32, i32)> {
    let s: String = s.to_ascii_lowercase().split_whitespace().collect();
    let small = |s: &str| s.parse::<i32>().ok().filter(|n| n.abs() < 1_000_000);
    match &*s {
        "odd" => Some((2, 1)),
        "even" => Some((2, 0)),
        _ => match s.split_once('n') {
            Some((a, b)) => Some((match a { "" | "+" => 1, "-" => -1, a => small(a)? }, if b.is_empty() { 0 } else { small(b)? })),
            None => Some((0, small(&s)?)),
        },
    }
}

/// "ul.menu > li:first-child". Nothing if a part of it isn't known.
fn selector(s: &str, deep: u32) -> Option<Vec<Step>> {
    let mut steps: Vec<Step> = vec![];
    let mut by = ' ';
    let mut rest = s.trim();
    while !rest.is_empty() {
        let mut step = Step { by, ..Step::default() };
        let start = rest;
        loop {
            let c = rest.chars().next().unwrap_or(' ');
            let word = |s: &str| -> usize { s.find(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_' || !c.is_ascii())).unwrap_or(s.len()) };
            match c {
                '*' => rest = &rest[1..],
                '.' | '#' => {
                    let n = word(&rest[1..]);
                    if n == 0 {
                        return None;
                    }
                    let name = rest[1..1 + n].to_string();
                    if c == '#' { step.id = name } else { step.classes.push(name) }
                    rest = &rest[1 + n..];
                }
                '[' => {
                    let (a, r) = rest[1..].split_once(']')?;
                    rest = r;
                    step.asks.push(match a.split_once('=') {
                        None => Ask::Has(a.trim().to_ascii_lowercase()),
                        Some((k, v)) => {
                            let how = k.chars().last().filter(|c| "~|^$*".contains(*c));
                            let v = v.trim().trim_end_matches(" i").trim_matches(['"', '\'']);
                            Ask::Is(k.trim_end_matches(['~', '|', '^', '$', '*']).trim().to_ascii_lowercase(), how.unwrap_or('='), v.into())
                        }
                    });
                }
                ':' => {
                    let n = word(&rest[1..]);
                    let name = rest[1..1 + n].to_ascii_lowercase();
                    rest = &rest[1 + n..];
                    let mut arg = "";
                    if rest.starts_with('(') {
                        let end = cut(&rest[1..], |c| c == ')').first().map(|s| s.len())?;
                        arg = &rest[1..1 + end];
                        rest = rest.get(end + 2..)?;
                    }
                    let one = |b, last, same| Ask::Nth { a: 0, b, last, same };
                    let every = |last, same| nth(arg).map(|(a, b)| Ask::Nth { a, b, last, same });
                    let list = || cut(arg, |c| c == ',').into_iter().map(|s| selector(s, deep + 1).filter(|s| s.len() == 1).map(|mut s| s.remove(0))).collect::<Option<Vec<Step>>>().filter(|_| deep < 4);
                    match &*name {
                        "first-child" => step.asks.push(one(1, false, false)),
                        "last-child" => step.asks.push(one(1, true, false)),
                        "only-child" => step.asks.extend([one(1, false, false), one(1, true, false)]),
                        "first-of-type" => step.asks.push(one(1, false, true)),
                        "last-of-type" => step.asks.push(one(1, true, true)),
                        "nth-child" => step.asks.push(every(false, false)?),
                        "nth-last-child" => step.asks.push(every(true, false)?),
                        "nth-of-type" => step.asks.push(every(false, true)?),
                        "nth-last-of-type" => step.asks.push(every(true, true)?),
                        "not" => step.asks.push(Ask::Not(list()?)),
                        "is" | "where" => step.asks.push(Ask::Any(list()?)),
                        "empty" => step.asks.push(Ask::Empty),
                        "root" => step.asks.push(Ask::Root),
                        "link" | "any-link" => step.asks.push(Ask::Has("href".into())),
                        _ => return None,
                    }
                }
                c if c.is_alphanumeric() && start.len() == rest.len() => {
                    let n = word(rest);
                    step.tag = rest[..n].to_ascii_lowercase();
                    rest = &rest[n..];
                }
                _ => break,
            }
        }
        if start.len() == rest.len() {
            return None;
        }
        steps.push(step);
        let next = rest.trim_start();
        by = next.chars().next().filter(|c| ">+~".contains(*c)).unwrap_or(' ');
        if by == ' ' && next.len() == rest.len() && !rest.is_empty() {
            return None;
        }
        rest = next.trim_start_matches(['>', '+', '~']).trim_start();
        if rest.is_empty() && by != ' ' {
            return None;
        }
    }
    (!steps.is_empty()).then_some(steps)
}

/// Whether "print and (min-width: 600px)" is so, or nothing if it isn't known.
fn media(s: &str, width: f32, paper: bool) -> Option<bool> {
    let mut any = false;
    for q in s.split(',') {
        let mut all = true;
        for p in q.to_ascii_lowercase().split(" and ") {
            let p = p.trim();
            all &= match p {
                "all" | "" => true,
                "print" => paper,
                "screen" => !paper,
                _ => {
                    let (k, v) = p.strip_prefix('(')?.strip_suffix(')')?.split_once(':')?;
                    let v = length(v, 16.0, width);
                    match k.trim() {
                        "min-width" => width >= v?,
                        "max-width" => width <= v?,
                        "prefers-color-scheme" => p.contains("light"),
                        _ => return None,
                    }
                }
            };
        }
        any |= all;
    }
    Some(any)
}

/// Reads a style sheet. Returns whether anything had to be left out.
pub(crate) fn rules(css: &str, width: f32, paper: bool, to: &mut Vec<Rule>) -> bool {
    let mut css = css.to_string();
    while let Some(i) = css.find("/*") {
        let e = css[i..].find("*/").map_or(css.len(), |e| i + e + 2);
        css.replace_range(i..e, "");
    }
    let mut left = false;
    let mut rest = &*css;
    while let Some((sel, r)) = rest.split_once('{') {
        // Such as @import, which has no block.
        let sel = sel.rsplit_once(';').map_or(sel, |s| s.1).trim();
        if let Some(at) = sel.strip_prefix('@') {
            let mut depth = 1;
            let end = r.char_indices().find(|c| {
                depth += (c.1 == '{') as i32 - (c.1 == '}') as i32;
                depth == 0
            });
            let inside = end.map_or(r, |e| &r[..e.0]);
            rest = end.map_or("", |e| &r[e.0 + 1..]);
            match at.strip_prefix("media").and_then(|q| media(q.trim(), width, paper)) {
                Some(true) => left |= rules(inside, width, paper, to),
                Some(false) => {}
                None => left |= !at.starts_with("page"),
            }
            continue;
        }
        let (body, r) = r.split_once('}').unwrap_or((r, ""));
        rest = r;
        let body = declarations(body);
        for sel in cut(sel, |c| c == ',') {
            let Some(steps) = selector(sel, 0) else {
                left = true;
                continue;
            };
            let weight = steps.iter().map(Step::weight).fold([0; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
            to.push(Rule { steps, weight, body: body.clone() });
        }
    }
    left
}

/// Puts variables in: "var(--gap, 8px)". Nothing if one isn't known.
pub(crate) fn filled(v: &str, vars: &[(String, String)], deep: u32) -> Option<String> {
    let Some(i) = v.find("var(") else { return Some(v.into()) };
    let inside = *cut(&v[i + 4..], |c| c == ')').first()?;
    let (name, other) = match cut(inside, |c| c == ',')[..] {
        [name] => (name, None),
        [name, ..] => (name, Some(&inside[name.len() + 1..])),
        [] => return None,
    };
    let mine = vars.iter().rev().find(|x| x.0 == name.trim()).map(|x| &*x.1).or(other)?;
    let whole = format!("{}{}{}", &v[..i], mine.trim(), v.get(i + 4 + inside.len() + 1..).unwrap_or(""));
    if deep > 20 || whole.len() > 10_000 {
        return None;
    }
    filled(&whole, vars, deep + 1)
}

pub(crate) fn color(s: &str) -> Option<Color> {
    const NAMES: [(&str, u32); 148] = [
        ("aliceblue", 0xf0f8ff), ("antiquewhite", 0xfaebd7), ("aqua", 0x00ffff), ("aquamarine", 0x7fffd4), ("azure", 0xf0ffff), ("beige", 0xf5f5dc), ("bisque", 0xffe4c4), ("black", 0x000000),
        ("blanchedalmond", 0xffebcd), ("blue", 0x0000ff), ("blueviolet", 0x8a2be2), ("brown", 0xa52a2a), ("burlywood", 0xdeb887), ("cadetblue", 0x5f9ea0), ("chartreuse", 0x7fff00), ("chocolate", 0xd2691e),
        ("coral", 0xff7f50), ("cornflowerblue", 0x6495ed), ("cornsilk", 0xfff8dc), ("crimson", 0xdc143c), ("cyan", 0x00ffff), ("darkblue", 0x00008b), ("darkcyan", 0x008b8b), ("darkgoldenrod", 0xb8860b),
        ("darkgray", 0xa9a9a9), ("darkgreen", 0x006400), ("darkgrey", 0xa9a9a9), ("darkkhaki", 0xbdb76b), ("darkmagenta", 0x8b008b), ("darkolivegreen", 0x556b2f), ("darkorange", 0xff8c00), ("darkorchid", 0x9932cc),
        ("darkred", 0x8b0000), ("darksalmon", 0xe9967a), ("darkseagreen", 0x8fbc8f), ("darkslateblue", 0x483d8b), ("darkslategray", 0x2f4f4f), ("darkslategrey", 0x2f4f4f), ("darkturquoise", 0x00ced1), ("darkviolet", 0x9400d3),
        ("deeppink", 0xff1493), ("deepskyblue", 0x00bfff), ("dimgray", 0x696969), ("dimgrey", 0x696969), ("dodgerblue", 0x1e90ff), ("firebrick", 0xb22222), ("floralwhite", 0xfffaf0), ("forestgreen", 0x228b22),
        ("fuchsia", 0xff00ff), ("gainsboro", 0xdcdcdc), ("ghostwhite", 0xf8f8ff), ("gold", 0xffd700), ("goldenrod", 0xdaa520), ("gray", 0x808080), ("green", 0x008000), ("greenyellow", 0xadff2f),
        ("grey", 0x808080), ("honeydew", 0xf0fff0), ("hotpink", 0xff69b4), ("indianred", 0xcd5c5c), ("indigo", 0x4b0082), ("ivory", 0xfffff0), ("khaki", 0xf0e68c), ("lavender", 0xe6e6fa),
        ("lavenderblush", 0xfff0f5), ("lawngreen", 0x7cfc00), ("lemonchiffon", 0xfffacd), ("lightblue", 0xadd8e6), ("lightcoral", 0xf08080), ("lightcyan", 0xe0ffff), ("lightgoldenrodyellow", 0xfafad2), ("lightgray", 0xd3d3d3),
        ("lightgreen", 0x90ee90), ("lightgrey", 0xd3d3d3), ("lightpink", 0xffb6c1), ("lightsalmon", 0xffa07a), ("lightseagreen", 0x20b2aa), ("lightskyblue", 0x87cefa), ("lightslategray", 0x778899), ("lightslategrey", 0x778899),
        ("lightsteelblue", 0xb0c4de), ("lightyellow", 0xffffe0), ("lime", 0x00ff00), ("limegreen", 0x32cd32), ("linen", 0xfaf0e6), ("magenta", 0xff00ff), ("maroon", 0x800000), ("mediumaquamarine", 0x66cdaa),
        ("mediumblue", 0x0000cd), ("mediumorchid", 0xba55d3), ("mediumpurple", 0x9370db), ("mediumseagreen", 0x3cb371), ("mediumslateblue", 0x7b68ee), ("mediumspringgreen", 0x00fa9a), ("mediumturquoise", 0x48d1cc), ("mediumvioletred", 0xc71585),
        ("midnightblue", 0x191970), ("mintcream", 0xf5fffa), ("mistyrose", 0xffe4e1), ("moccasin", 0xffe4b5), ("navajowhite", 0xffdead), ("navy", 0x000080), ("oldlace", 0xfdf5e6), ("olive", 0x808000),
        ("olivedrab", 0x6b8e23), ("orange", 0xffa500), ("orangered", 0xff4500), ("orchid", 0xda70d6), ("palegoldenrod", 0xeee8aa), ("palegreen", 0x98fb98), ("paleturquoise", 0xafeeee), ("palevioletred", 0xdb7093),
        ("papayawhip", 0xffefd5), ("peachpuff", 0xffdab9), ("peru", 0xcd853f), ("pink", 0xffc0cb), ("plum", 0xdda0dd), ("powderblue", 0xb0e0e6), ("purple", 0x800080), ("rebeccapurple", 0x663399),
        ("red", 0xff0000), ("rosybrown", 0xbc8f8f), ("royalblue", 0x4169e1), ("saddlebrown", 0x8b4513), ("salmon", 0xfa8072), ("sandybrown", 0xf4a460), ("seagreen", 0x2e8b57), ("seashell", 0xfff5ee),
        ("sienna", 0xa0522d), ("silver", 0xc0c0c0), ("skyblue", 0x87ceeb), ("slateblue", 0x6a5acd), ("slategray", 0x708090), ("slategrey", 0x708090), ("snow", 0xfffafa), ("springgreen", 0x00ff7f),
        ("steelblue", 0x4682b4), ("tan", 0xd2b48c), ("teal", 0x008080), ("thistle", 0xd8bfd8), ("tomato", 0xff6347), ("turquoise", 0x40e0d0), ("violet", 0xee82ee), ("wheat", 0xf5deb3),
        ("white", 0xffffff), ("whitesmoke", 0xf5f5f5), ("yellow", 0xffff00), ("yellowgreen", 0x9acd32),
    ];
    let s = s.trim().to_ascii_lowercase();
    if s == "transparent" {
        return Some(Color(0));
    }
    if let Some(n) = NAMES.iter().find(|n| n.0 == s) {
        return Some(Color(n.1 << 8 | 0xFF));
    }
    let Some((kind, v)) = s.split_once('(') else { return Color::parse(&s).ok() };
    let hsl = kind.starts_with("hsl");
    if !hsl && !kind.starts_with("rgb") {
        return None;
    }
    // Percentages are of 255 for red, green and blue, and of 1 for the rest.
    let v: Vec<f32> = v.trim_end_matches(')').split([',', ' ', '/']).filter(|p| !p.is_empty()).enumerate().map(|(i, p)| {
        let whole = if hsl || i == 3 { 1.0 } else { 255.0 };
        match p.strip_suffix('%') { Some(x) => x.parse::<f32>().map(|n| n / 100.0 * whole), None => p.trim_end_matches("deg").parse() }.unwrap_or(0.0)
    }).collect();
    let [r, g, b] = *v[..].first_chunk::<3>()?;
    let [r, g, b] = if hsl {
        let (h, s, l) = (r.rem_euclid(360.0) / 30.0, g.clamp(0.0, 1.0), b.clamp(0.0, 1.0));
        [0.0, 8.0, 4.0].map(|n| {
            let k = (n + h) % 12.0;
            255.0 * (l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0))
        })
    } else {
        [r, g, b]
    }
    .map(|c| c.round().clamp(0.0, 255.0) as u32);
    Some(Color(r << 24 | g << 16 | b << 8 | (v.get(3).unwrap_or(&1.0).clamp(0.0, 1.0) * 255.0).round() as u32))
}
/// "1px solid #ccc" as a width and a color.
pub(crate) fn edge(v: &str, size: f32, ink: Color) -> (f32, Color) {
    let (mut w, mut c, mut drawn) = (3.0, ink, false);
    for p in parts(v) {
        match p {
            "none" | "hidden" | "0" | "0px" => return (0.0, c),
            "solid" | "dashed" | "dotted" | "double" | "groove" | "ridge" | "inset" | "outset" => drawn = true,
            "thin" => w = 1.0,
            "medium" => w = 3.0,
            "thick" => w = 5.0,
            _ => {
                w = length(p, size, 0.0).unwrap_or(w);
                c = color(p).unwrap_or(c);
            }
        }
    }
    (if drawn { w.max(0.0) } else { 0.0 }, c)
}

/// A length in pixels. Percentages are of `whole`.
pub(crate) fn length(s: &str, em: f32, whole: f32) -> Option<f32> {
    let s = s.trim();
    if let Some((name, rest)) = s.split_once('(') {
        let body = rest.strip_suffix(')')?;
        let all = || cut(body, |c| c == ',').into_iter().map(|p| sum(p, em, whole, 0)).collect::<Option<Vec<f32>>>();
        return match name {
            "" | "calc" => sum(body, em, whole, 0),
            "min" => all()?.into_iter().reduce(f32::min),
            "max" => all()?.into_iter().reduce(f32::max),
            "clamp" => match all()?[..] { [a, b, c] => Some(b.min(c).max(a)), _ => None },
            _ => None,
        };
    }
    let n = s.char_indices().find(|(i, c)| (c.is_ascii_alphabetic() || *c == '%') && !(matches!(c, 'e' | 'E') && s[i + 1..].starts_with(|c: char| c.is_ascii_digit() || c == '-'))).map_or(s.len(), |c| c.0);
    let v: f32 = s[..n].parse().ok().filter(|v: &f32| v.is_finite() && v.abs() < 1e5)?;
    Some(match &s[n..] {
        "" | "px" => v,
        "em" => v * em,
        "rem" => v * 16.0,
        "ex" | "ch" => v * em * 0.55,
        "pt" => v / 0.75,
        "pc" => v * 16.0,
        "in" => v * 96.0,
        "cm" => v * 96.0 / 2.54,
        "mm" => v * 96.0 / 25.4,
        "%" => v / 100.0 * whole,
        _ => return None,
    })
}
/// "100% - 2 * 10px". Signs of plus and minus have spaces around them.
fn sum(s: &str, em: f32, whole: f32, deep: u32) -> Option<f32> {
    if deep > 20 {
        return None;
    }
    let mut total = 0.0;
    let mut sign = 1.0;
    let mut term = String::new();
    for p in parts(s).into_iter().chain(["+"]) {
        if p == "+" || p == "-" {
            // Times and divided by come first.
            let mut v: Option<f32> = None;
            let mut by = '*';
            for f in cut(&term.replace('*', " * ").replace('/', " / "), char::is_whitespace).into_iter().filter(|f| !f.is_empty()) {
                if f == "*" || f == "/" {
                    by = f.chars().next()?;
                    continue;
                }
                let x = match f.strip_prefix('(').and_then(|f| f.strip_suffix(')')) { Some(f) => sum(f, em, whole, deep + 1)?, None => length(f, em, whole)? };
                v = Some(v.map_or(x, |v| if by == '/' { v / x } else { v * x }));
            }
            total += sign * v?;
            sign = if p == "-" { -1.0 } else { 1.0 };
            term.clear();
        } else {
            term.push(' ');
            term.push_str(p);
        }
    }
    Some(total).filter(|t| t.is_finite())
}
