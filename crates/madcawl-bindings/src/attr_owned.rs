//! The objects an element has one of while it lives (`attributes`,
//! `classList`, `dataset`, `style`, its style sheet's, and a document's
//! `implementation`): found by element
//! and kind, and their wrappers kept as members of the element's
//! wrapper, so they live as long as it does.

use madcawl_dom::NodeId;
use madcawl_js::{Engine, Member};

use crate::attr::{PerElement, key};
use crate::event::{Held, Target};
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

impl<E: Engine> DomHost<E> {
    /// The `attributes` map of `el`: the same object while it lives.
    pub(crate) fn attr_map(&mut self, el: NodeId) -> SideRef {
        self.element_object(el, PerElement::Map)
    }

    /// The `classList` of `el`: the same object while it lives.
    pub(crate) fn token_list(&mut self, el: NodeId) -> SideRef {
        self.element_object(el, PerElement::TokenList)
    }

    /// The `dataset` of `el`: the same object while it lives.
    pub(crate) fn string_map(&mut self, el: NodeId) -> SideRef {
        self.element_object(el, PerElement::StringMap)
    }

    /// The `implementation` of document `doc`: the same object while it
    /// lives.
    pub(crate) fn implementation(&mut self, doc: NodeId) -> SideRef {
        self.element_object(doc, PerElement::Implementation)
    }

    /// The `style` of `el`: the same object while it lives.
    pub(crate) fn style_declaration(&mut self, el: NodeId) -> SideRef {
        self.element_object(el, PerElement::Style)
    }

    pub(crate) fn element_object(&mut self, el: NodeId, kind: PerElement) -> SideRef {
        if let Some(&r) = self.attrs.maps.get(&(el.index(), kind)) {
            return r;
        }
        let held = self.hold_target(Target::Node(el));
        let r = self.sides.add(match kind {
            PerElement::Map => SideData::AttrMap(held),
            PerElement::TokenList => SideData::TokenList(held),
            PerElement::StringMap => SideData::StringMap(held),
            PerElement::Implementation => SideData::Implementation(held),
            PerElement::Style => SideData::Style(Box::new(crate::style_attr::StyleState::new(held))),
            PerElement::Sheet(g, part) => SideData::Sheet(Box::new(crate::sheets::SheetObj::new(held, g, part))),
        });
        self.attrs.maps.insert((el.index(), kind), r);
        self.attrs.owned.entry(el.index()).or_default().push(r);
        r
    }

    /// The element an `Attr`, an `attributes` map, a `classList` or a
    /// `style` belongs to.
    pub(crate) fn owning_element(&self, r: SideRef) -> Option<NodeId> {
        match &self.sides.get(r).data {
            SideData::Attr(a) => a.element(),
            SideData::AttrMap(Held::Node(n)) | SideData::TokenList(Held::Node(n)) | SideData::StringMap(Held::Node(n)) | SideData::Implementation(Held::Node(n)) => Some(n.id()),
            SideData::Style(s) => s.element(),
            SideData::Sheet(s) => s.node().filter(|_| !s.detached),
            _ => None,
        }
    }

    /// On an engine that places wrappers, the wrapper `v` just made for
    /// `r`, an element's `Attr`, `attributes` map, `classList` or `style`, is a
    /// member of the element's wrapper.
    pub(crate) fn keep_owned(&mut self, e: &mut E, r: SideRef, v: E::Value) {
        if !E::PLACES_WRAPPERS {
            return;
        }
        let Some(el) = self.owning_element(r) else { return };
        let owner = self.wrap(e, el);
        let m = Member::of(e, owner.get(), v);
        e.release(owner);
        if let Some(mut old) = self.attrs.edges.insert(r, m) {
            old.forget();
        }
    }

