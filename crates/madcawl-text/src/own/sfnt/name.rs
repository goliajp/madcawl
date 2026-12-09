//! The `name` table: the family, subfamily and PostScript names a font is matched by.

use super::Bytes;

/// The names a font is found by; empty when the table lacks one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Names {
    /// Name 1, the family as legacy four-style grouping sees it.
    pub family: String,
    /// Name 2.
    pub subfamily: String,
    /// Name 6.
    pub postscript: String,
    /// Name 16, the typographic family, when the font has one.
    pub typographic_family: String,
}

const FAMILY: u16 = 1;
const SUBFAMILY: u16 = 2;
const POSTSCRIPT: u16 = 6;
const TYPOGRAPHIC_FAMILY: u16 = 16;
// characters kept of one name
const MAX_CHARS: usize = 256;

/// The names in a `name` table, each from its best record: Windows US English, then any Windows or Unicode
/// language, then Macintosh Roman.
pub(crate) fn read(t: Bytes) -> Names {
    Names {
        family: find(t, FAMILY),
        subfamily: find(t, SUBFAMILY),
        postscript: find(t, POSTSCRIPT),
        typographic_family: find(t, TYPOGRAPHIC_FAMILY),
    }
}

fn find(t: Bytes, id: u16) -> String {
    let (Some(count), Some(strings)) = (t.u16(2), t.u16(4)) else {
        return String::new();
    };
    let mut best: Option<(u8, u16, Bytes)> = None;
    for k in 0..count as usize {
        let rec = 6 + 12 * k;
        let (Some(platform), Some(encoding), Some(lang), Some(nid), Some(len), Some(off)) = (
            t.u16(rec),
            t.u16(rec + 2),
            t.u16(rec + 4),
            t.u16(rec + 6),
            t.u16(rec + 8),
            t.u16(rec + 10),
        ) else {
            break;
        };
        if nid != id {
            continue;
        }
        let rank = match (platform, encoding, lang) {
            (3, 1 | 10, 0x409) => 4,
            (3, 1 | 10, _) | (0, _, _) => 3,
            (3, 0, _) => 2,
            (1, 0, 0) => 1,
            _ => continue,
        };
        let Some(s) = t.slice(strings as usize + off as usize, len as usize) else {
            continue;
        };
        if best.is_none_or(|(r, _, _)| rank > r) {
            best = Some((rank, platform, s));
        }
    }
    match best {
        Some((_, 1, s)) => s.0.iter().take(MAX_CHARS).map(|&b| mac_roman(b)).collect(),
        Some((_, _, s)) => {
            let units =
                s.0.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&p| u16::from_be_bytes(p));
            char::decode_utf16(units)
                .take(MAX_CHARS)
                .map(|c| c.unwrap_or('\u{FFFD}'))
                .collect()
        }
        None => String::new(),
    }
}

// only ASCII is decoded from Macintosh Roman: font names outside it come in Unicode records as well
fn mac_roman(b: u8) -> char {
    if b < 0x80 { b as char } else { '\u{FFFD}' }
}
