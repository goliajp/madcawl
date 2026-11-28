//! The window's Performance: the time since the time origin, coarsened
//! to 100 microseconds as the High Resolution Time Standard has it for
//! a context that is not cross-origin isolated, the Performance
//! Timeline's entry getters, and User Timing's marks and measures
//! (`user_timing.rs` keeps them).

use madcawl_js::{Engine, ErrorKind, Owned};
use madcawl_str::DomString;

use crate::convert::{Any, Thrown, array_of, throw, throw_dom};
use crate::dict::{convert, dictionary, got, member};
use crate::host::DomHost;
use crate::side::{SideData, SideRef};
use crate::user_timing::{EntryKind, EntryState};

/// Milliseconds `ms` floored to 100 microseconds.
pub(crate) fn coarsen(ms: f64) -> f64 {
    (ms * 10.0).floor() / 10.0
}

pub(crate) fn now<E: Engine>(_: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<f64, Thrown> {
    Ok(coarsen(h.now_ms()))
}

pub(crate) fn time_origin<E: Engine>(_: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<f64, Thrown> {
    Ok(coarsen(h.time_origin_ms))
}

fn list<E: Engine>(e: &mut E, h: &mut DomHost<E>, entries: Vec<SideRef>) -> Result<Any<E>, Thrown> {
    let items = entries.into_iter().map(|r| h.wrap_side(e, r)).collect();
    Ok(Any(array_of(e, h, items)))
}

pub(crate) fn get_entries<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<Any<E>, Thrown> {
    let entries = h.timeline_entries(None, None);
    list(e, h, entries)
}

pub(crate) fn get_entries_by_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: SideRef, ty: DomString) -> Result<Any<E>, Thrown> {
    let entries = EntryKind::of(&ty).map_or_else(Vec::new, |k| h.timeline_entries(Some(k), None));
    list(e, h, entries)
}

pub(crate) fn get_entries_by_name<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    _: SideRef,
    name: DomString,
    ty: Option<DomString>,
) -> Result<Any<E>, Thrown> {
    let entries = match ty.as_ref().map(EntryKind::of) {
        Some(None) => Vec::new(),
        Some(Some(k)) => h.timeline_entries(Some(k), Some(&name)),
        None => h.timeline_entries(None, Some(&name)),
    };
    list(e, h, entries)
}

/// The attributes of the legacy PerformanceTiming interface: names a
/// mark may not take, and that a measure reads as navigation times.
const TIMING_NAMES: [&str; 21] = [
    "navigationStart", "unloadEventStart", "unloadEventEnd", "redirectStart", "redirectEnd", "fetchStart",
    "domainLookupStart", "domainLookupEnd", "connectStart", "connectEnd", "secureConnectionStart", "requestStart",
    "responseStart", "responseEnd", "domLoading", "domInteractive", "domContentLoadedEventStart",
    "domContentLoadedEventEnd", "domComplete", "loadEventStart", "loadEventEnd",
];

pub(super) fn timing_name(name: &DomString) -> Option<&'static str> {
    TIMING_NAMES.into_iter().find(|n| *name == DomString::from_wtf8(n.as_bytes()))
}

/// A `DOMHighResTimeStamp`, a restricted double: a TypeError for one
/// that is not finite.
pub(super) fn timestamp<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value) -> Result<f64, Thrown> {
    let n = e.to_number(h, v).ok_or(Thrown)?;
    if !n.is_finite() {
        return Err(throw(e, ErrorKind::Type, "a timestamp is not finite"));
    }
    Ok(n)
}

/// `detail` structured-cloned into the window's realm; null for none.
pub(super) fn cloned_detail<E: Engine>(e: &mut E, h: &mut DomHost<E>, detail: Option<Owned<E::Value>>) -> Result<Option<Owned<E::Value>>, Thrown> {
    let Some(d) = detail else { return Ok(None) };
    let realm = h.realm;
    let c = e.clone_value(h, realm, d.get());
    e.release(d);
    match c {
        Some(c) => got::<E>(c).map(Some),
        None => Err(throw_dom(e, h, "DataCloneError", "the detail cannot be cloned")),
    }
}

/// A new entry, unbuffered, carrying `detail`.
pub(super) fn entry<E: Engine>(e: &mut E, h: &mut DomHost<E>, s: EntryState, detail: Option<Owned<E::Value>>) -> SideRef {
    let r = h.sides.add(SideData::Entry(Box::new(s)));
    if let Some(d) = detail {
        h.set_detail(e, r, d.get());
        e.release(d);
    }
    r
}

/// The PerformanceMark constructor's steps: a mark of `name`, unbuffered.
pub(crate) fn new_mark<E: Engine>(e: &mut E, h: &mut DomHost<E>, name: DomString, options: E::Value) -> Result<SideRef, Thrown> {
    if timing_name(&name).is_some() {
        return Err(throw_dom(e, h, "SyntaxError", "a mark may not take the name of a navigation timing"));
    }
    let dict = dictionary(e, options, "the mark options")?;
    // dictionary members are read in the order of their names
    let mut detail = match dict {
        Some(d) => member(e, h, d, "detail")?,
        None => None,
    };
    let start = match dict {
        Some(d) => convert(e, h, d, "startTime", timestamp),
        None => Ok(None),
    };
    let start = match start {
        Ok(Some(s)) if s < 0.0 => Err(throw(e, ErrorKind::Type, "a mark's start time is negative")),
        Ok(s) => Ok(s.unwrap_or_else(|| coarsen(h.now_ms()))),
        Err(t) => Err(t),
    };
    let start = start.map_err(|t| release_with(e, detail.take(), t))?;
    let detail = cloned_detail(e, h, detail)?;
    Ok(entry(e, h, EntryState { name, kind: EntryKind::Mark, start, duration: 0.0 }, detail))
}

pub(super) fn release_with<E: Engine>(e: &mut E, v: Option<Owned<E::Value>>, t: Thrown) -> Thrown {
    if let Some(v) = v {
        e.release(v);
    }
    t
}

/// Wrap and buffer the new entry `r`.
pub(super) fn buffered<E: Engine>(e: &mut E, h: &mut DomHost<E>, r: SideRef) -> SideRef {
    let w = h.wrap_side(e, r);
    h.buffer_entry(e, r, w.get());
    e.release(w);
    r
}

pub(crate) fn mark<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: SideRef, name: DomString, options: E::Value) -> Result<SideRef, Thrown> {
    let r = new_mark(e, h, name, options)?;
    Ok(buffered(e, h, r))
}

pub(crate) fn clear_marks<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: SideRef, name: Option<DomString>) -> Result<(), Thrown> {
    h.clear_entries(e, EntryKind::Mark, name.as_ref());
    Ok(())
}

pub(crate) fn clear_measures<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: SideRef, name: Option<DomString>) -> Result<(), Thrown> {
    h.clear_entries(e, EntryKind::Measure, name.as_ref());
    Ok(())
}

pub(crate) use super::performance_measure::measure;

#[cfg(test)]
mod tests {
    #[test]
    fn time_is_floored_to_a_tenth_of_a_millisecond() {
        assert_eq!(super::coarsen(12.3456), 12.3);
        assert_eq!(super::coarsen(0.09), 0.0);
        assert_eq!(super::coarsen(1_800_000_000_123.47), 1_800_000_000_123.4);
    }
}
