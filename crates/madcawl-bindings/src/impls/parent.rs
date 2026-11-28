//! The ParentNode mixin's selector queries, shared by Document,
//! DocumentFragment and Element, and Element's `matches` and `closest`.

use madcawl_dom::NodeId;
use madcawl_js::Engine;
use madcawl_str::DomString;

use crate::convert::{Thrown, throw_dom};
use crate::host::DomHost;

/// `f` on the selector list's text; a SyntaxError when it is not one.
fn parsed<E: Engine, R>(
    e: &mut E,
    h: &mut DomHost<E>,
    selectors: &DomString,
    f: impl FnOnce(&madcawl_dom::Dom, &str) -> Result<R, madcawl_css::selector::SelectorError>,
) -> Result<R, Thrown> {
    let mut b = Vec::new();
    selectors.write_wtf8(&mut b);
    let text = String::from_utf8_lossy(&b);
    f(&h.dom, &text).map_err(|_| throw_dom(e, h, "SyntaxError", "not a valid selector list"))
}

fn matching<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, selectors: &DomString, limit: usize) -> Result<Vec<NodeId>, Thrown> {
    parsed(e, h, selectors, |dom, text| madcawl_css::style::query(dom, this, text, limit))
}

pub(crate) fn query_selector<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, selectors: DomString) -> Result<Option<NodeId>, Thrown> {
    Ok(matching(e, h, this, &selectors, 1)?.into_iter().next())
}

/// A fixed NodeList of what the selectors match.
pub(crate) fn query_selector_all<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, selectors: DomString) -> Result<crate::side::SideRef, Thrown> {
    let found = matching(e, h, this, &selectors, usize::MAX)?;
    Ok(h.fixed_list(found))
}

pub(crate) fn matches<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, selectors: DomString) -> Result<bool, Thrown> {
    parsed(e, h, &selectors, |dom, text| madcawl_css::style::matches(dom, this, text))
}

pub(crate) fn closest<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, selectors: DomString) -> Result<Option<NodeId>, Thrown> {
    parsed(e, h, &selectors, |dom, text| madcawl_css::style::closest(dom, this, text))
}
