//! The MediaQueryList interface (`media.rs` has the lists).

use madcawl_js::Engine;
use madcawl_str::{DomString, atom};

use crate::convert::{Any, Thrown};
use crate::event::Target;
use crate::host::DomHost;
use crate::listeners::Options;
use crate::side::SideRef;

pub(crate) fn media<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    Ok(DomString::from_wtf8(h.media_list(this).media.as_bytes()))
}

pub(crate) fn matches<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<bool, Thrown> {
    Ok(crate::media::evaluate(&h.media_list(this).media, &h.media.device))
}

pub(crate) fn add_listener<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, callback: Option<E::Value>) -> Result<(), Thrown> {
    if let Some(cb) = callback {
        let o = Options { capture: false, once: false, passive: None, signal: None };
        crate::listeners::add(e, h, Target::Side(this), atom!("change"), cb, &o);
    }
    Ok(())
}

pub(crate) fn remove_listener<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, callback: Option<E::Value>) -> Result<(), Thrown> {
    if let Some(cb) = callback {
        h.remove_listener(e, Target::Side(this), atom!("change"), false, cb);
    }
    Ok(())
}

pub(crate) fn onchange<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    Ok(Any(h.event_handler(e, Target::Side(this), atom!("change"))))
}

pub(crate) fn set_onchange<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, value: Option<E::Value>) -> Result<(), Thrown> {
    h.set_event_handler(e, Target::Side(this), atom!("change"), value);
    Ok(())
}
