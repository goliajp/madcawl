//! DOM's compareDocumentPosition, for nodes and for attributes, which
//! are side objects here (`attr.rs`): an attribute stands at its element,
//! after it and before its children, and an attribute on no element is
//! in no tree.

use madcawl_dom::NodeId;
use madcawl_js::Engine;

use crate::convert::{Thrown, throw};
use crate::generated::NodeClass;
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

const DISCONNECTED: u16 = 0x01;
const PRECEDING: u16 = 0x02;
const FOLLOWING: u16 = 0x04;
const CONTAINS: u16 = 0x08;
const CONTAINED_BY: u16 = 0x10;
const IMPLEMENTATION_SPECIFIC: u16 = 0x20;

/// A node, or an attribute and the element it is on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    pub(super) node: Option<NodeId>,
    pub(super) attr: Option<SideRef>,
}

pub(crate) fn compare_document_position<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, other: E::Value) -> Result<u16, Thrown> {
    let other = place(e, h, other)?;
    Ok(compare(h, Place { node: Some(this), attr: None }, other))
}

/// The same for `this`, an attribute.
pub(crate) fn attr_compare_document_position<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, other: E::Value) -> Result<u16, Thrown> {
    let other = place(e, h, other)?;
    let this = Place { node: h.attr(this).element(), attr: Some(this) };
    Ok(compare(h, this, other))
}

/// `v` as a node or an attribute, or a TypeError.
pub(super) fn place<E: Engine>(e: &mut E, h: &DomHost<E>, v: E::Value) -> Result<Place, Thrown> {
    let Some(obj) = e.host_of(v, &NodeClass::<E>::DEF) else {
        return Err(throw(e, madcawl_js::ErrorKind::Type, "the argument is not a node"));
    };
    Ok(match h.sides.of(obj) {
        None => Place { node: Some(h.node(obj)), attr: None },
        Some(r) => match &h.sides.get(r).data {
            SideData::Attr(a) => Place { node: a.element(), attr: Some(r) },
            _ => unreachable!("a side object of Node's brand is an attribute"),
        },
    })
}

/// The standard's steps with node1 `other` and node2 `this`.
fn compare<E: Engine>(h: &DomHost<E>, this: Place, other: Place) -> u16 {
    if this == other {
        return 0;
    }
    let (node1, attr1, node2, attr2) = (other.node, other.attr, this.node, this.attr);
    if let (Some(a1), Some(a2), Some(n)) = (attr1, attr2, node1)
        && node2 == Some(n)
    {
        return IMPLEMENTATION_SPECIFIC | if attr_before(h, n, a1, a2) { PRECEDING } else { FOLLOWING };
    }
    let (Some(n1), Some(n2)) = (node1, node2) else { return disconnected(h, this, other) };
    if h.dom.tree_root(n1) != h.dom.tree_root(n2) {
        return disconnected(h, this, other);
    }
    let same = n1 == n2;
    if (attr1.is_none() && !same && h.dom.is_inclusive_ancestor_of(n1, n2)) || (same && attr2.is_some()) {
        return CONTAINS | PRECEDING;
    }
    if (attr2.is_none() && !same && h.dom.is_inclusive_ancestor_of(n2, n1)) || (same && attr1.is_some()) {
        return CONTAINED_BY | FOLLOWING;
    }
    if h.dom.precedes_in_tree(n1, n2) { PRECEDING } else { FOLLOWING }
}

/// Different trees, or an attribute on no element: ordered by a key that
/// stays put while both live (a tree's root slot, an attribute's
/// address), so the answer is the same each time and the mirror of the
/// other way.
fn disconnected<E: Engine>(h: &DomHost<E>, this: Place, other: Place) -> u16 {
    let key = |p: Place| match (p.node, p.attr) {
        (Some(n), _) => (1, h.dom.tree_root(n).index() as usize),
        (None, Some(a)) => (0, a.0),
        (None, None) => unreachable!("a place is a node or an attribute"),
    };
    DISCONNECTED | IMPLEMENTATION_SPECIFIC | if key(other) < key(this) { PRECEDING } else { FOLLOWING }
}

/// Whether attribute `a` comes before attribute `b` in element `el`'s
/// attribute list; both are on it.
fn attr_before<E: Engine>(h: &DomHost<E>, el: NodeId, a: SideRef, b: SideRef) -> bool {
    let (x, y) = (h.attr(a), h.attr(b));
    for at in h.dom.attributes(el) {
        if at.ns == x.ns && at.local == x.local {
            return true;
        }
        if at.ns == y.ns && at.local == y.local {
            return false;
        }
    }
    unreachable!("both attributes are on the element")
}
