//! Formulas, written the way TeX has them and set by its rules (The TeXbook,
//! appendix G, simplified): \frac{a}{b}, x_i^2, \sum_{k=1}^n, \sqrt{x},
//! matrices, cases and aligned lines.
use crate::art::{Ink, Mark, Prim};
use crate::font::Face;
use crate::markup::shift;
use crate::model::Color;
use crate::rich::Thing;

const MATH: Face = Face { font: 3, bold: false, italic: false };
const ROMAN: Face = Face { font: 1, bold: false, italic: false };
const BOLD: Face = Face { font: 1, bold: true, italic: false };
/// Where fractions and signs are centered above the line.
const AXIS: f32 = 0.25;
const RULE: f32 = 0.045;

/// What a part is, which decides the room beside it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Class { Ord, Op, Bin, Rel, Open, Close, Punct, Inner }
use Class::*;

#[derive(Clone, Debug)]
enum Node {
    Sign(char, Class),
    /// A letter that stands upright, bold, in script or doubled.
    Styled(char, Alphabet),
    Row(Vec<Node>),
    Words(String, Alphabet),
    /// A name such as sin, and whether limits go below and above it.
    Name(String, bool),
    /// A sum or an integral. Limits of the first go below and above.
    Big(char, bool),
    Scripts(Box<Node>, Option<Box<Node>>, Option<Box<Node>>, Option<bool>),
    Frac { top: Box<Node>, low: Box<Node>, line: bool, big: Option<bool> },
    Root(Box<Node>, Option<Box<Node>>),
    Fence(char, Box<Node>, char),
    /// A bracket of a given size.
    Tall(char, f32, Class),
    Accent(char, Box<Node>, bool),
    Line(Box<Node>, bool),
    Brace(Box<Node>, bool),
    Stack(Box<Node>, Box<Node>, bool),
    Table { rows: Vec<Vec<Node>>, align: Vec<u8>, gap: f32, big: bool },
    Space(f32),
    Size(Vec<Node>, u8),
    Color(Color, Box<Node>),
    Class(Class, Box<Node>),
    Boxed(Box<Node>),
    Wrong(String),
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Alphabet { Plain, Roman, Bold, Script, Double, Old, Mono, Sans }

const SIGNS: &[(&str, char, Class)] = &[
    ("alpha", 'α', Ord), ("beta", 'β', Ord), ("gamma", 'γ', Ord), ("delta", 'δ', Ord), ("epsilon", 'ϵ', Ord), ("varepsilon", 'ε', Ord), ("zeta", 'ζ', Ord), ("eta", 'η', Ord), ("theta", 'θ', Ord), ("vartheta", 'ϑ', Ord),
    ("iota", 'ι', Ord), ("kappa", 'κ', Ord), ("lambda", 'λ', Ord), ("mu", 'μ', Ord), ("nu", 'ν', Ord), ("xi", 'ξ', Ord), ("omicron", 'ο', Ord), ("pi", 'π', Ord), ("varpi", 'ϖ', Ord), ("rho", 'ρ', Ord), ("varrho", 'ϱ', Ord), ("sigma", 'σ', Ord), ("varsigma", 'ς', Ord),
    ("tau", 'τ', Ord), ("upsilon", 'υ', Ord), ("phi", 'ϕ', Ord), ("varphi", 'φ', Ord), ("chi", 'χ', Ord), ("psi", 'ψ', Ord), ("omega", 'ω', Ord),
    ("Gamma", 'Γ', Ord), ("Delta", 'Δ', Ord), ("Theta", 'Θ', Ord), ("Lambda", 'Λ', Ord), ("Xi", 'Ξ', Ord), ("Pi", 'Π', Ord), ("Sigma", 'Σ', Ord), ("Upsilon", 'Υ', Ord), ("Phi", 'Φ', Ord), ("Psi", 'Ψ', Ord), ("Omega", 'Ω', Ord),
    ("partial", '∂', Ord), ("nabla", '∇', Ord), ("infty", '∞', Ord), ("forall", '∀', Ord), ("exists", '∃', Ord), ("nexists", '∄', Ord), ("neg", '¬', Ord), ("lnot", '¬', Ord), ("emptyset", '∅', Ord), ("varnothing", '∅', Ord), ("ell", 'ℓ', Ord), ("hbar", 'ℏ', Ord), ("Re", 'ℜ', Ord), ("Im", 'ℑ', Ord), ("wp", '℘', Ord), ("aleph", 'ℵ', Ord),
    ("prime", '′', Ord), ("angle", '∠', Ord), ("triangle", '△', Ord), ("square", '□', Ord), ("Box", '□', Ord), ("diamondsuit", '♦', Ord), ("heartsuit", '♥', Ord), ("clubsuit", '♣', Ord), ("spadesuit", '♠', Ord), ("top", '⊤', Ord), ("bot", '⊥', Ord), ("degree", '°', Ord), ("imath", 'ı', Ord), ("jmath", 'ȷ', Ord),
    ("pm", '±', Bin), ("mp", '∓', Bin), ("times", '×', Bin), ("div", '÷', Bin), ("cdot", '⋅', Bin), ("ast", '∗', Bin), ("circ", '∘', Bin), ("bullet", '∙', Bin), ("star", '⋆', Bin), ("oplus", '⊕', Bin), ("ominus", '⊖', Bin), ("otimes", '⊗', Bin), ("odot", '⊙', Bin), ("cap", '∩', Bin), ("cup", '∪', Bin), ("uplus", '⊎', Bin), ("wedge", '∧', Bin), ("land", '∧', Bin), ("vee", '∨', Bin), ("lor", '∨', Bin), ("setminus", '∖', Bin), ("dagger", '†', Bin), ("ddagger", '‡', Bin), ("diamond", '⋄', Bin),
    ("le", '≤', Rel), ("leq", '≤', Rel), ("leqslant", '≤', Rel), ("ge", '≥', Rel), ("geq", '≥', Rel), ("geqslant", '≥', Rel), ("ll", '≪', Rel), ("gg", '≫', Rel), ("ne", '≠', Rel), ("neq", '≠', Rel), ("equiv", '≡', Rel), ("approx", '≈', Rel), ("simeq", '≃', Rel), ("cong", '≅', Rel), ("sim", '∼', Rel), ("propto", '∝', Rel), ("doteq", '≐', Rel), ("coloneqq", '≔', Rel),
    ("subset", '⊂', Rel), ("supset", '⊃', Rel), ("subseteq", '⊆', Rel), ("supseteq", '⊇', Rel), ("in", '∈', Rel), ("notin", '∉', Rel), ("ni", '∋', Rel), ("vdash", '⊢', Rel), ("dashv", '⊣', Rel), ("models", '⊨', Rel), ("perp", '⊥', Rel), ("mid", '∣', Rel), ("parallel", '∥', Rel), ("prec", '≺', Rel), ("succ", '≻', Rel), ("preceq", '⪯', Rel), ("succeq", '⪰', Rel),
    ("to", '→', Rel), ("rightarrow", '→', Rel), ("leftarrow", '←', Rel), ("gets", '←', Rel), ("leftrightarrow", '↔', Rel), ("Rightarrow", '⇒', Rel), ("Leftarrow", '⇐', Rel), ("Leftrightarrow", '⇔', Rel), ("implies", '⟹', Rel), ("impliedby", '⟸', Rel), ("iff", '⟺', Rel), ("mapsto", '↦', Rel), ("longrightarrow", '⟶', Rel), ("longleftarrow", '⟵', Rel), ("longleftrightarrow", '⟷', Rel), ("Longrightarrow", '⟹', Rel), ("Longleftarrow", '⟸', Rel), ("Longleftrightarrow", '⟺', Rel),
    ("hookrightarrow", '↪', Rel), ("hookleftarrow", '↩', Rel), ("nearrow", '↗', Rel), ("searrow", '↘', Rel), ("uparrow", '↑', Rel), ("downarrow", '↓', Rel), ("rightleftharpoons", '⇌', Rel), ("therefore", '∴', Rel), ("because", '∵', Rel),
    ("ldots", '…', Inner), ("dots", '…', Inner), ("dotsc", '…', Inner), ("cdots", '⋯', Inner), ("dotsb", '⋯', Inner), ("vdots", '⋮', Ord), ("ddots", '⋱', Inner),
    ("langle", '⟨', Open), ("rangle", '⟩', Close), ("lfloor", '⌊', Open), ("rfloor", '⌋', Close), ("lceil", '⌈', Open), ("rceil", '⌉', Close), ("lbrace", '{', Open), ("rbrace", '}', Close), ("lvert", '|', Open), ("rvert", '|', Close), ("lVert", '‖', Open), ("rVert", '‖', Close), ("vert", '|', Ord), ("Vert", '‖', Ord), ("backslash", '\\', Ord), ("colon", ':', Punct),
];
const BIG: &[(&str, char, bool)] = &[
    ("sum", '∑', true), ("prod", '∏', true), ("coprod", '∐', true), ("int", '∫', false), ("iint", '∬', false), ("iiint", '∭', false), ("oint", '∮', false),
    ("bigcup", '⋃', true), ("bigcap", '⋂', true), ("bigvee", '⋁', true), ("bigwedge", '⋀', true), ("bigoplus", '⨁', true), ("bigotimes", '⨂', true),
];
const NAMES: [&str; 32] = ["sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "coth", "log", "ln", "lg", "exp", "arg", "deg", "dim", "hom", "ker", "lim", "max", "min", "sup", "inf", "det", "gcd", "Pr", "limsup", "liminf"];
const LIMITS: [&str; 10] = ["lim", "max", "min", "sup", "inf", "det", "gcd", "Pr", "limsup", "liminf"];
/// Brackets that have taller shapes, in the order that math.py gives them.
const FENCES: &str = "()[]{}⟨⟩|‖⌊⌋⌈⌉/\\√";

struct Reader<'a> { s: &'a str, i: usize, deep: u32, macros: Vec<(String, usize, String)>, left: u32 }
impl<'a> Reader<'a> {
    fn peek(&self) -> Option<char> { self.s[self.i..].chars().next() }
    fn next(&mut self) -> Option<char> { let c = self.peek()?; self.i += c.len_utf8(); Some(c) }
    fn blank(&mut self) { while self.peek().is_some_and(|c| c.is_whitespace()) { self.next(); } }
    fn command(&mut self) -> &'a str {
        let from = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) { self.next(); }
        if self.i == from { self.next(); }
        &self.s[from..self.i]
    }
    /// The text of a group, or of one sign.
    fn raw(&mut self) -> &'a str {
        self.blank();
        if self.peek() != Some('{') {
            let from = self.i;
            if self.next() == Some('\\') { self.command(); }
            return &self.s[from..self.i];
        }
        self.next();
        let from = self.i;
        let mut depth = 1;
        while let Some(c) = self.next() {
            match c { '\\' => { self.next(); } '{' => depth += 1, '}' => depth -= 1, _ => {} }
            if depth == 0 { return &self.s[from..self.i - 1]; }
        }
        &self.s[from..]
    }
    fn option(&mut self) -> Option<&'a str> {
        self.blank();
        let r = self.s[self.i..].strip_prefix('[')?;
        let n = r.find(']')?;
        self.i += n + 2;
        Some(&r[..n])
    }
    fn inner(&mut self, s: &str) -> Node {
        if self.deep > 40 || self.left == 0 { return Node::Wrong("too deep".into()); }
        let mut r = Reader { s, i: 0, deep: self.deep + 1, macros: self.macros.clone(), left: self.left };
        let n = r.row(&[]);
        self.left = r.left;
        n
    }
    fn arg(&mut self) -> Node { let s = self.raw(); self.inner(s) }
    fn boxed(&mut self) -> Box<Node> { Box::new(self.arg()) }

    /// Reads on until one of these commands, or the end.
    fn row(&mut self, until: &[&str]) -> Node {
        let mut out: Vec<Node> = vec![];
        loop {
            self.blank();
            let rest = &self.s[self.i..];
            if rest.is_empty() || until.iter().any(|u| rest.starts_with(u) && !(u.starts_with('\\') && u.ends_with(|c: char| c.is_alphabetic()) && rest[u.len()..].starts_with(|c: char| c.is_ascii_alphabetic()))) { break; }
            if self.left == 0 { break; }
            self.left -= 1;
            let c = self.next().unwrap();
            let n = match c {
                '^' | '_' | '\'' => {
                    let mut base = out.pop().unwrap_or(Node::Row(vec![]));
                    if matches!(base, Node::Space(_)) { out.push(base); base = Node::Row(vec![]); }
                    let (b, mut sub, mut sup, how) = match base { Node::Scripts(b, sub, sup, how) if !(c == '_' && sub.is_some() || c == '^' && sup.is_some()) => (b, sub, sup, how), b => (Box::new(b), None, None, None) };
                    if c == '\'' {
                        let mut n = 1;
                        while self.peek() == Some('\'') { self.next(); n += 1; }
                        let mut p = vec![Node::Sign('′', Ord); n];
                        if self.peek() == Some('^') { self.next(); p.push(self.arg()); }
                        if let Some(s) = sup.take() { p.insert(0, *s); }
                        sup = Some(Box::new(Node::Row(p)));
                    } else if c == '_' { sub = Some(self.boxed()); } else { sup = Some(self.boxed()); }
                    Node::Scripts(b, sub, sup, how)
                }
                '{' => { self.i -= 1; self.arg() }
                '}' | '$' => continue,
                '~' => Node::Space(0.33),
                '\\' => match self.known(&mut out, until) { Some(n) => n, None => continue },
                '%' => { while self.next().is_some_and(|c| c != '\n') {} continue }
                '&' => continue,
                '-' => Node::Sign('−', Bin),
                '*' => Node::Sign('∗', Bin),
                '+' => Node::Sign('+', Bin),
                '=' | '<' | '>' | ':' => Node::Sign(c, Rel),
                '(' | '[' => Node::Sign(c, Open),
                ')' | ']' | '!' | '?' => Node::Sign(c, Close),
                ',' | ';' => Node::Sign(c, Punct),
                '/' | '|' | '.' => Node::Sign(c, Ord),
                c if c.is_ascii_digit() => {
                    let mut s = c.to_string();
                    while let Some(d) = self.peek().filter(|d| d.is_ascii_digit() || matches!(d, '.' | ',') && self.s[self.i + 1..].starts_with(|c: char| c.is_ascii_digit())) { s.push(d); self.next(); }
                    Node::Words(s, Alphabet::Plain)
                }
                c => SIGNS.iter().find(|s| s.1 == c).map_or(Node::Sign(c, Ord), |s| Node::Sign(c, s.2)),
            };
            out.push(n);
        }
        // Nothing before or after it to join: then it is a sign, as in -1.
        for i in 0..out.len() {
            if class(&out[i]) != Bin { continue; }
            let before = out[..i].iter().rev().find(|n| !matches!(n, Node::Space(_))).map(class);
            let after = out[i + 1..].iter().find(|n| !matches!(n, Node::Space(_))).map(class);
            if before.is_none_or(|c| matches!(c, Bin | Op | Rel | Open | Punct)) || after.is_none_or(|c| matches!(c, Rel | Close | Punct)) { recast(&mut out[i]); }
        }
        if out.len() == 1 { out.pop().unwrap() } else { Node::Row(out) }
    }

    fn fence(&mut self) -> char {
        self.blank();
        match self.next() {
            Some('\\') => match self.command() { "|" => '‖', "{" => '{', "}" => '}', n => SIGNS.iter().find(|s| s.0 == n).map_or('.', |s| s.1) },
            Some('<') => '⟨',
            Some('>') => '⟩',
            Some(c) => c,
            None => '.',
        }
    }

    /// After a backslash. Nothing for what isn't seen.
    fn known(&mut self, out: &mut Vec<Node>, until: &[&str]) -> Option<Node> {
        let name = self.command();
        if let Some((n, count, body)) = self.macros.iter().rev().find(|m| m.0 == name).cloned() {
            let mut body = body;
            let args: Vec<&str> = (0..count).map(|_| self.raw()).collect();
            for (i, a) in args.iter().enumerate() { body = body.replace(&format!("#{}", i + 1), a); }
            let had = self.macros.clone();
            self.macros.retain(|m| m.0 != n);
            let r = self.inner(&body);
            self.macros = had;
            return Some(r);
        }
        if let Some(s) = SIGNS.iter().find(|s| s.0 == name) { return Some(Node::Sign(s.1, s.2)); }
        if let Some(b) = BIG.iter().find(|s| s.0 == name) { return Some(Node::Big(b.1, b.2)); }
        if NAMES.contains(&name) { return Some(Node::Name(match name { "limsup" => "lim sup".into(), "liminf" => "lim inf".into(), n => n.into() }, LIMITS.contains(&name))); }
        let letters = |s: &str, a: Alphabet| Node::Row(s.chars().filter(|c| !c.is_whitespace()).map(|c| if c.is_alphanumeric() { Node::Styled(c, a) } else { Node::Sign(c, Ord) }).collect());
        Some(match name {
            "frac" | "tfrac" | "dfrac" | "cfrac" => { let (top, low) = (self.boxed(), self.boxed()); Node::Frac { top, low, line: true, big: match name { "tfrac" => Some(false), "frac" => None, _ => Some(true) } } }
            "binom" => { let (top, low) = (self.boxed(), self.boxed()); Node::Fence('(', Box::new(Node::Frac { top, low, line: false, big: None }), ')') }
            "sqrt" => { let n = self.option().map(|s| Box::new(self.inner(s))); Node::Root(self.boxed(), n) }
            "left" => {
                let l = self.fence();
                let body = self.row(&["\\right"]);
                self.i += if self.s[self.i..].starts_with("\\right") { 6 } else { 0 };
                Node::Fence(l, Box::new(body), self.fence())
            }
            "middle" => Node::Sign(self.fence(), Rel),
            "big" | "bigl" | "bigr" | "bigm" => Node::Tall(self.fence(), 1.2, if name == "bigl" { Open } else if name == "bigr" { Close } else { Ord }),
            "Big" | "Bigl" | "Bigr" | "Bigm" => Node::Tall(self.fence(), 1.8, if name == "Bigl" { Open } else if name == "Bigr" { Close } else { Ord }),
            "bigg" | "biggl" | "biggr" | "Bigg" | "Biggl" | "Biggr" => Node::Tall(self.fence(), 2.6, if name.ends_with('l') { Open } else if name.ends_with('r') { Close } else { Ord }),
            "text" | "textrm" | "mbox" | "textnormal" | "hbox" => Node::Words(self.raw().replace("\\ ", " "), Alphabet::Roman),
            "textbf" => Node::Words(self.raw().into(), Alphabet::Bold),
            "texttt" => Node::Words(self.raw().into(), Alphabet::Mono),
            "mathrm" | "rm" | "mathup" => letters(self.raw(), Alphabet::Roman),
            "mathbf" | "boldsymbol" | "bm" | "bf" => { let s = self.raw(); if s.starts_with('\\') { self.inner(s) } else { letters(s, Alphabet::Bold) } }
            "mathsf" => letters(self.raw(), Alphabet::Sans),
            "mathtt" => letters(self.raw(), Alphabet::Mono),
            "mathcal" | "mathscr" => letters(self.raw(), Alphabet::Script),
            "mathbb" => letters(self.raw(), Alphabet::Double),
            "mathfrak" => letters(self.raw(), Alphabet::Old),
            "mathit" => self.arg(),
            "operatorname" => { let star = self.peek() == Some('*'); if star { self.next(); } Node::Name(self.raw().replace("\\,", " "), star) }
            "hat" | "widehat" => Node::Accent('\u{302}', self.boxed(), name != "hat"),
            "tilde" | "widetilde" => Node::Accent('\u{303}', self.boxed(), name != "tilde"),
            "vec" | "overrightarrow" => Node::Accent('→', self.boxed(), name != "vec"),
            "dot" => Node::Accent('\u{307}', self.boxed(), false),
            "ddot" => Node::Accent('\u{308}', self.boxed(), false),
            "check" => Node::Accent('\u{30c}', self.boxed(), false),
            "breve" => Node::Accent('\u{306}', self.boxed(), false),
            "bar" | "overline" => Node::Line(self.boxed(), true),
            "underline" => Node::Line(self.boxed(), false),
            "overbrace" => Node::Scripts(Box::new(Node::Brace(self.boxed(), true)), None, None, Some(true)),
            "underbrace" => Node::Scripts(Box::new(Node::Brace(self.boxed(), false)), None, None, Some(true)),
            "overset" | "stackrel" => { let over = self.boxed(); Node::Class(Rel, Box::new(Node::Stack(self.boxed(), over, true))) }
            "underset" => { let under = self.boxed(); Node::Class(Rel, Box::new(Node::Stack(self.boxed(), under, false))) }
            "xrightarrow" => { let over = self.boxed(); Node::Class(Rel, Box::new(Node::Stack(Box::new(Node::Sign('⟶', Rel)), over, true))) }
            "boxed" | "fbox" => Node::Boxed(self.boxed()),
            "limits" | "nolimits" => { if let Some(b) = out.pop() { out.push(Node::Scripts(Box::new(b), None, None, Some(name == "limits"))); } return None; }
            "not" => { let n = self.arg(); return Some(match n { Node::Sign('=', _) => Node::Sign('≠', Rel), Node::Sign('∈', _) => Node::Sign('∉', Rel), Node::Sign('⊂', _) => Node::Sign('⊄', Rel), Node::Sign('≡', _) => Node::Sign('≢', Rel), n => n }); }
            "pmod" => { let n = self.arg(); Node::Row(vec![Node::Space(0.8), Node::Sign('(', Open), Node::Name("mod".into(), false), Node::Space(0.3), n, Node::Sign(')', Close)]) }
            "bmod" | "mod" => Node::Class(Bin, Box::new(Node::Name("mod".into(), false))),
            "textcolor" | "color" => { let c = self.raw(); let c = crate::css::color(c).unwrap_or(Color(0xff)); if name == "color" { let r = self.row(until); Node::Color(c, Box::new(r)) } else { Node::Color(c, self.boxed()) } }
            "displaystyle" | "textstyle" | "scriptstyle" | "scriptscriptstyle" => { let r = self.row(until); Node::Size(vec![r], ["displaystyle", "textstyle", "scriptstyle", "scriptscriptstyle"].iter().position(|n| *n == name).unwrap_or(1) as u8) }
            "," | "thinspace" => Node::Space(1.0 / 6.0),
            ":" | ">" | "medspace" => Node::Space(2.0 / 9.0),
            ";" | "thickspace" => Node::Space(5.0 / 18.0),
            "!" => Node::Space(-1.0 / 6.0),
            " " | "\n" => Node::Space(0.25),
            "enspace" => Node::Space(0.5),
            "quad" => Node::Space(1.0),
            "qquad" => Node::Space(2.0),
            "{" => Node::Sign('{', Open),
            "}" => Node::Sign('}', Close),
            "|" => Node::Sign('‖', Ord),
            "%" | "$" | "&" | "#" | "_" => Node::Words(name.into(), Alphabet::Roman),
            "newcommand" | "renewcommand" | "def" => {
                let n = self.raw().trim_start_matches('\\').to_string();
                let count = self.option().and_then(|o| o.parse().ok()).unwrap_or(0usize);
                let body = self.raw().to_string();
                self.macros.push((n, count.min(9), body));
                return None;
            }
            "begin" => self.table(),
            "end" => { self.raw(); return None; }
            // Numbers and names are given outside of the formula.
            "label" | "tag" | "notag" | "nonumber" | "hspace" | "vspace" | "phantom" => { if !name.starts_with("no") { self.raw(); } return None; }
            "hline" | "\\" | "cr" | "right" => return None,
            n => Node::Wrong(format!("\\{n}")),
        })
    }

    fn table(&mut self) -> Node {
        let name = self.raw();
        let kind = name.trim_end_matches('*');
        let mut align: Vec<u8> = vec![];
        if kind == "array" { align = self.raw().chars().filter_map(|c| "lcr".find(c)).map(|i| i as u8).collect(); }
        if kind == "alignedat" || kind == "alignat" { self.raw(); }
        let end = format!("\\end{{{name}}}");
        let mut rows = vec![vec![]];
        loop {
            rows.last_mut().unwrap().push(self.row(&["&", "\\\\", "\\cr", &end]));
            let rest = &self.s[self.i..];
            if rest.starts_with('&') { self.i += 1; }
            else if rest.starts_with("\\\\") { self.i += 2; self.option(); rows.push(vec![]); }
            else if rest.starts_with("\\cr") { self.i += 3; rows.push(vec![]); }
            else { if rest.starts_with(&end) { self.i += end.len(); } break; }
            if rows.len() > 200 { break; }
        }
        if rows.last().is_some_and(|r| r.iter().all(|n| matches!(n, Node::Row(v) if v.is_empty()))) { rows.pop(); }
        let n = rows.iter().map(Vec::len).max().unwrap_or(0);
        let lines = matches!(kind, "aligned" | "align" | "split" | "alignedat" | "alignat" | "eqnarray" | "gather" | "gathered" | "multline" | "equation");
        let (gap, big) = if lines { (0.0, true) } else if kind == "smallmatrix" { (0.4, false) } else { (1.0, false) };
        if align.is_empty() { align = match kind { "cases" => vec![0; n], "aligned" | "align" | "split" | "alignedat" | "alignat" | "eqnarray" => (0..n).map(|i| if i % 2 == 0 { 2 } else { 0 }).collect(), _ => vec![1; n] }; }
        let t = Box::new(Node::Table { rows, align, gap, big });
        match kind {
            "pmatrix" => Node::Fence('(', t, ')'),
            "bmatrix" => Node::Fence('[', t, ']'),
            "Bmatrix" => Node::Fence('{', t, '}'),
            "vmatrix" => Node::Fence('|', t, '|'),
            "Vmatrix" => Node::Fence('‖', t, '‖'),
            "cases" => Node::Fence('{', t, '.'),
            _ => *t,
        }
    }
}
fn class(n: &Node) -> Class {
    match n {
        Node::Sign(_, c) | Node::Tall(_, _, c) | Node::Class(c, _) => *c,
        Node::Big(..) | Node::Name(..) => Op,
        Node::Scripts(b, ..) | Node::Color(_, b) => class(b),
        Node::Frac { .. } | Node::Fence(..) => Inner,
        _ => Ord,
    }
}
fn recast(n: &mut Node) {
    match n { Node::Sign(_, c) | Node::Class(c, _) => *c = Ord, Node::Scripts(b, ..) | Node::Color(_, b) => recast(b), _ => {} }
}

