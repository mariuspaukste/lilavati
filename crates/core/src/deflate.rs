//! Compression for PDFs and PNG pictures (RFC 1950 and 1951).

/// The sum that PNG, ZIP and saved files end with.
pub(crate) fn crc32(b: &[u8]) -> u32 {
    let mut c = !0u32;
    for x in b {
        c ^= *x as u32;
        for _ in 0..8 {
            c = c >> 1 ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        }
    }
    !c
}

const LEN: [(u16, u8); 29] = [(3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0)];
const DIST: [(u16, u8); 30] = [(1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2), (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5), (129, 6), (193, 6), (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10), (4097, 11), (6145, 11), (8193, 12), (12289, 12), (16385, 13), (24577, 13)];
/// The order in which code lengths of code lengths are sent.
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    hold: u64,
    n: u32,
}
impl Bits {
    fn put(&mut self, v: u32, n: u8) {
        self.hold |= (v as u64) << self.n;
        self.n += n as u32;
        while self.n >= 8 {
            self.out.push(self.hold as u8);
            self.hold >>= 8;
            self.n -= 8;
        }
    }
}

/// Code lengths for these counts, none longer than `most`.
fn lengths(counts: &[u32], most: u8) -> Vec<u8> {
    let mut counts = counts.to_vec();
    loop {
        let mut len = vec![0u8; counts.len()];
        // (count, first symbol) and which symbols hang below.
        let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<(u32, usize)>> = Default::default();
        let mut below: Vec<Vec<usize>> = vec![];
        for (i, c) in counts.iter().enumerate().filter(|(_, c)| **c > 0) {
            heap.push(std::cmp::Reverse((*c, below.len())));
            below.push(vec![i]);
        }
        if heap.len() == 1 {
            len[below[0][0]] = 1;
            return len;
        }
        while heap.len() > 1 {
            let (a, b) = (heap.pop().unwrap().0, heap.pop().unwrap().0);
            let mut all = std::mem::take(&mut below[a.1]);
            all.append(&mut below[b.1]);
            all.iter().for_each(|i| len[*i] += 1);
            heap.push(std::cmp::Reverse((a.0 + b.0, below.len())));
            below.push(all);
        }
        if len.iter().all(|l| *l <= most) {
            return len;
        }
        // Flatter counts make shorter codes.
        counts.iter_mut().filter(|c| **c > 0).for_each(|c| *c = *c / 2 + 1);
    }
}
/// The codes that go with lengths, already in the bit order they are sent in.
fn codes(len: &[u8]) -> Vec<u16> {
    let mut next = [0u16; 16];
    let mut code = 0u16;
    let mut count = [0u16; 16];
    len.iter().filter(|l| **l > 0).for_each(|l| count[*l as usize] += 1);
    for l in 1..16 {
        code = (code + count[l - 1]) << 1;
        next[l] = code;
    }
    len.iter().map(|l| {
        if *l == 0 {
            return 0;
        }
        let c = next[*l as usize];
        next[*l as usize] += 1;
        c.reverse_bits() >> (16 - l)
    }).collect()
}

fn block(b: &mut Bits, tokens: &[(u16, u16)], last: bool) {
    let of = |v: u16, t: &[(u16, u8)]| t.partition_point(|x| x.0 <= v) - 1;
    let (mut lit, mut dis) = (vec![0u32; 286], vec![0u32; 30]);
    lit[256] = 1;
    for (l, d) in tokens {
        if *d == 0 { lit[*l as usize] += 1 } else { lit[257 + of(*l, &LEN)] += 1; dis[of(*d, &DIST)] += 1; }
    }
    // Readers want at least two codes in each set.
    for set in [&mut lit, &mut dis] {
        for i in 0..2 {
            if set.iter().filter(|c| **c > 0).count() < 2 {
                set[i] = set[i].max(1);
            }
        }
    }
    let (ll, dl) = (lengths(&lit, 15), lengths(&dis, 15));
    let (lc, dc) = (codes(&ll), codes(&dl));
    let nl = ll.iter().rposition(|l| *l > 0).unwrap().max(256) + 1;
    let nd = dl.iter().rposition(|l| *l > 0).unwrap() + 1;
    // The lengths themselves, with runs written short.
    let all: Vec<u8> = ll[..nl].iter().chain(&dl[..nd]).copied().collect();
    let mut runs: Vec<(u8, u8, u8)> = vec![];
    let mut i = 0;
    while i < all.len() {
        let mut n = all[i..].iter().take_while(|l| **l == all[i]).count();
        let v = all[i];
        i += n;
        if v != 0 {
            runs.push((v, 0, 0));
            n -= 1;
        }
        while n > 0 {
            if v == 0 && n >= 11 { let k = n.min(138); runs.push((18, (k - 11) as u8, 7)); n -= k; }
            else if v == 0 && n >= 3 { let k = n.min(10); runs.push((17, (k - 3) as u8, 3)); n -= k; }
            else if v != 0 && n >= 3 { let k = n.min(6); runs.push((16, (k - 3) as u8, 2)); n -= k; }
            else { runs.push((v, 0, 0)); n -= 1; }
        }
    }
    let mut cl = vec![0u32; 19];
    runs.iter().for_each(|r| cl[r.0 as usize] += 1);
    let cl = lengths(&cl, 7);
    let cc = codes(&cl);
    let nc = ORDER.iter().rposition(|i| cl[*i] > 0).unwrap().max(3) + 1;
    b.put(last as u32, 1);
    b.put(2, 2);
    b.put(nl as u32 - 257, 5);
    b.put(nd as u32 - 1, 5);
    b.put(nc as u32 - 4, 4);
    ORDER[..nc].iter().for_each(|i| b.put(cl[*i] as u32, 3));
    for (s, extra, n) in runs {
        b.put(cc[s as usize] as u32, cl[s as usize]);
        b.put(extra as u32, n);
    }
    for (l, d) in tokens {
        if *d == 0 {
            b.put(lc[*l as usize] as u32, ll[*l as usize]);
            continue;
        }
        let k = of(*l, &LEN);
        b.put(lc[257 + k] as u32, ll[257 + k]);
        b.put((l - LEN[k].0) as u32, LEN[k].1);
        let k = of(*d, &DIST);
        b.put(dc[k] as u32, dl[k]);
        b.put((d - DIST[k].0) as u32, DIST[k].1);
    }
    b.put(lc[256] as u32, ll[256]);
}

