//! Documents script makes (`DOMImplementation`) and their document type
//! nodes. Such a document has no browsing context: nothing holds it but
//! counts, so a decrement on any node of its tree makes that node a
//! suspect, and the bindings let the collector enter the tree as it
//! enters a detached one. Its nodes are still connected, as the
//! standard has every node whose root is a document.

use madcawl_str::DomString;

use crate::dom::{Dom, NodeId};
use crate::node::{LOOSE, NodeKind, TYPE_MASK, TYPE_SHIFT};
use crate::tree::Extra;

/// A document's content type: `text/html` makes it an HTML document,
/// the others an XML document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentType {
    Html,
    /// `application/xhtml+xml`
    Xhtml,
    /// `image/svg+xml`
    Svg,
    /// `application/xml`
    Xml,
}

impl ContentType {
    pub fn mime(self) -> &'static str {
        match self {
            ContentType::Html => "text/html",
            ContentType::Xhtml => "application/xhtml+xml",
            ContentType::Svg => "image/svg+xml",
            ContentType::Xml => "application/xml",
        }
    }
}

impl Dom {
    /// An empty document of `ty` with no browsing context, in no
    /// count yet, as a new element is; `None` past the node limit.
    pub fn new_script_document(&mut self, ty: ContentType) -> Option<NodeId> {
        let cut = self.cut;
        let doc = self.new_document(false);
        self.cut = cut;
        let doc = doc?;
        self.m(doc).flags |= LOOSE | (ty as u32) << TYPE_SHIFT;
        Some(NodeId::at(doc))
    }

    /// Whether document `doc` is one script made.
    pub fn is_script_document(&self, doc: NodeId) -> bool {
        self.kind(doc) == NodeKind::Document && self.n(doc.index()).flags & LOOSE != 0
    }

    /// The content type of document `doc`; parsed ones are HTML.
    pub fn content_type(&self, doc: NodeId) -> ContentType {
        match (self.n(doc.index()).flags & TYPE_MASK) >> TYPE_SHIFT {
            0 => ContentType::Html,
            1 => ContentType::Xhtml,
            2 => ContentType::Svg,
            _ => ContentType::Xml,
        }
    }

    /// Whether the collector may skip `n`: it is in a document that
    /// lives by its browsing context (or its owner's), not in one
    /// script made.
    pub fn in_kept_document(&self, n: NodeId) -> bool {
        self.is_connected(n) && self.n(self.n(n.index()).owner).flags & LOOSE == 0
    }

    /// A document type node of the document with `name`, `public_id`
    /// and `system_id`, in no tree; `None` past the node or byte limit.
    pub fn new_doctype(&mut self, strings: [DomString; 3]) -> Option<NodeId> {
        let cost = strings.iter().map(DomString::len).sum();
        if !self.take(cost) {
            return None;
        }
        let cut = self.cut;
        let d = self.new_node(NodeKind::Doctype, self.doc);
        self.cut = cut;
        let Some(d) = d else {
            self.bytes -= cost;
            return None;
        };
        self.rare_mut(d).extra = Some(Box::new(Extra::Doctype(strings)));
        Some(NodeId::at(d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(x: &str) -> DomString {
        DomString::from_wtf8(x.as_bytes())
    }

    #[test]
    fn a_script_document_keeps_its_type_and_its_nodes_become_suspects() {
        let mut dom = Dom::new();
        assert_eq!(dom.content_type(dom.document()), ContentType::Html);
        assert!(!dom.is_script_document(dom.document()));
        let doc = dom.new_script_document(ContentType::Svg).unwrap();
        assert_eq!(dom.content_type(doc), ContentType::Svg);
        assert!(dom.is_script_document(doc) && dom.is_connected(doc));
        let el = dom.in_document(doc, |d| d.new_element(b"svg")).unwrap();
        dom.insert_node(doc, el, None);
        assert!(dom.is_connected(el) && !dom.in_kept_document(el));
        let held = dom.hold(doc);
        dom.let_go(held);
        let mut out = Vec::new();
        dom.take_suspects(&mut out);
        assert_eq!(out, vec![doc], "the element's document edge holds it");
        assert_eq!(dom.audit().mismatches(), 0);
    }

    #[test]
    fn the_template_contents_owner_of_a_script_document_lives_by_counts_too() {
        let mut dom = Dom::new();
        let doc = dom.new_script_document(ContentType::Html).unwrap();
        let t = dom.in_document(doc, |d| d.new_element(b"template")).unwrap();
        let inert = dom.owner_document(dom.contents(t).unwrap());
        assert!(inert != doc && dom.is_inert_document(inert));
        assert!(dom.is_connected(inert) && !dom.in_kept_document(inert));
        let page = dom.new_element(b"template").unwrap();
        let kept = dom.owner_document(dom.contents(page).unwrap());
        assert!(kept != inert && dom.in_kept_document(kept));
        assert_eq!(dom.audit().mismatches(), 0);
    }

    #[test]
    fn a_node_of_the_dom_s_own_document_is_no_suspect() {
        let mut dom = Dom::new();
        let doc = dom.document();
        let a = dom.new_element(b"div").unwrap();
        let b = dom.new_element(b"i").unwrap();
        dom.insert_node(doc, a, None);
        dom.insert_node(a, b, None);
        assert!(dom.in_kept_document(b));
        dom.remove_node(b);
        let mut out = Vec::new();
        dom.take_suspects(&mut out);
        assert!(!out.contains(&a) && !out.contains(&doc));
    }

    #[test]
    fn a_doctype_holds_its_strings_and_its_document() {
        let mut dom = Dom::new();
        let doc = dom.new_script_document(ContentType::Xml).unwrap();
        let d = dom.in_document(doc, |d| d.new_doctype([s("html"), s("p"), s("q")])).unwrap();
        assert_eq!(dom.kind(d), NodeKind::Doctype);
        assert_eq!(dom.owner_document(d), doc);
        assert_eq!(dom.doctype(d).unwrap(), &[s("html"), s("p"), s("q")]);
        assert_eq!(dom.ref_count(doc), 1);
        dom.insert_node(doc, d, None);
        assert_eq!(dom.audit().mismatches(), 0);
    }
}
