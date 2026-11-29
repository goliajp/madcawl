//! The HTML Standard's Storage over the host's areas (`storage.rs`).

use madcawl_js::Engine;
use madcawl_str::DomString;

use super::attributes::Names;
use crate::convert::{Thrown, throw_dom};
use crate::host::DomHost;
use crate::side::{SideData, SideRef};
use crate::storage::{Area, Full};

fn area<E: Engine>(h: &mut DomHost<E>, this: SideRef) -> &mut Area {
    let SideData::Storage(k) = h.sides.get(this).data else { unreachable!("a Storage's side object") };
    h.nav.storage.area(k)
}

pub(crate) fn length<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<u32, Thrown> {
    Ok(u32::try_from(area(h, this).len()).expect("fewer items than the quota has code units"))
}

pub(crate) fn key<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, index: u32) -> Result<Option<DomString>, Thrown> {
    Ok(area(h, this).key(index as usize).cloned())
}

pub(crate) fn get_item<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, key: DomString) -> Result<Option<DomString>, Thrown> {
    Ok(area(h, this).get(&key).cloned())
}

pub(crate) fn set_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, key: DomString, value: DomString) -> Result<(), Thrown> {
    match area(h, this).set(key, value) {
        Ok(()) => Ok(()),
        Err(Full) => Err(throw_dom(e, h, "QuotaExceededError", "the storage area is full")),
    }
}

pub(crate) fn remove_item<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, key: DomString) -> Result<(), Thrown> {
    area(h, this).remove(&key);
    Ok(())
}

pub(crate) fn clear<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<(), Thrown> {
    area(h, this).clear();
    Ok(())
}

pub(crate) fn supported_names<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Names, Thrown> {
    Ok(Names(area(h, this).keys().cloned().collect()))
}

/// A name the prototype chain has the engine does not ask for: the map
/// is not `[LegacyOverrideBuiltIns]`.
pub(crate) fn named_get<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, name: DomString) -> Result<Option<DomString>, Thrown> {
    Ok(area(h, this).get(&name).cloned())
}

pub(crate) fn named_set<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, name: DomString, value: DomString) -> Result<(), Thrown> {
    set_item(e, h, this, name, value)
}

/// False when there was no such item.
pub(crate) fn named_delete<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, name: DomString) -> Result<bool, Thrown> {
    Ok(area(h, this).remove(&name))
}
