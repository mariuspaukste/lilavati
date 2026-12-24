//! QR codes, so paper can lead to what only a screen can show.
//! Bytes only, medium error correction, up to version 20 (about 660 bytes).

/// Error correction bytes per block, and blocks, for each version.
const ECC: [usize; 20] = [10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26];
const BLOCKS: [usize; 20] = [1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16];

fn mul(a: u8, b: u8) -> u8 {
    let mut z = 0u16;
    for i in (0..8).rev() {
        z = z << 1 ^ (z >> 7) * 0x11D;
        z ^= (b as u16 >> i & 1) * a as u16;
    }
    z as u8
}
/// What's left after dividing by the generator of this many roots.
fn remainder(data: &[u8], n: usize) -> Vec<u8> {
    let mut gen = vec![0u8; n];
    gen[n - 1] = 1;
    let mut root = 1;
    for _ in 0..n {
        for j in 0..n {
            gen[j] = mul(gen[j], root);
            if j + 1 < n {
                gen[j] ^= gen[j + 1];
            }
        }
        root = mul(root, 2);
    }
    let mut r = vec![0u8; n];
    for b in data {
        let f = b ^ r.remove(0);
        r.push(0);
        r.iter_mut().zip(&gen).for_each(|(x, g)| *x ^= mul(*g, f));
    }
    r
}
fn aligns(ver: usize) -> Vec<usize> {
    if ver == 1 {
        return vec![];
    }
    let n = ver / 7 + 2;
    let step = (ver * 8 + n * 3 + 5) / (n * 4 - 4) * 2;
    let size = ver * 4 + 17;
    let mut v: Vec<usize> = (0..n - 1).map(|i| size - 7 - i * step).collect();
    v.push(6);
    v.reverse();
    v
}
/// Modules left for data and error correction.
fn raw(ver: usize) -> usize {
    let mut n = (16 * ver + 128) * ver + 64;
    if ver >= 2 {
        let a = ver / 7 + 2;
        n -= (25 * a - 10) * a - 55;
        if ver >= 7 {
            n -= 36;
        }
    }
    n
}

struct Grid {
    n: usize,
    dark: Vec<bool>,
    /// Patterns that data must go around.
    fixed: Vec<bool>,
}
impl Grid {
    fn set(&mut self, x: usize, y: usize, on: bool) {
        self.dark[y * self.n + x] = on;
        self.fixed[y * self.n + x] = true;
    }
    fn at(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.n + x]
    }
    fn format(&mut self, mask: u32) {
        // Medium correction is 0.
        let mut rem = mask;
        for _ in 0..10 {
            rem = rem << 1 ^ (rem >> 9) * 0x537;
        }
        let bits = (mask << 10 | rem) ^ 0x5412;
        let bit = |i: usize| bits >> i & 1 != 0;
        let n = self.n;
        for i in 0..6 {
            self.set(8, i, bit(i));
        }
        self.set(8, 7, bit(6));
        self.set(8, 8, bit(7));
        self.set(7, 8, bit(8));
        for i in 9..15 {
            self.set(14 - i, 8, bit(i));
        }
        for i in 0..8 {
            self.set(n - 1 - i, 8, bit(i));
        }
        for i in 8..15 {
            self.set(8, n - 15 + i, bit(i));
        }
        self.set(8, n - 8, true);
    }
    fn mask(&mut self, m: u32) {
        for y in 0..self.n {
            for x in 0..self.n {
                let on = match m {
                    0 => (x + y) % 2 == 0,
                    1 => y % 2 == 0,
                    2 => x % 3 == 0,
                    3 => (x + y) % 3 == 0,
                    4 => (x / 3 + y / 2) % 2 == 0,
                    5 => x * y % 2 + x * y % 3 == 0,
                    6 => (x * y % 2 + x * y % 3) % 2 == 0,
                    _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
                };
                let i = y * self.n + x;
                self.dark[i] ^= on && !self.fixed[i];
            }
        }
    }
    /// How hard this pattern is to read. Lower is better.
    fn penalty(&self) -> usize {
        let n = self.n;
        let mut p = 0;
        for flip in [false, true] {
            let at = |a: usize, b: usize| if flip { self.at(a, b) } else { self.at(b, a) };
            for a in 0..n {
                let mut run = 0;
                for b in 0..n {
                    run = if b > 0 && at(a, b) == at(a, b - 1) { run + 1 } else { 1 };
                    p += match run {
                        5 => 3,
                        r if r > 5 => 1,
                        _ => 0,
                    };
                    if b + 11 <= n {
                        let bits = (0..11).fold(0, |v, i| v << 1 | at(a, b + i) as u32);
                        if bits == 0b10111010000 || bits == 0b00001011101 {
                            p += 40;
                        }
                    }
                }
            }
        }
        for y in 1..n {
            for x in 1..n {
                let c = self.at(x, y);
                if c == self.at(x - 1, y) && c == self.at(x, y - 1) && c == self.at(x - 1, y - 1) {
                    p += 3;
                }
            }
        }
        let dark = self.dark.iter().filter(|d| **d).count();
        p + (dark * 20).abs_diff(n * n * 10) / (n * n) * 10
    }
}

