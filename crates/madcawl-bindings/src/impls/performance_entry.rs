//! The Performance Timeline's PerformanceEntry, and User Timing's
//! PerformanceMark and PerformanceMeasure over it: what an entry of the
//! timeline (`user_timing.rs`) reads, its detail kept as CustomEvent's
//! is (`details`).

use madcawl_js::{Engine, Key, Member};
use madcawl_str::DomString;

use crate::convert::{Any, Thrown};
use crate::host::DomHost;
use crate::side::SideRef;

pub(crate) fn name<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    Ok(h.entry(this).name.clone())
}

pub(crate) fn entry_type<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    Ok(DomString::from_wtf8(h.entry(this).kind.name().as_bytes()))
}

pub(crate) fn start_time<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    Ok(h.entry(this).start)
}

pub(crate) fn duration<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    Ok(h.entry(this).duration)
}

/// The default toJSON: an object of the four attributes.
pub(crate) fn to_json<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    let obj = e.new_object(h.realm);
    let s = h.entry(this);
    let (name, ty, start, duration) = (s.name.clone(), s.kind.name(), s.start, s.duration);
    let name = e.string(name);
    let ty = e.string(DomString::from_wtf8(ty.as_bytes()));
    let fields = [("name", name.get()), ("entryType", ty.get()), ("startTime", E::number(start)), ("duration", E::number(duration))];
    // a setter page script put on Object.prototype may throw
    let ok = fields.into_iter().all(|(k, v)| e.set(h, obj.get(), Key::Str(&DomString::from_latin1(k.as_bytes())), v));
    e.release(name);
    e.release(ty);
    if !ok {
        e.release(obj);
        return Err(Thrown);
    }
    Ok(Any(obj))
}

pub(crate) fn detail<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    let v = h.details.get(&this).and_then(Member::get).unwrap_or_else(E::null);
    Ok(Any(e.retain(v)))
}
