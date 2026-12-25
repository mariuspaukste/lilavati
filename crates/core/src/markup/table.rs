//! Tables: columns share the room by what is in them, cells may cover several.
use super::style::{Shape, Show, Style};
use super::{shift, Page, Spot, Took, ENDLESS};
use crate::art::Mark;
use crate::dom::El;
use crate::model::Color;

impl<'a> Page<'a> {
    pub(super) fn table(&mut self, e: &'a El, st: &Style, at: Spot, full: bool, out: &mut Vec<Mark>, path: &mut Vec<&'a El>) -> Took {
        let Spot { x, y, w, h: high } = at;
        // With the columns and rows it covers, and the column it begins in.
        type Cell<'b> = (&'b El, Style, Shape, usize, usize, usize);
        let mut rows: Vec<Vec<Cell<'a>>> = vec![];
        let lines = e.get("border").is_some_and(|b| b != "0");
        let own = (e.get("width").is_some() || full) && !self.loose;
        // Rows in the order they show: footers last, wherever they were written.
        let mut lines_of: Vec<(&'a El, Style, Shape, Vec<&'a El>, Color)> = vec![];
        let mut feet = vec![];
        let here = path.clone();
        for k in e.els() {
            let (s, b) = self.style(k, st, w, &here);
            if k.tag == "tr" {
                lines_of.push((k, s, b, here.clone(), Color(0)));
            } else if ["thead", "tbody", "tfoot"].contains(&&*k.tag) {
                let mut inside = here.clone();
                inside.push(k);
                for r in k.els().filter(|r| r.tag == "tr") {
                    let (rs, rb) = self.style(r, &s, w, &inside);
                    if rb.show != Show::None {
                        if k.tag == "tfoot" { &mut feet } else { &mut lines_of }.push((r, rs, rb, inside.clone(), b.back));
                    }
                }
            }
        }
        let lead = e.els().filter(|k| k.tag == "thead").flat_map(|k| k.els()).filter(|r| r.tag == "tr").count();
        lines_of.extend(feet);
        let highs: Vec<f32> = lines_of.iter().map(|l| l.2.high().unwrap_or(0.0)).collect();
        let asked: Vec<(Option<bool>, Option<bool>)> = lines_of.iter().map(|l| (l.2.before, l.2.after)).collect();
        for (r, s, b, mut p, group) in lines_of {
            // A row's color shows behind its cells, and a group's behind its rows.
            let behind = if b.back.visible() { b.back } else { group };
            p.push(r);
            rows.push(r.els().filter(|c| c.tag == "td" || c.tag == "th").map(|c| {
                let (cs, mut cb) = self.style(c, &s, w, &p);
                if !cb.back.visible() {
                    cb.back = behind;
                }
                for (have, row) in cb.border.iter_mut().zip([b.border[0], (0.0, Color(0)), b.border[2], (0.0, Color(0))]) {
                    if have.0 == 0.0 {
                        *have = row;
                    }
                }
                if lines && cb.border[0].0 == 0.0 {
                    cb.border = [(1.0, Color(0x9aa0_aaff)); 4];
                }
                (c, cs, cb, c.get("colspan").and_then(|n| n.parse().ok()).unwrap_or(1usize).clamp(1, 50), c.get("rowspan").and_then(|n| n.parse().ok()).unwrap_or(1usize), 0)
            }).collect());
        }
        // Cells from rows above take places in the rows they reach into.
        let count = rows.len();
        let mut busy: Vec<usize> = vec![];
        for (at, r) in rows.iter_mut().enumerate() {
            let mut i = 0;
            for c in r.iter_mut() {
                while busy.get(i).is_some_and(|b| *b > at) {
                    i += 1;
                }
                c.4 = if c.4 == 0 { count - at } else { c.4.min(count - at) };
                c.5 = i;
                if busy.len() < i + c.3 {
                    busy.resize(i + c.3, 0);
                }
                busy[i..i + c.3].fill(at + c.4);
                i += c.3;
            }
        }
        let n = rows.iter().flatten().map(|c| c.5 + c.3).max().unwrap_or(0usize);
        if n == 0 || path.iter().filter(|p| p.tag == "table").count() > 4 {
            return Took::default();
        }
        self.quiet += 1;
        // The least and the most each column could use.
        let (mut least, mut most) = (vec![0.0f32; n], vec![0.0f32; n]);
        // Columns with a width of their own keep it while the others share the rest.
        let mut set = vec![0.0f32; n];
        let was = std::mem::replace(&mut self.loose, true);
        // Cells over several columns come last: they ask only for what is still missing.
        for one in [true, false] {
            for (c, s, b, span, _, i) in rows.iter().flatten().filter(|c| (c.3 == 1) == one) {
                let own = *i..(i + span).min(n);
                let side = b.pad[1] + b.pad[3] + b.border[1].0.max(b.border[3].0);
                path.push(c);
                let low = self.fill(c, s, Spot { x: 0.0, y: 0.0, w: 1.0, h: None }, [false, false], &mut vec![], path).right + side + 0.02;
                let much = match b.width {
                    Some(w) => (if b.whole_box || b.part { w } else { w + side }).max(low),
                    None => (self.fill(c, s, Spot { x: 0.0, y: 0.0, w: ENDLESS, h: None }, [false, false], &mut vec![], path).right.min(ENDLESS / 2.0) + side + 0.02).max(low),
                };
                path.pop();
                if one {
                    (least[*i], most[*i]) = (least[*i].max(low), most[*i].max(much));
                    if b.width.is_some() {
                        set[*i] = set[*i].max(much);
                    }
                    continue;
                }
                // A width for several columns is for those that have none of their own.
                let free: Vec<usize> = own.clone().filter(|k| set[*k] == 0.0).collect();
                let left = much - own.clone().map(|k| set[k].max(if set[k] > 0.0 { least[k] } else { 0.0 })).sum::<f32>();
                if b.width.is_some() && left > 0.0 {
                    free.iter().for_each(|k| set[*k] = left / free.len() as f32);
                }
                for (to, need) in [(&mut least, low), (&mut most, much)] {
                    let have: f32 = to[own.clone()].iter().sum();
                    if need > have {
                        let n = own.len() as f32;
                        to[own.clone()].iter_mut().for_each(|v| *v += if have > 0.0 { (need - have) * *v / have } else { need / n });
                    }
                }
            }
        }
        self.loose = was;
        for i in 0..n {
            most[i] = if set[i] > 0.0 { set[i].max(least[i]) } else { most[i].max(least[i]) };
        }
        let set: Vec<bool> = set.iter().map(|s| *s > 0.0).collect();
        let (lo, hi) = (least.iter().sum::<f32>(), most.iter().sum::<f32>());
        let target = if own { w } else { hi.min(w) };
        let cols: Vec<f32> = if hi <= target {
            let own: f32 = most.iter().zip(&set).filter(|s| *s.1).map(|m| m.0).sum();
            let k = if own < hi - 1.0 { (target - own) / (hi - own) } else { target / hi.max(1.0) };
            let all = own >= hi - 1.0;
            most.iter().zip(&set).map(|(m, s)| if *s && !all { *m } else { m * k }).collect()
        } else if lo < target {
            least.iter().zip(&most).map(|(a, b)| a + (b - a).max(0.0) * (target - lo) / (hi - lo).max(0.01)).collect()
        } else {
            least.iter().map(|m| m * target / lo).collect()
        };
        let mut cells = vec![];
        let mut tall = vec![0.0f32; count];
        for (at, r) in rows.iter().enumerate() {
            for (c, s, b, span, down, i) in r {
                let cx = x + cols[..*i].iter().sum::<f32>();
                let cw: f32 = cols[*i..(i + span).min(n)].iter().sum();
                let edge = b.border.map(|e| e.0);
                let mut m = vec![];
                path.push(c);
                let inside = Spot { x: cx + b.pad[3] + edge[3], y: b.pad[0] + edge[0], w: (cw - b.pad[1] - b.pad[3] - edge[1].max(edge[3])).max(1.0), h: None };
                let h = self.fill(c, s, inside, [false, false], &mut m, path).h + b.pad[0] + b.pad[2] + edge[0].max(edge[2]);
                path.pop();
                if *down == 1 {
                    tall[at] = tall[at].max(h).max(b.high().unwrap_or(0.0));
                }
                cells.push((m, cx, cw, h, b, at, *down));
            }
        }
        // What a cell over several rows still needs goes to the last of them.
        for (_, _, _, h, b, at, down) in cells.iter().filter(|c| c.6 > 1) {
            let have: f32 = tall[*at..at + down].iter().sum();
            tall[at + down - 1] += (h.max(b.high().unwrap_or(0.0)) - have).max(0.0);
        }
        for (t, r) in tall.iter_mut().zip(&highs) {
            *t = t.max(*r);
        }
        // A table with a height gives what is left to its rows.
        let sum: f32 = tall.iter().sum();
        if let Some(h) = high.filter(|h| *h > sum && sum > 0.0) {
            tall.iter_mut().for_each(|t| *t *= h / sum);
        }
        for (mut m, bx, bw, h, b, at, down) in cells {
            let yy = y + tall[..at].iter().sum::<f32>();
            let tall: f32 = tall[at..at + down].iter().sum();
            shift(&mut m, 0.0, yy + (tall - h) * b.fall.unwrap_or(0.5));
            let at = out.len();
            out.extend(m);
            // Neighbours share their border.
            if self.loose {
                continue;
            }
            let half = b.border.map(|e| e.0 / 2.0);
            // Colors reach a little under the next cell, or a thin line shows between them.
            let more = if b.back.0 & 255 == 255 && b.border[1].0 == 0.0 && bx + bw < x + cols.iter().sum::<f32>() - 1.0 { 0.6 } else { 0.0 };
            self.frame(b, bx - half[3], yy - half[0], bw + half[1] + half[3] + more, tall + half[0] + half[2], at, out);
        }
        self.quiet -= 1;
        let all: f32 = tall.iter().sum();
        if self.quiet == 0 {
            // Rows stay whole, those with a cell in common stay together, and
            // two of them stay with the headings.
            let mut at = vec![y];
            for t in &tall {
                at.push(at.last().unwrap() + t);
            }
            for (i, (row, ask)) in rows.iter().zip(&asked).enumerate() {
                let end = row.iter().map(|c| i + c.4).max().unwrap_or(i + 1);
                self.paging.no.push([at[i], at[end]]);
                self.paging.can.push(at[i]);
                if ask.0 == Some(true) || i > 0 && asked[i - 1].1 == Some(true) {
                    self.paging.must.push(at[i]);
                }
            }
            let some = (lead + 2).min(count);
            self.paging.no.push([y, at[some]]);
            self.paging.no.push([at[count.saturating_sub(2).max(lead.min(count))], at[count]]);
            if lead > 0 && lead < count && at[lead] - y < 200.0 {
                self.paging.heads.push([y, y + all, at[lead] - y]);
            }
        }
        Took { h: all, right: x + cols.iter().sum::<f32>(), ..Took::default() }
    }
}