/// Side length and modules, row by row. None if the text is too long.
pub fn encode(s: &str) -> Option<(usize, Vec<bool>)> {
    let b = s.as_bytes();
    let (ver, room) = (1..=20).find_map(|v| {
        let room = raw(v) / 8 - ECC[v - 1] * BLOCKS[v - 1];
        let need = 4 + if v < 10 { 8 } else { 16 } + b.len() * 8;
        (need <= room * 8).then_some((v, room))
    })?;
    let mut bits: Vec<bool> = vec![];
    let mut put = |v: usize, n: usize| bits.extend((0..n).rev().map(|i| v >> i & 1 != 0));
    put(4, 4);
    put(b.len(), if ver < 10 { 8 } else { 16 });
    b.iter().for_each(|c| put(*c as usize, 8));
    let end = (room * 8 - bits.len()).min(4);
    bits.resize((bits.len() + end).div_ceil(8) * 8, false);
    let mut data: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0, |v, b| v << 1 | *b as u8)).collect();
    data.extend([0xEC, 0x11].iter().cycle().take(room - data.len()));

    // Blocks take turns, so one stain never ruins a whole block.
    let (blocks, ecc, total) = (BLOCKS[ver - 1], ECC[ver - 1], raw(ver) / 8);
    let (short, first) = (total / blocks - ecc, blocks - total % blocks);
    let mut parts = vec![];
    let mut k = 0;
    for i in 0..blocks {
        let n = short + (i >= first) as usize;
        parts.push((data[k..k + n].to_vec(), remainder(&data[k..k + n], ecc)));
        k += n;
    }
    let mut all: Vec<u8> = vec![];
    for i in 0..=short {
        all.extend(parts.iter().filter_map(|p| p.0.get(i)));
    }
    for i in 0..ecc {
        all.extend(parts.iter().map(|p| p.1[i]));
    }

    let n = ver * 4 + 17;
    let mut g = Grid { n, dark: vec![false; n * n], fixed: vec![false; n * n] };
    for i in 0..n {
        g.set(6, i, i % 2 == 0);
        g.set(i, 6, i % 2 == 0);
    }
    for (cx, cy) in [(3, 3), (n - 4, 3), (3, n - 4)] {
        for y in (cy as i32 - 4).max(0)..=(cy as i32 + 4).min(n as i32 - 1) {
            for x in (cx as i32 - 4).max(0)..=(cx as i32 + 4).min(n as i32 - 1) {
                let d = (x - cx as i32).abs().max((y - cy as i32).abs());
                g.set(x as usize, y as usize, d != 2 && d != 4);
            }
        }
    }
    let al = aligns(ver);
    for (i, cx) in al.iter().enumerate() {
        for (j, cy) in al.iter().enumerate() {
            if (i, j) == (0, 0) || (i, j) == (0, al.len() - 1) || (i, j) == (al.len() - 1, 0) {
                continue;
            }
            for y in 0..5usize {
                for x in 0..5usize {
                    g.set(cx + x - 2, cy + y - 2, x.abs_diff(2).max(y.abs_diff(2)) != 1);
                }
            }
        }
    }
    g.format(0);
    if ver >= 7 {
        let mut rem = ver;
        for _ in 0..12 {
            rem = rem << 1 ^ (rem >> 11) * 0x1F25;
        }
        let v = ver << 12 | rem;
        for i in 0..18 {
            let (a, c) = (n - 11 + i % 3, i / 3);
            g.set(a, c, v >> i & 1 != 0);
            g.set(c, a, v >> i & 1 != 0);
        }
    }
    // Data snakes up and down in pairs of columns, skipping the timing line.
    let mut i = 0;
    let mut right = n as i32 - 1;
    while right >= 1 {
        if right == 6 {
            right = 5;
        }
        for v in 0..n {
            for j in 0..2 {
                let x = right as usize - j;
                let up = (right + 1) & 2 == 0;
                let y = if up { n - 1 - v } else { v };
                if !g.fixed[y * n + x] && i < all.len() * 8 {
                    g.dark[y * n + x] = all[i / 8] >> (7 - i % 8) & 1 != 0;
                    i += 1;
                }
            }
        }
        right -= 2;
    }
    let best = (0..8).min_by_key(|m| {
        g.mask(*m);
        g.format(*m);
        let p = g.penalty();
        g.mask(*m);
        p
    })?;
    g.mask(best);
    g.format(best);
    Some((n, g.dark))
}
