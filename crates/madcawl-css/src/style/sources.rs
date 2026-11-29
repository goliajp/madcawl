//! The stylesheets a document names: its `<style>` elements (HTML and
//! SVG) and its `<link rel=stylesheet>` elements, in tree order.

use madcawl_dom::{Dom, NodeId, NodeKind};
use madcawl_html::Namespace;
use madcawl_str::atom;

use super::matching::text;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SheetSource {
    Inline {
        node: NodeId,
        text: String,
        media: Option<String>,
    },
    /// The `href` as written
    Link {
        node: NodeId,
        href: String,
        media: Option<String>,
    },
}

impl SheetSource {
    /// The element that names it.
    pub fn node(&self) -> NodeId {
        match self {
            SheetSource::Inline { node, .. } | SheetSource::Link { node, .. } => *node,
        }
    }
}

/// What kind of stylesheet an element names, told from its name and
/// attributes alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SheetOwner {
    Style,
    /// The `href` as written
    Link(String),
}

/// The stylesheet element `n` names, wherever it is: a `<style>` of CSS
/// type, or a `<link>` whose `rel` has `stylesheet` and not `alternate`
/// and that has an `href`.
pub fn sheet_owner(dom: &Dom, n: NodeId) -> Option<SheetOwner> {
    if dom.kind(n) != NodeKind::Element {
        return None;
    }
    let ns = dom.namespace(n);
    let name = dom.local_name(n);
    let attr = |a| dom.attribute(n, a).map(|v| text(v));
    if name == Some(atom!("style")) && matches!(ns, Some(Namespace::Html | Namespace::Svg)) {
        let css = attr(atom!("type")).is_none_or(|t| {
            let t = t.trim();
            t.is_empty() || t.eq_ignore_ascii_case("text/css")
        });
        return css.then_some(SheetOwner::Style);
    }
    if name != Some(atom!("link")) || ns != Some(Namespace::Html) {
        return None;
    }
    let rel = attr(atom!("rel")).unwrap_or_default().to_ascii_lowercase();
    let words = || rel.split(|c: char| c.is_ascii_whitespace());
    let sheet = words().any(|w| w == "stylesheet") && !words().any(|w| w == "alternate");
    attr(atom!("href")).filter(|_| sheet).map(|h| SheetOwner::Link(h.into_owned()))
}

/// The stylesheet element `n` names, with its text when inline.
pub fn sheet_source(dom: &Dom, n: NodeId) -> Option<SheetSource> {
    let owner = sheet_owner(dom, n)?;
    let media = dom.attribute(n, atom!("media")).map(|v| text(v).into_owned());
    Some(match owner {
        SheetOwner::Style => {
            let mut s = String::new();
            for c in dom.children(n) {
                if let Some(t) = dom.text(c).filter(|_| dom.kind(c) == NodeKind::Text) {
                    s.push_str(&text(t));
                }
            }
            SheetSource::Inline { node: n, text: s, media }
        }
        SheetOwner::Link(href) => SheetSource::Link { node: n, href, media },
    })
}

pub fn sheet_sources(dom: &Dom) -> Vec<SheetSource> {
    dom.descendants(dom.document()).filter_map(|n| sheet_source(dom, n)).collect()
}
