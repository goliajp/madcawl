use madcawl_dom::{Dom, NodeId, NodeKind};
use madcawl_js::Engine;
use madcawl_str::DomString;

use crate::convert::{Thrown, throw_dom};
use crate::event::Target;
use crate::host::DomHost;

pub(crate) use super::collections::child_nodes;
pub(crate) use super::element_geometry::get_root_node;
pub(crate) use super::node_clone::{clone_node, is_equal_node};
pub(crate) use super::node_order::compare_document_position;
pub(crate) use super::text_content::{set_text_content, text_content};

pub(crate) fn node_type<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<u16, Thrown> {
    Ok(match h.dom.kind(this) {
        NodeKind::Element => 1,
        NodeKind::Text => 3,
        NodeKind::ProcessingInstruction => 7,
        NodeKind::Comment => 8,
        NodeKind::Document => 9,
        NodeKind::Doctype => 10,
        NodeKind::Fragment => 11,
    })
}

pub(crate) fn node_name<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<DomString, Thrown> {
    let dom = &h.dom;
    Ok(match dom.kind(this) {
        NodeKind::Element => super::element::html_upper(dom, this),
        NodeKind::Text => DomString::from_wtf8(b"#text"),
        NodeKind::Comment => DomString::from_wtf8(b"#comment"),
        NodeKind::Document => DomString::from_wtf8(b"#document"),
        NodeKind::Fragment => DomString::from_wtf8(b"#document-fragment"),
        NodeKind::Doctype => dom.doctype(this).expect("a doctype")[0].clone(),
        NodeKind::ProcessingInstruction => dom.pi_target(this).expect("a target").to_dom_string(),
    })
}

/// The data of a text, comment or processing instruction node; null
/// for the others.
pub(crate) fn node_value<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<DomString>, Thrown> {
    Ok(if h.dom.kind(this).is_char_data() { h.dom.text(this).cloned() } else { None })
}

/// Replaces the data of character data, null as the empty string; does
/// nothing to other nodes.
pub(crate) fn set_node_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, value: Option<DomString>) -> Result<(), Thrown> {
    if !h.dom.kind(this).is_char_data() {
        return Ok(());
    }
    super::character_data::set_data(e, h, this, value.unwrap_or_else(DomString::empty))
}

/// The base URL of the node's node document.
pub(crate) fn base_uri<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<String, Thrown> {
    Ok(h.base_url(h.dom.owner_document(this)).as_str().to_owned())
}

pub(crate) fn is_connected<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<bool, Thrown> {
    Ok(h.dom.is_connected(this))
}

pub(crate) fn owner_document<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<NodeId>, Thrown> {
    Ok((h.dom.kind(this) != NodeKind::Document).then(|| h.dom.owner_document(this)))
}

pub(crate) fn parent_node<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<NodeId>, Thrown> {
    Ok(h.dom.parent(this))
}

pub(crate) fn parent_element<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<NodeId>, Thrown> {
    Ok(h.dom.parent(this).filter(|&p| h.dom.kind(p) == NodeKind::Element))
}

pub(crate) fn has_child_nodes<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<bool, Thrown> {
    Ok(h.dom.first_child(this).is_some())
}

pub(crate) fn first_child<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<NodeId>, Thrown> {
    Ok(h.dom.first_child(this))
}

pub(crate) fn last_child<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<NodeId>, Thrown> {
    Ok(h.dom.last_child(this))
}

pub(crate) fn previous_sibling<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<NodeId>, Thrown> {
    Ok(h.dom.previous_sibling(this))
}

pub(crate) fn next_sibling<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<NodeId>, Thrown> {
    Ok(h.dom.next_sibling(this))
}

pub(crate) fn contains<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId, other: Option<NodeId>) -> Result<bool, Thrown> {
    Ok(other.is_some_and(|o| h.dom.is_inclusive_ancestor_of(this, o)))
}

pub(crate) fn is_same_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: Target, other: E::Value) -> Result<bool, Thrown> {
    if other == E::null() || other == E::undefined() {
        return Ok(false);
    }
    let other = super::node_order::place(e, h, other)?;
    let target = match other.attr {
        Some(attr) => Target::Side(attr),
        None => Target::Node(other.node.expect("a node")),
    };
    Ok(this == target)
}

pub(crate) fn insert_before<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    this: NodeId,
    node: NodeId,
    child: Option<NodeId>,
) -> Result<NodeId, Thrown> {
    if let Err((name, why)) = pre_insert_check(&h.dom, this, node, child, false) {
        return Err(throw_dom(e, h, name, why));
    }
    let dom = &mut h.dom;
    let before = if child == Some(node) { dom.next_sibling(node) } else { child };
    if dom.kind(node) == NodeKind::Fragment {
        let children: Vec<NodeId> = dom.children(node).collect();
        // one record of the fragment's children at each of the two parents
        dom.begin_script_op();
        for &c in &children {
            dom.insert_node(this, c, before);
        }
        dom.end_script_op();
        h.nodes_inserted(e, this, &children);
    } else {
        dom.insert_node(this, node, before);
        h.nodes_inserted(e, this, &[node]);
    }
    Ok(node)
}

