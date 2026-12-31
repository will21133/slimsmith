//! Pictures inside the lines of a chat: finding them, and the tiny picture that takes their place.
use base64::{engine::general_purpose::STANDARD, Engine};
use memchr::memmem;

/// Shorter ones are not worth a file of their own
pub const LEAST: usize = 8000;
const PNG: &[u8] = include_bytes!("../assets/moved.png");
const JPG: &[u8] = include_bytes!("../assets/moved.jpg");
const MARK: &[u8] = b"slimsmith:";
pub type Hash = [u8; 32];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Png, Jpg }
impl Kind { pub fn ext(self) -> &'static str { match self { Kind::Png => "png", Kind::Jpg => "jpg" } } }

pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
pub fn unhex(s: &[u8]) -> Option<Hash> {
    if s.len() != 64 { return None; }
    let mut h = [0; 32];
    for (i, c) in s.chunks(2).enumerate() { h[i] = u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()?; }
    Some(h)
}
fn letter(b: u8) -> bool { b.is_ascii_alphanumeric() || b == b'+' || b == b'/' }

/// A text that is a picture: from `start` to `end` (without the quote that follows)
#[derive(Clone, Copy, Debug)]
pub struct Spot { pub start: usize, pub end: usize, pub kind: Kind }

/// All pictures that fill the rest of a JSON text, right behind its opening quote or behind "base64,"
pub fn spots(d: &[u8]) -> Vec<Spot> {
    let mut out = Vec::new();
    for (sign, kind) in [(&b"iVBORw0KGgo"[..], Kind::Png), (&b"/9j/"[..], Kind::Jpg)] {
        let mut at = 0;
        let find = memmem::Finder::new(sign);
        while let Some(i) = find.find(&d[at..]) {
            let start = at + i;
            if start == 0 || !matches!(d[start - 1], b'"' | b',') { at = start + 1; continue; }
            let mut end = start + d[start..].iter().position(|b| !letter(*b)).unwrap_or(d.len() - start);
            while end < d.len() && d[end] == b'=' { end += 1; }
            if d.get(end) == Some(&b'"') { out.push(Spot { start, end, kind }); }
            at = end;
        }
    }
    out.sort_by_key(|s| s.start);
    out
}
/// The picture itself, if writing it as text again gives exactly the same letters
pub fn decode(text: &[u8]) -> Option<Vec<u8>> {
    let b = STANDARD.decode(text).ok()?;
    (STANDARD.encode(&b).as_bytes() == text).then_some(b)
}
pub fn encode(b: &[u8]) -> String { STANDARD.encode(b) }
pub fn encoded_len(bytes: u64) -> u64 { bytes.div_ceil(3) * 4 }

/// A small real picture that says what it stands for, and carries the name of the original
pub fn stand_in(kind: Kind, hash: &Hash) -> String {
    let mut note = MARK.to_vec();
    note.extend(hex(hash).bytes());
    let mut b = Vec::with_capacity(PNG.len().max(JPG.len()) + 120);
    match kind {
        Kind::Png => {
            // Behind the head (8 bytes of signature and 25 of IHDR) comes a text chunk
            let mut c = b"tEXtComment\0".to_vec();
            c.extend(&note);
            b.extend(&PNG[..33]);
            b.extend(((c.len() - 4) as u32).to_be_bytes());
            b.extend(&c);
            b.extend(crc32fast::hash(&c).to_be_bytes());
            b.extend(&PNG[33..]);
        }
        Kind::Jpg => {
            b.extend(&JPG[..2]);
            b.extend([0xff, 0xfe]);
            b.extend(((note.len() + 2) as u16).to_be_bytes());
            b.extend(&note);
            b.extend(&JPG[2..]);
        }
    }
    encode(&b)
}
/// Which picture a stand-in stands for
pub fn stands_for(text: &[u8], kind: Kind) -> Option<Hash> {
    if text.len() >= LEAST { return None; }
    let b = STANDARD.decode(text).ok()?;
    let i = memmem::find(&b, MARK)? + MARK.len();
    let h = unhex(b.get(i..i + 64)?)?;
    (stand_in(kind, &h).as_bytes() == text).then_some(h)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_stand_in_names_its_picture() {
        for k in [Kind::Png, Kind::Jpg] {
            let s = stand_in(k, &[7; 32]);
            assert!(s.len() < LEAST, "{}", s.len());
            assert_eq!(stands_for(s.as_bytes(), k), Some([7; 32]));
            let line = format!("{{\"a\":\"{s}\"}}");
            assert_eq!(spots(line.as_bytes()).len(), 1);
        }
        assert_eq!(stands_for(encode(PNG).as_bytes(), Kind::Png), None);
    }
    #[test]
    fn only_whole_texts_are_pictures() {
        let p = "iVBORw0KGgo".to_string() + &"A".repeat(9001);
        let n = |s: String| spots(s.as_bytes()).len();
        assert_eq!(n(format!("\"{p}\"")), 1);
        assert_eq!(n(format!("\"data:image/png;base64,{p}=\"")), 1);
        assert_eq!(n(format!("\"see {p}\"")), 0);
        assert_eq!(n(format!("\"{p}... cut\"")), 0);
        assert_eq!(n(p.clone()), 0);
        // Letters that could be written in another way are left alone
        assert!(decode(b"iVBORw0KGgp=").is_none());
    }
}
