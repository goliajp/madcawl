//! The DOM Standard's name validation and its "validate and extract",
//! which `createElementNS` and the attribute members share. Names are
//! WTF-8, where a byte from 0x80 up is of a code point from U+0080 up.

use madcawl_js::Engine;
use madcawl_str::DomString;

use crate::convert::{Thrown, throw_dom};
use crate::host::DomHost;

const XML: &str = "http://www.w3.org/XML/1998/namespace";
const XMLNS: &str = "http://www.w3.org/2000/xmlns/";

/// ASCII whitespace, NUL, `/` or `>`: what ends a tag name.
fn ends_name(c: &u8) -> bool {
    matches!(c, b'\t' | b'\n' | 0x0C | b'\r' | b' ' | 0 | b'/' | b'>')
}

fn valid_prefix(b: &[u8]) -> bool {
    !b.is_empty() && !b.iter().any(ends_name)
}

pub(crate) fn valid_attribute_local_name(b: &[u8]) -> bool {
    valid_prefix(b) && !b.contains(&b'=')
}

/// Any name the HTML parser can make, which starts with an ASCII letter,
/// and those starting with `:`, `_` or beyond ASCII, whose ASCII is
/// restricted.
pub(crate) fn valid_element_local_name(b: &[u8]) -> bool {
    match b {
        [c, ..] if c.is_ascii_alphabetic() => !b.iter().any(ends_name),
        [b':' | b'_' | 0x80.., rest @ ..] => rest.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b':' | b'_' | 0x80..)),
        _ => false,
    }
}

/// A qualified name split and checked against its namespace.
pub(crate) struct Extracted {
    pub ns: Option<DomString>,
    pub prefix: Option<Vec<u8>>,
    pub local: Vec<u8>,
}

/// "Validate and extract": an InvalidCharacterError for a prefix that is
/// not valid or a local name `valid` refuses, a NamespaceError for a name
/// that does not go with its namespace.
pub(crate) fn validate_and_extract<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    namespace: Option<DomString>,
    name: &DomString,
    valid: fn(&[u8]) -> bool,
) -> Result<Extracted, Thrown> {
    let ns = namespace.filter(|n| !n.is_empty());
    let mut b = Vec::new();
    name.write_wtf8(&mut b);
    let (prefix, local) = match b.iter().position(|&c| c == b':') {
        Some(i) => (Some(&b[..i]), &b[i + 1..]),
        None => (None, &b[..]),
    };
    if prefix.is_some_and(|p| !valid_prefix(p)) || !valid(local) {
        return Err(throw_dom(e, h, "InvalidCharacterError", "not a valid qualified name"));
    }
    let is = |s: &str| ns.as_ref().is_some_and(|n| n.eq_str(s));
    let xmlns = prefix == Some(b"xmlns") || prefix.is_none() && local == b"xmlns";
    if prefix.is_some() && ns.is_none() || prefix == Some(b"xml") && !is(XML) || xmlns != is(XMLNS) {
        return Err(throw_dom(e, h, "NamespaceError", "the name and the namespace do not go together"));
    }
    Ok(Extracted { prefix: prefix.map(<[u8]>::to_vec), local: local.to_vec(), ns })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_valid_as_the_standard_has_them() {
        for ok in ["a", "a}<\"=", "A1", ":a", "_", "_0-.:", "\u{300}", "\u{e9}_a"] {
            assert!(valid_element_local_name(ok.as_bytes()), "{ok}");
        }
        for no in ["", "1a", "-a", ".a", "}", "a b", "a/", "a>", "a\0", "_}", ":<", "\u{e9}!"] {
            assert!(!valid_element_local_name(no.as_bytes()), "{no}");
        }
        for ok in ["a", "1", "=", "<", "-"] {
            assert!(valid_prefix(ok.as_bytes()), "{ok}");
        }
        for no in ["", "a b", "a/", "\u{c}"] {
            assert!(!valid_prefix(no.as_bytes()), "{no}");
        }
        assert!(valid_attribute_local_name(b"@x.y") && !valid_attribute_local_name(b"a=") && !valid_attribute_local_name(b""));
    }
}