/// Something that is set: how wide it is, how far it reaches up and down from
/// the line, and how much its top leans over.
#[derive(Default)]
struct Set { w: f32, up: f32, down: f32, lean: f32, art: Vec<Mark> }
impl Set {
    fn put(&mut self, mut o: Set, x: f32, up: f32) {
        shift(&mut o.art, x, -up);
        self.up = self.up.max(o.up + up);
        self.down = self.down.max(o.down - up);
        self.w = self.w.max(x + o.w);
        self.art.append(&mut o.art);
    }
}
/// How large and in which of TeX's styles: 0 display, 1 text, 2 script, 3 smaller.
#[derive(Clone, Copy)]
struct At { size: f32, style: u8, color: Color, cramped: bool }
impl At {
    fn em(self) -> f32 { self.size * [1.0, 1.0, 0.7, 0.5][self.style as usize] }
    fn less(self) -> At { At { style: (self.style.max(1) + 1).min(3), ..self } }
}

fn glyph(c: char, face: Face, at: At, size: f32) -> Set {
    let f = face.font();
    let [_, y0, x1, y1] = f.bounds(c);
    let w = f.advance(c);
    Set { w: w * size, up: y1 * size, down: -y0 * size, lean: (x1 - w).max(0.0) * size, art: vec![Prim::Text { x: 0.0, y: 0.0, s: c.to_string().into(), size, face, color: at.color, align: 0 }.into()] }
}
fn words(s: &str, face: Face, at: At) -> Set {
    let size = at.em();
    let f = face.font();
    let (up, down) = s.chars().filter(|c| *c != ' ').map(|c| f.bounds(c)).fold((0.0f32, 0.0f32), |(u, d), b| (u.max(b[3]), d.max(-b[1])));
    Set { w: face.width(s, size), up: up * size, down: down * size, lean: 0.0, art: vec![Prim::Text { x: 0.0, y: 0.0, s: s.into(), size, face, color: at.color, align: 0 }.into()] }
}
fn rule(x: f32, up: f32, w: f32, h: f32, at: At) -> Mark {
    Prim::Rect { x, y: -up - h / 2.0, w, h, r: 0.0, ink: Ink::fill(at.color.0) }.into()
}
/// A bracket that reaches so far, centered on the axis: a taller shape if the
/// font has one, or a larger size of the tallest.
fn bracket(c: char, tall: f32, at: At) -> Set {
    let em = at.em();
    let f = MATH.font();
    if c == '.' { return Set { w: 0.12 * em, ..Set::default() }; }
    let k = FENCES.chars().position(|x| x == c);
    let shapes = [c].into_iter().chain(k.into_iter().flat_map(|k| (0..8).filter_map(move |i| char::from_u32(0xE300 + k as u32 * 8 + i)))).filter(|c| f.glyph(*c) != 0);
    let height = |c: char| { let b = f.bounds(c); b[3] - b[1] };
    let all: Vec<char> = shapes.collect();
    if matches!(c, '|' | '‖') && tall > height(c) * em {
        // Just lines.
        let (w, line) = (if c == '|' { 0.28 } else { 0.5 } * em, 0.05 * em);
        let mut s = Set { w, up: AXIS * em + tall / 2.0, down: tall / 2.0 - AXIS * em, ..Set::default() };
        for x in if c == '|' { vec![w / 2.0] } else { vec![w * 0.32, w * 0.68] } { s.art.push(Prim::Rect { x: x - line / 2.0, y: -s.up, w: line, h: tall, r: 0.0, ink: Ink::fill(at.color.0) }.into()); }
        return s;
    }
    let Some(best) = all.iter().copied().find(|c| height(*c) * em >= tall).or(all.last().copied()) else { return glyph(c, MATH, at, em) };
    let size = em.max(tall / height(best).max(0.1));
    let g = glyph(best, MATH, at, size);
    let mut s = Set { w: g.w, ..Set::default() };
    let up = AXIS * em - (g.up - g.down) / 2.0;
    let w = g.w;
    s.put(g, 0.0, up);
    s.w = w;
    s
}

