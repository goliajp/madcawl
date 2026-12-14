use madcawl_dom::{ContentType, Dom, NodeId};
use madcawl_js::Engine;
use madcawl_str::{Atom, DomString};

use crate::convert::Thrown;
use crate::host::DomHost;

pub(crate) use super::collections::{
    child_element_count, children, first_element_child, get_elements_by_class_name, get_elements_by_tag_name,
    last_element_child, next_element_sibling, previous_element_sibling,
};
pub(crate) use super::attributes::{
    attributes, class_name, get_attribute, get_attribute_names, get_attribute_node, get_attribute_node_ns, has_attribute,
    has_attributes, remove_attribute, remove_attribute_node, set_attribute, set_attribute_node, set_attribute_node_ns,
    set_class_name, set_id, toggle_attribute,
};
pub(crate) use super::attributes_ns::{get_attribute_ns, has_attribute_ns, remove_attribute_ns, set_attribute_ns};
pub(crate) use super::element_geometry::{
    client_height, client_left, client_top, client_width, get_bounding_client_rect, get_client_rects, scroll_height, scroll_left, scroll_top,
    scroll_width, set_scroll_left, set_scroll_top,
};
pub(crate) use super::markup::{inner_html, outer_html, set_inner_html, set_outer_html};
pub(crate) use super::parent::{append, closest, matches, matches as webkit_matches_selector, prepend, query_selector, query_selector_all};

/// The element's `classList`: the same object while the element lives.
pub(crate) fn class_list<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<crate::side::SideRef, Thrown> {
    Ok(h.token_list(this))
}

/// `el.classList = v`, forwarded to the list's `value`.
pub(crate) fn set_class_list<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, v: DomString) -> Result<(), Thrown> {
    let r = h.token_list(this);
    super::dom_token_list::set_value(e, h, r, v)
}

/// The element's `dataset`: the same object while the element lives.
pub(crate) fn dataset<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<crate::side::SideRef, Thrown> {
    Ok(h.string_map(this))
}

/// The element's `style`: the same object while the element lives.
pub(crate) fn style<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<crate::side::SideRef, Thrown> {
    h.define_css_properties(e);
    Ok(h.style_declaration(this))
}

/// `el.style = v`, forwarded to the declaration's `cssText`.
pub(crate) fn set_style<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, v: DomString) -> Result<(), Thrown> {
    h.define_css_properties(e);
    let r = h.style_declaration(this);
    super::css_style_declaration::set_css_text(e, h, r, v)
}

/// Whether element `el` takes HTML's case rules: it is in the HTML
/// namespace and its node document is an HTML document.
pub(crate) fn html_cased(dom: &Dom, el: NodeId) -> bool {
    dom.in_html_namespace(el) && dom.content_type(dom.owner_document(el)) == ContentType::Html
}

/// The qualified name, in ASCII upper case for an HTML element in an
/// HTML document.
pub(crate) fn html_upper(dom: &Dom, el: NodeId) -> DomString {
    let mut b = Vec::new();
    dom.write_qualified_name(el, &mut b);
    if html_cased(dom, el) {
        b.make_ascii_uppercase();
    }
    DomString::from_wtf8(&b)
}

fn atom_string(a: Option<Atom>) -> DomString {
    a.map_or_else(DomString::empty, Atom::to_dom_string)
}

pub(crate) fn namespace_uri<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<DomString>, Thrown> {
    Ok(h.dom.namespace_url(this))
}

pub(crate) fn prefix<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<DomString>, Thrown> {
    Ok(h.dom.prefix(this).map(Atom::to_dom_string))
}

pub(crate) fn local_name<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<DomString, Thrown> {
    Ok(atom_string(h.dom.local_name(this)))
}

pub(crate) fn tag_name<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<DomString, Thrown> {
    Ok(html_upper(&h.dom, this))
}

pub(crate) fn id<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<DomString, Thrown> {
    Ok(atom_string(h.dom.element_id(this)))
}

pub(crate) fn remove<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<(), Thrown> {
    if h.dom.parent(this).is_some() {
        h.dom.remove_node(this);
    }
    Ok(())
}
