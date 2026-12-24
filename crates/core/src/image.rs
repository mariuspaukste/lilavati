//! Just enough image decoding to put PNG and JPEG files into a PDF.

pub fn base64(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

pub fn to_base64(b: &[u8]) -> String {
    const L: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            o.push(if i <= c.len() { L[(v >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    o
}

pub enum Picture {
    /// Bytes to embed as they are, and the number of color channels.
    Jpeg { w: u32, h: u32, channels: u8, data: Vec<u8> },
    Raw { w: u32, h: u32, rgb: Vec<u8>, alpha: Option<Vec<u8>> },
}

/// Width and height, without unpacking the picture.
pub fn size(b: &[u8]) -> Option<(u32, u32)> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        let n = |o: usize| b.get(o..o + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap()));
        return Some((n(16)?, n(20)?)).filter(|(w, h)| *w > 0 && *h > 0);
    }
    match jpeg(b)? {
        Picture::Jpeg { w, h, .. } if w > 0 && h > 0 => Some((w, h)),
        _ => None,
    }
}
pub fn decode(b: &[u8]) -> Option<Picture> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(b)
    } else if b.starts_with(&[0xFF, 0xD8]) {
        jpeg(b)
    } else {
        None
    }
}

fn jpeg(b: &[u8]) -> Option<Picture> {
    let mut i = 2;
    while i + 9 < b.len() {
        if b[i] != 0xFF {
            return None;
        }
        let m = b[i + 1];
        if m == 0xFF {
            i += 1;
            continue;
        }
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if (0xC0..=0xCF).contains(&m) && ![0xC4, 0xC8, 0xCC].contains(&m) {
            let at = |o: usize| u16::from_be_bytes([b[i + o], b[i + o + 1]]) as u32;
            return Some(Picture::Jpeg { w: at(7), h: at(5), channels: b[i + 9], data: b.to_vec() });
        }
        i += 2 + len;
    }
    None
}

fn png(b: &[u8]) -> Option<Picture> {
    let be = |o: usize| Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?));
    let (w, h) = (be(16)?, be(20)?);
    let (depth, color, interlace) = (*b.get(24)?, *b.get(25)?, *b.get(28)?);
    // Browsers write 8-bit, non-interlaced PNGs, which is where ours come from.
    if depth != 8 || interlace != 0 || w == 0 || h == 0 || w as u64 * h as u64 > 1 << 26 {
        return None;
    }
    let ch = match color {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    let (mut idat, mut pal, mut trns) = (vec![], &b[0..0], &b[0..0]);
    let mut i = 8;
    while let Some(len) = be(i) {
        let len = len as usize;
        let body = b.get(i + 8..(i + 8).checked_add(len)?)?;
        match &b[i + 4..i + 8] {
            b"IDAT" => idat.extend_from_slice(body),
            b"PLTE" => pal = body,
            b"tRNS" => trns = body,
            b"IEND" => break,
            _ => {}
        }
        i += len + 12;
    }
    let stride = w as usize * ch;
    let mut px = inflate(idat.get(2..)?, (stride + 1) * h as usize)?;
    if px.len() < (stride + 1) * h as usize {
        return None;
    }
    let mut prev = vec![0u8; stride];
    for row in px.chunks_exact_mut(stride + 1).take(h as usize) {
        let (f, row) = row.split_first_mut()?;
        for i in 0..stride {
            let a = if i >= ch { row[i - ch] } else { 0 } as i32;
            let u = prev[i] as i32;
            let c = if i >= ch { prev[i - ch] } else { 0 } as i32;
            let add = match f {
                0 => 0,
                1 => a,
                2 => u,
                3 => (a + u) / 2,
                4 => {
                    let p = a + u - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - u).abs(), (p - c).abs());
                    if pa <= pb && pa <= pc { a } else if pb <= pc { u } else { c }
                }
                _ => return None,
            };
            row[i] = row[i].wrapping_add(add as u8);
        }
        prev.copy_from_slice(row);
    }
    let n = (w * h) as usize;
    let (mut rgb, mut al) = (Vec::with_capacity(n * 3), Vec::with_capacity(n));
    for row in px.chunks_exact(stride + 1).take(h as usize) {
        for p in row[1..].chunks_exact(ch) {
            match color {
                0 | 4 => rgb.extend([p[0]; 3]),
                3 => rgb.extend(pal.get(p[0] as usize * 3..p[0] as usize * 3 + 3)?),
                _ => rgb.extend(&p[..3]),
            }
            al.push(match color {
                3 => *trns.get(p[0] as usize).unwrap_or(&255),
                4 | 6 => p[ch - 1],
                _ => 255,
            });
        }
    }
    let alpha = al.iter().any(|a| *a != 255).then_some(al);
    Some(Picture::Raw { w, h, rgb, alpha })
}

