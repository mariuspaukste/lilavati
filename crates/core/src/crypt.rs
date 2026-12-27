//! A password for a PDF: SHA-2 (FIPS 180-4), AES (FIPS 197) and the way in which
//! ISO 32000-2 uses them (7.6, revision 6, AES with 256 bits).

/// The first bits after the point of the square or cube roots of primes, which SHA-2 begins with.
fn roots(n: usize, cube: bool) -> Vec<u64> {
    let prime = |p: &u64| (2..).take_while(|d| d * d <= *p).all(|d| p % d != 0);
    (2u64..).filter(prime).take(n).map(|p| {
        // The largest r for which (r / 2^64)² or ³ is not above p. In whole numbers of 256 bits.
        let (mut lo, mut hi) = (0u128, 32u128 << 64);
        while hi - lo > 1 {
            let m = (lo + hi) / 2;
            if above(m, cube, p) { hi = m } else { lo = m }
        }
        lo as u64
    }).collect()
}
/// Whether m^2 or m^3, with 64 bits after the point, is more than p.
fn above(m: u128, cube: bool, p: u64) -> bool {
    let mul = |a: &[u64], b: &[u64]| {
        let mut o = vec![0u64; a.len() + b.len()];
        for (i, x) in a.iter().enumerate() {
            let mut c = 0u128;
            for (j, y) in b.iter().enumerate() {
                let t = *x as u128 * *y as u128 + o[i + j] as u128 + c;
                o[i + j] = t as u64;
                c = t >> 64;
            }
            o[i + b.len()] = c as u64;
        }
        o
    };
    let m = [m as u64, (m >> 64) as u64];
    let (r, at) = if cube { (mul(&mul(&m, &m), &m), 3) } else { (mul(&m, &m), 2) };
    r[at + 1..].iter().any(|v| *v > 0) || r[at] >= p
}

fn compress512(h: &mut [u64; 8], b: &[u8], k: &[u64]) {
    let mut w: Vec<u64> = b.chunks(8).map(|c| u64::from_be_bytes(c.try_into().unwrap_or_default())).collect();
    for i in 16..80 {
        let (x, y) = (w[i - 15], w[i - 2]);
        let (s0, s1) = (x.rotate_right(1) ^ x.rotate_right(8) ^ x >> 7, y.rotate_right(19) ^ y.rotate_right(61) ^ y >> 6);
        w.push(w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1));
    }
    let mut v = *h;
    for i in 0..80 {
        let [a, b, c, d, e, f, g, l] = v;
        let t = l.wrapping_add(e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41)).wrapping_add(e & f ^ !e & g).wrapping_add(k[i]).wrapping_add(w[i]);
        let u = (a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39)).wrapping_add(a & b ^ a & c ^ b & c);
        v = [t.wrapping_add(u), a, b, c, d.wrapping_add(t), e, f, g];
    }
    for (h, v) in h.iter_mut().zip(v) { *h = h.wrapping_add(v) }
}
fn compress256(h: &mut [u32; 8], b: &[u8], k: &[u64]) {
    let mut w: Vec<u32> = b.chunks(4).map(|c| u32::from_be_bytes(c.try_into().unwrap_or_default())).collect();
    for i in 16..64 {
        let (x, y) = (w[i - 15], w[i - 2]);
        let (s0, s1) = (x.rotate_right(7) ^ x.rotate_right(18) ^ x >> 3, y.rotate_right(17) ^ y.rotate_right(19) ^ y >> 10);
        w.push(w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1));
    }
    let mut v = *h;
    for i in 0..64 {
        let [a, b, c, d, e, f, g, l] = v;
        let t = l.wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25)).wrapping_add(e & f ^ !e & g).wrapping_add((k[i] >> 32) as u32).wrapping_add(w[i]);
        let u = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22)).wrapping_add(a & b ^ a & c ^ b & c);
        v = [t.wrapping_add(u), a, b, c, d.wrapping_add(t), e, f, g];
    }
    for (h, v) in h.iter_mut().zip(v) { *h = h.wrapping_add(v) }
}
fn padded(b: &[u8], block: usize) -> Vec<u8> {
    let mut m = b.to_vec();
    m.push(0x80);
    while (m.len() + 8) % block != 0 { m.push(0) }
    m.extend((b.len() as u64 * 8).to_be_bytes());
    m
}

