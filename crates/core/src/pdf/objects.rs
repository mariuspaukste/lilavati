//! The pieces that a PDF file is made of: numbered objects, streams, strings.
use crate::deflate::zlib;
use std::fmt::Write;

#[derive(Default)]
pub(super) struct Out {
    pub(super) buf: Vec<u8>,
    pub(super) at: Vec<usize>,
    /// If only those with the password may read it.
    pub(super) lock: Option<crate::crypt::Lock>,
}
impl Out {
    pub(super) fn id(&mut self) -> usize {
        self.at.push(0);
        self.at.len()
    }
    pub(super) fn obj(&mut self, id: usize, body: &str) {
        self.at[id - 1] = self.buf.len();
        let shut = self.lock.as_mut().map(|l| l.strings(body));
        let body = shut.as_deref().unwrap_or(body);
        self.buf.extend(format!("{id} 0 obj\n{body}\nendobj\n").bytes());
    }
    pub(super) fn stream(&mut self, id: usize, dict: &str, body: &[u8]) {
        let small = if dict.contains("/Filter") || body.len() < 60 { vec![] } else { zlib(body) };
        if small.is_empty() || small.len() >= body.len() {
            return self.plain(id, dict, body);
        }
        self.plain(id, &format!("{dict}/Filter/FlateDecode"), &small);
    }
    /// As it is: other programs look for the description without unpacking anything.
    pub(super) fn plain(&mut self, id: usize, dict: &str, body: &[u8]) {
        self.at[id - 1] = self.buf.len();
        let shut = self.lock.as_mut().map(|l| (l.strings(dict), l.shut(body)));
        let (dict, body) = shut.as_ref().map_or((dict, body), |(d, b)| (d, b));
        self.buf.extend(format!("{id} 0 obj\n<<{dict}/Length {}>>\nstream\n", body.len()).bytes());
        self.buf.extend_from_slice(body);
        self.buf.extend_from_slice(b"\nendstream\nendobj\n");
    }
}

pub(super) fn text_string(s: &str) -> String {
    let mut o = String::from("<FEFF");
    for u in s.encode_utf16() {
        let _ = write!(o, "{u:04X}");
    }
    o.push('>');
    o
}
/// Links are ASCII; anything else is percent-encoded and brackets are escaped.
pub(super) fn uri_string(s: &str) -> String {
    let mut o = String::from("(");
    for b in s.bytes() {
        match b {
            b'(' | b')' | b'\\' => {
                o.push('\\');
                o.push(b as char);
            }
            0x21..=0x7E => o.push(b as char),
            _ => {
                let _ = write!(o, "%{b:02X}");
            }
        }
    }
    o.push(')');
    o
}
