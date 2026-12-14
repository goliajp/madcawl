//! Attributes as `Attr` objects. The DOM keeps an attribute as an entry
//! of its element, not as a node; an `Attr` is a side object made when
//! script asks for one, the same object for an attribute while it lives
//! (found by element, namespace and local name, which no two attributes
//! of one element share). While on an element it holds the element by a
//! count and reads and writes the element's entry; taken off, it keeps
//! the value it had and is on no element. Every path that takes an
//! entry off an element goes through [`DomHost::detach_attr`] first.
//!
//! On an engine that places wrappers, the wrappers of an element's
//! `Attr`s and of its `attributes` map are members of the element's
//! wrapper, so what script put on them lives as long as the element's
//! wrapper does, as an attribute node lives as long as its element; and
//! each holds the element's wrapper (`holds.rs`), so the two die
//! together.

use std::collections::HashMap;

use madcawl_dom::NodeId;
use madcawl_html::AttrNamespace;
use madcawl_js::{Engine, Member};
use madcawl_str::{Atom, DomString};

use crate::event::{Held, Target};
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

pub(crate) struct AttrState {
    /// The element, by a count, while the attribute is on it.
    pub owner: Option<Held>,
    pub ns: AttrNamespace,
    /// A static atom.
    pub prefix: Option<Atom>,
    pub local: Atom,
    /// The value while it is on no element.
    pub value: DomString,
    /// Its node document, by a count, while it is on no element.
    pub document: Option<Held>,
}

impl AttrState {
    pub(crate) fn element(&self) -> Option<NodeId> {
        self.owner.as_ref().map(|h| match h.target() {
            Target::Node(n) => n,
            _ => unreachable!("an attribute's element is a node"),
        })
    }
}

/// The objects an element has one of while it lives.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum PerElement {
    Map,
    TokenList,
    Style,
    StringMap,
    /// A document's `implementation`
    Implementation,
    /// Its style sheet, its document's sheet list, and the parts of a
    /// sheet by its generation (`sheets.rs`)
    Sheet(u32, u32),
}

/// An attribute's key: element index, namespace, local name.
pub(crate) type Key = (u32, u8, u32);

pub(crate) fn key(el: NodeId, ns: AttrNamespace, local: Atom) -> Key {
    (el.index(), ns as u8, local.index())
}

pub(crate) struct Attrs<E: Engine> {
    pub(crate) by_attr: HashMap<Key, SideRef>,
    /// The `attributes` map, the `classList` and the `style` of each
    /// element that has one, by element index and which it is.
    pub(crate) maps: HashMap<(u32, PerElement), SideRef>,
    /// The side objects whose wrappers are members of each element's
    /// wrapper, and those members.
    pub(crate) owned: HashMap<u32, Vec<SideRef>>,
    pub(crate) edges: HashMap<SideRef, Member<E>>,
    /// The members of objects an element let go of, taken off its
    /// wrapper when the host next settles
    pub(crate) released: Vec<(NodeId, Member<E>)>,
}

impl<E: Engine> Default for Attrs<E> {
    fn default() -> Self {
        Attrs { by_attr: HashMap::new(), maps: HashMap::new(), owned: HashMap::new(), edges: HashMap::new(), released: Vec::new() }
    }
}

impl<E: Engine> DomHost<E> {
    pub(crate) fn attr(&self, r: SideRef) -> &AttrState {
        match &self.sides.get(r).data {
            SideData::Attr(a) => a,
            _ => unreachable!("an attribute's side object"),
        }
    }

    pub(crate) fn attr_mut(&mut self, r: SideRef) -> &mut AttrState {
        match &mut self.sides.get_mut(r).data {
            SideData::Attr(a) => a,
            _ => unreachable!("an attribute's side object"),
        }
    }

