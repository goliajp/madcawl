//! The HTML Standard's DOMStringMap, an element's `dataset`: a live view
//! of its `data-*` attributes, each named by the rest of its name with
//! every hyphen before an ASCII lower case letter dropped and the letter
//! upper-cased (`data-foo-bar` is `fooBar`).

use madcawl_dom::NodeId;
use madcawl_html::AttrNamespace;
use madcawl_js::Engine;
use madcawl_str::DomString;

use crate::convert::{Thrown, throw_dom};
use crate::host::DomHost;
use super::attributes::Names;
use crate::side::SideRef;

fn element<E: Engine>(h: &DomHost<E>, this: SideRef) -> NodeId {
    h.owning_element(this).expect("a dataset's element")
}

/// The property name of attribute `local`, if it is a `data-*` one
/// without an ASCII upper case letter.
fn property_name(local: &[u8]) -> Option<Vec<u8>> {
    let rest = local.strip_prefix(b"data-")?;
    if rest.iter().any(u8::is_ascii_uppercase) {
        return None;
    }
    let mut out = Vec::with_capacity(rest.len());
    let mut i = 0;
    while i < rest.len() {
        match rest.get(i + 1) {
            Some(&c) if rest[i] == b'-' && c.is_ascii_lowercase() => {
                out.push(c.to_ascii_uppercase());
                i += 2;
            }
            _ => {
                out.push(rest[i]);
                i += 1;
            }
        }
    }
    Some(out)
}

/// The attribute name of property `name`: `data-`, then each ASCII upper
/// case letter as a hyphen and the letter lower-cased.
fn attribute_name(name: &[u8]) -> Vec<u8> {
    let mut out = b"data-".to_vec();
    for &c in name {
        if c.is_ascii_uppercase() {
            out.extend([b'-', c.to_ascii_lowercase()]);
        } else {
            out.push(c);
        }
    }
    out
}

fn bytes(s: &DomString) -> Vec<u8> {
    let mut b = Vec::new();
    s.write_wtf8(&mut b);
    b
}

/// The element's name-value pairs, in the order of its attributes.
fn pairs<E: Engine>(h: &DomHost<E>, el: NodeId) -> impl Iterator<Item = (Vec<u8>, &DomString)> + '_ {
    h.dom
        .attributes(el)
        .filter(|a| a.ns == AttrNamespace::None && a.prefix.is_none())
        .filter_map(|a| property_name(&bytes(&a.local.to_dom_string())).map(|n| (n, a.value)))
}

pub(crate) fn supported_names<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Names, Thrown> {
    let el = element(h, this);
    Ok(Names(pairs(h, el).map(|(n, _)| DomString::from_wtf8(&n)).collect()))
}

pub(crate) fn named_get<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, name: DomString) -> Result<Option<DomString>, Thrown> {
    let el = element(h, this);
    let name = bytes(&name);
    Ok(pairs(h, el).find(|(n, _)| *n == name).map(|(_, v)| v.clone()))
}

pub(crate) fn named_set<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, name: DomString, value: DomString) -> Result<(), Thrown> {
    let n = bytes(&name);
    if n.windows(2).any(|w| w[0] == b'-' && w[1].is_ascii_lowercase()) {
        return Err(throw_dom(e, h, "SyntaxError", "a dataset name has a hyphen before a lower case letter"));
    }
    let el = element(h, this);
    super::attributes::set_attribute(e, h, el, DomString::from_wtf8(&attribute_name(&n)), value)
}

/// False, deleting nothing, when `name` is no supported property name.
pub(crate) fn named_delete<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, name: DomString) -> Result<bool, Thrown> {
    if named_get(e, h, this, name.clone())?.is_none() {
        return Ok(false);
    }
    let el = element(h, this);
    super::attributes::remove_attribute(e, h, el, DomString::from_wtf8(&attribute_name(&bytes(&name))))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{attribute_name, property_name};

    #[test]
    fn names_map_both_ways_as_the_standard_has_it() {
        let p = |s: &str| property_name(s.as_bytes()).map(|v| String::from_utf8(v).unwrap());
        assert_eq!(p("data-foo-bar").as_deref(), Some("fooBar"));
        assert_eq!(p("data-").as_deref(), Some(""));
        assert_eq!(p("data--x").as_deref(), Some("X"));
        assert_eq!(p("data-a-").as_deref(), Some("a-"));
        assert_eq!(p("data-a-1").as_deref(), Some("a-1"));
        assert_eq!(p("data-\u{e9}-\u{e9}").as_deref(), Some("\u{e9}-\u{e9}"));
        assert_eq!(p("data-Foo"), None);
        assert_eq!(p("datafoo"), None);
        assert_eq!(String::from_utf8(attribute_name(b"fooBarB")).unwrap(), "data-foo-bar-b");
        assert_eq!(String::from_utf8(attribute_name(b"a-1")).unwrap(), "data-a-1");
    }
}
