//! Element's and Document's members that take an attribute by namespace
//! and name. The DOM keeps attributes in no namespace and
//! in the XLink, XML and XMLNS namespaces, and prefixes that are static
//! atoms; asking for any other is a NotSupportedError.

use madcawl_dom::NodeId;
use madcawl_html::AttrNamespace;
use madcawl_js::Engine;
use madcawl_str::{Atom, DomString};

use super::attributes::{find_ns, full, namespace, set, take_off};
use super::names::{Extracted, valid_attribute_local_name, validate_and_extract};
use crate::convert::{Thrown, throw_dom};
use crate::host::DomHost;
use crate::side::SideRef;

/// The namespace and prefix of `x` as the DOM keeps them.
fn kept<E: Engine>(e: &mut E, h: &mut DomHost<E>, x: &Extracted) -> Result<(AttrNamespace, Option<Atom>), Thrown> {
    let ns = namespace(x.ns.clone());
    let prefix = match &x.prefix {
        None => Some(None),
        Some(p) => Atom::lookup_static(p).filter(|a| a.index() < u32::from(u16::MAX)).map(Some),
    };
    match (ns, prefix) {
        (Some(ns), Some(prefix)) => Ok((ns, prefix)),
        _ => Err(throw_dom(e, h, "NotSupportedError", "only attributes in no namespace or the XLink, XML and XMLNS namespaces, with a known prefix, are kept")),
    }
}

pub(crate) fn get_attribute_ns<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId, ns: Option<DomString>, local: DomString) -> Result<Option<DomString>, Thrown> {
    Ok(find_ns(h, this, ns, &local).and_then(|k| h.dom.attributes(this).nth(k)).map(|a| a.value.clone()))
}

pub(crate) fn has_attribute_ns<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId, ns: Option<DomString>, local: DomString) -> Result<bool, Thrown> {
    Ok(find_ns(h, this, ns, &local).is_some())
}

pub(crate) fn remove_attribute_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, ns: Option<DomString>, local: DomString) -> Result<(), Thrown> {
    if let Some(k) = find_ns(h, this, ns, &local) {
        take_off(e, h, this, k);
    }
    Ok(())
}

/// `setAttributeNS`: the attribute of that namespace and local name gets
/// the value, keeping its prefix, or one is added after the others.
pub(crate) fn set_attribute_ns<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    this: NodeId,
    ns: Option<DomString>,
    name: DomString,
    value: DomString,
) -> Result<(), Thrown> {
    let x = validate_and_extract(e, h, ns, &name, valid_attribute_local_name)?;
    let (ns, prefix) = kept(e, h, &x)?;
    let local = h.names.hold(&x.local);
    if ns == AttrNamespace::None {
        return set(e, h, this, local, &value);
    }
    let mut v = Vec::new();
    value.write_wtf8(&mut v);
    let at = h.dom.attributes(this).position(|a| a.ns == ns && a.local == local);
    let done = match at {
        Some(k) => {
            let keep = h.dom.attributes(this).nth(k).expect("the attribute found").prefix;
            let done = h.dom.set_attribute_at(this, k, keep, &v);
            super::html_element::attribute_changed_at(h, this, k);
            done
        }
        None => {
            let done = h.dom.add_attribute(this, ns, prefix, local, &v);
            super::html_element::attribute_changed(h, this, ns, local);
            done
        }
    };
    if !done {
        return Err(full(e, h));
    }
    Ok(())
}

/// `createAttributeNS`: an `Attr` on no element.
pub(crate) fn create_attribute_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, ns: Option<DomString>, name: DomString) -> Result<SideRef, Thrown> {
    let x = validate_and_extract(e, h, ns, &name, valid_attribute_local_name)?;
    let (ns, prefix) = kept(e, h, &x)?;
    let local = h.names.hold(&x.local);
    Ok(h.loose_attr_ns(this, ns, prefix, local))
}