fn set(n: &Node, at: At) -> Set {
    let em = at.em();
    match n {
        Node::Sign(c, _) => {
            let c = *c;
            if MATH.font().glyph(c) == 0 { return words(&c.to_string(), if ROMAN.font().glyph(c) == 0 { Face::default() } else { ROMAN }, at); }
            let mut g = glyph(c, MATH, at, em);
            if c == '′' {
                // This one is drawn high already.
                let mut s = Set::default();
                let w = g.w;
                g.lean = 0.0;
                s.put(g, 0.0, -0.42 * em);
                s.w = w;
                return s;
            }
            g
        }
        Node::Styled(c, a) => {
            let base = match a { Alphabet::Script => 0xE100, Alphabet::Double => 0xE120, Alphabet::Old => 0xE140, _ => 0 };
            let face = match a { Alphabet::Bold => BOLD, Alphabet::Mono => Face { font: 2, ..ROMAN }, Alphabet::Sans => Face { font: 0, ..ROMAN }, _ => ROMAN };
            if base > 0 && c.is_ascii_uppercase() { glyph(char::from_u32(base + *c as u32 - 'A' as u32).unwrap_or(*c), MATH, at, em) } else { glyph(*c, face, at, em) }
        }
        Node::Words(s, a) => match a {
            Alphabet::Plain => words(s, MATH, at),
            Alphabet::Bold => words(s, BOLD, at),
            Alphabet::Mono => words(s, Face { font: 2, ..ROMAN }, at),
            _ => words(s, ROMAN, at),
        },
        Node::Name(s, _) => words(s, ROMAN, at),
        Node::Big(c, _) => {
            let k = "∑∏∐∫∬∭∮⋃⋂⋁⋀⨁⨂".chars().position(|x| x == *c).unwrap_or(0) as u32;
            let tall = char::from_u32(0xE200 + k).filter(|c| MATH.font().glyph(*c) != 0);
            let (c, size) = match (at.style, tall) { (0, Some(t)) => (t, em), (0, None) => (*c, em * 1.7), _ => (*c, em) };
            let g = glyph(c, MATH, at, size);
            let (w, lean) = (g.w, g.lean);
            let up = AXIS * em - (g.up - g.down) / 2.0;
            let mut s = Set::default();
            s.put(g, 0.0, up);
            (s.w, s.lean) = (w, lean);
            s
        }
        Node::Row(all) => row(all, at),
        Node::Space(v) => Set { w: v * em, ..Set::default() },
        Node::Class(_, n) => set(n, at),
        Node::Color(c, n) => set(n, At { color: *c, ..at }),
        Node::Size(all, style) => row(all, At { style: *style, ..at }),
        Node::Scripts(b, sub, sup, how) => scripts(b, sub.as_deref(), sup.as_deref(), *how, at),
        Node::Frac { top, low, line, big } => {
            let at = match big { Some(true) => At { style: 0, ..at }, Some(false) => At { style: 1, ..at }, None => at };
            let em = at.em();
            let inner = if at.style == 0 { At { style: 1, ..at } } else { at.less() };
            let (a, b) = (set(top, inner), set(low, At { cramped: true, ..inner }));
            let w = a.w.max(b.w) + if *line { 0.24 * em } else { 0.0 };
            let (axis, half, gap) = (AXIS * em, RULE * em / 2.0, if at.style == 0 { 0.13 } else { 0.05 } * em);
            let (mut up, mut dn) = if at.style == 0 { (0.677 * em, 0.686 * em) } else { (0.394 * em, 0.345 * em) };
            up = up.max(axis + half + gap + a.down);
            dn = dn.max(b.up + gap + half - axis);
            let mut s = Set::default();
            if *line { s.art.push(rule(0.0, axis, w, RULE * em, at)); }
            let (xa, xb) = ((w - a.w) / 2.0, (w - b.w) / 2.0);
            s.put(a, xa, up);
            s.put(b, xb, -dn);
            // A little room beside the line.
            let mut o = Set::default();
            o.put(s, 0.06 * em, 0.0);
            o.w = w + 0.12 * em;
            o
        }
        Node::Root(n, index) => {
            let b = set(n, At { cramped: true, ..at });
            let gap = if at.style == 0 { 0.13 } else { 0.08 } * em;
            let tall = b.up + b.down + gap + RULE * em;
            let mut r = bracket('√', tall.max(0.9 * em), at);
            let (h, w) = (r.up + r.down, r.w);
            // The line on top goes over all of it.
            let top = b.up + gap.max((h - b.up - b.down) / 2.0);
            let move_up = top + RULE * em - r.up;
            shift(&mut r.art, 0.0, -move_up);
            let mut s = Set { up: top + RULE * em, down: (h - top - RULE * em).max(b.down), art: r.art, ..Set::default() };
            let bw = b.w;
            let edge = MATH.font().bounds('√')[2] * em;
            let x = w.min(edge.max(w * 0.98));
            s.art.push(Prim::Rect { x: x - 0.03 * em, y: -s.up, w: bw + 0.08 * em, h: RULE * em, r: 0.0, ink: Ink::fill(at.color.0) }.into());
            s.put(b, x, 0.0);
            s.w = x + bw + 0.05 * em;
            if let Some(i) = index {
                let i = set(i, At { style: 3, ..at });
                let dx = (i.w - w * 0.45).max(0.0);
                let up = (s.up + s.down) * 0.55 - s.down;
                let mut o = Set::default();
                let sw = s.w;
                o.put(s, dx, 0.0);
                o.put(i, 0.0, up);
                o.w = dx + sw;
                return o;
            }
            s
        }
        Node::Fence(l, n, r) => {
            let b = set(n, at);
            let axis = AXIS * em;
            // Nine tenths of it at least, as TeX does.
            let far = (b.up - axis).max(b.down + axis);
            let tall = if far > 0.55 * em { (2.0 * far * 0.901).max(2.0 * far - 0.5 * em) } else { 0.0 };
            let (a, z) = (bracket(*l, tall, at), bracket(*r, tall, at));
            let mut s = Set::default();
            let (aw, bw, zw) = (a.w, b.w, z.w);
            s.put(a, 0.0, 0.0);
            s.put(b, aw, 0.0);
            s.put(z, aw + bw, 0.0);
            s.w = aw + bw + zw;
            s
        }
        Node::Tall(c, h, _) => bracket(*c, h * em, at),
        Node::Accent(c, n, wide) => {
            let b = set(n, At { cramped: true, ..at });
            let mut s = Set::default();
            let (w, up, lean) = (b.w, b.up, b.lean);
            // Letters lean, and what is on them goes along.
            let slant = if matches!(**n, Node::Sign(c, Ord) if c.is_alphabetic()) { up * 0.12 } else { 0.0 };
            s.put(b, 0.0, 0.0);
            let y = up.max(0.44 * em) + 0.06 * em;
            if *c == '→' {
                let len = if *wide { w } else { (w * 0.9).clamp(0.4 * em, 0.6 * em) };
                let (x, y, t) = ((w - len) / 2.0 + slant, -(y + 0.07 * em), 0.04 * em);
                let line = |pts: Vec<[f32; 2]>| -> Mark { Prim::Path { pts: pts.into(), closed: false, ink: Ink::line(at.color.0, t) }.into() };
                s.art.push(line(vec![[x, y], [x + len, y]]));
                s.art.push(line(vec![[x + len - 0.12 * em, y - 0.07 * em], [x + len, y], [x + len - 0.12 * em, y + 0.07 * em]]));
                s.up = -y + 0.1 * em;
            } else {
                let [x0, y0, x1, y1] = MATH.font().bounds(*c);
                let k = if *wide { (w / em / (x1 - x0)).clamp(1.0, 2.6) } else { 1.0 };
                let size = em * k;
                s.art.push(Prim::Text { x: w / 2.0 + slant - (x0 + x1) / 2.0 * size, y: -y + y0 * size, s: c.to_string().into(), size, face: MATH, color: at.color, align: 0 }.into());
                s.up = y + (y1 - y0) * size;
            }
            (s.w, s.lean) = (w, lean);
            s
        }
        Node::Line(n, over) => {
            let mut b = set(n, At { cramped: *over || at.cramped, ..at });
            let gap = 0.12 * em;
            let lean = if matches!(**n, Node::Sign(c, _) if c.is_alphabetic()) { b.up * 0.1 } else { 0.0 };
            if *over { b.art.push(rule(lean, b.up + gap, b.w, RULE * em, at)); b.up += gap + 0.06 * em; } else { b.art.push(rule(0.0, -b.down - gap, b.w, RULE * em, at)); b.down += gap + 0.06 * em; }
            b
        }
        Node::Brace(n, over) => {
            let mut b = set(n, at);
            let (h, t) = (0.22 * em, 0.05 * em);
            let base = if *over { -b.up - 0.1 * em } else { b.down + 0.1 * em };
            let d = if *over { -1.0 } else { 1.0 };
            let (w, mid) = (b.w, b.w / 2.0);
            let bend = |x: f32, y: f32, dx: f32, dy: f32, flat: bool| (0..=8).map(move |i| { let a = i as f32 / 8.0 * std::f32::consts::FRAC_PI_2; if flat { [x + dx * a.sin(), y + dy * (1.0 - a.cos())] } else { [x + dx * (1.0 - a.cos()), y + dy * a.sin()] } });
            let r = (h / 2.0).min(w / 4.0);
            let mut pts: Vec<[f32; 2]> = bend(0.0, base, r, d * h / 2.0, false).collect();
            pts.extend(bend(mid - r, base + d * h / 2.0, r, d * h / 2.0, true));
            let back: Vec<[f32; 2]> = pts.iter().rev().map(|p| [w - p[0], p[1]]).collect();
            pts.extend(back);
            b.art.push(Prim::Path { pts: pts.into(), closed: false, ink: Ink::line(at.color.0, t) }.into());
            if *over { b.up += 0.14 * em + h } else { b.down += 0.14 * em + h }
            b
        }
        Node::Stack(n, o, over) => {
            let (b, o) = (set(n, at), set(o, at.less()));
            let w = b.w.max(o.w);
            let (bx, ox, up) = ((w - b.w) / 2.0, (w - o.w) / 2.0, if *over { b.up + 0.11 * em + o.down } else { -(b.down + 0.13 * em + o.up) });
            let mut s = Set::default();
            s.put(b, bx, 0.0);
            s.put(o, ox, up);
            s.w = w;
            s
        }
        Node::Boxed(n) => {
            let b = set(n, at);
            let pad = 0.3 * em;
            let (w, up, down) = (b.w + 2.0 * pad, b.up + pad, b.down + pad);
            let mut s = Set::default();
            s.art.push(Prim::Rect { x: 0.0, y: -up, w, h: up + down, r: 0.0, ink: Ink { fill: Color(0), stroke: at.color, width: 0.05 * em, dash: 0.0 } }.into());
            s.put(b, pad, 0.0);
            (s.w, s.up, s.down) = (w, up, down);
            s
        }
        Node::Table { rows, align, gap, big } => {
            let inner = At { style: if *big { 0 } else { at.style.max(1) }, ..at };
            let cells: Vec<Vec<Set>> = rows.iter().map(|r| r.iter().enumerate().map(|(i, n)| {
                // What stands left of = keeps its distance to it.
                let mut s = set(n, inner);
                if *big && i % 2 == 1 { if let Some(first) = first(n).filter(|c| matches!(c, Rel | Bin)) { let d = if first == Rel { 0.278 } else { 0.222 } * em; shift(&mut s.art, d, 0.0); s.w += d; } }
                s
            }).collect()).collect();
            let n = align.len().max(cells.iter().map(Vec::len).max().unwrap_or(0));
            let wide: Vec<f32> = (0..n).map(|i| cells.iter().filter_map(|r| r.get(i)).map(|c| c.w).fold(0.0, f32::max)).collect();
            let between = |i: usize| if *big { if i % 2 == 0 { 0.0 } else { 2.0 * em } } else { gap * em };
            let left = |i: usize| (0..i).map(|k| wide[k] + between(k)).sum::<f32>();
            let lead = if *big { 1.5 } else { 1.2 } * em;
            // Lines are evenly apart unless something tall needs more.
            let (mut y, mut lines, mut depth) = (0.0f32, vec![], 0.0f32);
            for (i, r) in cells.iter().enumerate() {
                let (u, d) = r.iter().fold((0.7 * em, 0.25 * em), |(u, d): (f32, f32), c| (u.max(c.up), d.max(c.down)));
                if i > 0 { y += lead.max(depth + u + if *big { 0.35 } else { 0.18 } * em); }
                lines.push((y, u, d));
                depth = d;
            }
            let (first_up, total) = (lines.first().map_or(0.0, |l| l.1), y + depth);
            let shift_up = (first_up + total) / 2.0 - first_up + AXIS * em;
            let mut s = Set::default();
            for (r, (y, _, _)) in cells.into_iter().zip(&lines) {
                for (i, c) in r.into_iter().enumerate() {
                    let x = left(i) + match align.get(i).unwrap_or(&1) { 0 => 0.0, 1 => (wide[i] - c.w) / 2.0, _ => wide[i] - c.w };
                    s.put(c, x, shift_up - y);
                }
            }
            s.w = left(n) - if n > 0 { between(n - 1) } else { 0.0 };
            s
        }
        Node::Wrong(m) => words(m, Face { font: 2, ..ROMAN }, At { color: Color(0xc535_2bff), ..at }),
    }
}
fn first(n: &Node) -> Option<Class> {
    match n { Node::Row(v) => v.first().map(class), n => Some(class(n)) }
}

