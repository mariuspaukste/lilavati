//! What a person's data moves, colors, shows or hides among the drawings of a page.
use super::*;

impl Moving {
    /// Boxes that are wider or in another color for other people, and the field that they follow.
    pub(super) fn lively(&self, f: &Fields, with: &[usize], named: &HashMap<usize, HashSet<String>>, flow: &Flowing, map: &Map, open: &mut Vec<String>, doubtful: &mut usize) -> (Vec<Live>, Vec<(usize, usize)>) {
        let base = &self.cases[0]; let (mut live, mut gone, mut lost) = (vec![], vec![], 0);
        if with.len() < 3 { if self.cases.len() < 3 { open.push("bars and colors stay as they were for the first person. Three or more people, each with PDF and payload, show what they follow".into()); } return (live, gone); }
        let mut met: HashSet<usize> = HashSet::new();
        for b in &base.boxes {
            let same: Vec<Option<&Bar>> = with.iter().enumerate().map(|(q, k)| { let Some(dy) = flow.moved(b.page, flow.band(b.page, b.y), q) else { return None }; self.cases[*k].boxes.iter().filter(|o| o.page == b.page && (o.x - b.x).abs() < 0.4 && (o.y - b.y - dy).abs() < 0.6 && (o.h - b.h).abs() < 0.4).nth(base.boxes.iter().filter(|o| o.page == b.page && o.item < b.item && (o.x - b.x).abs() < 0.4 && (o.y - b.y).abs() < 0.4 && (o.h - b.h).abs() < 0.4).count()) }).collect();
            if !met.insert(b.item + b.page * 1_000_000) { continue; }
            if same.iter().flatten().count() < 3 { if same.iter().flatten().count() < with.len() { lost += 1; } continue; }
            let known: Vec<(usize, &Bar)> = same.iter().enumerate().filter_map(|(i, s)| Some((i, (*s)?))).collect();
            let wide = known.iter().any(|k| (k.1.w - b.w).abs() > 0.5); let dyed = known.iter().any(|k| k.1.fill != b.fill);
            if !wide && !dyed { continue; }
            // Words that stand on the same height say whose bar it is.
            let mut words: HashSet<String> = HashSet::new();
            for (i, s) in base.slots.iter().enumerate() { if s.page == b.page && s.lines[0].y > b.y - 14.0 && s.lines[0].y < b.y + b.h + 9.0 { let w = plain_words(&s.words).to_lowercase(); let w = w.trim_end_matches(['*', ':']).trim(); words.insert(w.into()); if let Some(x) = w.split_whitespace().next() { words.insert(x.into()); } if let Some(n) = named.get(&i) { words.extend(n.iter().cloned()); } } }
            let nums: Vec<&Way> = f.ways.iter().filter(|w| known.iter().all(|k| f.all[k.0].get(*w).and_then(Json::num).is_some())).collect();
            let val = |w: &Way, i: usize| f.all[i].get(w).and_then(Json::num).unwrap_or(0.0);
            let mut way = None; let mut w = pdf_num(b.w);
            if wide {
                let c: Vec<(Way, f64, f64)> = nums.iter().filter_map(|w| { let (a, z) = line(&known.iter().map(|k| (val(w, k.0), k.1.w)).collect::<Vec<_>>(), 0.55)?; Some(((*w).clone(), a, z)) }).collect();
                match f.best(c.iter().map(|c| c.0.clone()).collect(), &words, None) { Some((p, d)) => { if d { *doubtful += 1; } let (_, a, z) = c.iter().find(|c| c.0 == p).unwrap(); w = format!("{{{{ {} * {} + {} }}}}", pdf_num4(*a), lua(&p), pdf_num(*z)); way = Some(p); } None => { lost += 1; continue; } }
            }
            let fill = if !dyed { Color::Flat(b.fill) } else {
                let runs = |w: &Way| -> Option<Vec<(f64, f64, [u8; 3])>> { let mut v: Vec<(f64, [u8; 3])> = known.iter().map(|k| (val(w, k.0), k.1.fill)).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut o: Vec<(f64, f64, [u8; 3])> = vec![]; for (x, c) in v { match o.last_mut() { Some(l) if l.2 == c => l.1 = x, Some(l) if l.1 == x => return None, _ => o.push((x, x, c)) } } let kinds: HashSet<[u8; 3]> = o.iter().map(|x| x.2).collect(); (o.len() == kinds.len()).then_some(o) };
                let pick = way.clone().filter(|w| runs(w).is_some()).map(|w| (w, false)).or_else(|| f.best(nums.iter().filter(|w| runs(w).is_some()).map(|w| (*w).clone()).collect(), &words, None));
                match pick { Some((p, d)) => { if d { *doubtful += 1; } let r = runs(&p).unwrap(); Color::Steps(lua(&p), r) } None => {
                    // Each value of a field has its color.
                    let table = |w: &Way| -> Option<BTreeMap<String, [u8; 3]>> { let mut m: BTreeMap<String, [u8; 3]> = BTreeMap::new(); for k in &known { let v = match f.all[k.0].get(w)? { Json::Str(s) => quoted(s), Json::Num(n) => format!("{n}"), _ => return None }; if *m.entry(v).or_insert(k.1.fill) != k.1.fill { return None; } } (m.len() < 9 && known.len() > m.len() + 3).then_some(m) };
                    match f.best(f.ways.iter().filter(|w| table(w).is_some()).cloned().collect(), &words, None) { Some((p, d)) => { if d { *doubtful += 1; } let m = table(&p).unwrap(); let mut n: HashMap<[u8; 3], usize> = HashMap::new(); for c in m.values() { *n.entry(*c).or_default() += 1; } let most = n.into_iter().max_by_key(|x| (x.1, x.0)).unwrap().0; Color::Kinds(lua(&p), m.into_iter().collect(), most) } None => { lost += 1; continue; } } } }
            };
            live.push(Live { page: b.page, x: b.x, y: b.y, h: b.h, w, fill, see: b.see, wide: b.w, move_: None }); gone.push((b.page, b.item));
        }
        // Boxes of one size in one column mean the same, so they learn from each other: a score that one of them never had, another did.
        let groups: Vec<(i64, i64, i64)> = live.iter().map(|l| ((l.x * 4.0).round() as i64, (l.h * 4.0).round() as i64, if l.w.contains("{{") { -1 } else { (l.wide * 4.0).round() as i64 })).collect();
        for i in 0..live.len() { let Color::Steps(w, mine) = &live[i].fill else { continue }; let mut r = mine.clone();
            for j in 0..live.len() { let near = |a: i64, b: i64| (a - b).abs() <= 6; if !(near(groups[i].0, groups[j].0) && near(groups[i].1, groups[j].1) && (near(groups[i].2, groups[j].2) && (groups[i].2 < 0) == (groups[j].2 < 0))) || i == j { continue; } let Color::Steps(_, o) = &live[j].fill else { continue };
                let both: Vec<(f64, f64, [u8; 3])> = { let mut v: Vec<(f64, [u8; 3])> = r.iter().chain(o).flat_map(|x| [(x.0, x.2), (x.1, x.2)]).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut q: Vec<(f64, f64, [u8; 3])> = vec![]; for (x, c) in v { match q.last_mut() { Some(l) if l.2 == c => l.1 = x, _ => q.push((x, x, c)) } } q };
                let kinds: HashSet<[u8; 3]> = both.iter().map(|x| x.2).collect(); if kinds.len() == both.len() && both.windows(2).all(|w| w[0].1 < w[1].0) && r.iter().filter(|x| o.iter().any(|y| y.2 == x.2)).count() > 1 { r = both; } }
            let w = w.clone(); live[i].fill = Color::Steps(w, r); }
        // The same for colors that go by a word.
        let field = |w: &str| w.rsplit('.').next().unwrap_or(w).to_string();
        for i in 0..live.len() { let Color::Kinds(w, mine, most) = &live[i].fill else { continue }; let (w, mut m, most) = (w.clone(), mine.clone(), *most);
            for j in 0..live.len() { let Color::Kinds(v, o, _) = &live[j].fill else { continue }; if i == j || (live[i].x - live[j].x).abs() > 1.5 || (live[i].h - live[j].h).abs() > 1.5 || (live[i].wide - live[j].wide).abs() > 1.5 || field(&w) != field(v) { continue; }
                if o.iter().any(|(k, c)| m.iter().any(|(q, d)| q == k && d != c)) || !o.iter().any(|x| m.contains(x)) { continue; } for x in o { if !m.contains(x) { m.push(x.clone()); } } }
            m.sort(); live[i].fill = Color::Kinds(w, m, most); }
        // A box that never changed, while the same box on another page did: its page may only lack the case. The other boxes of both pages show which field stands for which.
        for b in &base.boxes { let at = gone.iter().position(|g| *g == (b.page, b.item)); if at.is_some_and(|n| live[n].w.contains("{{")) { continue; }
            let twin = |l: &&Live, x: f64, y: f64, w: f64, h: f64| !l.w.contains("{{") && (l.x - x).abs() < 0.4 && (l.y - y).abs() < 0.6 && (l.wide - w).abs() < 0.4 && (l.h - h).abs() < 0.4;
            let rule = |l: &Live| match &l.fill { Color::Kinds(w, ..) | Color::Steps(w, _) => Some(w.clone()), Color::Flat(_) => None };
            let mut says: HashSet<String> = HashSet::new(); let mut found = None;
            for l in live.iter().filter(|l| l.page != b.page && twin(l, b.x, b.y, b.w, b.h)) { let Some(w) = rule(l) else { continue }; if match &l.fill { Color::Kinds(_, m, _) => !m.iter().any(|x| x.1 == b.fill), Color::Steps(_, r) => !r.iter().any(|x| x.2 == b.fill), _ => true } { continue; }
                for o in live.iter().filter(|o| o.page == l.page && rule(o).as_ref() == Some(&w)) { for q in live.iter().filter(|q| q.page == b.page && twin(q, o.x, o.y, o.wide, o.h)) { if let Some(v) = rule(q).filter(|v| field(v) == field(&w)) { says.insert(v); found = Some(l.fill.clone()); } } } }
            let (Some(c), 1) = (found, says.len()) else { continue }; let w = says.into_iter().next().unwrap();
            let fill = match c { Color::Kinds(_, m, d) => Color::Kinds(w, m, d), Color::Steps(_, r) => Color::Steps(w, r), c => c };
            if let Some(n) = at { if rule(&live[n]).is_some_and(|v| field(&v) != field(rule(&Live { page: 0, x: 0.0, y: 0.0, h: 0.0, w: String::new(), fill: fill.clone(), see: 1.0, wide: 0.0, move_: None }).as_deref().unwrap_or(""))) { live[n].fill = fill; } continue; }
            live.push(Live { page: b.page, x: b.x, y: b.y, h: b.h, w: pdf_num(b.w), fill, see: b.see, wide: b.w, move_: None }); gone.push((b.page, b.item)); }
        // A mark that stands elsewhere for each person, such as a point in a matrix.
        let sign = |s: &Shape| { let b = frame(&s.segs); (format!("{:?}{:?}", s.fill, s.line), ((b[2] - b[0]) * 5.0).round() as i64, ((b[3] - b[1]) * 5.0).round() as i64, s.segs.len()) };
        let of = |c: &Case, p: usize| -> Vec<(usize, (String, i64, i64, usize), [f64; 4])> { c.shapes[p].iter().map(|(i, s)| (*i, sign(s), frame(&s.segs))).collect() };
        for p in 0..base.shapes.len() { let all: Vec<_> = with.iter().map(|k| self.cases[*k].shapes.get(p).map_or(vec![], |_| of(&self.cases[*k], p))).collect();
            for (n, (i, s, b)) in of(base, p).iter().enumerate() { if gone.contains(&(p, *i)) || flow.cuts.contains_key(&p) && (flow.fixed.contains(&(p, *i)) || (0..with.len()).any(|k| flow.moved(p, flow.band(p, b[3]), k).is_none_or(|d| d.abs() > 0.3))) || all.iter().all(|a| a.iter().any(|x| x.1 == *s && (x.2[0] - b[0]).abs() < 0.5 && (x.2[1] - b[1]).abs() < 0.5)) { continue; }
                let nth = of(base, p)[..n].iter().filter(|x| x.1 == *s).count(); let many = of(base, p).iter().filter(|x| x.1 == *s).count();
                let there: Option<Vec<[f64; 4]>> = all.iter().map(|a| { let l: Vec<_> = a.iter().filter(|x| x.1 == *s).collect(); (l.len() == many).then(|| l[nth].2) }).collect(); let Some(there) = there else { continue };
                let axis = |a: usize| -> Option<String> { let d: Vec<f64> = there.iter().map(|x| x[a] - b[a]).collect(); if d.iter().all(|d| d.abs() < 0.3) { return Some("0".into()); }
                    let c: Vec<(Way, f64, f64)> = f.ways.iter().filter_map(|w| { let v: Vec<(f64, f64)> = d.iter().enumerate().map(|(k, d)| f.all[k].get(w).and_then(Json::num).map(|x| (x, *d))).collect::<Option<_>>()?; let (a, z) = line(&v, 0.8)?; Some((w.clone(), a, z)) }).collect();
                    let (w, _) = f.best(c.iter().map(|c| c.0.clone()).collect(), &HashSet::new(), None)?; let (_, a, z) = c.iter().find(|c| c.0 == w)?; Some(format!("{{{{ {} * {} + {} }}}}", pdf_num4(*a), lua(&w), pdf_num(*z))) };
                let (Some(x), Some(y)) = (axis(0), axis(1)) else { lost += 1; continue };
                let Some((_, shape)) = base.shapes[p].iter().find(|x| x.0 == *i) else { continue };
                live.push(Live { page: p, x: b[0], y: b[1], h: b[3] - b[1], w: String::new(), fill: Color::Flat([0; 3]), see: 1.0, wide: b[2] - b[0], move_: Some(format!("<g transform=\"translate({x} {y})\">{}</g>", drawn_as(shape))) }); gone.push((p, *i));
            }
        }
        // An outline whose corners follow fields, such as a net.
        for p in 0..base.shapes.len() { let sort = |s: &Shape| (format!("{:?}{:?}", s.fill, s.line), s.segs.iter().map(|g| match g { Seg::M(_) => 'M', Seg::L(_) => 'L', Seg::C(..) => 'C', Seg::Z => 'Z' }).collect::<String>());
            for (n, (i, s)) in base.shapes[p].iter().enumerate() { let kind = sort(s); let b3 = frame(&s.segs)[3]; if gone.contains(&(p, *i)) || flow.cuts.contains_key(&p) && (flow.fixed.contains(&(p, *i)) || (0..with.len()).any(|k| flow.moved(p, flow.band(p, b3), k).is_none_or(|d| d.abs() > 0.3))) || !(2..80).contains(&kind.1.len()) || trace::boxed(&s.segs).is_some() { continue; }
                let nth = base.shapes[p][..n].iter().filter(|x| sort(&x.1) == kind).count(); let mates: Option<Vec<&Shape>> = with.iter().map(|k| self.cases[*k].shapes.get(p)?.iter().filter(|x| sort(&x.1) == kind).nth(nth).map(|x| &x.1)).collect(); let Some(mates) = mates else { continue };
                let points = |s: &Shape| -> Vec<(f64, f64)> { s.segs.iter().flat_map(|g| match g { Seg::M(a) | Seg::L(a) => vec![*a], Seg::C(a, b, c) => vec![*a, *b, *c], Seg::Z => vec![] }).collect() };
                let own = points(s); let all: Vec<Vec<(f64, f64)>> = mates.iter().map(|m| points(m)).collect();
                let flat = |g: usize, a: usize| { let of = |p: (f64, f64)| if a == 0 { p.0 } else { p.1 }; all.iter().all(|m| (of(m[g]) - of(own[g])).abs() < 0.5) };
                if (0..own.len()).all(|g| flat(g, 0) && flat(g, 1)) { continue; }
                let near: HashSet<String> = { let b = frame(&s.segs); base.slots.iter().filter(|q| q.page == p && q.lines[0].y > b[1] - 40.0 && q.lines[0].y < b[3] + 9.0 && q.lines[0].x < b[2] + 60.0 && q.lines[0].end > b[0] - 5.0).map(|q| plain_words(&q.words).to_lowercase()).collect() };
                // The number beside it says which field it is, if there is one.
                let read: Vec<String> = base.slots.iter().filter(|q| { let b = frame(&s.segs); q.page == p && (q.lines[0].y - (b[1] + b[3]) / 2.0).abs() < 9.0 && q.lines[0].x > b[0] && q.lines[0].x < b[0] + 200.0 }).flat_map(|q| map.values.iter().filter(move |v| v.0 == q.id).map(|v| v.1.clone())).collect();
                let mut whole = true; let mut said: Vec<String> = vec![];
                for g in 0..own.len() { let (fx, fy) = (flat(g, 0), flat(g, 1)); if fx && fy { said.push(format!("{} {}", pdf_num(own[g].0), pdf_num(own[g].1))); continue; }
                    let c: Vec<(Way, (f64, f64), (f64, f64))> = f.ways.iter().filter_map(|w| { let x: Vec<f64> = f.all.iter().map(|m| m.get(w).and_then(Json::num)).collect::<Option<_>>()?; let of = |a: usize| { let v = all.iter().map(|m| if a == 0 { m[g].0 } else { m[g].1 }); if flat(g, a) { Some((0.0, if a == 0 { own[g].0 } else { own[g].1 })) } else { line(&x.iter().copied().zip(v).collect::<Vec<_>>(), 0.9) } }; Some((w.clone(), of(0)?, of(1)?)) }).collect();
                    let pick = c.iter().find(|c| read.contains(&lua(&c.0))).map(|c| c.0.clone()).or_else(|| f.best(c.iter().map(|c| c.0.clone()).collect(), &near, None).map(|x| x.0));
                    let Some((w, x, y)) = pick.and_then(|w| c.into_iter().find(|c| c.0 == w)) else { whole = false; break };
                    let e = |q: (f64, f64)| if q.0 == 0.0 { pdf_num(q.1) } else { format!("{{{{ {} * {} + {} }}}}", pdf_num4(q.0), lua(&w), pdf_num(q.1)) };
                    said.push(format!("{} {}", e(x), e(y))); }
                let mut d = String::new(); if whole { let mut q = said.into_iter(); for g in &s.segs { match g { Seg::M(_) => d += &format!("M{}", q.next().unwrap()), Seg::L(_) => d += &format!("L{}", q.next().unwrap()), Seg::C(..) => d += &format!("C{} {} {}", q.next().unwrap(), q.next().unwrap(), q.next().unwrap()), Seg::Z => d.push('Z') } } }
                if !whole { lost += 1; continue; } let b = frame(&s.segs); let whole = drawn_as(s); let Some(k) = whole.find("\" fill=") else { continue };
                live.push(Live { page: p, x: b[0], y: b[1], h: b[3] - b[1], w: String::new(), fill: Color::Flat([0; 3]), see: 1.0, wide: b[2] - b[0], move_: Some(format!("<path d=\"{d}{}", &whole[k..])) }); gone.push((p, *i));
            }
        }
        // Drawings that only some have, or one of several in the same place.
        let mut pool: HashMap<((String, Vec<(i64, i64)>), String), (Vec<(f64, bool)>, usize)> = HashMap::new();
        for (round, p) in (0..2).flat_map(|r| (0..base.shapes.len()).map(move |p| (r, p))) {
            let sign = |s: &Shape| (format!("{:?}{:?}{:?}", s.fill, s.line, s.see), { let b = frame(&s.segs); s.segs.iter().flat_map(|g| match g { Seg::M(a) | Seg::L(a) => vec![*a], Seg::C(a, b, c) => vec![*a, *b, *c], Seg::Z => vec![] }).map(|a| (((a.0 - b[0]) * 2.0).round() as i64, ((a.1 - b[1]) * 2.0).round() as i64)).collect::<Vec<_>>() });
            let flows = flow.cuts.contains_key(&p);
            // Where something of another person would stand on the page of the first.
            let back = |k: usize, y: f64| -> Option<f64> { if !flows { return Some(y); } (0..=flow.cuts[&p].len()).find_map(|n| { let b = flow.start[p] + 1 + n; let d = flow.moved(p, b, k)?; (flow.band(p, y - d) == b).then_some(y - d) }) };
            let mut seen: Vec<(Vec<f64>, _, Vec<Option<bool>>, Shape, Option<usize>)> = vec![];
            for (n, k) in with.iter().enumerate() { let Some(l) = self.cases[*k].shapes.get(p) else { continue }; for (i, s) in l { if matches!(s.fill, Paint::Blend(_)) || s.segs.len() > 60 { continue; } let b = frame(&s.segs); let Some(y) = back(n, b[1]) else { continue }; let g = sign(s);
                let at = seen.iter().position(|q| (q.0[0] - b[0]).abs() < 0.6 && (q.0[1] - y).abs() < 0.9 && q.1 == g && q.2[n].is_none()); let e = match at { Some(e) => e, None => { seen.push((vec![b[0], y, b[2], y + b[3] - b[1]], g, vec![None; with.len()], s.clone(), None)); seen.len() - 1 } };
                seen[e].2[n] = Some(true); if *k == 0 { seen[e].4 = Some(*i); } if *k == 0 { seen[e].3 = s.clone(); } else if seen[e].4.is_none() && seen[e].2.iter().flatten().count() == 1 { let mut q = s.clone(); for g in &mut q.segs { let up = |a: &mut (f64, f64)| a.1 += y - b[1]; match g { Seg::M(a) | Seg::L(a) => up(a), Seg::C(a, b, c) => { up(a); up(b); up(c); } Seg::Z => {} } } seen[e].3 = q; } } }
            // Who hasn't got it, although the part of the page is there. One of another size, or somewhere else, is no missing one.
            let mut taken: Vec<Vec<(f64, f64, String)>> = vec![vec![]; with.len()]; for q in &seen { for n in 0..with.len() { if q.2[n].is_some() { taken[n].push((q.0[0], q.0[1], q.1.0.clone())); } } }
            let count = |g: &(String, Vec<(i64, i64)>), n: usize| self.cases[with[n]].shapes.get(p).map_or(0, |l| l.iter().filter(|x| sign(&x.1) == *g).count());
            let steady: Vec<bool> = seen.iter().map(|q| q.2.iter().any(Option::is_none) && { let c = count(&q.1, 0); c > 0 && (1..with.len()).all(|n| count(&q.1, n) == c) }).collect();
            for (e, q) in seen.iter_mut().enumerate() { if steady[e] { q.2.iter_mut().for_each(|h| *h = None); continue; } let band = flow.band(p, q.0[1]); for n in 0..with.len() { if q.2[n].is_none() && flow.moved(p, band, n).is_some() && !taken[n].iter().any(|t| t.2 == q.1.0 && (t.0 - q.0[0]).abs() < 1.5 && (t.1 - q.0[1]).abs() < 1.5) { q.2[n] = Some(false); } } }
            let some: Vec<usize> = (0..seen.len()).filter(|e| seen[*e].2.iter().any(|h| *h == Some(false)) && seen[*e].4.is_none_or(|i| !gone.contains(&(p, i)) && !flow.fixed.contains(&(p, i)))).collect();
            let mut found: Vec<(usize, String)> = vec![];
            for e in some { let q = &seen[e]; if live.iter().any(|l| l.page == p && (l.x - q.0[0]).abs() < 0.6 && (l.y - q.0[1]).abs() < 0.9 && l.move_.is_none()) { continue; }
                let near: HashSet<String> = base.slots.iter().filter(|s| s.page == p && (s.lines[0].y - q.0[3]).abs() < 14.0).map(|s| plain_words(&s.words).to_lowercase()).collect();
                let mate = |i: usize| map.entries.iter().find(|x| x.at == base.slots[i].id).map(|x| x.facts.iter().map(|f| f.1.clone()).collect::<Vec<_>>());
                // The field that chose the text beside it is the likeliest.
                let beside: Vec<String> = (0..base.slots.len()).filter(|i| { let s = &base.slots[*i]; s.page == p && s.lines[0].y - 14.0 < q.0[3] && s.lines.last().unwrap().y + 6.0 > q.0[1] }).filter_map(mate).flatten().filter(|f| f.contains("payload")).collect();
                let only = Fields { all: f.all.clone(), ways: f.ways.iter().filter(|w| beside.contains(&lua(w))).cloned().collect() };
                if let Some((w, d)) = when(&only, &q.2, &near).or_else(|| when(f, &q.2, &near)) { if d && round == 1 { *doubtful += 1; } found.push((e, w)); } else if q.4.is_some() && round == 1 { lost += 1; } }
            // Marks of one kind follow one rule: also where nobody so far has shown the other one.
            let path = |q: &(Vec<f64>, (String, Vec<(i64, i64)>), Vec<Option<bool>>, Shape, Option<usize>)| -> Vec<Way> { (0..base.slots.len()).filter(|i| { let s = &base.slots[*i]; s.page == p && s.lines[0].y - 14.0 < q.0[3] && s.lines.last().unwrap().y + 6.0 > q.0[1] }).filter_map(|i| map.entries.iter().find(|x| x.at == base.slots[i].id)).flat_map(|x| x.facts.iter().map(|f| f.1.clone())).filter_map(|x| f.ways.iter().find(|w| lua(w) == x).cloned()).collect() };
            let kinds: Vec<(String, Vec<(i64, i64)>)> = { let mut k: Vec<_> = found.iter().map(|(e, _)| seen[*e].1.clone()).collect(); k.sort(); k.dedup(); k };
            let mut whole: Vec<((String, Vec<(i64, i64)>), String, bool, f64)> = vec![];
            for g in &kinds { let last: HashSet<String> = found.iter().filter(|(e, _)| seen[*e].1 == *g).flat_map(|(e, _)| path(&seen[*e])).filter_map(|w| w.last().cloned()).collect();
                for l in last { let mut v: Vec<(f64, bool)> = vec![]; let mut places = 0; for q in seen.iter().filter(|q| q.1 == *g) { let Some(w) = path(q).into_iter().find(|w| w.last() == Some(&l)) else { continue }; places += 1; for (h, a) in q.2.iter().zip(&f.all) { if let (Some(h), Some(x)) = (h, a.get(&w).and_then(Json::num)) { v.push((x, *h)); } } }
                    if round == 0 { let e = pool.entry((g.clone(), l.clone())).or_default(); e.0.extend(v); e.1 += places; continue; } if let Some(e) = pool.get(&(g.clone(), l.clone())) { v = e.0.clone(); places = e.1; }
                    let of = |t: bool, a: fn(f64, f64) -> f64, z: f64| v.iter().filter(|x| x.1 == t).map(|x| x.0).fold(z, a); let (ylo, yhi, nlo, nhi) = (of(true, f64::min, f64::MAX), of(true, f64::max, f64::MIN), of(false, f64::min, f64::MAX), of(false, f64::max, f64::MIN));
                    if places < 2 || v.len() < 6 || nlo == f64::MAX { continue; } if nhi < ylo { whole.push((g.clone(), l, true, (nhi + ylo) / 2.0)); break; } else if yhi < nlo { whole.push((g.clone(), l, false, (yhi + nlo) / 2.0)); break; } } }
            if round == 0 { continue; }
            let say = |w: &Way, more: bool, at: f64| format!("({} or 0) {} {}", lua(w), if more { ">" } else { "<" }, pdf_num(at));
            // Two that take turns: how the one lies to the other.
            let mut pairs: Vec<((String, Vec<(i64, i64)>), (f64, f64), Shape, (String, Vec<(i64, i64)>))> = vec![];
            for (a, _) in &found { for (b, _) in &found { let (q, r) = (&seen[*a], &seen[*b]); if q.1 != r.1 && (q.0[0] - r.0[0]).abs() < 4.0 && (q.0[1] - r.0[1]).abs() < 4.0 && !pairs.iter().any(|x| x.0 == q.1) { pairs.push((q.1.clone(), (r.0[0] - q.0[0], r.0[1] - q.0[1]), r.3.clone(), r.1.clone())); } } }
            for (g, l, more, at) in &whole { let list: Vec<usize> = (0..seen.len()).filter(|e| seen[*e].1 == *g).collect(); for e in list { let Some(w) = path(&seen[e]).into_iter().find(|w| w.last() == Some(l)) else { continue };
                if let Some(x) = found.iter_mut().find(|x| x.0 == e) { x.1 = say(&w, *more, *at); continue; }
                if seen[e].4.is_some_and(|i| gone.contains(&(p, i)) || flow.fixed.contains(&(p, i))) { continue; } let swaps = seen[e].2.contains(&Some(false));
                found.push((e, say(&w, *more, *at)));
                if swaps && seen.iter().any(|q| q.1 != *g && (q.0[0] - seen[e].0[0]).abs() < 4.0 && (q.0[1] - seen[e].0[1]).abs() < 4.0) { continue; }
                if let Some((_, d, other, og)) = pairs.iter().find(|x| x.0 == *g) { if let Some((_, _, m2, a2)) = whole.iter().find(|x| x.0 == *og) { let o = frame(&other.segs); let (dx, dy) = (seen[e].0[0] + d.0 - o[0], seen[e].0[1] + d.1 - o[1]); let mut n = other.clone(); for q in &mut n.segs { let up = |a: &mut (f64, f64)| { a.0 += dx; a.1 += dy; }; match q { Seg::M(a) | Seg::L(a) => up(a), Seg::C(a, b, c) => { up(a); up(b); up(c); } Seg::Z => {} } } let b = frame(&n.segs); seen.push((vec![b[0], b[1], b[2], b[3]], og.clone(), vec![None; with.len()], n, None)); found.push((seen.len() - 1, say(&w, *m2, *a2))); } }
            } }
            for (e, w) in &found { let q = &seen[*e]; if q.4.is_none() && flows && !found.iter().any(|(o, _)| seen[*o].4.is_some() && (seen[*o].0[0] - q.0[0]).abs() < 3.0 && (seen[*o].0[1] - q.0[1]).abs() < 3.0) { continue; }
                let svg = format!("<g display=\"{{{{ {w} and \"inline\" or \"none\" }}}}\">{}</g>", drawn_as(&q.3));
                live.push(Live { page: p, x: q.0[0], y: q.0[1], h: q.0[3] - q.0[1], w: String::new(), fill: Color::Flat([0; 3]), see: 1.0, wide: q.0[2] - q.0[0], move_: Some(svg) }); gone.push((p, q.4.unwrap_or(usize::MAX - *e))); }
        }
        if lost > 0 { open.push(format!("{lost} boxes differ between people, and no single field explains them, or they stand elsewhere. Draw them with values of the payload in svg(…), or bring the rows into a loop")); }
        (live, gone)
    }
}
