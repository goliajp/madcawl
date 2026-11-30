//! IntersectionObserver and IntersectionObserverEntry (`observe.rs`,
//! `observe_io.rs`): the constructor reads IntersectionObserverInit as
//! the standard does, its members in lexicographic order; `root` is an
//! element or a document, the margins up to four lengths in px or
//! percentages, the thresholds a number or a sequence of them from 0 to
//! 1, at most `MAX_THRESHOLDS`.

use madcawl_dom::{NodeId, NodeKind};
use madcawl_js::{Engine, ErrorKind, ValueKind};
use madcawl_str::DomString;

use crate::convert::{Any, Thrown, array_of, node, plain, throw, throw_dom};
use crate::dict::{Flow, convert, for_each_item, is_object, iterator_method};
use crate::event::{Held, Target};
use crate::generated::NodeClass;
use crate::host::DomHost;
use crate::observe::ObsSide;
use crate::observe_io::{IoEntry, IoState, IoTarget, Margin};
use crate::side::{SideData, SideRef};

/// The most thresholds an observer may have.
const MAX_THRESHOLDS: usize = 1024;

/// A length in px, the unit matched ignoring ASCII case: its number.
fn strip_px(t: &str) -> Option<&str> {
    let cut = t.len().checked_sub(2)?;
    (t.is_char_boundary(cut) && t[cut..].eq_ignore_ascii_case("px")).then(|| &t[..cut])
}

/// Up to four margins in px or %, as the standard parses a margin: none
/// is 0px.
fn margins(s: &str) -> Option<[Margin; 4]> {
    let mut v = Vec::new();
    for t in s.split_ascii_whitespace() {
        let (num, pct) = match t.strip_suffix('%') {
            Some(n) => (n, true),
            None => (strip_px(t)?, false),
        };
        if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b)) {
            return None;
        }
        let n: f64 = num.parse().ok().filter(|n: &f64| n.is_finite())?;
        v.push(if pct { Margin::Pct(n) } else { Margin::Px(n) });
    }
    Some(match v[..] {
        [] => [Margin::Px(0.0); 4],
        [a] => [a, a, a, a],
        [a, b] => [a, b, a, b],
        [a, b, c] => [a, b, c, b],
        [a, b, c, d] => [a, b, c, d],
        _ => return None,
    })
}

fn serialize(m: &[Margin; 4]) -> String {
    let one = |m: &Margin| match *m {
        Margin::Px(v) => format!("{}px", v + 0.0),
        Margin::Pct(v) => format!("{}%", v + 0.0),
    };
    m.iter().map(one).collect::<Vec<_>>().join(" ")
}

fn margin_member<E: Engine>(e: &mut E, h: &mut DomHost<E>, init: E::Value, name: &str) -> Result<[Margin; 4], Thrown> {
    let text = convert(e, h, init, name, |e, h, v| e.to_string(h, v).ok_or(Thrown))?;
    let Some(text) = text else { return Ok([Margin::Px(0.0); 4]) };
    let mut b = Vec::new();
    text.write_wtf8(&mut b);
    match margins(&String::from_utf8_lossy(&b)) {
        Some(m) => Ok(m),
        None => Err(throw_dom(e, h, "SyntaxError", "the margin is not up to four lengths in px or %")),
    }
}

fn threshold<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value) -> Result<f64, Thrown> {
    let n = e.to_number(h, v).ok_or(Thrown)?;
    // a WebIDL double: not finite is a TypeError before the range check
    if !n.is_finite() {
        return Err(throw(e, ErrorKind::Type, "a threshold is not a finite number"));
    }
    if !(0.0..=1.0).contains(&n) {
        return Err(throw(e, ErrorKind::Range, "a threshold is not a number from 0 to 1"));
    }
    Ok(n)
}

/// `(double or sequence<double>)`, each checked, sorted.
fn read_thresholds<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value) -> Result<Vec<f64>, Thrown> {
    let mut out = Vec::new();
    match is_object(e, v).then(|| iterator_method(e, h, v)).transpose()?.flatten() {
        Some(method) => {
            let r = for_each_item(e, h, v, method.get(), |e, h, item| {
                if out.len() == MAX_THRESHOLDS {
                    return Err(throw(e, ErrorKind::Range, "more than 1024 thresholds"));
                }
                out.push(threshold(e, h, item)?);
                Ok(Flow::Next)
            });
            e.release(method);
            r?;
        }
        None => out.push(threshold(e, h, v)?),
    }
    out.sort_by(f64::total_cmp);
    if out.is_empty() {
        out.push(0.0);
    }
    Ok(out)
}

fn read_root<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value) -> Result<Option<NodeId>, Thrown> {
    if e.kind(v) == ValueKind::Null {
        return Ok(None);
    }
    let n = node(e, h, v, &NodeClass::<E>::DEF)?;
    match h.dom.kind(n) {
        NodeKind::Element | NodeKind::Document => Ok(Some(n)),
        _ => Err(throw(e, ErrorKind::Type, "root is not an element or a document")),
    }
}

