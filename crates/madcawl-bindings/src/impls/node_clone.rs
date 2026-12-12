//! cloneNode and isEqualNode, for nodes and for attributes (side
//! objects here, `attr.rs`). A document is not cloned: there is one
//! document a realm, and a copy of it would be a second.

use madcawl_dom::{NodeId, NodeKind};
use madcawl_js::Engine;

use crate::convert::{Thrown, throw_dom};
use crate::host::DomHost;
use crate::side::SideRef;

use super::node_order::{Place, place};

pub(crate) fn clone_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, deep: bool) -> Result<NodeId, Thrown> {
    if h.dom.kind(this) == NodeKind::Document {
        return Err(throw_dom(e, h, "NotSupportedError", "a document is not cloned"));
    }
    let Some(copy) = h.dom.clone_node(this, deep) else { return Err(super::document::full(e, h)) };
    copy_started(h, this, copy);
    Ok(copy)
}

/// A script element's copy is already started when it is, as the
/// script's cloning steps have it; the two trees have one shape.
fn copy_started<E: Engine>(h: &mut DomHost<E>, from: NodeId, to: NodeId) {
    let pairs: Vec<(NodeId, NodeId)> = std::iter::once((from, to)).chain(h.dom.descendants(from).zip(h.dom.descendants(to))).collect();
    for (a, b) in pairs {
        if crate::scripts::is_script(&h.dom, a) && h.scripts.flags(a).started {
            let flags = crate::scripts::Flags { started: true, ..h.scripts.flags(b) };
            h.scripts.flags.insert(b.index(), flags);
        }
    }
}

/// A new attribute on no element, with this one's name and value.
pub(crate) fn attr_clone_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, _deep: bool) -> Result<SideRef, Thrown> {
    let value = super::attr::value(e, h, this)?;
    let a = h.attr(this);
    let r = h.loose_attr_ns(a.ns, a.prefix, a.local);
    h.attr_mut(r).value = value;
    Ok(r)
}

pub(crate) fn is_equal_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, other: E::Value) -> Result<bool, Thrown> {
    let this = Place { node: Some(this), attr: None };
    equal(e, h, this, other)
}

pub(crate) fn attr_is_equal_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, other: E::Value) -> Result<bool, Thrown> {
    let this = Place { node: h.attr(this).element(), attr: Some(this) };
    equal(e, h, this, other)
}

/// `other` is a node, an attribute or null (equal to nothing).
fn equal<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: Place, other: E::Value) -> Result<bool, Thrown> {
    if other == E::null() {
        return Ok(false);
    }
    let other = place(e, h, other)?;
    Ok(match (this.attr, other.attr) {
        (Some(a), Some(b)) => {
            let (x, y) = (h.attr(a), h.attr(b));
            let same_name = x.ns == y.ns && x.local == y.local;
            same_name && super::attr::value(e, h, a)? == super::attr::value(e, h, b)?
        }
        (None, None) => h.dom.is_equal_node(this.node.expect("a node"), other.node.expect("a node")),
        _ => false,
    })
}
