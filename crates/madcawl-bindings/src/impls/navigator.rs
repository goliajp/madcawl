//! The window's Navigator (`cookie.rs` decides cookieEnabled).

use madcawl_js::Engine;

use crate::convert::Thrown;
use crate::host::DomHost;
use crate::side::SideRef;

pub(crate) fn cookie_enabled<E: Engine>(_: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<bool, Thrown> {
    Ok(h.cookie_enabled())
}