struct Bits<'a> {
    b: &'a [u8],
    i: usize,
    acc: u32,
    n: u32,
}
impl Bits<'_> {
    fn take(&mut self, n: u32) -> Option<u32> {
        while self.n < n {
            self.acc |= (*self.b.get(self.i)? as u32) << self.n;
            self.i += 1;
            self.n += 8;
        }
        let v = self.acc & ((1 << n) - 1);
        self.acc >>= n;
        self.n -= n;
        Some(v)
    }
}

struct Huff {
    count: [u16; 16],
    sym: Vec<u16>,
}
impl Huff {
    fn new(lens: &[u8]) -> Huff {
        let mut count = [0u16; 16];
        for l in lens {
            count[*l as usize] += 1;
        }
        count[0] = 0;
        let mut off = [0usize; 16];
        for i in 1..16 {
            off[i] = off[i - 1] + count[i - 1] as usize;
        }
        let mut sym = vec![0; lens.len()];
        for (s, l) in lens.iter().enumerate().filter(|(_, l)| **l > 0) {
            sym[off[*l as usize]] = s as u16;
            off[*l as usize] += 1;
        }
        Huff { count, sym }
    }
    fn read(&self, b: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= b.take(1)? as i32;
            let c = self.count[len] as i32;
            if code - c < first {
                return self.sym.get((index + code - first) as usize).copied();
            }
            index += c;
            first = (first + c) << 1;
            code <<= 1;
        }
        None
    }
}

/// Raw DEFLATE, refusing to grow past `max` bytes.
pub fn inflate(b: &[u8], max: usize) -> Option<Vec<u8>> {
    const LB: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const LX: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
    const DB: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    let mut b = Bits { b, i: 0, acc: 0, n: 0 };
    let mut out = Vec::with_capacity(max);
    loop {
        let last = b.take(1)? == 1;
        let (lit, dist) = match b.take(2)? {
            0 => {
                b.acc = 0;
                b.n = 0;
                let len = u16::from_le_bytes([*b.b.get(b.i)?, *b.b.get(b.i + 1)?]) as usize;
                let body = b.b.get(b.i + 4..b.i + 4 + len)?;
                if out.len() + len > max {
                    return None;
                }
                out.extend_from_slice(body);
                b.i += 4 + len;
                if last {
                    return Some(out);
                }
                continue;
            }
            1 => {
                let mut l = [8u8; 288];
                l[144..256].fill(9);
                l[256..280].fill(7);
                (Huff::new(&l), Huff::new(&[5; 30]))
            }
            2 => {
                let (nl, nd, nc) = (b.take(5)? as usize + 257, b.take(5)? as usize + 1, b.take(4)? as usize + 4);
                let mut cl = [0u8; 19];
                for i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].into_iter().take(nc) {
                    cl[i] = b.take(3)? as u8;
                }
                let h = Huff::new(&cl);
                let mut l: Vec<u8> = vec![];
                while l.len() < nl + nd {
                    let (v, n) = match h.read(&mut b)? {
                        16 => (*l.last()?, 3 + b.take(2)?),
                        17 => (0, 3 + b.take(3)?),
                        18 => (0, 11 + b.take(7)?),
                        s => (s as u8, 1),
                    };
                    l.extend((0..n).map(|_| v));
                }
                (Huff::new(&l[..nl]), Huff::new(&l[nl..nl + nd]))
            }
            _ => return None,
        };
        loop {
            match lit.read(&mut b)? {
                256 => break,
                s if s < 256 => out.push(s as u8),
                s => {
                    let s = s as usize - 257;
                    let len = *LB.get(s)? as usize + b.take(LX[s] as u32)? as usize;
                    let d = dist.read(&mut b)? as usize;
                    let back = *DB.get(d)? as usize + b.take((d as u32 / 2).saturating_sub(1))? as usize;
                    if back > out.len() || out.len() + len > max {
                        return None;
                    }
                    for _ in 0..len {
                        out.push(out[out.len() - back]);
                    }
                }
            }
            if out.len() > max {
                return None;
            }
        }
        if last {
            return Some(out);
        }
    }
}
