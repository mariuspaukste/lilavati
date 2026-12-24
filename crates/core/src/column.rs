//! Columns of a data table, stored by type. Numbers sit in plain arrays and
//! repeated words are kept once, so large tables stay small and quick to scan.
use crate::data::Cell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub enum Column {
    /// NaN stands for a missing value.
    Num(Vec<f64>),
    /// Each row is an index into `words`.
    Text { words: Vec<Rc<str>>, codes: Vec<u32> },
    Mixed(Vec<Cell>),
}

impl PartialEq for Column {
    fn eq(&self, o: &Column) -> bool {
        match (self, o) {
            // By bits, so missing values equal each other.
            (Column::Num(a), Column::Num(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits()),
            (Column::Text { words: a, codes: c }, Column::Text { words: b, codes: d }) => c == d && a == b,
            (Column::Mixed(a), Column::Mixed(b)) => a == b,
            _ => false,
        }
    }
}

/// Collects cells and settles on the tightest form that holds them all.
#[derive(Default)]
pub struct Builder {
    nums: Vec<f64>,
    words: Vec<Rc<str>>,
    index: HashMap<Rc<str>, u32>,
    codes: Vec<u32>,
    mixed: Vec<Cell>,
    len: usize,
}

impl Builder {
    pub fn push(&mut self, c: Cell) {
        self.len += 1;
        if !self.mixed.is_empty() {
            self.mixed.push(c);
            return;
        }
        let blank = matches!(&c, Cell::Str(s) if s.is_empty());
        match &c {
            // Numbers so far, or blanks that may turn out to be missing numbers.
            Cell::Num(n) if n.is_finite() && self.nums.len() + 1 == self.len => {
                self.nums.push(*n);
                self.codes.clear();
                return;
            }
            Cell::Str(s) if self.codes.len() + 1 == self.len || blank && self.nums.len() + 1 == self.len => {
                if blank && self.nums.len() + 1 == self.len {
                    self.nums.push(f64::NAN);
                }
                if self.codes.len() + 1 == self.len {
                    let k = match self.index.get(s) {
                        Some(k) => *k,
                        None => {
                            self.words.push(s.clone());
                            self.index.insert(s.clone(), self.words.len() as u32 - 1);
                            self.words.len() as u32 - 1
                        }
                    };
                    self.codes.push(k);
                }
                return;
            }
            _ => {}
        }
        // Neither form fits any more: spell out what came before.
        let n = self.len - 1;
        let old = std::mem::take(self).finish_as(n);
        self.mixed = (0..n).map(|r| old.get(r)).collect();
        self.mixed.push(c);
        self.len = n + 1;
    }
    fn finish_as(self, len: usize) -> Column {
        if !self.mixed.is_empty() {
            Column::Mixed(self.mixed)
        } else if self.codes.len() == len {
            Column::Text { words: self.words, codes: self.codes }
        } else {
            Column::Num(self.nums)
        }
    }
    pub fn finish(self) -> Column {
        let n = self.len;
        self.finish_as(n)
    }
}

impl FromIterator<Cell> for Column {
    fn from_iter<T: IntoIterator<Item = Cell>>(it: T) -> Column {
        let mut b = Builder::default();
        it.into_iter().for_each(|c| b.push(c));
        b.finish()
    }
}

impl Column {
    pub fn len(&self) -> usize {
        match self {
            Column::Num(v) => v.len(),
            Column::Text { codes, .. } => codes.len(),
            Column::Mixed(v) => v.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn get(&self, r: usize) -> Cell {
        match self {
            Column::Num(v) if v[r].is_nan() => Cell::Str("".into()),
            Column::Num(v) => Cell::Num(v[r]),
            Column::Text { words, codes } => Cell::Str(words[codes[r] as usize].clone()),
            Column::Mixed(v) => v[r].clone(),
        }
    }
    #[inline]
    pub fn num(&self, r: usize) -> Option<f64> {
        match self {
            Column::Num(v) => Some(v[r]).filter(|n| !n.is_nan()),
            Column::Text { .. } => None,
            Column::Mixed(v) => v[r].num(),
        }
    }
    /// Keep the rows whose value is `want`.
    pub fn keep(&self, rows: &mut Vec<u32>, want: &Cell) {
        match (self, want) {
            (Column::Num(v), Cell::Num(n)) => rows.retain(|r| v[*r as usize] == *n),
            (Column::Num(v), Cell::Str(s)) if s.is_empty() => rows.retain(|r| v[*r as usize].is_nan()),
            (Column::Text { words, codes }, Cell::Str(s)) => match words.iter().position(|w| w == s) {
                Some(k) => rows.retain(|r| codes[*r as usize] == k as u32),
                None => rows.clear(),
            },
            (Column::Mixed(v), w) => rows.retain(|r| v[*r as usize] == *w),
            _ => rows.clear(),
        }
    }
    /// Number the distinct values in order of first appearance among `rows`.
    /// Returns the values and, for each of `rows`, which one it has.
    pub fn groups(&self, rows: &[u32]) -> (Vec<Cell>, Vec<u32>) {
        let mut keys = vec![];
        let mut first: Vec<u32> = vec![];
        let out = match self {
            Column::Text { words, codes } => {
                let mut seen = vec![u32::MAX; words.len()];
                rows.iter()
                    .map(|r| {
                        let s = &mut seen[codes[*r as usize] as usize];
                        if *s == u32::MAX {
                            *s = first.len() as u32;
                            first.push(*r);
                        }
                        *s
                    })
                    .collect()
            }
            Column::Num(v) => {
                let mut seen = HashMap::<u64, u32>::new();
                rows.iter()
                    .map(|r| {
                        // Minus zero is zero.
                        let n = v[*r as usize] + 0.0;
                        *seen.entry(n.to_bits()).or_insert_with(|| {
                            first.push(*r);
                            first.len() as u32 - 1
                        })
                    })
                    .collect()
            }
            Column::Mixed(v) => {
                let mut seen = HashMap::<String, u32>::new();
                rows.iter()
                    .map(|r| {
                        *seen.entry(format!("{:?}", v[*r as usize])).or_insert_with(|| {
                            first.push(*r);
                            first.len() as u32 - 1
                        })
                    })
                    .collect()
            }
        };
        keys.extend(first.iter().map(|r| self.get(*r as usize)));
        (keys, out)
    }
    /// Distinct values over all rows.
    pub fn distinct(&self) -> Vec<Cell> {
        match self {
            Column::Text { words, .. } => words.iter().map(|w| Cell::Str(w.clone())).collect(),
            _ => self.groups(&(0..self.len() as u32).collect::<Vec<_>>()).0,
        }
    }
}
