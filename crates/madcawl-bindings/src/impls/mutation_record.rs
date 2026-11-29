//! The DOM Standard's MutationRecord (`mutation.rs`): what one change
//! was, or the changes of one operation at a parent. Its `addedNodes`
//! and `removedNodes` are fixed lists made the first time they are read,
//! the same object after.

use madcawl_dom::NodeId;
use madcawl_js::Engine;
use madcawl_str::DomString;

use crate::convert::Thrown;
use crate::event::{Held, Target};
use crate::host::DomHost;
use crate::mutation::{Kind, MutationSide, Record};
use crate::side::{SideData, SideRef};

fn record<E: Engine>(h: &DomHost<E>, this: SideRef) -> &Record {
    let SideData::Mutation(m) = &h.sides.get(this).data else { unreachable!("a record's side object") };
    let MutationSide::Record(r, ..) = &**m else { unreachable!("a record") };
    r
}

fn node_of(held: Option<&Held>) -> Option<NodeId> {
    match held?.target() {
        Target::Node(n) => Some(n),
        _ => unreachable!("a record holds nodes"),
    }
}

pub(crate) fn r#type<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    let s = match record(h, this).kind {
        Kind::ChildList => "childList",
        Kind::Attributes => "attributes",
        Kind::CharacterData => "characterData",
    };
    Ok(DomString::from_latin1(s.as_bytes()))
}

pub(crate) fn target<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<NodeId, Thrown> {
    Ok(node_of(Some(&record(h, this).target)).expect("a target"))
}

/// The list of the nodes added (`added`) or removed, made once.
fn nodes<E: Engine>(h: &mut DomHost<E>, this: SideRef, added: bool) -> SideRef {
    let SideData::Mutation(m) = &h.sides.get(this).data else { unreachable!("a record's side object") };
    let MutationSide::Record(r, a, b) = &**m else { unreachable!("a record") };
    if let Some(Held::Side(l)) = if added { a } else { b } {
        return *l;
    }
    let nodes = if added { &r.added } else { &r.removed };
    let list = h.fixed_list(nodes.iter().map(|n| node_of(Some(n)).expect("a node")).collect());
    let held = h.hold_target(Target::Side(list));
    let SideData::Mutation(m) = &mut h.sides.get_mut(this).data else { unreachable!("a record's side object") };
    let MutationSide::Record(_, a, b) = &mut **m else { unreachable!("a record") };
    *(if added { a } else { b }) = Some(held);
    list
}

pub(crate) fn added_nodes<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
    Ok(nodes(h, this, true))
}

pub(crate) fn removed_nodes<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
    Ok(nodes(h, this, false))
}

pub(crate) fn previous_sibling<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Option<NodeId>, Thrown> {
    Ok(node_of(record(h, this).prev.as_ref()))
}

pub(crate) fn next_sibling<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Option<NodeId>, Thrown> {
    Ok(node_of(record(h, this).next.as_ref()))
}

pub(crate) fn attribute_name<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Option<DomString>, Thrown> {
    Ok(record(h, this).name.clone())
}

pub(crate) fn attribute_namespace<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Option<DomString>, Thrown> {
    Ok(record(h, this).ns.clone())
}

pub(crate) fn old_value<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Option<DomString>, Thrown> {
    Ok(record(h, this).old.clone())
}
