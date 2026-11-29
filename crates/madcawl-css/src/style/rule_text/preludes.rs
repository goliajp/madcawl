//! The preludes and blocks CSSOM writes in its own form: an `@import`'s
//! URL, a `@supports` condition and a `@keyframes` block.

use crate::selector::{write_ident, write_string};

/// `@import url("…") conditions;` of prelude `p`.
pub(super) fn import(p: &str, out: &mut String) {
    let (url, rest) = import_url(p);
    out.push_str("@import url(");
    write_string(&url, out);
    out.push(')');
    if !rest.is_empty() {
        out.push(' ');
        out.push_str(rest);
    }
    out.push(';');
}

/// The URL of an `@import` prelude, `url(…)` or a string, and what
/// follows it, trimmed.
fn import_url(p: &str) -> (String, &str) {
    let p = p.trim();
    if p.len() >= 4 && p[..4].eq_ignore_ascii_case("url(") {
        let inner = &p[4..];
        let end = inner.find(')').unwrap_or(inner.len());
        let url = inner[..end].trim();
        let (url, _) = quoted(url).unwrap_or((url.to_owned(), ""));
        return (url, inner.get(end + 1..).unwrap_or("").trim());
    }
    quoted(p).map_or((String::new(), p), |(u, rest)| (u, rest.trim()))
}

/// The string `s` starts with, unescaped, and what follows it.
fn quoted(s: &str) -> Option<(String, &str)> {
    let q = s.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let mut out = String::new();
    let mut chars = s.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => out.extend(chars.next().map(|(_, c)| c)),
            c if c == q => return Some((out, &s[i + 1..])),
            c => out.push(c),
        }
    }
    Some((out, ""))
}

/// A `@supports` condition with its whitespace collapsed, none inside
/// parentheses' edges, and one after a declaration's colon; a
/// `selector()` argument as written.
pub(super) fn condition_text(c: &str) -> String {
    let mut out = String::new();
    let (mut space, mut depth, mut i) = (false, 0u32, 0);
    let b = c.as_bytes();
    while i < c.len() {
        let ch = c[i..].chars().next().expect("a char at a boundary");
        if ch.is_whitespace() {
            space = true;
            i += ch.len_utf8();
            continue;
        }
        if space && !out.is_empty() && !out.ends_with('(') && ch != ')' {
            out.push(' ');
        }
        space = false;
        if c[i..].len() >= 9 && c[i..i + 9].eq_ignore_ascii_case("selector(") {
            let end = close_of(b, i + 9, (b'(', b')'));
            out.push_str(&c[i..end]);
            i = end;
            continue;
        }
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ':' if depth > 0 => space = true,
            _ => {}
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// The index past the `close` that closes an `open` opened before `at`.
fn close_of(b: &[u8], mut at: usize, (open, close): (u8, u8)) -> usize {
    let mut depth = 1;
    while at < b.len() {
        match b[at] {
            c if c == open => depth += 1,
            c if c == close => {
                depth -= 1;
                if depth == 0 {
                    return at + 1;
                }
            }
            _ => {}
        }
        at += 1;
    }
    b.len()
}

/// `@keyframes name {` then each keyframe on its own line by its
/// offsets, `from` as `0%` and `to` as `100%`, then `}`.
pub(super) fn keyframes(name: &str, block: &str, out: &mut String) {
    out.push_str("@keyframes ");
    if name.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')) {
        write_ident(name, out);
    } else {
        out.push_str(name);
    }
    out.push_str(" {\n");
    let block = block.strip_prefix('{').and_then(|b| b.strip_suffix('}')).unwrap_or(block);
    let b = block.as_bytes();
    let mut at = 0;
    while let Some(open) = block[at..].find('{').map(|o| at + o) {
        let close = close_of(b, open + 1, (b'{', b'}'));
        let offsets: Vec<String> = block[at..open]
            .split(',')
            .map(|o| match o.trim().to_ascii_lowercase().as_str() {
                "from" => "0%".to_owned(),
                "to" => "100%".to_owned(),
                o => o.to_owned(),
            })
            .collect();
        out.push_str("  ");
        out.push_str(&offsets.join(", "));
        super::declarations(block.get(open + 1..close.saturating_sub(1)).unwrap_or(""), out);
        out.push('\n');
        at = close;
    }
    out.push('}');
}