/// Everything that takes time to make once.
pub struct Crypt { k: Vec<u64>, r: Vec<u64>, sbox: [u8; 256] }
impl Default for Crypt {
    fn default() -> Self {
        let mut sbox = [0x63u8; 256];
        let (mut p, mut q) = (1u8, 1u8);
        loop {
            p ^= p << 1 ^ if p & 0x80 != 0 { 0x1B } else { 0 };
            q ^= q << 1;
            q ^= q << 2;
            q ^= q << 4;
            if q & 0x80 != 0 { q ^= 9 }
            sbox[p as usize] = q ^ q.rotate_left(1) ^ q.rotate_left(2) ^ q.rotate_left(3) ^ q.rotate_left(4) ^ 0x63;
            if p == 1 { break }
        }
        Crypt { k: roots(80, true), r: roots(16, false), sbox }
    }
}
impl Crypt {
    pub fn sha256(&self, b: &[u8]) -> Vec<u8> {
        let mut h: [u32; 8] = std::array::from_fn(|i| (self.r[i] >> 32) as u32);
        padded(b, 64).chunks(64).for_each(|c| compress256(&mut h, c, &self.k));
        h.iter().flat_map(|v| v.to_be_bytes()).collect()
    }
    fn sha512(&self, b: &[u8], short: bool) -> Vec<u8> {
        let mut h: [u64; 8] = std::array::from_fn(|i| self.r[i + if short { 8 } else { 0 }]);
        // The length has 128 bits here.
        let mut m = b.to_vec();
        m.push(0x80);
        while (m.len() + 16) % 128 != 0 { m.push(0) }
        m.extend((b.len() as u128 * 8).to_be_bytes());
        m.chunks(128).for_each(|c| compress512(&mut h, c, &self.k));
        h.iter().take(if short { 6 } else { 8 }).flat_map(|v| v.to_be_bytes()).collect()
    }
    /// The words of a key of 16 or 32 bytes, for each round.
    fn rounds(&self, key: &[u8]) -> Vec<[u8; 16]> {
        let n = key.len() / 4;
        let mut w: Vec<[u8; 4]> = key.chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
        let mut rc = 1u8;
        for i in n..4 * (n + 7) {
            let mut t = w[i - 1];
            if i % n == 0 {
                t = [t[1], t[2], t[3], t[0]].map(|b| self.sbox[b as usize]);
                t[0] ^= rc;
                rc = rc << 1 ^ if rc & 0x80 != 0 { 0x1B } else { 0 };
            } else if n > 6 && i % n == 4 {
                t = t.map(|b| self.sbox[b as usize]);
            }
            let b = w[i - n];
            w.push(std::array::from_fn(|k| b[k] ^ t[k]));
        }
        w.chunks(4).map(|c| std::array::from_fn(|i| c[i / 4][i % 4])).collect()
    }
    fn block(&self, k: &[[u8; 16]], s: &mut [u8; 16]) {
        let twice = |b: u8| b << 1 ^ if b & 0x80 != 0 { 0x1B } else { 0 };
        let add = |s: &mut [u8; 16], k: &[u8; 16]| s.iter_mut().zip(k).for_each(|(s, k)| *s ^= k);
        let last = k.len() - 1;
        add(s, &k[0]);
        for (i, k) in k.iter().enumerate().skip(1) {
            let t: [u8; 16] = std::array::from_fn(|j| self.sbox[s[(j + 4 * (j % 4)) % 16] as usize]);
            *s = t;
            if i < last {
                for c in s.chunks_mut(4) {
                    let all = c[0] ^ c[1] ^ c[2] ^ c[3];
                    let o = [c[0], c[1], c[2], c[3]];
                    for j in 0..4 { c[j] = o[j] ^ all ^ twice(o[j] ^ o[(j + 1) % 4]) }
                }
            }
            add(s, k);
        }
    }
    /// Block after block, each mixed with the one before.
    fn cbc(&self, key: &[u8], iv: [u8; 16], b: &[u8]) -> Vec<u8> {
        let (k, mut s) = (self.rounds(key), iv);
        let mut o = Vec::with_capacity(b.len());
        for c in b.chunks_exact(16) {
            s.iter_mut().zip(c).for_each(|(s, c)| *s ^= c);
            self.block(&k, &mut s);
            o.extend(s);
        }
        o
    }
    /// 2.B of the standard: slow on purpose, so that guessing takes long.
    fn hash(&self, password: &[u8], salt: &[u8], user: &[u8]) -> Vec<u8> {
        let mut k = self.sha256(&[password, salt, user].concat());
        for i in 0.. {
            let one = [password, &k, user].concat();
            let e = self.cbc(&k[..16], k[16..32].try_into().unwrap_or_default(), &one.repeat(64));
            k = match e[..16].iter().map(|b| *b as u32).sum::<u32>() % 3 { 0 => self.sha256(&e), 1 => self.sha512(&e, true), _ => self.sha512(&e, false) };
            if i >= 63 && *e.last().unwrap_or(&0) as u32 <= i - 31 { break }
        }
        k.truncate(32);
        k
    }
}