pub(crate) fn append_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, node: NodeId) -> Result<NodeId, Thrown> {
    insert_before(e, h, this, node, None)
}

pub(crate) fn remove_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, child: NodeId) -> Result<NodeId, Thrown> {
    if h.dom.parent(child) != Some(this) {
        return Err(throw_dom(e, h, "NotFoundError", "the node is not a child of this node"));
    }
    h.dom.remove_node(child);
    Ok(child)
}

/// The DOM Standard's replace of `child` of `this` by `node`, where
/// `node` is no fragment: one removal and one insertion, with inserted
/// scripts run once both are done.
pub(crate) fn replace_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: NodeId, node: NodeId, child: NodeId) -> Result<NodeId, Thrown> {
    if let Err((name, why)) = pre_insert_check(&h.dom, this, node, Some(child), true) {
        return Err(throw_dom(e, h, name, why));
    }
    let dom = &mut h.dom;
    let before = match dom.next_sibling(child) {
        Some(n) if n == node => dom.next_sibling(node),
        n => n,
    };
    // node leaves its parent first, a record of its own; then one record
    // of the child removed and node added
    if node != child && dom.parent(node).is_some() {
        dom.remove_node(node);
    }
    dom.begin_script_op();
    dom.remove_node(child);
    dom.insert_node(this, node, before);
    dom.end_script_op();
    h.nodes_inserted(e, this, &[node]);
    Ok(child)
}

/// The DOM Standard's pre-insertion validity, for the node kinds there
/// are so far, and with `replace` the checks of replacing `child`: the
/// exception's name and message when it fails.
fn pre_insert_check(dom: &Dom, parent: NodeId, node: NodeId, child: Option<NodeId>, replace: bool) -> Result<(), (&'static str, &'static str)> {
    let hierarchy = |why| Err(("HierarchyRequestError", why));
    let pk = dom.kind(parent);
    if !pk.is_container() {
        return hierarchy("the parent cannot have children");
    }
    if dom.is_inclusive_ancestor_of(node, parent) {
        return hierarchy("the node is an ancestor of the parent");
    }
    if child.is_some_and(|c| dom.parent(c) != Some(parent)) {
        return Err(("NotFoundError", "the child is not a child of the parent"));
    }
    let nk = dom.kind(node);
    if nk == NodeKind::Document
        || (nk == NodeKind::Text && pk == NodeKind::Document)
        || (nk == NodeKind::Doctype && pk != NodeKind::Document)
    {
        return hierarchy("the node cannot go there");
    }
    if pk == NodeKind::Document {
        return document_check(dom, parent, node, child, replace).map_or(Ok(()), hierarchy);
    }
    Ok(())
}