    /// Side object `r` is being freed, or its wrapper died: it is no
    /// longer an element's `Attr` or map, and the member its wrapper was
    /// went with that wrapper.
    pub(crate) fn forget_owned(&mut self, r: SideRef, freed: bool) {
        if let Some(mut m) = self.attrs.edges.remove(&r) {
            m.forget();
        }
        if !freed {
            return;
        }
        self.forget_loose(r);
        let (el, k) = match &self.sides.get(r).data {
            SideData::Attr(a) => match a.element() {
                Some(el) => (el, Some(key(el, a.ns, a.local))),
                None => return,
            },
            SideData::AttrMap(Held::Node(n)) | SideData::TokenList(Held::Node(n)) | SideData::StringMap(Held::Node(n)) | SideData::Implementation(Held::Node(n)) => (n.id(), None),
            SideData::Style(s) => match s.element() {
                Some(el) => (el, None),
                None => return,
            },
            SideData::Sheet(s) => match s.node().filter(|_| !s.detached) {
                Some(el) => (el, None),
                None => return,
            },
            _ => return,
        };
        let sheet = match &self.sides.get(r).data {
            SideData::Sheet(s) => Some(PerElement::Sheet(s.key.0, s.key.1)),
            _ => None,
        };
        match k {
            Some(k) if self.attrs.by_attr.get(&k) == Some(&r) => drop(self.attrs.by_attr.remove(&k)),
            Some(_) => {}
            None => {
                let kinds = [PerElement::Map, PerElement::TokenList, PerElement::Style, PerElement::StringMap, PerElement::Implementation];
                let kinds = kinds.into_iter().chain(sheet);
                for k in kinds.map(|o| (el.index(), o)) {
                    if self.attrs.maps.get(&k) == Some(&r) {
                        self.attrs.maps.remove(&k);
                    }
                }
            }
        }
        self.disown(el, r);
    }

    /// `r`, object `kind` of `el`, is no longer one: it lives while
    /// script holds it, and `el` makes another when asked.
    pub(crate) fn release_owned(&mut self, el: NodeId, r: SideRef, kind: PerElement) {
        if self.attrs.maps.get(&(el.index(), kind)) == Some(&r) {
            self.attrs.maps.remove(&(el.index(), kind));
        }
        if let Some(m) = self.attrs.edges.remove(&r) {
            self.attrs.released.push((el, m));
        }
        self.disown(el, r);
    }

    /// Takes the members of the objects let go of off their elements'
    /// wrappers.
    pub(crate) fn clear_released(&mut self, e: &mut E) {
        for (_, mut m) in std::mem::take(&mut self.attrs.released) {
            m.clear(e);
        }
    }

    /// `n`'s wrapper is gone, and the members it held with it.
    pub(crate) fn drop_owned(&mut self, n: NodeId) {
        for (_, m) in self.attrs.released.iter_mut().filter(|(el, _)| *el == n) {
            m.forget();
        }
        for r in self.attrs.owned.get(&n.index()).into_iter().flatten() {
            if let Some(mut m) = self.attrs.edges.remove(r) {
                m.forget();
            }
        }
    }

    pub(crate) fn trace_owned(&self, n: NodeId, t: &mut E::Tracer) {
        for r in self.attrs.owned.get(&n.index()).into_iter().flatten() {
            if let Some(m) = self.attrs.edges.get(r) {
                m.trace(t);
            }
        }
    }

    pub(crate) fn unlink_owned(&mut self, n: NodeId, u: &mut E::Unlinker) {
        for (_, m) in self.attrs.released.iter_mut().filter(|(el, _)| *el == n) {
            m.unlink(u);
        }
        for r in self.attrs.owned.get(&n.index()).into_iter().flatten() {
            if let Some(mut m) = self.attrs.edges.remove(r) {
                m.unlink(u);
            }
        }
    }

    pub(crate) fn close_owned(&mut self, e: &mut E) {
        let released = std::mem::take(&mut self.attrs.released).into_iter().map(|(_, m)| m);
        for mut m in std::mem::take(&mut self.attrs.edges).into_values().chain(released) {
            m.close(e);
        }
    }
}
