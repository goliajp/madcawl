//! A document's `implementation`: document type nodes of the document,
//! and new documents with no browsing context, an XML document from
//! `createDocument`, an HTML one from `createHTMLDocument`.

use madcawl_dom::{ContentType, NodeId};
use madcawl_html::Namespace;
use madcawl_js::{Engine, ValueKind};
use madcawl_str::DomString;

use super::document::full;
use crate::convert::{self as cv, Thrown, throw_dom};
use crate::event::Held;
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

/// The implementation's associated document.
fn document<E: Engine>(h: &DomHost<E>, this: SideRef) -> NodeId {
    match &h.sides.get(this).data {
        SideData::Implementation(Held::Node(n)) => n.id(),
        _ => unreachable!("a DOMImplementation holds its document"),
    }
}

/// A document type node of the associated document; a name with ASCII
/// whitespace, NUL or `>` is not a valid doctype name.
pub(crate) fn create_document_type<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    this: SideRef,
    name: DomString,
    public_id: DomString,
    system_id: DomString,
) -> Result<NodeId, Thrown> {
    if name.units().any(|u| matches!(u, 0x09 | 0x0A | 0x0C | 0x0D | 0x20 | 0x00 | 0x3E)) {
        return Err(throw_dom(e, h, "InvalidCharacterError", "not a valid doctype name"));
    }
    let doc = document(h, this);
    h.dom.in_document(doc, |d| d.new_doctype([name, public_id, system_id])).ok_or_else(|| full(e, h))
}

/// An XML document, its content type by `namespace`: `doctype` and
/// then an element named `name` (when not empty) appended, as
/// `createElementNS` makes one.
pub(crate) fn create_document<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    _this: SideRef,
    namespace: Option<DomString>,
    name: DomString,
    doctype: E::Value,
) -> Result<NodeId, Thrown> {
    let doctype = cv::node_or_null(e, h, doctype, &crate::generated::DocumentTypeClass::<E>::DEF)?;
    let is = |n: Namespace| namespace.as_ref().is_some_and(|s| s.eq_str(n.url()));
    let ty = if is(Namespace::Html) {
        ContentType::Xhtml
    } else if is(Namespace::Svg) {
        ContentType::Svg
    } else {
        ContentType::Xml
    };
    let doc = h.dom.new_script_document(ty).ok_or_else(|| full(e, h))?;
    // held while it is built: let go of, it is freed when nothing else holds it
    let held = h.dom.hold(doc);
    let built = fill_document(e, h, doc, namespace, name, doctype);
    h.dom.let_go(held);
    built.map(|()| doc)
}

fn fill_document<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    doc: NodeId,
    namespace: Option<DomString>,
    name: DomString,
    doctype: Option<NodeId>,
) -> Result<(), Thrown> {
    let element = if name.is_empty() { None } else { Some(super::document::create_element_ns(e, h, doc, namespace, name)?) };
    for n in doctype.into_iter().chain(element) {
        super::node::append_child(e, h, doc, n)?;
    }
    Ok(())
}

/// An HTML document holding `<!DOCTYPE html>` and `html` with `head` and
/// `body`, and in the head a `title` holding `title` when one is given.
pub(crate) fn create_html_document<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: SideRef, title: E::Value) -> Result<NodeId, Thrown> {
    let title = match e.kind(title) {
        ValueKind::Undefined => None,
        _ => Some(cv::dom_string(e, h, title)?),
    };
    let doc = h.dom.new_script_document(ContentType::Html).ok_or_else(|| full(e, h))?;
    let held = h.dom.hold(doc);
    let built = h.dom.in_document(doc, |d| html_tree(d, doc, title));
    h.dom.let_go(held);
    match built {
        Some(()) => Ok(doc),
        None => Err(full(e, h)),
    }
}

/// The tree of a new HTML document, built into `doc` with it as the
/// DOM's document; `None` past a limit, with what was made left in it.
fn html_tree(d: &mut madcawl_dom::Dom, doc: NodeId, title: Option<DomString>) -> Option<()> {
    let html = DomString::from_wtf8(b"html");
    let doctype = d.new_doctype([html, DomString::empty(), DomString::empty()])?;
    d.insert_node(doc, doctype, None);
    let root = d.new_element(b"html")?;
    d.insert_node(doc, root, None);
    let head = d.new_element(b"head")?;
    d.insert_node(root, head, None);
    if let Some(title) = title {
        let el = d.new_element(b"title")?;
        d.insert_node(head, el, None);
        let text = d.new_text(title)?;
        d.insert_node(el, text, None);
    }
    let body = d.new_element(b"body")?;
    d.insert_node(root, body, None);
    Some(())
}

/// Always true, as the standard has it now.
pub(crate) fn has_feature<E: Engine>(_: &mut E, _: &mut DomHost<E>, _this: SideRef) -> Result<bool, Thrown> {
    Ok(true)
}
