//! Bringing two changed versions of one text together, line by line.

/// Lines `at..at + gone` of the old text make way for `new`.
struct Change<'a> {
    at: usize,
    gone: usize,
    new: &'a [&'a str],
}

/// What turns `a` into `b`, as few and small changes as can be found quickly.
fn changes<'a>(a: &[&str], b: &'a [&'a str]) -> Vec<Change<'a>> {
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let (n, m) = (x.len() as isize, y.len() as isize);
    if n == 0 && m == 0 {
        return vec![];
    }
    // Myers' way: the furthest one gets on each diagonal with d changes.
    let max = (n + m).min(1500);
    let mid = max + 1;
    let mut v = vec![0isize; (2 * mid + 1) as usize];
    let mut trace: Vec<Vec<isize>> = vec![];
    let mut found = false;
    'all: for d in 0..=max {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let at = (mid + k) as usize;
            let mut i = if k == -d || (k != d && v[at - 1] < v[at + 1]) { v[at + 1] } else { v[at - 1] + 1 };
            while i < n && i - k < m && x[i as usize] == y[(i - k) as usize] {
                i += 1;
            }
            v[at] = i;
            if i >= n && i - k >= m {
                found = true;
                break 'all;
            }
            k += 2;
        }
    }
    if !found {
        return vec![Change { at: head, gone: x.len(), new: &b[head..b.len() - tail] }];
    }
    // Walk back, and note which lines are the same in both.
    let (mut i, mut j) = (n, m);
    let mut same = vec![];
    for d in (0..trace.len() as isize).rev() {
        let v = &trace[d as usize];
        let k = i - j;
        let at = (mid + k) as usize;
        let before = if k == -d || (k != d && v[at - 1] < v[at + 1]) { k + 1 } else { k - 1 };
        let pi = if d == 0 { 0 } else { v[(mid + before) as usize] };
        let pj = if d == 0 { 0 } else { pi - before };
        while i > pi && j > pj {
            i -= 1;
            j -= 1;
            same.push((i as usize, j as usize));
        }
        (i, j) = (pi, pj);
    }
    same.reverse();
    same.push((x.len(), y.len()));
    let mut out = vec![];
    let (mut i, mut j) = (0, 0);
    for (p, q) in same {
        if p > i || q > j {
            out.push(Change { at: head + i, gone: p - i, new: &b[head + j..head + q] });
        }
        (i, j) = (p + 1, q + 1);
    }
    out
}

