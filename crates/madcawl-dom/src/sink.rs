//! Creating nodes, and the tree builder's sink.

use madcawl_html::{AttrNamespace, AttrRef, Attrs, Namespace, ParseError, QuirksMode, TreeSink};
use madcawl_str::{Atom, DomString, atom};

use crate::attrs::Unit;
use crate::dom::{Dom, NodeId};
use crate::names::ElementNs;
use crate::node::{
    HAS_CLASS, HAS_ID, HAS_STYLE, INERT, LOOSE, NS_SHIFT, NodeKind, QUIRKS_MASK, QUIRKS_SHIFT,
};
use crate::tree::{Change, Extra};

const FULL: &str = "the parser stops while there is room for its nodes";

impl Dom {
    /// Gives back what the tables' growth left unused, for a document
    /// whose parse is done: the attribute heap grows by doubling, and a
    /// page that fills 68 000 of its units would keep room for 131 072.
    pub fn trim(&mut self) {
        self.attrs.trim();
        self.rare.shrink_to_fit();
    }

    /// An element owned by `owner`; a template gets its contents.
    pub(crate) fn element(&mut self, ns: Namespace, local: Atom, owner: u32) -> Option<u32> {
        let template = ns == Namespace::Html && local == atom!("template");
        // a template, its contents and maybe their owner document: all
        // or none
        if template && self.arena.count() + 3 > self.limits.nodes {
            self.cut = Some(crate::Refused::Nodes);
            return None;
        }
        let el = self.new_node(NodeKind::Element, owner)?;
        self.atoms.keep(local);
        let ns_bits = match ns {
            Namespace::Html => 0,
            Namespace::Svg => 1,
            Namespace::MathMl => 2,
            Namespace::Other => unreachable!("an element of another namespace is made by name"),
        };
        let n = self.m(el);
        n.name = local.index();
        n.flags |= ns_bits << NS_SHIFT;
        if template {
            let inert = self.inert_of(owner).expect("room checked");
            let contents = self
                .new_node(NodeKind::Fragment, inert)
                .expect("room checked");
            self.rare_mut(el).contents = contents;
            self.inc(contents);
        }
        if ns == Namespace::Html && local == atom!("select") {
            self.rare_mut(el).select_known = true;
        }
        Some(el)
    }

    /// The template contents owner of document `doc`; one of a document
    /// script made lives by counts as that document does.
    fn inert_of(&mut self, doc: u32) -> Option<u32> {
        if self.n(doc).flags & INERT != 0 {
            return Some(doc);
        }
        let have = self.rare[self.n(doc).rare as usize].inert;
        if have != 0 {
            return Some(have);
        }
        let inert = self.new_document(true)?;
        self.m(inert).flags |= self.n(doc).flags & LOOSE;
        self.rare_mut(doc).inert = inert;
        self.inc(inert);
        Some(inert)
    }

    /// Add one attribute; false once the byte limit is reached, when
    /// it is left out or its value is cut short.
    pub(crate) fn add_attr(&mut self, el: u32, a: AttrRef<'_>) -> bool {
        let mut b = self.n(el).attrs;
        let room = if b == 0 { 32 } else { 16 };
        if !self.charge(room) {
            return false;
        }
        if b == 0 {
            b = self.attrs.alloc(1);
        }
        self.atoms.keep(a.local);
        let (value, classes, id, whole) = self.attr_value(a.ns, a.local, a.value);
        b = self
            .attrs
            .push(b, Unit::attr(a.local, a.ns, a.prefix, value));
        let mut flags = 0;
        if let Some(k) = classes {
            self.attrs.set_classes(b, k);
            flags |= HAS_CLASS;
        }
        if let Some(id) = id {
            self.attrs.set_id(b, id);
            flags |= HAS_ID;
        }
        if a.ns == AttrNamespace::None && a.local == atom!("style") {
            flags |= HAS_STYLE;
        }
        let n = self.m(el);
        n.attrs = b;
        n.flags |= flags;
        whole
    }

    fn has_attr_ns(&self, el: u32, ns: AttrNamespace, local: Atom) -> bool {
        self.attributes(NodeId::at(el))
            .any(|x| x.ns == ns && x.local == local)
    }

    fn string(&mut self, s: &[u8]) -> DomString {
        let s = self.admit(s);
        DomString::from_wtf8(s)
    }
}

impl Dom {
    /// An element the parser makes, in the node document it parses
    /// into, with the start tag's attributes.
    pub(crate) fn create_parsed(&mut self, ns: ElementNs, local: Atom, attrs: Attrs<'_>) -> NodeId {
        let el = self.element_named(ns, None, local, self.doc).expect(FULL);
        // 16 bytes for the block's head, 16 for each attribute
        if !attrs.is_empty() && self.charge(16) {
            self.m(el).attrs = self.attrs.alloc(attrs.len());
        }
        // past the byte limit the rest is left out; a value the id or
        // class table refuses leaves only itself out
        for a in attrs.iter() {
            if !self.add_attr(el, a) && self.cut.is_some() {
                break;
            }
        }
        NodeId::at(el)
    }

