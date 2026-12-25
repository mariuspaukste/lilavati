//! Reads ZIP files, which is what .docx and .xlsx are.
use crate::image::inflate;

/// No file in it may grow larger than this.
const MOST: usize = 200 << 20;

pub struct Zip<'a> {
    b: &'a [u8],
    /// Name, how it is packed, packed size, size, place.
    files: Vec<(String, u16, usize, usize, usize)>,
}
impl<'a> Zip<'a> {
    pub fn open(b: &'a [u8]) -> Result<Zip<'a>, String> {
        let two = |i: usize| b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize);
        let four = |i: usize| b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize);
        // The list of files stands at the end, before a comment.
        let end = (b.len().saturating_sub(66_000)..b.len().saturating_sub(21)).rev().find(|i| b[*i..].starts_with(b"PK\x05\x06")).ok_or("this isn't a ZIP file, or its end is missing")?;
        let (n, mut at) = (two(end + 10).unwrap_or(0), four(end + 16).unwrap_or(0));
        let mut files = vec![];
        for _ in 0..n {
            let read = || {
                b.get(at..)?.starts_with(b"PK\x01\x02").then_some(())?;
                let name = String::from_utf8_lossy(b.get(at + 46..at + 46 + two(at + 28)?)?).replace('\\', "/");
                Some(((name, two(at + 10)? as u16, four(at + 20)?, four(at + 24)?, four(at + 42)?), at + 46 + two(at + 28)? + two(at + 30)? + two(at + 32)?))
            };
            let (f, next) = read().ok_or("the ZIP file is damaged")?;
            files.push(f);
            at = next;
        }
        Ok(Zip { b, files })
    }
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|f| &*f.0)
    }
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let (_, how, packed, size, at) = self.files.iter().find(|f| f.0 == name).or_else(|| self.files.iter().find(|f| f.0.eq_ignore_ascii_case(name)))?;
        let two = |i: usize| Some(u16::from_le_bytes([*self.b.get(i)?, *self.b.get(i + 1)?]) as usize);
        let from = at + 30 + two(at + 26)? + two(at + 28)?;
        let body = self.b.get(from..from.checked_add(*packed)?)?;
        match how { 0 => Some(body.to_vec()), 8 if *size <= MOST => inflate(body, *size), _ => None }
    }
    pub fn text(&self, name: &str) -> Option<String> {
        Some(String::from_utf8_lossy(&self.read(name)?).into_owned())
    }
}
