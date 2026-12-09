//! The images a page's `img` elements name, loaded without the network: a `data:` URL from the URL itself,
//! anything else from what the caller resolves it to (a file the caller named for that URL, or a file
//! beside a page read from a file). Each distinct source is read and decoded once, and the decoded pixels of
//! one page are at most [`MAX_DECODED`] bytes: an image that would pass it, or that `Limits` refuses, is
//! drawn as one that did not load. `srcset` and `<picture>` are not read; only `src` is.

use std::collections::HashMap;
use std::sync::Arc;

use madcawl_dom::{Dom, NodeId};
use madcawl_html::Namespace;
use madcawl_image::{Image, Limits};
use madcawl_paint::PageImages;
use madcawl_str::atom;

/// The most bytes of decoded pixels one page holds.
pub const MAX_DECODED: u64 = 256 << 20;

/// A page's images and the bytes their pixels take.
#[derive(Default)]
pub struct Loaded {
    pub images: PageImages,
    pub decoded: u64,
}

/// The `src` of every HTML `img` element of `dom`, trimmed of ASCII whitespace, when it is not empty.
fn sources(dom: &Dom) -> Vec<(NodeId, String)> {
    let mut out = Vec::new();
    for n in dom.descendants(dom.document()) {
        if dom.namespace(n) != Some(Namespace::Html) || dom.local_name(n) != Some(atom!("img")) {
            continue;
        }
        let Some(v) = dom.attribute(n, atom!("src")) else {
            continue;
        };
        let mut b = Vec::new();
        v.write_wtf8(&mut b);
        let s = String::from_utf8_lossy(&b);
        let s = s.trim_matches(|c: char| c.is_ascii_whitespace());
        if !s.is_empty() {
            out.push((n, s.to_owned()));
        }
    }
    out
}

/// Loads the images of `dom`, `resolve` giving the bytes of a URL that is not a `data:` URL.
pub fn load(dom: &Dom, resolve: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> Loaded {
    let mut out = Loaded::default();
    let mut seen: HashMap<String, Option<Arc<Image>>> = HashMap::new();
    for (n, url) in sources(dom) {
        let img = match seen.get(&url) {
            Some(i) => i.clone(),
            None => {
                let bytes = match data_url(&url) {
                    Some(b) => Some(b),
                    None if is_data(&url) => None,
                    None => resolve(&url),
                };
                let i = bytes
                    .and_then(|b| decode(&b, &mut out.decoded))
                    .map(Arc::new);
                seen.insert(url, i.clone());
                i
            }
        };
        if let Some(i) = img {
            out.images.insert(n, i);
        }
    }
    out
}

// the pixels of `bytes` when they fit under what the page has left
fn decode(bytes: &[u8], used: &mut u64) -> Option<Image> {
    let (w, h) = madcawl_image::size(bytes).ok()?;
    let need = u64::from(w) * u64::from(h) * 4;
    if *used + need > MAX_DECODED {
        return None;
    }
    let img = madcawl_image::decode(bytes, Limits::default()).ok()?;
    *used += img.data.len() as u64;
    Some(img)
}

/// The bytes of the file a relative URL names below `base`, as a page read from a file finds it.
pub fn beside(base: &std::path::Path, url: &str) -> Option<Vec<u8>> {
    let p = crate::load::sheet_path(base, url, None)?;
    crate::load::read_file(&p, crate::load::MAX_FILE).ok()
}

fn is_data(url: &str) -> bool {
    url.get(..5)
        .is_some_and(|s| s.eq_ignore_ascii_case("data:"))
}

/// The bytes of a `data:` URL, base64 or percent-encoded; `None` for another URL or a malformed one.
pub fn data_url(url: &str) -> Option<Vec<u8>> {
    if !is_data(url) {
        return None;
    }
    let (head, body) = url[5..].split_once(',')?;
    let body = percent_decode(body.as_bytes());
    let head = head.trim_end_matches(|c: char| c.is_ascii_whitespace());
    let base64 = head.len() >= 7 && {
        let tail = &head.as_bytes()[head.len() - 7..];
        let tail = std::str::from_utf8(tail).ok()?;
        tail.eq_ignore_ascii_case(";base64")
    };
    if base64 {
        forgiving_base64(&body)
    } else {
        Some(body)
    }
}

fn hex(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// `%XX` as the byte it names; a `%` not followed by two hex digits stays as it is.
pub fn percent_decode(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let (Some(h), Some(l)) = (
                b.get(i + 1).copied().and_then(hex),
                b.get(i + 2).copied().and_then(hex),
            )
        {
            out.push(h << 4 | l);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// Base64 as the HTML standard's forgiving decode reads it: ASCII whitespace ignored, the padding
/// optional.
pub fn forgiving_base64(b: &[u8]) -> Option<Vec<u8>> {
    let mut v: Vec<u8> = b
        .iter()
        .copied()
        .filter(|c| !matches!(c, b' ' | b'\t' | b'\n' | b'\x0c' | b'\r'))
        .collect();
    if v.len().is_multiple_of(4) {
        for _ in 0..2 {
            if v.last() == Some(&b'=') {
                v.pop();
            }
        }
    }
    if v.len() % 4 == 1 {
        return None;
    }
    let digit = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let mut out = Vec::with_capacity(v.len() / 4 * 3 + 2);
    for chunk in v.chunks(4) {
        let mut acc = 0u32;
        for &c in chunk {
            acc = acc << 6 | digit(c)?;
        }
        let bits = chunk.len() * 6;
        acc <<= 24 - bits;
        let bytes = acc.to_be_bytes();
        out.extend_from_slice(&bytes[1..1 + bits / 8]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_urls() {
        assert_eq!(data_url("data:,a%20b").unwrap(), b"a b");
        assert_eq!(data_url("DATA:text/plain;base64,aGk=").unwrap(), b"hi");
        assert_eq!(data_url("data:;base64,aG k").unwrap(), b"hi");
        assert_eq!(data_url("data:image/png;BASE64 ,aGk%3D").unwrap(), b"hi");
        assert_eq!(data_url("data:;base64,a"), None);
        assert_eq!(data_url("data:;base64,a*bc"), None);
        assert_eq!(data_url("data:nocomma"), None);
        assert_eq!(data_url("cid:x"), None);
        assert_eq!(percent_decode(b"%4g%41%"), b"%4gA%");
        assert_eq!(forgiving_base64(b"").unwrap(), b"");
        assert_eq!(forgiving_base64(b"Zm9vYg==").unwrap(), b"foob");
        assert_eq!(forgiving_base64(b"Zm9vYmE").unwrap(), b"fooba");
        assert_eq!(forgiving_base64(b"Zm9vYmFy").unwrap(), b"foobar");
        assert_eq!(forgiving_base64(b"Zm9v=YmFy"), None);
    }
}
