//! The DOM Standard's MutationObserver (`mutation.rs`): its callback is a
//! member of the observer (`details`); `observe` reads the
//! MutationObserverInit dictionary and checks it as the standard does.

use madcawl_dom::NodeId;
use madcawl_js::{Engine, ErrorKind, ValueKind};
use madcawl_str::DomString;

use crate::convert::{Any, Thrown, array_of, throw};
use crate::dict::{Flow, convert, for_each_item, is_object, iterator_method};
use crate::host::DomHost;
use crate::mutation::{MutationSide, Options};
use crate::side::{SideData, SideRef};

/// The most names an `attributeFilter` may list; a longer one is refused.
const MAX_FILTER: usize = 4096;

pub(crate) fn constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, callback: E::Value) -> Result<SideRef, Thrown> {
    if !e.is_callable(callback) {
        return Err(throw(e, ErrorKind::Type, "the MutationObserver callback is not a function"));
    }
    h.mutations.made += 1;
    let r = h.sides.add(SideData::Mutation(Box::new(MutationSide::Observer(Vec::new(), h.mutations.made))));
    h.set_value(e, r, callback);
    Ok(r)
}

/// A `sequence<DOMString>` from the iterable `v`, by Web IDL's iterator
/// protocol.
fn names<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value) -> Result<Vec<DomString>, Thrown> {
    if !is_object(e, v) {
        return Err(throw(e, ErrorKind::Type, "attributeFilter is not a sequence"));
    }
    let Some(method) = iterator_method(e, h, v)? else { return Err(throw(e, ErrorKind::Type, "attributeFilter is not iterable")) };
    let mut out = Vec::new();
    let r = for_each_item(e, h, v, method.get(), |e, h, item| {
        if out.len() == MAX_FILTER {
            return Err(throw(e, ErrorKind::Type, "attributeFilter lists more than 4096 names"));
        }
        out.push(e.to_string(h, item).ok_or(Thrown)?);
        Ok(Flow::Next)
    });
    e.release(method);
    r.map(|()| out)
}

/// The dictionary's members in lexicographic order, as Web IDL converts
/// them, then the standard's checks.
fn options<E: Engine>(e: &mut E, h: &mut DomHost<E>, init: E::Value) -> Result<Options, Thrown> {
    match e.kind(init) {
        ValueKind::Undefined | ValueKind::Null | ValueKind::Object | ValueKind::Function => {}
        _ => return Err(throw(e, ErrorKind::Type, "the observe options are not a dictionary")),
    }
    let given = !matches!(e.kind(init), ValueKind::Undefined | ValueKind::Null);
    let flag = |e: &mut E, h: &mut DomHost<E>, name: &str| -> Result<Option<bool>, Thrown> {
        if !given {
            return Ok(None);
        }
        convert(e, h, init, name, |e, _, v| Ok(e.to_boolean(v)))
    };
    let filter = if given { convert(e, h, init, "attributeFilter", names)? } else { None };
    let attribute_old = flag(e, h, "attributeOldValue")?;
    let attributes = flag(e, h, "attributes")?;
    let character_data = flag(e, h, "characterData")?;
    let character_data_old = flag(e, h, "characterDataOldValue")?;
    let child_list = flag(e, h, "childList")?.unwrap_or(false);
    let subtree = flag(e, h, "subtree")?.unwrap_or(false);
    let attributes = attributes.unwrap_or(attribute_old.is_some() || filter.is_some());
    let character_data = character_data.unwrap_or(character_data_old.is_some());
    let (attribute_old, character_data_old) = (attribute_old.unwrap_or(false), character_data_old.unwrap_or(false));
    let problem = if !child_list && !attributes && !character_data {
        Some("the options observe none of childList, attributes and characterData")
    } else if attribute_old && !attributes {
        Some("attributeOldValue needs attributes")
    } else if filter.is_some() && !attributes {
        Some("attributeFilter needs attributes")
    } else if character_data_old && !character_data {
        Some("characterDataOldValue needs characterData")
    } else {
        None
    };
    if let Some(p) = problem {
        return Err(throw(e, ErrorKind::Type, p));
    }
    Ok(Options { child_list, attributes, character_data, subtree, attribute_old, character_data_old, filter })
}

pub(crate) fn observe<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, target: NodeId, init: E::Value) -> Result<(), Thrown> {
    let o = options(e, h, init)?;
    h.register_observer(e, this, target, o);
    Ok(())
}

pub(crate) fn disconnect<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<(), Thrown> {
    h.disconnect_observer(e, this);
    Ok(())
}

pub(crate) fn take_records<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    h.queue_mutation_records(e);
    let records = h.take_queue(this);
    let items = records
        .into_iter()
        .map(|rec| {
            let s = h.sides.add(SideData::Mutation(Box::new(MutationSide::Record(rec, None, None))));
            h.wrap_side(e, s)
        })
        .collect();
    Ok(Any(array_of(e, h, items)))
}