/// How much of the shorter line is in both, from its ends inwards. 0 to 1,
/// and a little less if one has more to it.
fn alike(a: &str, b: &str) -> f32 {
    let (x, y): (Vec<char>, Vec<char>) = (a.trim().chars().collect(), b.trim().chars().collect());
    let n = x.len().min(y.len());
    let head = x.iter().zip(&y).take_while(|(a, b)| a == b).count();
    let tail = x[head..].iter().rev().zip(y[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    if n == 0 { 0.0 } else { (head + tail) as f32 / n as f32 - 0.05 * (1.0 - n as f32 / x.len().max(y.len()) as f32) }
}

#[derive(Clone, PartialEq)]
enum Fate<'a> {
    Same,
    Gone,
    New(&'a str),
}
/// What one side did: to every piece of the old text, and put in before it.
struct Side<'a> {
    fate: Vec<Fate<'a>>,
    before: Vec<Vec<&'a str>>,
}
fn side<'a>(o: &[&str], x: &'a [&'a str], lines: bool) -> Side<'a> {
    let mut s = Side { fate: vec![Fate::Same; o.len()], before: vec![vec![]; o.len() + 1] };
    for c in changes(o, x) {
        let old = &o[c.at..c.at + c.gone];
        let (n, m) = (old.len(), c.new.len());
        // Which new line is an old one, changed? The rest were taken out or put in.
        let mut pair = vec![None; m];
        if n * m > 0 && n * m <= 4000 {
            let mut best = vec![vec![0.0f32; m + 1]; n + 1];
            let score = |i: usize, j: usize| {
                let s = if lines { alike(old[i], c.new[j]) } else { 1.0 };
                if s >= 0.5 { s } else { -1.0 }
            };
            for i in (0..n).rev() {
                for j in (0..m).rev() {
                    best[i][j] = best[i + 1][j].max(best[i][j + 1]).max(best[i + 1][j + 1] + score(i, j));
                }
            }
            let (mut i, mut j) = (0, 0);
            while i < n && j < m {
                if score(i, j) > 0.0 && best[i][j] == best[i + 1][j + 1] + score(i, j) {
                    pair[j] = Some(i);
                    (i, j) = (i + 1, j + 1);
                } else if best[i][j] == best[i + 1][j] {
                    i += 1;
                } else {
                    j += 1;
                }
            }
        }
        for i in 0..n {
            s.fate[c.at + i] = Fate::Gone;
        }
        // New ones go in front of the next old one that is still there.
        let mut next = c.at;
        for (j, l) in c.new.iter().enumerate() {
            match pair[j] {
                Some(i) => {
                    s.fate[c.at + i] = Fate::New(l);
                    next = c.at + i + 1;
                }
                None => s.before[next].push(l),
            }
        }
    }
    s
}

fn split(s: &str) -> Vec<&str> {
    // An empty text has no lines, rather than an empty one.
    if s.is_empty() { vec![] } else { s.split('\n').collect() }
}
/// Words, numbers and signs, each on its own.
fn words(s: &str) -> Vec<&str> {
    let kind = |c: char| if c.is_alphanumeric() || c == '_' { 0 } else if c.is_whitespace() { 1 } else { 2 };
    let mut out = vec![];
    let mut from = 0;
    let mut was = None;
    for (i, c) in s.char_indices() {
        let k = kind(c);
        if was.is_some_and(|w| w != k || k == 2) {
            out.push(&s[from..i]);
            from = i;
        }
        was = Some(k);
    }
    if from < s.len() {
        out.push(&s[from..]);
    }
    out
}

/// `ours` with what `theirs` changed since `base`. Different lines, and
/// different places in a line, never get in each other's way. Where both
/// changed the same words, ours stay, and the line that lost is returned.
pub fn weave(base: &str, ours: &str, theirs: &str) -> (String, Vec<String>) {
    if ours == theirs || theirs == base {
        return (ours.into(), vec![]);
    }
    if ours == base {
        return (theirs.into(), vec![]);
    }
    let (o, x, y) = (split(base), split(ours), split(theirs));
    let (a, b) = (side(&o, &x, true), side(&o, &y, true));
    let (mut out, mut lost): (Vec<String>, Vec<String>) = (vec![], vec![]);
    for k in 0..=o.len() {
        out.extend(a.before[k].iter().map(|s| s.to_string()));
        if a.before[k] != b.before[k] {
            out.extend(b.before[k].iter().map(|s| s.to_string()));
        }
        if k == o.len() {
            break;
        }
        match (&a.fate[k], &b.fate[k]) {
            (Fate::Same, Fate::Same) => out.push(o[k].into()),
            // Something changed is worth more than nothing.
            (Fate::New(l), Fate::Same | Fate::Gone) | (Fate::Same | Fate::Gone, Fate::New(l)) => out.push(l.to_string()),
            (Fate::New(p), Fate::New(q)) if p == q => out.push(p.to_string()),
            (Fate::New(p), Fate::New(q)) => match within(o[k], p, q) {
                Some(l) => out.push(l),
                None => {
                    lost.push(q.to_string());
                    out.push(p.to_string());
                }
            },
            _ => {}
        }
    }
    (out.join("\n"), lost)
}
/// The same inside one line. None if both changed the same words.
fn within(base: &str, ours: &str, theirs: &str) -> Option<String> {
    let (o, x, y) = (words(base), words(ours), words(theirs));
    let (a, b) = (side(&o, &x, false), side(&o, &y, false));
    let mut out = String::new();
    for k in 0..=o.len() {
        let (p, q) = (&a.before[k], &b.before[k]);
        if !p.is_empty() && !q.is_empty() && p != q {
            return None;
        }
        out.extend(if p.is_empty() { q.iter() } else { p.iter() }.copied());
        if k == o.len() {
            break;
        }
        match (&a.fate[k], &b.fate[k]) {
            (Fate::Same, Fate::Same) => out += o[k],
            (Fate::New(l), Fate::Same) | (Fate::Same, Fate::New(l)) => out += l,
            (p, q) if p == q => if let Fate::New(l) = p { out += l },
            (Fate::Gone, Fate::Same) | (Fate::Same, Fate::Gone) => {}
            _ => return None,
        }
    }
    Some(out)
}
