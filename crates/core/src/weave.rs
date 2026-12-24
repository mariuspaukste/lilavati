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

/// An empty text has no lines, rather than an empty one.
fn split(s: &str) -> Vec<&str> {
    if s.is_empty() { vec![] } else { s.split('\n').collect() }
}

/// `ours` with what `theirs` changed since `base`. Lines that both changed
/// stay ours, and the ones that lost are returned.
pub fn weave(base: &str, ours: &str, theirs: &str) -> (String, Vec<String>) {
    if ours == theirs || theirs == base {
        return (ours.into(), vec![]);
    }
    if ours == base {
        return (theirs.into(), vec![]);
    }
    let (o, x, y) = (split(base), split(ours), split(theirs));
    let (cx, cy) = (changes(&o, &x), changes(&o, &y));
    let (mut out, mut lost): (Vec<&str>, Vec<String>) = (vec![], vec![]);
    let (mut i, mut j, mut at) = (0, 0, 0);
    while i < cx.len() || j < cy.len() {
        let a = cx.get(i);
        let b = cy.get(j);
        let meet = matches!((a, b), (Some(a), Some(b)) if a.at < b.at + b.gone && b.at < a.at + a.gone);
        if !meet {
            // Added at one spot by both: ours first.
            let ours = match (a, b) {
                (Some(a), Some(b)) => (a.at, a.at + a.gone) <= (b.at, b.at + b.gone),
                (a, _) => a.is_some(),
            };
            let c = if ours { i += 1; a.unwrap() } else { j += 1; b.unwrap() };
            out.extend(&o[at..c.at.max(at)]);
            // Both added the very same.
            if !(a.is_some_and(|a| b.is_some_and(|b| a.at == b.at && a.gone == b.gone && a.new == b.new)) && ours) {
                out.extend(c.new);
            }
            at = at.max(c.at + c.gone);
            continue;
        }
        // Take in all changes that hang together, from both sides.
        let (from, mut to) = (a.unwrap().at.min(b.unwrap().at), a.unwrap().at.max(b.unwrap().at));
        let (si, sj) = (i, j);
        loop {
            let was = (i, j);
            while i < cx.len() && (cx[i].at < to || i == si) {
                to = to.max(cx[i].at + cx[i].gone);
                i += 1;
            }
            while j < cy.len() && (cy[j].at < to || j == sj) {
                to = to.max(cy[j].at + cy[j].gone);
                j += 1;
            }
            if (i, j) == was {
                break;
            }
        }
        let side = |c: &[Change<'_>]| -> Vec<String> {
            let (mut r, mut p) = (vec![], from);
            for c in c {
                r.extend(o[p..c.at].iter().map(|s| s.to_string()));
                r.extend(c.new.iter().map(|s| s.to_string()));
                p = c.at + c.gone;
            }
            r.extend(o[p..to].iter().map(|s| s.to_string()));
            r
        };
        out.extend(&o[at..from]);
        let (p, q) = (side(&cx[si..i]), side(&cy[sj..j]));
        at = to;
        let n = to - from;
        // The same number of lines: go through them one by one. What is beyond
        // them was added below.
        for k in 0..p.len().max(q.len()) {
            let old = if k < n { Some(o[from + k]) } else { None };
            let (a, b) = (p.get(k), q.get(k));
            let ours = if p.len() >= n && q.len() >= n {
                match (a, b) {
                    (Some(a), Some(b)) if a == b => Some(a),
                    (Some(a), Some(b)) if old == Some(&**a) => Some(b),
                    (Some(a), Some(b)) if old == Some(&**b) => Some(a),
                    (Some(a), Some(b)) => {
                        lost.push(b.clone());
                        Some(a)
                    }
                    (Some(a), None) => Some(a),
                    (None, b) => b,
                }
            } else {
                if let Some(b) = b.filter(|b| !p.contains(b) && !o[from..to].contains(&&***b)) {
                    lost.push(b.clone());
                }
                a
            };
            if let Some(l) = ours {
                // Lives as long as the texts it came from.
                let l: &str = l;
                let l = x.iter().chain(&y).chain(&o).find(|s| ***s == *l).copied().unwrap_or("");
                out.push(l);
            }
        }
    }
    out.extend(&o[at..]);
    (out.join("\n"), lost)
}
