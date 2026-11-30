//! The window's Screen: a windowless page's screen is its viewport
//! (`media.rs`), so it has no other area, and its depth is the 24 bits
//! every engine reports.

use madcawl_js::Engine;

use crate::convert::Thrown;
use crate::host::DomHost;
use crate::side::SideRef;

/// The bits per pixel `colorDepth` and `pixelDepth` report.
const DEPTH: u32 = 24;

/// A viewport length in whole CSS pixels.
pub(crate) fn whole(v: f64) -> u32 {
    v.round().clamp(0.0, f64::from(i32::MAX)) as u32
}

pub(crate) fn avail_width<E: Engine>(_: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<u32, Thrown> {
    Ok(whole(h.media.device.width))
}

pub(crate) fn avail_height<E: Engine>(_: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<u32, Thrown> {
    Ok(whole(h.media.device.height))
}

pub(crate) fn width<E: Engine>(_: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<u32, Thrown> {
    Ok(whole(h.media.device.width))
}

pub(crate) fn height<E: Engine>(_: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<u32, Thrown> {
    Ok(whole(h.media.device.height))
}

pub(crate) fn color_depth<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<u32, Thrown> {
    Ok(DEPTH)
}

pub(crate) fn pixel_depth<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<u32, Thrown> {
    Ok(DEPTH)
}
