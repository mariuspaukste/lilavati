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
    let (mut idat, mut pal, mut trns, mut head) = (vec![], &b[0..0], &b[0..0], &b[0..0]);
    let mut i = 8;
    while let Some(len) = be(i) {
        let len = len as usize;
        let name = b.get(i + 4..i + 8)?;
        let body = b.get(i + 8..(i + 8).checked_add(len)?)?;
        // Parts with a capital letter first are needed, so they have to be whole.
        if name[0].is_ascii_uppercase() && be(i + 8 + len)? != crate::deflate::crc32(&b[i + 4..i + 8 + len]) {
            return None;
        }
        match name {
            b"IHDR" => head = body,
            b"IDAT" => idat.extend_from_slice(body),
            b"PLTE" => pal = body,
            b"tRNS" => trns = body,
            b"IEND" => break,
            _ => {}
        }
        i += len + 12;
    }
    if head.len() < 13 {
        return None;
    }
    let side = |o: usize| u32::from_be_bytes([head[o], head[o + 1], head[o + 2], head[o + 3]]);
    let (w, h, depth, color, interlace) = (side(0), side(4), head[8] as usize, head[9], head[12]);
    if w == 0 || h == 0 || w as u64 * h as u64 > 1 << 26 || interlace > 1 {
        return None;
    }
    let ch = match (color, depth) {
        (0, 1 | 2 | 4 | 8 | 16) | (3, 1 | 2 | 4 | 8) => 1,
        (2, 8 | 16) => 3,
        (4, 8 | 16) => 2,
        (6, 8 | 16) => 4,
        _ => return None,
    };
    let (w, h, bits) = (w as usize, h as usize, ch * depth);
    // An interlaced picture is seven smaller ones: where each starts and how far its dots are apart.
    let passes: &[[usize; 4]] = if interlace == 1 {
        &[[0, 0, 8, 8], [4, 0, 8, 8], [0, 4, 4, 8], [2, 0, 4, 4], [0, 2, 2, 4], [1, 0, 2, 2], [0, 1, 1, 2]]
    } else {
        &[[0, 0, 1, 1]]
    };
    let sizes = passes.iter().map(|[x, y, dx, dy]| {
        let (pw, ph) = (w.saturating_sub(*x).div_ceil(*dx), h.saturating_sub(*y).div_ceil(*dy));
        if pw == 0 { (0, 0, 0) } else { (pw, ph, (pw * bits).div_ceil(8)) }
    });
    let total = sizes.clone().map(|(_, ph, stride)| (stride + 1) * ph).sum();
    let mut px = inflate(idat.get(2..)?, total)?;
    if px.len() < total {
        return None;
    }
    let (mut rgb, mut al) = (vec![0; w * h * 3], vec![255; w * h]);
    // One color may stand for "nothing here".
    let two = |i: usize| trns.get(i * 2..i * 2 + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let clear = match color { 0 => two(0).map(|v| [v; 3]), 2 => two(0).and_then(|r| Some([r, two(1)?, two(2)?])), _ => None };
    let mut rest = &mut px[..];
    for ([x0, y0, dx, dy], (pw, ph, stride)) in passes.iter().zip(sizes) {
        let (now, later) = rest.split_at_mut(if pw == 0 { 0 } else { (stride + 1) * ph });
        rest = later;
        unfilter(now, stride, bits.div_ceil(8))?;
        for (y, row) in now.chunks_exact(stride + 1).enumerate() {
            let row = &row[1..];
            let sample = |k: usize| match depth {
                8 => row[k] as u16,
                16 => u16::from_be_bytes([row[k * 2], row[k * 2 + 1]]),
                d => (row[k * d / 8] >> (8 - d - k * d % 8)) as u16 & ((1 << d) - 1),
            };
            for x in 0..pw {
                let s = |c: usize| sample(x * ch + c);
                let eight = |v: u16| match depth { 8 => v as u8, 16 => (v >> 8) as u8, d => (v * (255 / ((1 << d) - 1))) as u8 };
                let c = match color { 2 | 6 => [s(0), s(1), s(2)], _ => [s(0); 3] };
                let at = (y0 + y * dy) * w + x0 + x * dx;
                let own = if color == 3 { pal.get(c[0] as usize * 3..c[0] as usize * 3 + 3)?.try_into().ok()? } else { c.map(eight) };
                rgb[at * 3..at * 3 + 3].copy_from_slice(&own);
                al[at] = match color {
                    3 => *trns.get(c[0] as usize).unwrap_or(&255),
                    4 | 6 => eight(s(ch - 1)),
                    _ => if clear == Some(c) { 0 } else { 255 },
                };
            }
        }
    }
    let alpha = al.iter().any(|a| *a != 255).then_some(al);
    Some(Picture::Raw { w: w as u32, h: h as u32, rgb, alpha })
}

/// Rows are written as differences from what is before and above them.
pub(crate) fn unfilter(px: &mut [u8], stride: usize, back: usize) -> Option<()> {
    let mut prev = vec![0u8; stride];
    for row in px.chunks_exact_mut(stride + 1) {
        let (f, row) = row.split_first_mut()?;
        for i in 0..stride {
            let a = if i >= back { row[i - back] } else { 0 } as i32;
            let u = prev[i] as i32;
            let c = if i >= back { prev[i - back] } else { 0 } as i32;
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
    Some(())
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
    let mut out = Vec::with_capacity(max.min(b.b.len().saturating_mul(4)));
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