    /// The `Attr` of attribute `k` of element `el`, made if it has none.
    pub(crate) fn attr_of(&mut self, el: NodeId, k: usize) -> SideRef {
        let a = self.dom.attributes(el).nth(k).expect("an attribute of the element");
        let (ns, prefix, local) = (a.ns, a.prefix, a.local);
        if let Some(&r) = self.attrs.by_attr.get(&key(el, ns, local)) {
            return r;
        }
        let state = AttrState { owner: None, ns, prefix, local, value: DomString::empty(), document: None };
        let r = self.sides.add(SideData::Attr(state));
        self.own_attr(r, el);
        r
    }

    /// A new `Attr` of document `doc` on no element.
    pub(crate) fn loose_attr(&mut self, doc: NodeId, local: Atom) -> SideRef {
        self.loose_attr_ns(doc, AttrNamespace::None, None, local)
    }

    /// A new `Attr` of document `doc` in namespace `ns` with `prefix` (a
    /// static atom) on no element.
    pub(crate) fn loose_attr_ns(&mut self, doc: NodeId, ns: AttrNamespace, prefix: Option<Atom>, local: Atom) -> SideRef {
        let document = Some(self.hold_target(Target::Node(doc)));
        let state = AttrState { owner: None, ns, prefix, local, value: DomString::empty(), document };
        self.sides.add(SideData::Attr(state))
    }

    /// The node document of `Attr` `r`.
    pub(crate) fn attr_document(&self, r: SideRef) -> NodeId {
        let a = self.attr(r);
        match (a.element(), &a.document) {
            (Some(el), _) => self.dom.owner_document(el),
            (None, Some(Held::Node(d))) => d.id(),
            _ => unreachable!("an attribute on no element holds its document"),
        }
    }

    /// The place among `el`'s attributes of the one `Attr` `r` is for.
    pub(crate) fn place_of(&self, el: NodeId, r: SideRef) -> Option<usize> {
        let a = self.attr(r);
        self.dom.attributes(el).position(|x| x.ns == a.ns && x.local == a.local)
    }

    /// Put `r`, on no element, on `el`, whose attribute it now is.
    fn own_attr(&mut self, r: SideRef, el: NodeId) {
        let held = self.hold_target(Target::Node(el));
        let a = self.attr_mut(r);
        a.owner = Some(held);
        a.value = DomString::empty();
        let document = a.document.take();
        if let Some(d) = document {
            self.let_go_held(d);
        }
        let a = self.attr(r);
        let k = key(el, a.ns, a.local);
        self.attrs.by_attr.insert(k, r);
        self.attrs.owned.entry(el.index()).or_default().push(r);
    }

    /// Attach `r`, a script's `Attr` now in the DOM as an attribute of
    /// `el`, with its wrapper's members.
    pub(crate) fn attach_attr(&mut self, e: &mut E, r: SideRef, el: NodeId) {
        self.own_attr(r, el);
        if let Some(w) = self.live_side_wrapper(e, r) {
            self.keep_owned(e, r, w.get());
            self.keep_target(e, r, w.get());
            e.release(w);
        }
    }

    /// The attribute `k` of `el` is about to be taken off: its `Attr`,
    /// if it has one, keeps its value and is on no element from now.
    pub(crate) fn detach_attr(&mut self, e: &mut E, el: NodeId, k: usize) -> Option<SideRef> {
        let a = self.dom.attributes(el).nth(k).expect("an attribute of the element");
        let (k, value) = (key(el, a.ns, a.local), a.value.clone());
        let r = self.attrs.by_attr.remove(&k)?;
        self.disown(el, r);
        if let Some(mut m) = self.attrs.edges.remove(&r) {
            m.clear(e);
        }
        if let Some(mut m) = self.target_edges.remove(&r) {
            m.clear(e);
        }
        let document = self.hold_target(Target::Node(self.dom.owner_document(el)));
        let a = self.attr_mut(r);
        let held = a.owner.take().expect("an attribute on its element");
        a.value = value;
        a.document = Some(document);
        self.let_go_held(held);
        Some(r)
    }

    pub(crate) fn disown(&mut self, el: NodeId, r: SideRef) {
        if let Some(list) = self.attrs.owned.get_mut(&el.index()) {
            list.retain(|&x| x != r);
            if list.is_empty() {
                self.attrs.owned.remove(&el.index());
            }
        }
    }
}