/// Closes a file: each string and stream with the same key, but another beginning.
pub struct Lock { c: Crypt, key: Vec<u8>, count: u64, dict: String }
impl Lock {
    /// `seed` is something that only the maker of the file has, such as all that stands in it.
    pub fn new(password: &str, print: bool, copy: bool, seed: &[u8]) -> Lock {
        let c = Crypt::default();
        let mut end = password.len().min(127);
        while !password.is_char_boundary(end) { end -= 1 }
        let user = &password.as_bytes()[..end];
        let key = c.sha256(&[b"key", user, seed].concat());
        let more = |w: &[u8]| c.sha256(&[w, &key[..], seed].concat());
        let (us, os, master) = (more(b"user"), more(b"owner"), more(b"master"));
        let zero = [0; 16];
        let of = |pass: &[u8], salt: &[u8], user: &[u8]| (
            [&c.hash(pass, &salt[..8], user)[..], &salt[..16]].concat(),
            c.cbc(&c.hash(pass, &salt[8..16], user), zero, &key),
        );
        let (u, ue) = of(user, &us, b"");
        let (o, oe) = of(&master, &os, &u);
        // Changing is never allowed, reading aloud always.
        let may = 0xFFFF_F2C0u32 | if print { 1 << 2 | 1 << 11 } else { 0 } | if copy { 1 << 4 } else { 0 };
        let mut perms = [0xFF; 16];
        perms[..4].copy_from_slice(&may.to_le_bytes());
        perms[8..12].copy_from_slice(b"Tadb");
        perms[12..].copy_from_slice(&more(b"rest")[..4]);
        let perms = c.cbc(&key, zero, &perms);
        let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02X}")).collect::<String>();
        let dict = format!("<</Filter/Standard/V 5/R 6/Length 256/P {}/U<{}>/UE<{}>/O<{}>/OE<{}>/Perms<{}>/CF<</StdCF<</CFM/AESV3/AuthEvent/DocOpen/Length 32>>>>/StmF/StdCF/StrF/StdCF>>", may as i32, hex(&u), hex(&ue), hex(&o), hex(&oe), hex(&perms));
        Lock { c, key, count: 0, dict }
    }
    pub fn dict(&self) -> &str { &self.dict }
    pub fn shut(&mut self, b: &[u8]) -> Vec<u8> {
        self.count += 1;
        let iv: [u8; 16] = self.c.sha256(&[&self.key[..], &self.count.to_be_bytes()].concat())[..16].try_into().unwrap_or_default();
        let fill = 16 - b.len() % 16;
        let mut o = iv.to_vec();
        o.extend(self.c.cbc(&self.key, iv, &[b, &vec![fill as u8; fill]].concat()));
        o
    }
    /// An object with its strings shut.
    pub fn strings(&mut self, s: &str) -> String {
        let b = s.as_bytes();
        let (mut o, mut i, mut from) = (String::with_capacity(s.len() * 2), 0, 0);
        while i < b.len() {
            let mut own = vec![];
            let start = i;
            match b[i] {
                b'<' if b.get(i + 1) == Some(&b'<') => { i += 2; continue }
                b'<' => {
                    let end = s[i..].find('>').map_or(b.len(), |e| i + e);
                    let h: Vec<u8> = b[i + 1..end].iter().filter_map(|c| (*c as char).to_digit(16).map(|d| d as u8)).collect();
                    own.extend(h.chunks(2).map(|c| c[0] << 4 | c.get(1).unwrap_or(&0)));
                    i = end + 1;
                }
                b'(' => {
                    let mut deep = 0;
                    loop {
                        match b.get(i) {
                            Some(b'\\') => { i += 1; own.extend(b.get(i)); }
                            Some(b'(') => { if deep > 0 { own.push(b'(') } deep += 1; }
                            Some(b')') => { deep -= 1; if deep == 0 { i += 1; break } own.push(b')') }
                            Some(c) => own.push(*c),
                            None => break,
                        }
                        i += 1;
                    }
                }
                _ => { i += 1; continue }
            }
            o.push_str(&s[from..start]);
            o.push('<');
            for x in self.shut(&own) { o.push_str(&format!("{x:02X}")) }
            o.push('>');
            from = i;
        }
        o.push_str(&s[from..]);
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
    /// The examples of the standards themselves.
    // spec: pdf.crypt
    #[test]
    fn as_the_standards_say() {
        let c = Crypt::default();
        assert_eq!(hex(&c.sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(hex(&c.sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&c.sha512(b"abc", true)), "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7");
        assert_eq!(hex(&c.sha512(b"abc", false)), "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f");
        let plain: Vec<u8> = (0..16).map(|i| i * 0x11).collect();
        let key = |n: u8| (0..n).collect::<Vec<u8>>();
        assert_eq!(hex(&c.cbc(&key(16), [0; 16], &plain)), "69c4e0d86a7b0430d8cdb78070b4c55a");
        assert_eq!(hex(&c.cbc(&key(32), [0; 16], &plain)), "8ea2b7ca516745bfeafc49904b496089");
    }
    // spec: pdf.crypt
    #[test]
    fn strings_in_objects() {
        let mut l = Lock::new("x", true, true, b"seed");
        let s = l.strings("<</A(one \\(two\\))/B<FEFF0041>/C 5 0 R/D[<</E/F>>]>>");
        assert!(s.starts_with("<</A<") && s.ends_with(">/C 5 0 R/D[<</E/F>>]>>") && !s.contains("one"), "{s}");
    }
}

/// Files that open without a password although they are shut, as many makers
/// write them so that nobody changes them.
pub struct Opener { c: Crypt, key: Vec<u8>, back: [u8; 256], how: How }
#[derive(Clone, Copy, PartialEq)]
pub enum How { Plain, Rc4, Aes, Aes256 }
impl Opener {
    /// `v` and `r` say which kind it is. None if a password is needed.
    pub fn new(how: How, r: u32, bytes: usize, o: &[u8], u: &[u8], ue: &[u8], p: i32, id: &[u8], meta: bool) -> Option<Opener> {
        let c = Crypt::default();
        let mut back = [0; 256];
        for (i, s) in c.sbox.iter().enumerate() { back[*s as usize] = i as u8; }
        let mut a = Opener { c, key: vec![], back, how };
        if r >= 5 {
            let (u, ue) = (u.get(..48)?, ue.get(..32)?);
            let of = |salt: &[u8]| if r == 5 { a.c.sha256(salt) } else { a.c.hash(b"", salt, b"") };
            if of(&u[32..40]) != u[..32] { return None; }
            a.key = a.uncbc(&of(&u[40..48]), [0; 16], ue);
            return Some(a);
        }
        const PAD: [u8; 32] = [0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08, 0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A];
        let n = if r == 2 { 5 } else { bytes.clamp(5, 16) };
        let mut k = md5(&[&PAD[..], o.get(..32)?, &p.to_le_bytes(), id, if r >= 4 && !meta { &[0xFF; 4][..] } else { &[] }].concat());
        if r >= 3 { for _ in 0..50 { k = md5(&k[..n]); } }
        a.key = k[..n].to_vec();
        let right = if r == 2 { rc4(&a.key, &PAD) == u } else {
            let mut x = rc4(&a.key, &md5(&[&PAD[..], id].concat()));
            for i in 1..20u8 { x = rc4(&a.key.iter().map(|b| b ^ i).collect::<Vec<_>>(), &x); }
            u.get(..16)? == x
        };
        right.then_some(a)
    }
    pub fn open(&self, b: &[u8], object: u32, generation: u32) -> Vec<u8> {
        let own = |salt: &[u8]| { let k = md5(&[&self.key[..], &object.to_le_bytes()[..3], &generation.to_le_bytes()[..2], salt].concat()); k[..(self.key.len() + 5).min(16)].to_vec() };
        let aes = |k: &[u8]| {
            let Some((iv, b)) = b.split_first_chunk::<16>() else { return vec![] };
            let mut o = self.uncbc(k, *iv, b);
            let n = o.last().map_or(0, |n| *n as usize);
            if (1..=16).contains(&n) && n <= o.len() { o.truncate(o.len() - n); }
            o
        };
        match self.how { How::Plain => b.to_vec(), How::Rc4 => rc4(&own(b""), b), How::Aes => aes(&own(b"sAlT")), How::Aes256 => aes(&self.key) }
    }
    fn uncbc(&self, key: &[u8], iv: [u8; 16], b: &[u8]) -> Vec<u8> {
        let (k, mut last) = (self.c.rounds(key), iv);
        let times = |a: u8, mut n: u8| { let (mut a, mut o) = (a, 0); while n > 0 { if n & 1 == 1 { o ^= a; } a = a << 1 ^ if a & 0x80 != 0 { 0x1B } else { 0 }; n >>= 1; } o };
        let table: Vec<[u8; 256]> = [14, 11, 13, 9].iter().map(|n| std::array::from_fn(|i| times(i as u8, *n))).collect();
        let mut out = Vec::with_capacity(b.len());
        for c in b.chunks_exact(16) {
            let mut s: [u8; 16] = std::array::from_fn(|i| c[i] ^ k[k.len() - 1][i]);
            for r in (0..k.len() - 1).rev() {
                let t: [u8; 16] = std::array::from_fn(|j| self.back[s[(j + 16 - 4 * (j % 4)) % 16] as usize] ^ k[r][j]);
                s = if r == 0 { t } else { std::array::from_fn(|j| { let (col, row) = (j / 4 * 4, j % 4); (0..4).fold(0, |a, i| a ^ table[i][t[col + (row + i) % 4] as usize]) }) };
            }
            out.extend(s.iter().zip(last).map(|(a, b)| a ^ b));
            last.copy_from_slice(c);
        }
        out
    }
}
fn rc4(key: &[u8], b: &[u8]) -> Vec<u8> {
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j = 0u8;
    for i in 0..256 { j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]); s.swap(i, j as usize); }
    let (mut i, mut j) = (0u8, 0u8);
    b.iter().map(|b| { i = i.wrapping_add(1); j = j.wrapping_add(s[i as usize]); s.swap(i as usize, j as usize); b ^ s[s[i as usize].wrapping_add(s[j as usize]) as usize] }).collect()
}
fn md5(b: &[u8]) -> Vec<u8> {
    const TURN: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let mut m = b.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 { m.push(0) }
    m.extend((b.len() as u64 * 8).to_le_bytes());
    let mut h = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476];
    for c in m.chunks_exact(64) {
        let w: [u32; 16] = std::array::from_fn(|i| u32::from_le_bytes([c[4 * i], c[4 * i + 1], c[4 * i + 2], c[4 * i + 3]]));
        let [mut a, mut b, mut c, mut d] = h;
        for i in 0..64 {
            let (f, g) = match i / 16 { 0 => (b & c | !b & d, i), 1 => (d & b | !d & c, (5 * i + 1) % 16), 2 => (b ^ c ^ d, (3 * i + 5) % 16), _ => (c ^ (b | !d), 7 * i % 16) };
            let k = ((i as f64 + 1.0).sin().abs() * 4294967296.0) as u32;
            let t = a.wrapping_add(f).wrapping_add(k).wrapping_add(w[g]);
            (a, d, c, b) = (d, c, b, b.wrapping_add(t.rotate_left(TURN[i / 16][i % 4])));
        }
        h = [h[0].wrapping_add(a), h[1].wrapping_add(b), h[2].wrapping_add(c), h[3].wrapping_add(d)];
    }
    h.iter().flat_map(|v| v.to_le_bytes()).collect()
}
