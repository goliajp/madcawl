use madcawl_js::Engine;
use madcawl_str::Atom;

use crate::convert::{Thrown, throw_dom};
use crate::event::Target;
use crate::host::DomHost;
use crate::listeners::options;
use crate::side::SideRef;

pub(crate) fn add_event_listener<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    this: Target,
    ty: Atom,
    callback: Option<E::Value>,
    opts: E::Value,
) -> Result<(), Thrown> {
    let o = options(e, h, opts, true)?;
    if let Some(cb) = callback {
        crate::listeners::add(e, h, this, ty, cb, &o);
    }
    Ok(())
}

pub(crate) fn remove_event_listener<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    this: Target,
    ty: Atom,
    callback: Option<E::Value>,
    opts: E::Value,
) -> Result<(), Thrown> {
    let o = options(e, h, opts, false)?;
    if let Some(cb) = callback {
        h.remove_listener(e, this, ty, o.capture, cb);
    }
    Ok(())
}

/// `dispatchEvent`: the event is untrusted from now on, once the
/// dispatch's own check passed, so that an event still being dispatched
/// throws and keeps its isTrusted.
pub(crate) fn dispatch_event<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: Target, event: SideRef) -> Result<bool, Thrown> {
    let ev = h.event(event);
    if ev.dispatching || !ev.initialized {
        return Err(throw_dom(e, h, "InvalidStateError", "the event is being dispatched or was not initialized"));
    }
    h.event_mut(event).trusted = false;
    h.dispatch(e, event, this)
}

/// `new EventTarget()`: an object with listeners and no more.
pub(crate) fn constructor<E: Engine>(_: &mut E, h: &mut DomHost<E>) -> Result<SideRef, Thrown> {
    Ok(h.sides.add(crate::side::SideData::Target))
}
