//! The ParentNode mixin's selector queries, `prepend` and `append`,
//! shared by Document, DocumentFragment and Element, and Element's
//! `matches` and `closest`.

use madcawl_dom::{HeldNode, NodeId};
use madcawl_js::Engine;
use madcawl_str::DomString;

use crate::convert::{Thrown, dom_string, throw_dom};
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

/// A `(Node or DOMString)` argument: a node as it is, anything else by
/// ToString.
enum Part {
    Node(NodeId),
    Text(DomString),
}

fn parts<E: Engine>(e: &mut E, h: &mut DomHost<E>, nodes: &[E::Value]) -> Result<Vec<Part>, Thrown> {
    let mut out = Vec::with_capacity(nodes.len());
    for &v in nodes {
        out.push(match e.host_of(v, &crate::generated::NodeClass::<E>::DEF) {
            Some(obj) if h.sides.of(obj).is_some() => return Err(throw_dom(e, h, "HierarchyRequestError", "an Attr is not inserted")),
            Some(obj) => Part::Node(h.node(obj)),
            None => Part::Text(dom_string(e, h, v)?),
        });
    }
    Ok(out)
}

/// A new text node of `doc`, held.
fn text<E: Engine>(e: &mut E, h: &mut DomHost<E>, doc: NodeId, data: DomString) -> Result<HeldNode, Thrown> {
    match h.dom.in_document(doc, |d| d.new_text(data)) {
        Some(t) => Ok(h.dom.hold(t)),
        None => Err(super::document::full(e, h)),
    }
}

/// The DOM Standard's converting nodes into a node, in the node document
/// of `this`: the one node, a new text node, or a new fragment of them
/// all. One it made is held, for the caller to let go.
fn into_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, nodes: &[E::Value]) -> Result<(NodeId, Option<HeldNode>), Thrown> {
    let mut parts = parts(e, h, nodes)?;
    let doc = h.dom.owner_document(this);
    if parts.len() == 1 {
        return match parts.pop().expect("one part") {
            Part::Node(n) => Ok((n, None)),
            Part::Text(s) => text(e, h, doc, s).map(|t| (t.id(), Some(t))),
        };
    }
    let Some(f) = h.dom.in_document(doc, |d| d.new_fragment()) else { return Err(super::document::full(e, h)) };
    let f = h.dom.hold(f);
    for p in parts {
        let (n, made) = match p {
            Part::Node(n) => (n, None),
            Part::Text(s) => match text(e, h, doc, s) {
                Ok(t) => (t.id(), Some(t)),
                Err(x) => {
                    h.dom.let_go(f);
                    return Err(x);
                }
            },
        };
        let done = super::node::insert_before(e, h, f.id(), n, None);
        if let Some(t) = made {
            h.dom.let_go(t);
        }
        if let Err(x) = done {
            h.dom.let_go(f);
            return Err(x);
        }
    }
    Ok((f.id(), Some(f)))
}

/// Insert what `nodes` convert into before `child` of `this`, or last.
fn insert<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, nodes: &[E::Value], first: bool) -> Result<(), Thrown> {
    let (node, made) = into_node(e, h, this, nodes)?;
    let child = if first { h.dom.first_child(this) } else { None };
    let done = super::node::insert_before(e, h, this, node, child);
    if let Some(m) = made {
        h.dom.let_go(m);
    }
    done.map(|_| ())
}

pub(crate) fn prepend<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, nodes: Vec<E::Value>) -> Result<(), Thrown> {
    insert(e, h, this, &nodes, true)
}

pub(crate) fn append<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, nodes: Vec<E::Value>) -> Result<(), Thrown> {
    insert(e, h, this, &nodes, false)
}
