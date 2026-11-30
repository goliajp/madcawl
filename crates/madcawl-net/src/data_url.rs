//! The body of a `data:` URL, as Fetch's data: URL processor reads it:
//! the part after the first comma, percent-decoded, then
//! forgiving-base64 decoded when the media type part ends in `;base64`.
//! The media type itself is not read. A URL longer than a response
//! body may be (`MAX_BODY`) fails, as a body that long would.

use crate::fetch::MAX_BODY;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Each byte's place in the alphabet; 0xFF for one not in it.
const SEXTETS: [u8; 256] = {
    let mut t = [0xFF; 256];
    let mut i = 0;
    while i < 64 {
        t[ALPHABET[i] as usize] = i as u8;
        i += 1;
    }
    t
};

/// The body of `url`, a serialized URL; `None` when it is not a `data:`
/// URL, is longer than `MAX_BODY` or the processor fails.
pub fn body(url: &str) -> Option<Vec<u8>> {
    if url.len() > MAX_BODY {
        return None;
    }
    let url = url.split_once('#').map_or(url, |(u, _)| u);
    let rest = url.get(..5).filter(|s| s.eq_ignore_ascii_case("data:")).map(|_| &url[5..])?;
    let (mime, encoded) = rest.split_once(',')?;
    let body = percent_decode(encoded.as_bytes());
    let mime = mime.trim_matches(|c: char| c.is_ascii_whitespace()).as_bytes();
    let Some(head) = mime.len().checked_sub(6).filter(|&n| mime[n..].eq_ignore_ascii_case(b"base64")) else { return Some(body) };
    let mut head = &mime[..head];
    while let Some(h) = head.strip_suffix(b" ") {
        head = h;
    }
    if !head.ends_with(b";") {
        return Some(body);
    }
    forgiving_base64(&body)
}

fn percent_decode(b: &[u8]) -> Vec<u8> {
    let hex = |c: u8| (c as char).to_digit(16);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, _, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The Infra Standard's forgiving-base64 decode.
fn forgiving_base64(b: &[u8]) -> Option<Vec<u8>> {
    let mut data: Vec<u8> = b.iter().copied().filter(|c| !matches!(c, b'\t' | b'\n' | b'\x0c' | b'\r' | b' ')).collect();
    if data.len().is_multiple_of(4) {
        for _ in 0..2 {
            if data.last() == Some(&b'=') {
                data.pop();
            }
        }
    }
    if data.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(data.len() * 3 / 4);
    let (mut buf, mut bits) = (0u32, 0);
    for c in data {
        let v = SEXTETS[usize::from(c)];
        if v == 0xFF {
            return None;
        }
        let v = u32::from(v);
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::body;

    #[test]
    fn reads_the_body_after_the_first_comma_percent_decoded() {
        assert_eq!(body("data:text/css,p%20{}").unwrap(), b"p {}");
        assert_eq!(body("DATA:,a,b#frag").unwrap(), b"a,b");
        assert_eq!(body("data:text/css,%zz%4").unwrap(), b"%zz%4");
        assert_eq!(body("data:text/css"), None);
        assert_eq!(body("https://a.test/,x"), None);
        let long = format!("data:,{}", "a".repeat(super::MAX_BODY));
        assert_eq!(body(&long), None);
    }

    #[test]
    fn base64_bodies_are_forgiving_and_fail_when_malformed() {
        assert_eq!(body("data:text/css;base64,cCB7IH0=").unwrap(), b"p { }");
        assert_eq!(body("data:text/css ; BASE64 ,cCB7%20IH0").unwrap(), b"p { }");
        assert_eq!(body("data:text/css;base64,cCB7I"), None);
        assert_eq!(body("data:text/css;base64,c*B7"), None);
        // not a base64 parameter: the body as it is
        assert_eq!(body("data:text/cssbase64,cCB7").unwrap(), b"cCB7");
    }
}
