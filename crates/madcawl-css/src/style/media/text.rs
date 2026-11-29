//! A media query list as the CSSOM serializes it, the text a
//! `MediaQueryList` gives as its `media`.

use crate::Span;
use crate::tokenizer::{Kind, Token};

use super::super::{Device, tokens};
use super::{queries, query};

/// `src` serialized: its queries joined by `, `, each with its names,
/// numbers and units in lowercase and its tokens spaced as browsers
/// space them (`(min-width: 600px)`), and `not all` for one that does
/// not parse; empty for an empty list.
pub fn serialize_media(src: &str) -> String {
    let toks = tokens(src, Span::new(0, src.len()));
    let mut out = String::new();
    if toks.is_empty() {
        return out;
    }
    let d = Device::default();
    for (n, q) in queries(&toks).enumerate() {
        if n > 0 {
            out.push_str(", ");
        }
        if !query(src, q, &d).0 {
            out.push_str("not all");
            continue;
        }
        let mut prev: Option<Kind> = None;
        for t in q {
            let glued = matches!(
                (prev, t.kind),
                (None | Some(Kind::OpenParen | Kind::Function), _)
                    | (_, Kind::CloseParen | Kind::Colon)
                    | (Some(Kind::Delim(b'<' | b'>')), Kind::Delim(b'='))
            );
            if !glued {
                out.push(' ');
            }
            write(src, t, &mut out);
            prev = Some(t.kind);
        }
    }
    out
}

fn write(src: &str, t: &Token, out: &mut String) {
    let at = out.len();
    match t.kind {
        Kind::Ident | Kind::Function => t.write_value(src, out),
        _ => out.push_str(&src[t.span.start as usize..t.span.end as usize]),
    }
    if matches!(t.kind, Kind::Ident | Kind::Function | Kind::Number | Kind::Percentage | Kind::Dimension) {
        out[at..].make_ascii_lowercase();
    }
    if t.kind == Kind::Function {
        out.push('(');
    }
}

#[cfg(test)]
mod tests {
    use super::serialize_media;

    #[test]
    fn a_list_is_serialized_as_browsers_give_it() {
        for (src, want) in [
            ("", ""),
            ("  ", ""),
            ("(MAX-WIDTH:600PX)", "(max-width: 600px)"),
            ("SCREEN  and (min-width:1E3px) ,print", "screen and (min-width: 1e3px), print"),
            ("only screen and (orientation:landscape)", "only screen and (orientation: landscape)"),
            ("not all and (monochrome)", "not all and (monochrome)"),
            ("(400px<=width<=700px)", "(400px <= width <= 700px)"),
            ("(aspect-ratio: 16/9)", "(aspect-ratio: 16 / 9)"),
            ("(prefers-color-scheme: dark)", "(prefers-color-scheme: dark)"),
            ("(width: calc(100px + 2em))", "(width: calc(100px + 2em))"),
            ("foo bar baz", "not all"),
            ("(min-width: 1px),", "(min-width: 1px), not all"),
            ("(unknown-feature)", "(unknown-feature)"),
        ] {
            assert_eq!(serialize_media(src), want, "{src:?}");
        }
    }
}