fn row(all: &[Node], at: At) -> Set {
    let em = at.em();
    let mut s = Set::default();
    let mut x = 0.0;
    let mut last: Option<Class> = None;
    for n in all {
        if let Node::Space(v) = n { x += v * em; s.w = x; continue; }
        let c = class(n);
        if let Some(l) = last {
            // Of TeX's table: thin room always, the wider ones not in small print.
            let small = at.style > 1;
            x += em * match (l, c) {
                (Op, Ord | Op) | (Ord | Close | Inner, Op) => 1.0 / 6.0,
                (Op, Inner) if !small => 1.0 / 6.0,
                (Punct, _) | (Inner, Ord | Open | Punct | Inner) | (Ord | Close, Inner) if !small => 1.0 / 6.0,
                (Bin, _) | (_, Bin) if !small => 2.0 / 9.0,
                (Rel, Rel) => 0.0,
                (Rel, Ord | Op | Open | Inner) | (Ord | Op | Close | Inner, Rel) if !small => 5.0 / 18.0,
                _ => 0.0,
            };
        }
        last = Some(c);
        let b = set(n, at);
        let (w, lean) = (b.w, b.lean);
        s.put(b, x, 0.0);
        x += w;
        (s.w, s.lean) = (x, lean);
    }
    s
}

