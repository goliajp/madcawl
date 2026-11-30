//! ResizeObserver, ResizeObserverEntry and ResizeObserverSize
//! (`observe.rs`, `observe_ro.rs`): `observe` reads ResizeObserverOptions'
//! `box` as the standard's enumeration, and observing a target again
//! replaces its observation. An entry's box sizes are frozen arrays of
//! one ResizeObserverSize, made at each read.

use madcawl_dom::NodeId;
use madcawl_js::{Engine, ErrorKind, Owned, ValueKind};

use crate::convert::{Any, Thrown, array_of, throw};
use crate::dict::{convert, is_object};
use crate::event::{Held, Target};
use crate::host::DomHost;
use crate::observe::ObsSide;
use crate::observe_ro::{BoxKind, RoEntry, RoState, RoTarget};
use crate::side::{SideData, SideRef};

pub(crate) fn constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, callback: E::Value) -> Result<SideRef, Thrown> {
    if !e.is_callable(callback) {
        return Err(throw(e, ErrorKind::Type, "the ResizeObserver callback is not a function"));
    }
    h.geometry.observers.made += 1;
    let r = h.sides.add(SideData::Observe(ObsSide::Resize(Box::new(RoState { targets: Vec::new() }))));
    h.set_value(e, r, callback);
    Ok(r)
}

fn state_mut<E: Engine>(h: &mut DomHost<E>, r: SideRef) -> &mut RoState {
    match h.obs_mut(r) {
        ObsSide::Resize(s) => s,
        _ => unreachable!("a resize observer"),
    }
}

fn box_kind<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value) -> Result<BoxKind, Thrown> {
    let s = e.to_string(h, v).ok_or(Thrown)?;
    let mut b = Vec::new();
    s.write_wtf8(&mut b);
    match b.as_slice() {
        b"content-box" => Ok(BoxKind::Content),
        b"border-box" => Ok(BoxKind::Border),
        b"device-pixel-content-box" => Ok(BoxKind::DevicePixelContent),
        _ => Err(throw(e, ErrorKind::Type, "box is not a ResizeObserverBoxOptions value")),
    }
}

pub(crate) fn observe<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, target: NodeId, options: E::Value) -> Result<(), Thrown> {
    if !matches!(e.kind(options), ValueKind::Undefined | ValueKind::Null) && !is_object(e, options) {
        return Err(throw(e, ErrorKind::Type, "the observe options are not a dictionary"));
    }
    let kind = match is_object(e, options) {
        true => convert(e, h, options, "box", box_kind)?.unwrap_or(BoxKind::Content),
        false => BoxKind::Content,
    };
    unobserve(e, h, this, target)?;
    if !h.has_room(this) {
        return Err(throw(e, ErrorKind::Type, "too many observed targets"));
    }
    state_mut(h, this).targets.push(RoTarget { node: target, kind, last: [-1.0, -1.0] });
    h.add_registration(e, this, target);
    Ok(())
}

pub(crate) fn unobserve<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, target: NodeId) -> Result<(), Thrown> {
    let st = state_mut(h, this);
    let before = st.targets.len();
    st.targets.retain(|t| t.node != target);
    if st.targets.len() != before {
        h.drop_registration(e, this, target);
    }
    Ok(())
}

pub(crate) fn disconnect<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<(), Thrown> {
    let nodes: Vec<NodeId> = std::mem::take(&mut state_mut(h, this).targets).into_iter().map(|t| t.node).collect();
    for n in nodes {
        h.drop_registration(e, this, n);
    }
    Ok(())
}

fn entry<E: Engine>(h: &DomHost<E>, r: SideRef) -> &RoEntry {
    match h.obs(r) {
        ObsSide::RoEntry(x) => x,
        _ => unreachable!("a resize observer entry"),
    }
}

pub(crate) fn target<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<NodeId, Thrown> {
    match entry(h, this).target.target() {
        Target::Node(n) => Ok(n),
        _ => unreachable!("an entry's target"),
    }
}

pub(crate) fn content_rect<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
    match &entry(h, this).content_rect {
        Held::Side(r) => Ok(*r),
        _ => unreachable!("a rectangle"),
    }
}

/// A frozen array of one new ResizeObserverSize of `size`.
fn sizes<E: Engine>(e: &mut E, h: &mut DomHost<E>, size: [f64; 2]) -> Any<E> {
    let s = h.sides.add(SideData::Observe(ObsSide::Size(size)));
    let items: Vec<Owned<E::Value>> = vec![h.wrap_side(e, s)];
    let a = array_of(e, h, items);
    e.freeze(h.realm, a.get());
    Any(a)
}

pub(crate) fn border_box_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    let s = entry(h, this).sizes.border;
    Ok(sizes(e, h, s))
}

pub(crate) fn content_box_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    let s = entry(h, this).sizes.content;
    Ok(sizes(e, h, s))
}

pub(crate) fn device_pixel_content_box_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    let s = entry(h, this).sizes.device;
    Ok(sizes(e, h, s))
}

fn size<E: Engine>(h: &DomHost<E>, r: SideRef) -> [f64; 2] {
    match h.obs(r) {
        ObsSide::Size(s) => *s,
        _ => unreachable!("a resize observer size"),
    }
}

pub(crate) fn inline_size<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    Ok(size(h, this)[0])
}

pub(crate) fn block_size<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    Ok(size(h, this)[1])
}
