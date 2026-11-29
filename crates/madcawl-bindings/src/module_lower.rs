//! A parsed module's text made into what the engine compiles
//! (`module_parse.rs` reads it).

use crate::module_parse::{Anonymous, Parsed};

/// `src` with `edits` (in order) made, keeping the line breaks of what
/// they replace.
pub(crate) fn apply(src: &str, edits: &[(usize, usize, &str)]) -> String {
    let mut out = String::with_capacity(src.len() + 64);
    let mut at = 0;
    for &(a, b, with) in edits {
        out.push_str(&src[at..a]);
        out.push_str(with);
        out.extend(src[a..b].chars().filter(|&c| c == '\n'));
        at = b;
    }
    out.push_str(&src[at..]);
    out
}

/// A string literal's value; a lone surrogate becomes U+FFFD.
pub(crate) fn unquote(lit: &str) -> String {
    let inner = &lit[1..lit.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    let mut high: Option<u32> = None;
    while let Some(c) = chars.next() {
        let unit = match c {
            '\\' => escape(&mut chars),
            c => Some(u32::from(c)),
        };
        let Some(u) = unit else { continue };
        match (high.take(), u) {
            (Some(h), 0xdc00..=0xdfff) => out.extend(char::from_u32(0x10000 + ((h - 0xd800) << 10) + (u - 0xdc00))),
            (h, _) => {
                if h.is_some() {
                    out.push('\u{fffd}');
                }
                match u {
                    0xd800..=0xdbff => high = Some(u),
                    _ => out.push(char::from_u32(u).unwrap_or('\u{fffd}')),
                }
            }
        }
    }
    if high.is_some() {
        out.push('\u{fffd}');
    }
    out
}

type Chars<'a> = std::iter::Peekable<std::str::Chars<'a>>;

/// The code unit or point of an escape, after its `\`; `None` for a
/// line continuation.
fn escape(chars: &mut Chars<'_>) -> Option<u32> {
    let c = match chars.next()? {
        'u' => return code_unit(chars),
        'x' => return hex(chars, 2),
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        'b' => '\u{8}',
        'f' => '\u{c}',
        'v' => '\u{b}',
        '0' => '\0',
        '\r' => {
            chars.next_if_eq(&'\n');
            return None;
        }
        '\n' | '\u{2028}' | '\u{2029}' => return None,
        c => c,
    };
    Some(u32::from(c))
}

/// The code point of a `\u` escape after the `u`: four hex digits, or
/// hex digits in braces.
fn code_unit(chars: &mut Chars<'_>) -> Option<u32> {
    if chars.next_if_eq(&'{').is_none() {
        return hex(chars, 4);
    }
    let mut v = 0u32;
    while let Some(c) = chars.next().filter(|&c| c != '}') {
        v = v.saturating_mul(16).saturating_add(c.to_digit(16)?);
    }
    Some(v)
}

fn hex(chars: &mut Chars<'_>, n: usize) -> Option<u32> {
    let mut v = 0;
    for _ in 0..n {
        v = v * 16 + chars.next()?.to_digit(16)?;
    }
    Some(v)
}

/// What the engine compiles for module `p`.
pub(crate) struct Lowered {
    /// The body of a generator function that, called with the loader's
    /// record, hands over the getters of the module's exports and the
    /// setters of its imports, then yields; its next step runs the
    /// module's body. It is compiled on its own first, so that it can only
    /// be one function body, whatever it holds.
    pub body: String,
    /// The classic script that makes that generator function from the
    /// same text; with `live`, a function of the object of getters that
    /// the module reads its imports through instead of local copies the
    /// loader sets.
    pub script: String,
}

/// Module `p` lowered. A default export with no name of its own is named
/// "default" before the body runs when it is a function declaration, and
/// after it otherwise. The script keeps the body's first line on its own
/// first line, so the engine reports the module's lines.
pub(crate) fn lower(p: &Parsed, live: bool) -> Lowered {
    let getters: Vec<String> = p.locals.iter().map(|(n, _)| format!("()=>{n}")).collect();
    let getters = getters.join(",");
    let (early, late) = match p.anonymous_default {
        Some(Anonymous::Hoisted) => ("__madcawl_m.n(__madcawl_d);", ""),
        Some(Anonymous::Late) => ("", ";__madcawl_m.n(__madcawl_d)"),
        None => ("", ""),
    };
    let (decl, setters) = if live {
        (String::new(), "null".to_owned())
    } else {
        let names: Vec<&str> = p.imports.iter().map(|i| i.local.as_str()).collect();
        let decl = if names.is_empty() { String::new() } else { format!("let {};", names.join(",")) };
        let setters: Vec<String> = names.iter().map(|n| format!("__madcawl_v=>{{{n}=__madcawl_v}}")).collect();
        (decl, format!("[{}]", setters.join(",")))
    };
    let body = format!("\"use strict\";{decl}__madcawl_m.l([{getters}],{setters});{early}yield;{}\n{late}", p.body);
    let (head, tail) = if live {
        ("(function(__madcawl_w){with(__madcawl_w)return function*(__madcawl_m){", "}})")
    } else {
        ("(function*(__madcawl_m){", "})")
    };
    let mut script = String::with_capacity(head.len() + body.len() + tail.len());
    script.push_str(head);
    script.push_str(&body);
    script.push_str(tail);
    Lowered { body, script }
}
