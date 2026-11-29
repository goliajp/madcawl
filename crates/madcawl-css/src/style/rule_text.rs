//! A stylesheet's rules as CSSOM reads them: each one's `type` and its
//! `cssText`. Declarations are written as a declaration block's
//! `cssText` writes them; a group rule's child rules follow, one a line;
//! a media query list as `MediaList` serializes it (`not all` for one
//! that does not parse); an `@import` URL as `url("…")`; a `@supports`
//! condition spaced as browsers space it; keyframes by their offsets
//! (`from` as `0%`). `@layer` names, `@page` selectors and an `@import`'s
//! conditions are written as the sheet has them, trimmed. The rules
//! nested in a style rule are left out of its text.

mod preludes;

use crate::Span;
use crate::sheet::{Body, Rule, Stylesheet};

use crate::selector::{write_ident, write_string};

use super::block::Declarations;
use preludes::{condition_text, import, keyframes};
use super::media::serialize_media;

/// CSSOM's `CSSRule.type` of `rule`: 0 for those that have no number.
pub fn rule_type(rule: &Rule) -> u16 {
    match rule {
        Rule::Style(_) => 1,
        Rule::Import { .. } => 3,
        Rule::Media { .. } => 4,
        Rule::FontFace(_) => 5,
        Rule::Page { .. } => 6,
        Rule::Keyframes { .. } => 7,
        Rule::Namespace { .. } => 10,
        Rule::Supports { .. } => 12,
        Rule::Layer { .. } | Rule::NestedDeclarations(_) => 0,
    }
}

/// The selector text of `rule` when it is a style rule.
pub fn selector_text(sheet: &Stylesheet, rule: &Rule) -> Option<String> {
    let Rule::Style(s) = rule else { return None };
    let mut out = String::new();
    s.selectors.to_css(sheet.names(), &mut out);
    Some(out)
}

/// `rule`'s `cssText`, appended to `out`.
pub fn rule_css(sheet: &Stylesheet, rule: &Rule, out: &mut String) {
    let src = sheet.source();
    let at = |s: Span| src.get(s.start as usize..s.end as usize).unwrap_or("").trim();
    match rule {
        Rule::Style(s) => {
            s.selectors.to_css(sheet.names(), out);
            block(src, &s.body, out);
        }
        Rule::Media { query, rules } => group(sheet, &format!("@media {}", serialize_media(at(*query))), rules, out),
        Rule::Supports { condition, rules } => group(sheet, &format!("@supports {}", condition_text(at(*condition))), rules, out),
        Rule::Layer { names, rules: Some(rules) } => group(sheet, &prelude("@layer", at(*names)), rules, out),
        Rule::Layer { names, rules: None } => {
            out.push_str(&prelude("@layer", at(*names)));
            out.push(';');
        }
        Rule::Import { prelude: p } => import(at(*p), out),
        Rule::Namespace { prefix, url } => {
            out.push_str("@namespace ");
            if let Some(p) = prefix {
                write_ident(sheet.names().get(*p), out);
                out.push(' ');
            }
            out.push_str("url(");
            write_string(sheet.names().get(*url), out);
            out.push_str(");");
        }
        Rule::FontFace(body) => {
            out.push_str("@font-face");
            block(src, body, out);
        }
        Rule::Page { selector, body } => {
            out.push_str(&prelude("@page", at(*selector)));
            block(src, body, out);
        }
        Rule::Keyframes { name, block: b } => keyframes(at(*name), at(*b), out),
        Rule::NestedDeclarations(_) => {}
    }
}

/// ` { decls }` of a body, or ` { }` when it has none.
fn block(src: &str, body: &Body, out: &mut String) {
    declarations(src.get(body.span.start as usize..body.span.end as usize).unwrap_or(""), out);
}

/// ` { decls }` of declarations `text`, or ` { }` for none.
fn declarations(text: &str, out: &mut String) {
    let mut decls = String::new();
    Declarations::parse(text).write_css(&mut decls);
    out.push_str(" {");
    if !decls.is_empty() {
        out.push(' ');
        out.push_str(&decls);
    }
    out.push_str(" }");
}

fn prelude(name: &str, rest: &str) -> String {
    if rest.is_empty() { name.to_owned() } else { format!("{name} {rest}") }
}

/// A group rule: `head {`, each child rule on its own line indented by
/// two spaces, `}`.
fn group(sheet: &Stylesheet, head: &str, rules: &[Rule], out: &mut String) {
    out.push_str(head);
    out.push_str(" {\n");
    for r in rules {
        out.push_str("  ");
        rule_css(sheet, r, out);
        out.push('\n');
    }
    out.push('}');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(css: &str) -> Vec<(u16, String)> {
        let sheet = Stylesheet::parse(css.to_owned()).unwrap();
        sheet
            .rules()
            .iter()
            .map(|r| {
                let mut s = String::new();
                rule_css(&sheet, r, &mut s);
                (rule_type(r), s)
            })
            .collect()
    }

    #[test]
    fn rules_read_as_cssom_writes_them() {
        let t = texts(
            "@import url(a.css) screen;@namespace s\\vg url(\"http://x/\\a\");
             p > a.x , #y{color:red;margin:0 0 0 0}
             q{}
             @media screen and (min-width:100px){p{color:blue}}
             @media screen,{}
             @supports (display:grid) and (not  ( gap:1px )) and selector(a:hover){div{display:grid}}
             @layer base;
             @font-face{font-family:F}
             @keyframes spin{from{opacity:0}50%,TO{opacity:1}}",
        );
        let want = [
            (3, "@import url(\"a.css\") screen;"),
            (10, "@namespace svg url(\"http://x/\\a \");"),
            (1, "p > a.x, #y { color: red; margin: 0px; }"),
            (1, "q { }"),
            (4, "@media screen and (min-width: 100px) {\n  p { color: blue; }\n}"),
            (4, "@media screen, not all {\n}"),
            (12, "@supports (display: grid) and (not (gap: 1px)) and selector(a:hover) {\n  div { display: grid; }\n}"),
            (0, "@layer base;"),
            (5, "@font-face { font-family: F; }"),
            (7, "@keyframes spin {\n  0% { opacity: 0; }\n  50%, 100% { opacity: 1; }\n}"),
        ];
        assert_eq!(t, want.map(|(n, s)| (n, s.to_owned())));
    }

    #[test]
    fn an_import_url_is_written_as_a_url_string() {
        assert_eq!(texts("@import 'b.css' print;@import url( \"c\\\"d\" );")[1].1, "@import url(\"c\\\"d\");");
        assert_eq!(texts("@import 'b.css' print;")[0].1, "@import url(\"b.css\") print;");
    }

    #[test]
    fn a_style_rule_has_its_selector_text() {
        let sheet = Stylesheet::parse("a:hover , b { }".to_owned()).unwrap();
        assert_eq!(selector_text(&sheet, &sheet.rules()[0]).as_deref(), Some("a:hover, b"));
    }
}
