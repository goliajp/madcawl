//! The images a page's `img` elements name, loaded without the network: a `data:` URL from the URL itself,
//! anything else from the file the caller resolves it to (a file the caller named for that URL, or a file
//! below the directory of a page read from a file). Each distinct source is read and decoded once, and the
//! decoded pixels of one page are at most [`MAX_DECODED`] bytes: an image that would pass it, or that
//! `Limits` refuses, is drawn as one that did not load, and once one image has been refused for the
//! budget no later source is resolved or read. A file's size is read from its first bytes before the rest
//! is read. `srcset` and `<picture>` are not read; only `src` is.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read as _;
use std::path::Path;
use std::sync::Arc;

use madcawl_dom::{Dom, NodeId};
use madcawl_html::Namespace;
use madcawl_image::{Image, Limits};
use madcawl_paint::PageImages;
use madcawl_str::atom;

use crate::load::{MAX_FILE, open_regular, sheet_path};

/// The most bytes of decoded pixels one page holds.
pub const MAX_DECODED: u64 = 256 << 20;
// what is read of a file before its size is known; every format's size is in its first bytes but a JPEG's,
// which can come after metadata of any length, and is then read from the whole file
const HEAD: u64 = 64 << 10;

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

/// Loads the images of `dom`, `resolve` opening the file of a URL that is not a `data:` URL.
pub fn load(dom: &Dom, resolve: &mut dyn FnMut(&str) -> Option<File>) -> Loaded {
    load_within(dom, resolve, MAX_DECODED)
}

