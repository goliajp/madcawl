//! The MediaQueryListEvent interface: the `change` a media query list
//! gets, with its list and whether it now matches.

use madcawl_js::Engine;
use madcawl_str::DomString;

use crate::convert::{Thrown, dom_string};
use crate::dict::{convert, dictionary};
use crate::event_kinds::Extra;
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

pub(crate) fn constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, ty: DomString, init: E::Value) -> Result<SideRef, Thrown> {
    let (r, _) = super::event::make(e, h, ty, init, false)?;
    let (mut matches, mut media) = (false, DomString::empty());
    if let Some(d) = dictionary(e, init, "the media query list event's options")? {
        matches = convert(e, h, d, "matches", |e, _, v| Ok(e.to_boolean(v)))?.unwrap_or(false);
        media = convert(e, h, d, "media", dom_string)?.unwrap_or_else(DomString::empty);
    }
    h.event_mut(r).extra = Extra::Media { media, matches };
    Ok(r)
}

fn parts<E: Engine>(h: &DomHost<E>, r: SideRef) -> (&DomString, bool) {
    match &h.sides.get(r).data {
        SideData::Event(ev) => match &ev.extra {
            Extra::Media { media, matches } => (media, *matches),
            _ => unreachable!("a media query list event"),
        },
        _ => unreachable!("an event's side object"),
    }
}

pub(crate) fn media<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    Ok(parts(h, this).0.clone())
}

pub(crate) fn matches<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<bool, Thrown> {
    Ok(parts(h, this).1)
}