fn scripts(b: &Node, sub: Option<&Node>, sup: Option<&Node>, how: Option<bool>, at: At) -> Set {
    let em = at.em();
    let above = how.unwrap_or(match b { Node::Big(_, l) | Node::Name(_, l) => *l && at.style == 0, _ => false });
    let base = set(b, at);
    let (a, z) = (sub.map(|n| set(n, At { cramped: true, ..at.less() })), sup.map(|n| set(n, at.less())));
    let (w, up, down, lean) = (base.w, base.up, base.down, base.lean);
    let mut s = Set::default();
    if above {
        let all = w.max(a.as_ref().map_or(0.0, |a| a.w)).max(z.as_ref().map_or(0.0, |z| z.w));
        s.put(base, (all - w) / 2.0, 0.0);
        if let Some(z) = z { let (x, y) = ((all - z.w) / 2.0 + lean / 2.0, up + 0.12 * em + z.down); s.put(z, x, y); }
        if let Some(a) = a { let (x, y) = ((all - a.w) / 2.0 - lean / 2.0, -(down + 0.12 * em + a.up)); s.put(a, x, y); }
        s.w = all;
        return s;
    }
    s.put(base, 0.0, 0.0);
    let single = matches!(b, Node::Sign(..) | Node::Styled(..) | Node::Words(..));
    let least = if at.cramped { 0.289 } else if at.style == 0 { 0.413 } else { 0.363 } * em;
    let mut u = if single { least } else { least.max(up - 0.27 * em) };
    let mut d = if single { 0.15 * em } else { (down + 0.035 * em).max(0.15 * em) };
    if z.is_some() { d = d.max(0.247 * em); }
    if let Some(z) = &z { u = u.max(z.down + 0.11 * em); }
    if let Some(a) = &a { d = d.max(a.up - 0.345 * em); }
    if let (Some(a), Some(z)) = (&a, &z) {
        let gap = u - z.down - (a.up - d);
        if gap < 4.0 * RULE * em { d += 4.0 * RULE * em - gap; }
    }
    // An integral leans, so its lower limit goes back under it.
    let big = matches!(b, Node::Big(..));
    let mut right = w;
    if let Some(z) = z { let x = w + lean + if big { 0.02 * em } else { 0.0 }; right = right.max(x + z.w); s.put(z, x, u); }
    if let Some(a) = a { let x = if big { w - lean * 1.6 } else { w }; right = right.max(x + a.w); s.put(a, x, -d); }
    s.w = right + 0.05 * em;
    s
}

