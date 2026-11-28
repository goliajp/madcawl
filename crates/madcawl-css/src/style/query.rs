//! `querySelector`, `querySelectorAll`, `matches` and `closest`: the
//! elements under or above a node that a selector list matches, by the
//! same matcher the cascade uses.
//! The list is parsed on its own, as the whole of a one-rule sheet, so
//! text a selector list cannot hold is refused rather than read as more
//! rules. `:scope` is the element the call is made on; for a query of a
//! document or a fragment, the root.

use madcawl_dom::{Dom, NodeId, NodeKind};
use madcawl_html::QuirksMode;
use madcawl_str::HeldAtoms;

use crate::selector::SelectorError;
use crate::sheet::Stylesheet;

use super::device::Device;
use super::matching::Matcher;
use super::rules::{Origin, Rules};
use super::states::ElementStates;

/// The elements among the descendants of `scope`, in tree order, that
/// `selectors` matches, at most `limit` of them; an error when it is
/// not a selector list.
pub fn query(dom: &Dom, scope: NodeId, selectors: &str, limit: usize) -> Result<Vec<NodeId>, SelectorError> {
    let element = (dom.kind(scope) == NodeKind::Element).then_some(scope);
    with_matcher(dom, selectors, element, |hit| {
        let mut out = Vec::new();
        for n in dom.descendants(scope) {
            if out.len() >= limit {
                break;
            }
            if dom.kind(n) == NodeKind::Element && hit(n) {
                out.push(n);
            }
        }
        out
    })
}

/// Whether `selectors` matches element `el` (`Element.matches`).
pub fn matches(dom: &Dom, el: NodeId, selectors: &str) -> Result<bool, SelectorError> {
    with_matcher(dom, selectors, Some(el), |hit| hit(el))
}

/// The nearest of `el` and its ancestor elements that `selectors`
/// matches (`Element.closest`).
pub fn closest(dom: &Dom, el: NodeId, selectors: &str) -> Result<Option<NodeId>, SelectorError> {
    with_matcher(dom, selectors, Some(el), |hit| {
        std::iter::successors(Some(el), |&n| dom.parent(n)).take_while(|&n| dom.kind(n) == NodeKind::Element).find(|&n| hit(n))
    })
}

/// `f` given a test of an element against `selectors`, parsed once,
/// with `:scope` matching `scope` (none: the root).
fn with_matcher<R>(dom: &Dom, selectors: &str, scope: Option<NodeId>, f: impl FnOnce(&dyn Fn(NodeId) -> bool) -> R) -> Result<R, SelectorError> {
    let sheet = Stylesheet::of_selectors(selectors.to_owned())?;
    let held = HeldAtoms::new();
    let mut rules = Rules::new();
    rules.add(&sheet, Origin::Author, &held, &Device::default());
    if rules.entries.is_empty() {
        return Err(SelectorError);
    }
    let states = ElementStates::new();
    let m = Matcher {
        dom,
        rules: &rules,
        quirks: dom.quirks_mode() == QuirksMode::Quirks,
        places: Default::default(),
        states: &states,
        pseudo: Default::default(),
        scope,
    };
    Ok(f(&|n| rules.entries.iter().any(|e| m.entry(e, n))))
}
