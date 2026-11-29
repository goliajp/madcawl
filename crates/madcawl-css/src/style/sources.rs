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
    Link {
        node: NodeId,
        key: LinkKey,
        media: Option<String>,
    },
}

/// A link's CORS settings attribute, `crossorigin`: absent, no CORS;
/// `use-credentials` in any case; any other value, as `anonymous`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cors {
    None,
    Anonymous,
    UseCredentials,
}

impl Cors {
    pub fn of(value: Option<&str>) -> Cors {
        match value {
            None => Cors::None,
            Some(v) if v.eq_ignore_ascii_case("use-credentials") => Cors::UseCredentials,
            Some(_) => Cors::Anonymous,
        }
    }
}

/// What a linked stylesheet's bytes are kept under: the `href` as
/// written and the mode its link fetches it in, so two links to one
/// `href` in different modes get their own response.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LinkKey {
    pub href: String,
    pub cors: Cors,
}

impl LinkKey {
    pub fn new(href: &str, cors: Cors) -> LinkKey {
        LinkKey { href: href.to_owned(), cors }
    }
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
    Link(LinkKey),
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
    let cors = Cors::of(attr(atom!("crossorigin")).as_deref());
    attr(atom!("href")).filter(|_| sheet).map(|h| SheetOwner::Link(LinkKey { href: h.into_owned(), cors }))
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
        SheetOwner::Link(key) => SheetSource::Link { node: n, key, media },
    })
}

pub fn sheet_sources(dom: &Dom) -> Vec<SheetSource> {
    dom.descendants(dom.document()).filter_map(|n| sheet_source(dom, n)).collect()
}