/// A formula ready to stand in a line, or by itself if it is on `display`.
pub(crate) fn formula(tex: &str, size: f32, color: Color, display: bool) -> Thing {
    let mut r = Reader { s: tex, i: 0, deep: 0, macros: vec![], left: 20_000 };
    let n = r.row(&[]);
    let s = set(&n, At { size, style: if display { 0 } else { 1 }, color, cramped: false });
    let mut art = s.art;
    shift(&mut art, 0.0, s.up);
    Thing { w: s.w, up: s.up, down: s.down, art }
}
/// What a sign of the math font stands for: its taller brackets and its
/// script letters have places of their own, which mean nothing elsewhere.
pub(crate) fn meant(c: char) -> char {
    let u = c as u32;
    match u {
        0xE100..=0xE119 => char::from_u32(0x1D49C + u - 0xE100),
        0xE120..=0xE139 => char::from_u32(0x1D538 + u - 0xE120),
        0xE140..=0xE159 => char::from_u32(0x1D504 + u - 0xE140),
        0xE200..=0xE20C => "∑∏∐∫∬∭∮⋃⋂⋁⋀⨁⨂".chars().nth(u as usize - 0xE200),
        0xE300..=0xE3FF => FENCES.chars().nth((u as usize - 0xE300) / 8),
        _ => None,
    }.unwrap_or(c)
}
/// What a formula has that isn't known here.
pub fn unknown(tex: &str) -> Vec<String> {
    fn walk(n: &Node, out: &mut Vec<String>) {
        match n {
            Node::Wrong(m) => out.push(m.clone()),
            Node::Row(v) | Node::Size(v, _) => v.iter().for_each(|n| walk(n, out)),
            Node::Scripts(b, x, y, _) => { walk(b, out); [x, y].into_iter().flatten().for_each(|n| walk(n, out)); }
            Node::Frac { top, low, .. } | Node::Stack(top, low, _) => { walk(top, out); walk(low, out); }
            Node::Root(n, i) => { walk(n, out); if let Some(i) = i { walk(i, out); } }
            Node::Fence(_, n, _) | Node::Accent(_, n, _) | Node::Line(n, _) | Node::Brace(n, _) | Node::Color(_, n) | Node::Class(_, n) | Node::Boxed(n) => walk(n, out),
            Node::Table { rows, .. } => rows.iter().flatten().for_each(|n| walk(n, out)),
            _ => {}
        }
    }
    let mut out = vec![];
    walk(&Reader { s: tex, i: 0, deep: 0, macros: vec![], left: 20_000 }.row(&[]), &mut out);
    out.sort();
    out.dedup();
    out
}