/// Compressed with a zlib header, the way PDFs and PNGs want it.
pub fn zlib(data: &[u8]) -> Vec<u8> {
    const WINDOW: usize = 32768;
    let mut b = Bits { out: vec![0x78, 0x9C], ..Bits::default() };
    // Where the same three bytes stood before, and before that.
    let (mut head, mut prev) = (vec![u32::MAX; 1 << 15], vec![u32::MAX; WINDOW]);
    let hash = |i: usize| ((data[i] as usize) << 10 ^ (data[i + 1] as usize) << 5 ^ data[i + 2] as usize) & 0x7FFF;
    let mut tokens: Vec<(u16, u16)> = vec![];
    let find = |i: usize, head: &[u32], prev: &[u32]| -> (usize, usize) {
        if i + 3 > data.len() {
            return (0, 0);
        }
        let most = (data.len() - i).min(258);
        let (mut at, mut best, mut from) = (head[hash(i)], 2, 0);
        for _ in 0..48 {
            let p = at as usize;
            if at == u32::MAX || i - p > WINDOW - 1 {
                break;
            }
            if i + best < data.len() && data[p + best] == data[i + best] {
                let n = data[p..].iter().zip(&data[i..i + most]).take_while(|(a, b)| a == b).count();
                if n > best {
                    (best, from) = (n, i - p);
                    if n == most {
                        break;
                    }
                }
            }
            at = prev[p % WINDOW];
        }
        if from == 0 { (0, 0) } else { (best, from) }
    };
    let mut i = 0;
    while i < data.len() {
        let (mut n, d) = find(i, &head, &prev);
        // A longer match one further on is worth a single byte now.
        if n > 3 && n < 32 && i + 1 < data.len() {
            head_at(&mut head, &mut prev, data.len(), i, &hash);
            if find(i + 1, &head, &prev).0 > n {
                n = 0;
            }
        } else {
            head_at(&mut head, &mut prev, data.len(), i, &hash);
        }
        // Three bytes from far away cost more than they save.
        if n < 3 || n == 3 && d > 4096 {
            tokens.push((data[i] as u16, 0));
            i += 1;
        } else {
            tokens.push((n as u16, d as u16));
            for k in i + 1..i + n {
                head_at(&mut head, &mut prev, data.len(), k, &hash);
            }
            i += n;
        }
        if tokens.len() == 40_000 {
            block(&mut b, &tokens, false);
            tokens.clear();
        }
    }
    block(&mut b, &tokens, true);
    b.put(0, ((8 - b.n % 8) % 8) as u8);
    let (mut x, mut y) = (1u32, 0u32);
    for c in data.chunks(5552) {
        for v in c {
            x += *v as u32;
            y += x;
        }
        (x, y) = (x % 65521, y % 65521);
    }
    b.out.extend((y << 16 | x).to_be_bytes());
    b.out
}
#[inline]
fn head_at(head: &mut [u32], prev: &mut [u32], len: usize, i: usize, hash: &impl Fn(usize) -> usize) {
    if i + 3 <= len {
        let h = hash(i);
        prev[i % 32768] = head[h];
        head[h] = i as u32;
    }
}

/// A picture as a PNG file, from three bytes for each pixel.
pub fn png(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
    painted(w, h, rgb, 3)
}
/// The same with four bytes for each dot, the last says how much it covers.
pub fn png_see_through(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
    painted(w, h, rgba, 4)
}
fn painted(w: usize, h: usize, rgb: &[u8], n: usize) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut part = |tag: &[u8; 4], body: &[u8]| {
        out.extend((body.len() as u32).to_be_bytes());
        let mut t = tag.to_vec();
        t.extend_from_slice(body);
        out.extend_from_slice(&t);
        out.extend(crc32(&t).to_be_bytes());
    };
    let mut head = vec![];
    head.extend((w as u32).to_be_bytes());
    head.extend((h as u32).to_be_bytes());
    head.extend([8, if n == 4 { 6 } else { 2 }, 0, 0, 0]);
    part(b"IHDR", &head);
    // Each row as what differs from the one above it.
    let mut rows = Vec::with_capacity((w * n + 1) * h);
    for y in 0..h {
        let row = &rgb[y * w * n..(y + 1) * w * n];
        if y == 0 {
            rows.push(0);
            rows.extend_from_slice(row);
        } else {
            rows.push(2);
            rows.extend(row.iter().zip(&rgb[(y - 1) * w * n..]).map(|(a, b)| a.wrapping_sub(*b)));
        }
    }
    part(b"IDAT", &zlib(&rows));
    part(b"IEND", &[]);
    out
}