/// The same with at most `budget` bytes of decoded pixels.
pub fn load_within(
    dom: &Dom,
    resolve: &mut dyn FnMut(&str) -> Option<File>,
    budget: u64,
) -> Loaded {
    let mut out = Loaded::default();
    let mut seen: HashMap<String, Option<Arc<Image>>> = HashMap::new();
    let mut spent = false;
    for (n, url) in sources(dom) {
        let img = match seen.get(&url) {
            Some(i) => i.clone(),
            None => {
                let left = budget - out.decoded;
                let got = if spent {
                    Got::Failed
                } else if let Some(b) = data_url(&url) {
                    decode(&b, left)
                } else if is_data(&url) {
                    Got::Failed
                } else {
                    resolve(&url).map_or(Got::Failed, |f| from_file(&f, left))
                };
                let i = match got {
                    Got::Image(i) => {
                        out.decoded += i.data.len() as u64;
                        Some(Arc::new(i))
                    }
                    Got::Failed => None,
                    Got::OverBudget => {
                        spent = true;
                        None
                    }
                };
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

enum Got {
    Image(Image),
    Failed,
    OverBudget,
}

// why an image of `w` by `h` pixels is not decoded with `left` bytes to spare, if it is not
fn refused(w: u32, h: u32, left: u64) -> Option<Got> {
    let l = Limits::default();
    let pixels = u64::from(w) * u64::from(h);
    if w.max(h) > l.max_side || pixels > l.max_pixels {
        Some(Got::Failed)
    } else {
        (pixels * 4 > left).then_some(Got::OverBudget)
    }
}

// the pixels of `bytes` when they fit in `left` bytes
fn decode(bytes: &[u8], left: u64) -> Got {
    let Ok((w, h)) = madcawl_image::size(bytes) else {
        return Got::Failed;
    };
    if let Some(no) = refused(w, h, left) {
        return no;
    }
    madcawl_image::decode(bytes, Limits::default()).map_or(Got::Failed, Got::Image)
}

// the same for the file `f`, its first bytes read and its size checked before the rest is read
fn from_file(f: &File, left: u64) -> Got {
    let mut b = Vec::new();
    if f.take(HEAD).read_to_end(&mut b).is_err() {
        return Got::Failed;
    }
    if let Ok((w, h)) = madcawl_image::size(&b)
        && let Some(no) = refused(w, h, left)
    {
        return no;
    }
    let rest = MAX_FILE + 1 - b.len() as u64;
    if f.take(rest).read_to_end(&mut b).is_err() || b.len() as u64 > MAX_FILE {
        return Got::Failed;
    }
    decode(&b, left)
}

/// The file a relative URL names below the directory `base`, opened when it is a regular file there once
/// links and `..` are resolved.
pub fn beside(base: &Path, url: &str) -> Option<File> {
    // the parent of a bare file name is empty
    let base = if base.as_os_str().is_empty() {
        Path::new(".")
    } else {
        base
    };
    let root = base.canonicalize().ok()?;
    let p = sheet_path(&root, url, Some(std::slice::from_ref(&root)))?;
    open_regular(&p).ok()
}

// the URL with the ASCII tabs and newlines a URL parser drops taken out
fn url_bytes(url: &str) -> impl Iterator<Item = u8> + '_ {
    url.bytes().filter(|c| !matches!(c, b'\t' | b'\n' | b'\r'))
}

fn is_data(url: &str) -> bool {
    let head: Vec<u8> = url_bytes(url).take(5).collect();
    head.eq_ignore_ascii_case(b"data:")
}

/// The bytes of a `data:` URL, base64 or percent-encoded, as the fetch standard's data URL processor
/// reads it; `None` for another URL or a malformed one.
pub fn data_url(url: &str) -> Option<Vec<u8>> {
    if !is_data(url) {
        return None;
    }
    let all: Vec<u8> = url_bytes(url).collect();
    let rest = all[5..].split(|&c| c == b'#').next()?;
    let comma = rest.iter().position(|&c| c == b',')?;
    let head = rest[..comma].trim_ascii();
    let body = percent_decode(&rest[comma + 1..]);
    // `;`, any spaces, then `base64` in any case
    let base64 = head.len() >= 6 && head[head.len() - 6..].eq_ignore_ascii_case(b"base64") && {
        let before = &head[..head.len() - 6];
        let spaces = before.iter().rev().take_while(|&&c| c == b' ').count();
        before[..before.len() - spaces].ends_with(b";")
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
        assert_eq!(data_url("data:,a#b,c").unwrap(), b"a");
        assert_eq!(data_url("data:text/plain;  BaSe64,aGk=").unwrap(), b"hi");
        assert_eq!(data_url("da\nta:;base\t64,a\r\nGk=").unwrap(), b"hi");
        assert_eq!(data_url("data:x;y base64,aGk=").unwrap(), b"aGk=");
        assert_eq!(data_url("data:base64,aGk=").unwrap(), b"aGk=");
        assert_eq!(data_url("data:\u{20ac}\u{20ac}\u{20ac},a").unwrap(), b"a");
        assert_eq!(data_url("data:\u{20ac};base64,aGk=").unwrap(), b"hi");
        assert!(is_data("d\tata:,") && !is_data("data"));
        assert_eq!(percent_decode(b"%4g%41%"), b"%4gA%");
        assert_eq!(forgiving_base64(b"").unwrap(), b"");
        assert_eq!(forgiving_base64(b"Zm9vYg==").unwrap(), b"foob");
        assert_eq!(forgiving_base64(b"Zm9vYmE").unwrap(), b"fooba");
        assert_eq!(forgiving_base64(b"Zm9vYmFy").unwrap(), b"foobar");
        assert_eq!(forgiving_base64(b"Zm9v=YmFy"), None);
    }

    // a 2x1 GIF, red then blue: eight bytes of pixels
    const GIF: &[u8] = &[
        b'G', b'I', b'F', b'8', b'9', b'a', 2, 0, 1, 0, 0x80, 0, 0, 255, 0, 0, 0, 0, 255, 0x2c, 0,
        0, 0, 0, 2, 0, 1, 0, 0, 2, 2, 0x44, 0x0a, 0, 0x3b,
    ];

    #[test]
    fn past_the_budget_no_later_source_is_read() {
        let dir =
            std::env::temp_dir().join(format!("madcawl-images-budget-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["a", "b", "c"] {
            std::fs::write(dir.join(f), GIF).unwrap();
        }
        let (dom, _) = crate::load::parse(
            b"<img src=a><img src=b><img src=c><img src=a><img src='data:,x'>",
            None,
        );
        let mut asked = Vec::new();
        let mut resolve = |u: &str| {
            asked.push(u.to_owned());
            beside(&dir, u)
        };
        // a fits, b does not, and c is not resolved
        let l = load_within(&dom, &mut resolve, 12);
        assert_eq!(asked, ["a", "b"]);
        assert_eq!(l.decoded, 8);
        assert_eq!(l.images.sizes().len(), 2, "both elements of a");
        let l = load_within(&dom, &mut |u: &str| beside(&dir, u), 24);
        assert_eq!((l.decoded, l.images.sizes().len()), (24, 4));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