    /// Whether the parser may put `child` into `parent`: a document
    /// takes one element child ("insert an element at the adjusted
    /// insertion location" gives up otherwise), and no node goes into
    /// itself or its own subtree. Only script, by moving nodes the
    /// parser still holds, makes the parser try either.
    fn can_insert(&self, parent: NodeId, child: NodeId) -> bool {
        !self.contains_cheap(child.index(), parent.index())
            && (self.kind(parent) != NodeKind::Document
                || self.kind(child) != NodeKind::Element
                || !self.children(parent).any(|c| c != child && self.kind(c) == NodeKind::Element))
    }

    /// `x` is `a` or below it; a node without children answers at once,
    /// which is every node the parser has just made.
    pub(crate) fn contains_cheap(&self, a: u32, x: u32) -> bool {
        a == x || (self.n(a).first() != 0 && self.is_inclusive_ancestor(a, x))
    }
}

impl TreeSink for Dom {
    type Handle = NodeId;

    fn document(&self) -> NodeId {
        NodeId::at(self.doc)
    }

    fn create_element(&mut self, ns: Namespace, local: Atom, attrs: Attrs<'_>) -> NodeId {
        self.create_parsed(ElementNs::Known(ns), local, attrs)
    }

    fn create_comment(&mut self, data: &[u8]) -> NodeId {
        let s = self.string(data);
        NodeId::at(
            self.new_char_data(NodeKind::Comment, self.doc, s)
                .expect(FULL),
        )
    }

    fn create_processing_instruction(&mut self, target: &[u8], data: &[u8]) -> NodeId {
        let target = self.admit(target);
        let name = self.atoms.hold(target);
        let s = self.string(data);
        let pi = self
            .new_char_data(NodeKind::ProcessingInstruction, self.doc, s)
            .expect(FULL);
        self.m(pi).name = name.index();
        NodeId::at(pi)
    }

    fn append_doctype(&mut self, name: &[u8], public_id: &[u8], system_id: &[u8]) {
        let strings = [
            self.string(name),
            self.string(public_id),
            self.string(system_id),
        ];
        let d = self.new_node(NodeKind::Doctype, self.doc).expect(FULL);
        self.rare_mut(d).extra = Some(Box::new(Extra::Doctype(strings)));
        self.insert(self.doc, d, 0);
    }

    fn append(&mut self, parent: NodeId, child: NodeId) {
        if self.can_insert(parent, child) {
            self.insert(parent.index(), child.index(), 0);
        }
    }

    fn insert_before(&mut self, parent: NodeId, child: NodeId, before: NodeId) {
        if self.can_insert(parent, child) {
            self.insert(parent.index(), child.index(), before.index());
        }
    }

    fn insert_text(&mut self, parent: NodeId, before: Option<NodeId>, text: &[u8]) {
        // text cannot be a document's child: possible only once script
        // made the document the parent foster parenting finds
        if self.kind(parent) != NodeKind::Document {
            self.add_text(parent.index(), before.map_or(0, NodeId::index), text);
        }
    }

    fn remove(&mut self, node: NodeId) {
        self.detach(node.index());
    }

    fn reparent_children(&mut self, from: NodeId, to: NodeId) {
        let (from, to) = (from.index(), to.index());
        assert!(self.kind_of(from).is_container(), "children of a container");
        // a child script moved `to` into stays where it is
        let mut c = self.n(from).first();
        while c != 0 {
            let next = self.n(c).next;
            if !self.contains_cheap(c, to) {
                self.insert(to, c, 0);
            }
            c = next;
        }
    }

    fn parent(&self, node: NodeId) -> Option<NodeId> {
        Dom::parent(self, node)
    }

    fn add_attrs_if_missing(&mut self, element: NodeId, attrs: Attrs<'_>) {
        let el = element.index();
        assert_eq!(
            self.kind_of(el),
            NodeKind::Element,
            "attributes go on an element"
        );
        for a in attrs.iter() {
            if self.has_attr_ns(el, a.ns, a.local) {
                continue;
            }
            let w = self.attr_watch(el, a.ns, a.local);
            let added = self.add_attr(el, a);
            self.log_watched(el, w);
            if !added && self.cut.is_some() {
                break;
            }
        }
        self.notify(Change::Attributes(el));
    }

    fn template_contents(&mut self, template: NodeId) -> NodeId {
        self.contents(template).expect("a template element")
    }

    fn set_quirks_mode(&mut self, mode: QuirksMode) {
        let bits = match mode {
            QuirksMode::NoQuirks => 0,
            QuirksMode::LimitedQuirks => 1,
            QuirksMode::Quirks => 2,
        };
        let doc = self.doc;
        let n = self.m(doc);
        n.flags = n.flags & !QUIRKS_MASK | bits << QUIRKS_SHIFT;
    }

    fn associate_form(&mut self, element: NodeId, form: NodeId, intended_parent: NodeId) {
        if self.root_of(intended_parent.index()) == self.root_of(form.index()) {
            self.rare_mut(element.index()).form = form.index();
        }
    }

    fn children_finished(&mut self, element: NodeId) {
        if self.is_html(element.index(), atom!("option")) {
            self.clone_into_selectedcontent(element.index());
        }
        self.frame_finished(element.index());
    }

    fn parse_error(&mut self, error: ParseError) {
        if error == ParseError::DocumentTooLarge {
            self.stopped = true;
        }
    }

    fn is_full(&self) -> bool {
        self.refused().is_some()
    }
}