/// Step 6 of pre-insertion validity (and of replace) for a document
/// parent: one doctype, then at most one element. A node already in
/// the document counts as one of its children, a child replaced does
/// not. Why it fails, if it does.
fn document_check(dom: &Dom, parent: NodeId, node: NodeId, child: Option<NodeId>, replace: bool) -> Option<&'static str> {
    let is = |n: NodeId, k: NodeKind| dom.kind(n) == k;
    let has = |k: NodeKind| dom.children(parent).any(|c| is(c, k) && !(replace && Some(c) == child));
    let doctype_after = child.is_some_and(|c| std::iter::successors(dom.next_sibling(c), |&n| dom.next_sibling(n)).any(|n| is(n, NodeKind::Doctype)));
    let element_before = child.is_some_and(|c| std::iter::successors(dom.previous_sibling(c), |&n| dom.previous_sibling(n)).any(|n| is(n, NodeKind::Element)));
    // an element goes neither before the doctype nor in the doctype's place
    let not_before_doctype = || doctype_after || (!replace && child.is_some_and(|c| is(c, NodeKind::Doctype)));
    match dom.kind(node) {
        NodeKind::Fragment => {
            if dom.children(node).any(|c| is(c, NodeKind::Text)) {
                return Some("a document has no text child");
            }
            let n = dom.children(node).filter(|&c| is(c, NodeKind::Element)).count();
            if n > 1 || (n == 1 && has(NodeKind::Element)) {
                Some("a document has one element child")
            } else if n == 1 && not_before_doctype() {
                Some("a document's element follows its doctype")
            } else {
                None
            }
        }
        NodeKind::Element if has(NodeKind::Element) => Some("a document has one element child"),
        NodeKind::Element if not_before_doctype() => Some("a document's element follows its doctype"),
        NodeKind::Doctype if has(NodeKind::Doctype) => Some("a document has one doctype"),
        NodeKind::Doctype if element_before || (!replace && child.is_none() && has(NodeKind::Element)) => {
            Some("a document's doctype goes before its element")
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use madcawl_dom::{Dom, NodeId};
    use madcawl_str::DomString;

    use super::document_check;

    const ONE_ELEMENT: Option<&str> = Some("a document has one element child");
    const AFTER_DOCTYPE: Option<&str> = Some("a document's element follows its doctype");
    const ONE_DOCTYPE: Option<&str> = Some("a document has one doctype");
    const BEFORE_ELEMENT: Option<&str> = Some("a document's doctype goes before its element");

    /// A document of a doctype, a comment and its element, and a new
    /// element and comment in no tree.
    fn page() -> (Dom, [NodeId; 6]) {
        let mut dom = Dom::new();
        let d = dom.document();
        assert!(dom.parse_into(d, b"<!doctype html><!--a--><html></html>"));
        let kids: Vec<NodeId> = dom.children(d).collect();
        let el = dom.new_element(b"x").unwrap();
        let c = dom.new_comment(DomString::from_wtf8(b"b")).unwrap();
        (dom, [d, kids[0], kids[1], kids[2], el, c])
    }

    #[test]
    fn inserting_into_a_document_keeps_one_doctype_before_one_element() {
        let (mut dom, [d, doctype, comment, html, el, c]) = page();
        assert_eq!(document_check(&dom, d, el, None, false), ONE_ELEMENT);
        assert_eq!(document_check(&dom, d, html, None, false), ONE_ELEMENT, "the element itself counts");
        assert_eq!(document_check(&dom, d, doctype, Some(html), false), ONE_DOCTYPE, "the doctype itself counts");
        assert_eq!(document_check(&dom, d, c, Some(doctype), false), None);
        dom.remove_node(html);
        assert_eq!(document_check(&dom, d, el, Some(doctype), false), AFTER_DOCTYPE, "before the doctype");
        assert_eq!(document_check(&dom, d, el, Some(comment), false), None);
        assert_eq!(document_check(&dom, d, el, None, false), None);
        dom.insert_node(d, c, Some(doctype));
        assert_eq!(document_check(&dom, d, el, Some(c), false), AFTER_DOCTYPE, "a doctype follows the child");
        dom.insert_node(d, html, None);
        dom.remove_node(doctype);
        assert_eq!(document_check(&dom, d, doctype, None, false), BEFORE_ELEMENT, "appended after the element");
        assert_eq!(document_check(&dom, d, doctype, Some(html), false), None);
        assert_eq!(document_check(&dom, d, doctype, Some(comment), false), None);
        dom.insert_node(d, el, None);
        dom.remove_node(html);
        assert_eq!(document_check(&dom, d, doctype, Some(comment), false), None);
        assert_eq!(document_check(&dom, d, doctype, Some(el), false), None);
    }

    #[test]
    fn a_fragment_brings_at_most_one_element_and_no_text() {
        let (mut dom, [d, doctype, _, html, el, _]) = page();
        let f = dom.new_fragment().unwrap();
        dom.insert_node(f, el, None);
        assert_eq!(document_check(&dom, d, f, None, false), ONE_ELEMENT);
        dom.remove_node(html);
        assert_eq!(document_check(&dom, d, f, None, false), None);
        assert_eq!(document_check(&dom, d, f, Some(doctype), false), AFTER_DOCTYPE);
        dom.insert_node(f, html, None);
        assert_eq!(document_check(&dom, d, f, None, false), ONE_ELEMENT, "two elements");
        dom.remove_node(html);
        let t = dom.new_text(DomString::from_wtf8(b"t")).unwrap();
        dom.insert_node(f, t, None);
        assert_eq!(document_check(&dom, d, f, None, false), Some("a document has no text child"));
    }

    #[test]
    fn a_replaced_child_does_not_count() {
        let (mut dom, [d, doctype, comment, html, el, _]) = page();
        assert_eq!(document_check(&dom, d, el, Some(html), true), None);
        assert_eq!(document_check(&dom, d, el, Some(comment), true), ONE_ELEMENT);
        assert_eq!(document_check(&dom, d, doctype, Some(doctype), true), None);
        assert_eq!(document_check(&dom, d, doctype, Some(comment), true), ONE_DOCTYPE);
        dom.remove_node(html);
        assert_eq!(document_check(&dom, d, el, Some(doctype), true), None, "an element in the doctype's place");
        dom.insert_node(d, html, None);
        dom.remove_node(doctype);
        assert_eq!(document_check(&dom, d, doctype, Some(comment), true), None);
        dom.insert_node(d, comment, None);
        assert_eq!(document_check(&dom, d, doctype, Some(comment), true), BEFORE_ELEMENT, "an element precedes the child");
    }
}
