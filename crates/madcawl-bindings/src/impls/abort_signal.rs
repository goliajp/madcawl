//! The AbortSignal interface's members (`abort.rs` has the signal).

use madcawl_js::Engine;
use madcawl_str::atom;

use crate::convert::{Any, Thrown, throw};
use crate::dict::{Flow, for_each_item, is_object, iterator_method};
use crate::event::Target;
use crate::host::DomHost;
use crate::side::SideRef;

/// `AbortSignal.abort(reason)`: a signal aborted already.
pub(crate) fn abort<E: Engine>(e: &mut E, h: &mut DomHost<E>, reason: E::Value) -> Result<SideRef, Thrown> {
    let reason = (reason != E::undefined()).then_some(reason);
    Ok(h.aborted_signal(e, reason))
}

pub(crate) fn timeout<E: Engine>(e: &mut E, h: &mut DomHost<E>, ms: u64) -> Result<SideRef, Thrown> {
    let realm = h.caller_realm(e)?;
    let w = h.window_of_realm(realm).expect("a live window's realm");
    Ok(h.timeout_signal(e, ms, w))
}

/// `AbortSignal.any(signals)`: `signals` read as a sequence of
/// AbortSignal, each held while the rest are read (reading may run
/// script).
pub(crate) fn any<E: Engine>(e: &mut E, h: &mut DomHost<E>, signals: E::Value) -> Result<SideRef, Thrown> {
    let method = if is_object(e, signals) { iterator_method(e, h, signals)? } else { None };
    let Some(method) = method else { return Err(throw(e, madcawl_js::ErrorKind::Type, "the signals are not a sequence")) };
    let mut held = Vec::new();
    let r = for_each_item(e, h, signals, method.get(), |e, h, item| {
        let Some(obj) = e.host_of(item, &crate::generated::AbortSignalClass::<E>::DEF) else {
            return Err(throw(e, madcawl_js::ErrorKind::Type, "an item is not an AbortSignal"));
        };
        let s = h.sides.of(obj).expect("a live signal");
        held.push(h.hold_target(Target::Side(s)));
        Ok(Flow::Next)
    });
    e.release(method);
    let list: Vec<SideRef> = held.iter().map(|x| match x.target() {
        Target::Side(s) => s,
        _ => unreachable!("a signal"),
    }).collect();
    let out = r.map(|()| h.any_signal(e, &list));
    for x in held {
        h.let_go_held(x);
    }
    out
}

pub(crate) fn aborted<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<bool, Thrown> {
    Ok(h.signal(this).aborted)
}

pub(crate) fn reason<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    Ok(Any(h.reason(e, this)))
}

pub(crate) fn throw_if_aborted<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<(), Thrown> {
    if !h.signal(this).aborted {
        return Ok(());
    }
    let reason = h.reason(e, this);
    let _sentinel = e.throw(reason).into_raw();
    Err(Thrown)
}

pub(crate) fn onabort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    Ok(Any(h.event_handler(e, Target::Side(this), atom!("abort"))))
}

pub(crate) fn set_onabort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, value: Option<E::Value>) -> Result<(), Thrown> {
    h.set_event_handler(e, Target::Side(this), atom!("abort"), value);
    Ok(())
}
