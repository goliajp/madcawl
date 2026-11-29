//! A record of the changes that may change the computed styles of the
//! document, for a reader that keeps its styles across changes and
//! restyles only what an attribute change reaches. Nothing is recorded,
//! and nothing allocated, until the reader asks. Each attribute change
//! of an element in the document is kept with its name, and the old
//! value of an `id` or `class`; a change outside the document is left
//! out. Any other change in the document (an insertion, a removal, a
//! text change, a namespaced attribute), or more changes than the record
//! holds, marks the record whole: the reader styles everything again.

use madcawl_html::AttrNamespace;
use madcawl_str::{Atom, DomString, atom};

use crate::dom::{Dom, NodeId};
use crate::tree::Change;

/// An attribute change of an element in the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleChange {
    pub el: NodeId,
    /// Its local name; the attribute has no namespace
    pub name: Atom,
    /// For `id` and `class`, the value before; `None` when it had none
    /// or for any other attribute
    pub old: Option<DomString>,
}

pub(crate) struct StyleLog {
    changes: Vec<StyleChange>,
    cap: usize,
    whole: bool,
    /// The attribute change about to be notified was described
    noted: bool,
}

impl Dom {
    /// Starts recording, at most `cap` attribute changes between two
    /// `take_style_changes`; the first take is whole.
    pub fn track_style(&mut self, cap: usize) {
        assert!(cap > 0, "room for one change");
        if self.style_log.is_none() {
            self.style_log = Some(Box::new(StyleLog { changes: Vec::new(), cap, whole: true, noted: false }));
        }
    }

    pub fn tracks_style(&self) -> bool {
        self.style_log.is_some()
    }

    /// Moves the attribute changes since the last call into `out`, in
    /// order; false when the record is whole (`out` then gets nothing).
    pub fn take_style_changes(&mut self, out: &mut Vec<StyleChange>) -> bool {
        let Some(l) = self.style_log.as_mut() else { return false };
        let kept = !std::mem::take(&mut l.whole);
        if kept {
            out.append(&mut l.changes);
        }
        l.changes.clear();
        kept
    }

    /// Describes the change of attribute `local` in `ns` of element `el`
    /// about to be made, while the record is kept.
    #[cold]
    #[inline(never)]
    pub(crate) fn note_style_attr(&mut self, el: u32, ns: AttrNamespace, local: Atom) {
        let n = NodeId::at(el);
        let inside = self.in_main_tree(n);
        let old = (inside && (local == atom!("id") || local == atom!("class"))).then(|| self.attribute(n, local).cloned()).flatten();
        let Some(l) = self.style_log.as_mut() else { return };
        if ns != AttrNamespace::None || l.whole {
            return;
        }
        l.noted = true;
        if !inside {
            return;
        }
        if l.changes.len() == l.cap {
            l.whole = true;
            l.changes = Vec::new();
            return;
        }
        l.changes.push(StyleChange { el: n, name: local, old });
    }

    /// As `note_style_attr`, for attribute `k` of `el` in the order
    /// `attributes` gives them.
    pub(crate) fn note_style_attr_at(&mut self, el: NodeId, k: usize) {
        let named = self.style_log.as_ref().and_then(|_| self.attributes(el).nth(k).map(|a| (a.ns, a.local)));
        if let Some((ns, local)) = named {
            self.note_style_attr(el.index(), ns, local);
        }
    }

    #[cold]
    #[inline(never)]
    pub(crate) fn log_style(&mut self, change: &Change) {
        let in_doc = match *change {
            Change::Inserted(n) | Change::Text(n) => self.in_main_tree(NodeId::at(n)),
            Change::Removed { parent, .. } => self.in_main_tree(NodeId::at(parent)),
            Change::Attributes(_) | Change::Freed(_) => false,
        };
        let Some(l) = self.style_log.as_mut() else { return };
        match change {
            Change::Attributes(_) if std::mem::take(&mut l.noted) => {}
            Change::Attributes(_) => l.whole = true,
            _ if in_doc => l.whole = true,
            _ => {}
        }
        if l.whole {
            l.changes = Vec::new();
        }
    }
}

#[cfg(test)]
mod tests {
    use madcawl_str::{DomString, atom};

    use super::*;

    fn el(dom: &mut Dom, parent: NodeId) -> NodeId {
        let e = dom.new_element(b"div").unwrap();
        dom.insert_node(parent, e, None);
        e
    }

    #[test]
    fn attribute_changes_in_the_document_are_kept_with_the_old_class() {
        let mut dom = Dom::new();
        let doc = dom.document();
        let a = el(&mut dom, doc);
        let mut out = Vec::new();
        assert!(!dom.take_style_changes(&mut out), "nothing kept before it is asked");
        dom.track_style(4);
        assert!(!dom.take_style_changes(&mut out), "the first take is whole");
        dom.set_attribute(a, atom!("class"), b"x");
        dom.set_attribute(a, atom!("class"), b"y");
        dom.set_attribute(a, atom!("title"), b"t");
        assert!(dom.take_style_changes(&mut out));
        let old = |c: &StyleChange| c.old.clone();
        assert_eq!(out.iter().map(old).collect::<Vec<_>>(), vec![None, Some(DomString::from_wtf8(b"x")), None]);
        assert_eq!(out[2].name, atom!("title"));
        out.clear();
        let gone = dom.new_element(b"p").unwrap();
        dom.set_attribute(gone, atom!("class"), b"z");
        assert!(dom.take_style_changes(&mut out) && out.is_empty(), "outside the document: left out");
    }

    #[test]
    fn a_change_to_the_tree_or_too_many_make_it_whole() {
        let mut dom = Dom::new();
        let doc = dom.document();
        let a = el(&mut dom, doc);
        dom.track_style(2);
        let mut out = Vec::new();
        dom.take_style_changes(&mut out);
        let detached = dom.new_element(b"p").unwrap();
        let t = dom.new_text(DomString::from_wtf8(b"t")).unwrap();
        dom.insert_node(detached, t, None);
        assert!(dom.take_style_changes(&mut out), "a tree outside the document changes nothing");
        dom.insert_node(a, detached, None);
        assert!(!dom.take_style_changes(&mut out), "an insertion into the document");
        for v in [&b"1"[..], b"2", b"3"] {
            dom.set_attribute(a, atom!("title"), v);
        }
        assert!(!dom.take_style_changes(&mut out) && out.is_empty(), "past its cap");
        let k = dom.attributes(a).position(|x| x.local == atom!("title")).unwrap();
        dom.remove_attribute(a, k);
        assert!(dom.take_style_changes(&mut out));
        assert_eq!(out.len(), 1);
    }
}