pub(crate) fn constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, callback: E::Value, init: E::Value) -> Result<SideRef, Thrown> {
    if !e.is_callable(callback) {
        return Err(throw(e, ErrorKind::Type, "the IntersectionObserver callback is not a function"));
    }
    if !matches!(e.kind(init), ValueKind::Undefined | ValueKind::Null | ValueKind::Object | ValueKind::Function) {
        return Err(throw(e, ErrorKind::Type, "the IntersectionObserver options are not a dictionary"));
    }
    let given = is_object(e, init);
    let mut st = IoState {
        root: None,
        margin: [Margin::Px(0.0); 4],
        scroll_margin: [Margin::Px(0.0); 4],
        thresholds: vec![0.0],
        delay: 0,
        track_visibility: false,
        targets: Vec::new(),
        queue: Vec::new(),
    };
    if given {
        st.delay = convert(e, h, init, "delay", |e, h, v| crate::convert::to_long(e, h, v))?.unwrap_or(0);
        let root = convert(e, h, init, "root", read_root)?.flatten();
        st.margin = margin_member(e, h, init, "rootMargin")?;
        st.scroll_margin = margin_member(e, h, init, "scrollMargin")?;
        st.thresholds = convert(e, h, init, "threshold", read_thresholds)?.unwrap_or(st.thresholds);
        st.track_visibility = convert(e, h, init, "trackVisibility", |e, _, v| Ok(e.to_boolean(v)))?.unwrap_or(false);
        if st.track_visibility {
            st.delay = st.delay.max(100);
        }
        st.root = root.map(|n| h.hold_target(Target::Node(n)));
    }
    h.geometry.observers.made += 1;
    let r = h.sides.add(SideData::Observe(ObsSide::Intersection(Box::new(st))));
    h.set_value(e, r, callback);
    Ok(r)
}

fn state<E: Engine>(h: &DomHost<E>, r: SideRef) -> &IoState {
    match h.obs(r) {
        ObsSide::Intersection(s) => s,
        _ => unreachable!("an intersection observer"),
    }
}

fn state_mut<E: Engine>(h: &mut DomHost<E>, r: SideRef) -> &mut IoState {
    match h.obs_mut(r) {
        ObsSide::Intersection(s) => s,
        _ => unreachable!("an intersection observer"),
    }
}

pub(crate) fn root<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    match state(h, this).root.as_ref().map(Held::target) {
        Some(Target::Node(n)) => Ok(Any(h.wrap(e, n))),
        _ => Ok(Any(plain::<E>(E::null()))),
    }
}

pub(crate) fn root_margin<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    Ok(DomString::from_wtf8(serialize(&state(h, this).margin).as_bytes()))
}

pub(crate) fn scroll_margin<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    Ok(DomString::from_wtf8(serialize(&state(h, this).scroll_margin).as_bytes()))
}

pub(crate) fn thresholds<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    let items = state(h, this).thresholds.iter().map(|&t| plain::<E>(E::number(t))).collect();
    let a = array_of(e, h, items);
    e.freeze(h.realm, a.get());
    Ok(Any(a))
}

pub(crate) fn delay<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    Ok(f64::from(state(h, this).delay))
}

pub(crate) fn track_visibility<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<bool, Thrown> {
    Ok(state(h, this).track_visibility)
}

pub(crate) fn observe<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, target: NodeId) -> Result<(), Thrown> {
    if state(h, this).targets.iter().any(|t| t.node == target) {
        return Ok(());
    }
    if !h.has_room(this) {
        return Err(throw(e, ErrorKind::Type, "too many observed targets"));
    }
    state_mut(h, this).targets.push(IoTarget { node: target, index: -1, intersecting: false });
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

pub(crate) fn take_records<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    let entries = h.take_entries(e, this);
    Ok(Any(array_of(e, h, entries)))
}

fn entry<E: Engine>(h: &DomHost<E>, r: SideRef) -> &IoEntry {
    match h.obs(r) {
        ObsSide::IoEntry(x) => x,
        _ => unreachable!("an intersection observer entry"),
    }
}

fn side(h: &Held) -> SideRef {
    match h {
        Held::Side(r) => *r,
        _ => unreachable!("a rectangle"),
    }
}

pub(crate) fn time<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    Ok(entry(h, this).time)
}

pub(crate) fn root_bounds<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Option<SideRef>, Thrown> {
    Ok(entry(h, this).root_bounds.as_ref().map(side))
}

pub(crate) fn bounding_client_rect<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
    Ok(side(&entry(h, this).bounds))
}

pub(crate) fn intersection_rect<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
    Ok(side(&entry(h, this).intersection))
}

pub(crate) fn is_intersecting<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<bool, Thrown> {
    Ok(entry(h, this).intersecting)
}

/// Nothing is covered here: an intersecting target of an observer that
/// tracks visibility is visible.
pub(crate) fn is_visible<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<bool, Thrown> {
    Ok(entry(h, this).visible)
}

pub(crate) fn intersection_ratio<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    Ok(entry(h, this).ratio)
}

pub(crate) fn target<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<NodeId, Thrown> {
    match entry(h, this).target.target() {
        Target::Node(n) => Ok(n),
        _ => unreachable!("an entry's target"),
    }
}
