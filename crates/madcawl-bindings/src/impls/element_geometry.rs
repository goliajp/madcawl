//! CSSOM View's geometry of elements and DOM's getRootNode, from the
//! boxes of `geometry.rs`. Nothing scrolls, so canvas coordinates are
//! viewport coordinates and every scroll position is 0. An element with
//! no box reads 0 everywhere, an empty DOMRectList and a zero DOMRect;
//! the root element's client size is the viewport's, and its scroll size
//! is at least that. There are no scrollbars, so a client size is the
//! padding box's.

use madcawl_css::style::{Display, Position};
use madcawl_dom::{NodeId, NodeKind};
use madcawl_js::Engine;
use madcawl_str::atom;

use crate::convert::Thrown;
use crate::geometry::NodeBox;
use crate::host::DomHost;
use crate::side::SideRef;

/// With no shadow trees, the root of `this`'s tree, whatever `options` asks.
pub(crate) fn get_root_node<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId, _options: E::Value) -> Result<NodeId, Thrown> {
    Ok(h.dom.tree_root(this))
}

fn is_root<E: Engine>(h: &DomHost<E>, n: NodeId) -> bool {
    h.dom.parent(n) == Some(h.dom.document()) && h.dom.kind(n) == NodeKind::Element
}

fn is_html<E: Engine>(h: &DomHost<E>, n: NodeId, names: &[madcawl_str::Atom]) -> bool {
    h.dom.in_html_namespace(n) && h.dom.local_name(n).is_some_and(|l| names.contains(&l))
}

/// `n`'s boxes and whether its first box is inline, when it has one.
fn boxes<E: Engine>(h: &mut DomHost<E>, n: NodeId) -> Option<(NodeBox, bool)> {
    let b = h.node_box(n)?.clone();
    let inline = styles(h).get(n).is_some_and(|s| s.display == Display::Inline);
    Some((b, inline))
}

fn styles<E: Engine>(h: &DomHost<E>) -> &madcawl_css::style::Styles {
    &h.css.kept.as_ref().expect("styled with the boxes").styles
}

pub(crate) fn get_client_rects<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<SideRef, Thrown> {
    let pieces = h.node_box(this).map(|b| b.pieces.clone()).unwrap_or_default();
    Ok(h.new_rect_list(&pieces))
}

pub(crate) fn get_bounding_client_rect<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<SideRef, Thrown> {
    let r = h.node_box(this).map_or([0.0; 4], |b| b.border);
    Ok(h.new_rect(r, true))
}

pub(crate) fn scroll_top<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: NodeId) -> Result<f64, Thrown> {
    Ok(0.0)
}

pub(crate) use scroll_top as scroll_left;

pub(crate) fn set_scroll_top<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: NodeId, _: f64) -> Result<(), Thrown> {
    Ok(())
}

pub(crate) use set_scroll_top as set_scroll_left;

/// The client size, or with `scroll` the scroll size, axis `y` or x.
fn size<E: Engine>(h: &mut DomHost<E>, n: NodeId, scroll: bool, y: bool) -> f64 {
    let Some((b, inline)) = boxes(h, n) else { return 0.0 };
    if inline {
        return 0.0;
    }
    let (cw, ch) = b.client();
    let client = if is_root(h, n) {
        let d = h.media.device;
        if y { d.height } else { d.width }
    } else if y {
        ch
    } else {
        cw
    };
    if !scroll {
        return client.round();
    }
    let first = b.pieces[0];
    let reach = if y { b.reach.1 - first[1] - b.borders[0] - b.borders[2] } else { b.reach.0 - first[0] - b.borders[3] - b.borders[1] };
    client.max(reach).round()
}

pub(crate) fn scroll_width<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<f64, Thrown> {
    Ok(size(h, this, true, false))
}

pub(crate) fn scroll_height<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<f64, Thrown> {
    Ok(size(h, this, true, true))
}

pub(crate) fn client_width<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<f64, Thrown> {
    Ok(size(h, this, false, false))
}

pub(crate) fn client_height<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<f64, Thrown> {
    Ok(size(h, this, false, true))
}

/// The border width of `side` (0 top, 3 left), for a box that is not inline.
fn border<E: Engine>(h: &mut DomHost<E>, n: NodeId, side: usize) -> f64 {
    match boxes(h, n) {
        Some((b, false)) => b.borders[side].round(),
        _ => 0.0,
    }
}

pub(crate) fn client_top<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<f64, Thrown> {
    Ok(border(h, this, 0))
}

pub(crate) fn client_left<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<f64, Thrown> {
    Ok(border(h, this, 3))
}

/// CSSOM View's offsetParent: none for the root and body elements, one
/// without a box or fixed; else the nearest ancestor that is positioned
/// or the body, or for a static one a table cell or table.
fn offset_parent_of<E: Engine>(h: &mut DomHost<E>, n: NodeId) -> Option<NodeId> {
    h.node_box(n)?;
    let st = styles(h);
    let position = |n| st.get(n).map(|s| s.position);
    if is_root(h, n) || is_html(h, n, &[atom!("body")]) || position(n) == Some(Position::Fixed) {
        return None;
    }
    let fixed_static = position(n) == Some(Position::Static);
    let mut up = h.dom.parent(n);
    while let Some(a) = up.filter(|&a| h.dom.kind(a) == NodeKind::Element) {
        let positioned = position(a).is_some_and(|p| p != Position::Static);
        let cell = fixed_static && is_html(h, a, &[atom!("td"), atom!("th"), atom!("table")]);
        if positioned || cell || is_html(h, a, &[atom!("body")]) {
            return Some(a);
        }
        up = h.dom.parent(a);
    }
    None
}

pub(crate) fn offset_parent<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<NodeId>, Thrown> {
    Ok(offset_parent_of(h, this))
}

/// The offset of axis `y` or x: from the offsetParent's padding edge, or
/// from the canvas when there is none or it is a static body.
fn offset<E: Engine>(h: &mut DomHost<E>, n: NodeId, y: bool) -> f64 {
    let Some(b) = h.node_box(n).map(|b| b.border) else { return 0.0 };
    let i = usize::from(y);
    let parent = offset_parent_of(h, n).filter(|&p| {
        let body = is_html(h, p, &[atom!("body")]);
        !body || styles(h).get(p).is_some_and(|s| s.position != Position::Static)
    });
    let Some(p) = parent.and_then(|p| h.node_box(p).cloned()) else { return b[i].round() };
    let edge = if y { p.borders[0] } else { p.borders[3] };
    (b[i] - p.border[i] - edge).round()
}

pub(crate) fn offset_top<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<f64, Thrown> {
    Ok(offset(h, this, true))
}

pub(crate) fn offset_left<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<f64, Thrown> {
    Ok(offset(h, this, false))
}

pub(crate) fn offset_width<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<f64, Thrown> {
    Ok(h.node_box(this).map_or(0.0, |b| b.border[2].round()))
}

pub(crate) fn offset_height<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<f64, Thrown> {
    Ok(h.node_box(this).map_or(0.0, |b| b.border[3].round()))
}
