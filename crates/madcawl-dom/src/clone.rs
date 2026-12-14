//! Cloning a node for script (`cloneNode`): a copy owned by the node's
//! node document, in no tree, with its descendants when asked, and a
//! template's contents copied with them; and the standard's node
//! equality (`isEqualNode`), the two trees walked side by side.

use crate::dom::{Dom, NodeId};
use crate::node::NodeKind;
use crate::tree::Extra;

impl Dom {
    /// A copy of `n`, and of everything below it when `deep`; `None`
    /// for a document, which is not copied here, and when the node or
    /// byte limit stops the copy, whose part made is then let go of.
    pub fn clone_node(&mut self, n: NodeId, deep: bool) -> Option<NodeId> {
        if self.kind(n) == NodeKind::Document {
            return None;
        }
        let cut = std::mem::take(&mut self.cut);
        let doc = self.n(n.index()).owner;
        let copy = self.copy_tree(n.index(), doc, deep);
        let refused = self.cut.is_some();
        self.cut = cut;
        match (copy, refused) {
            (Some(c), false) => Some(NodeId::at(c)),
            (Some(c), true) => {
                // a DOM freed by count frees it as it does any tree let go of
                if self.by_count {
                    let held = self.hold(NodeId::at(c));
                    self.let_go(held);
                }
                None
            }
            (None, _) => None,
        }
    }

    /// A copy of `x` owned by `doc`, with its children when `deep`; it
    /// stops at the first refusal, which `cut` then records.
    fn copy_tree(&mut self, x: u32, doc: u32, deep: bool) -> Option<u32> {
        let kind = self.kind_of(x);
        let copy = match kind {
            NodeKind::Element => self.clone_element(x, doc, deep)?,
            NodeKind::Text | NodeKind::Comment | NodeKind::ProcessingInstruction => {
                let s = self.char_data(x).clone();
                let c = self.new_char_data(kind, doc, s)?;
                self.m(c).name = self.n(x).name;
                c
            }
            NodeKind::Doctype => {
                let strings = self.doctype(NodeId::at(x)).expect("a doctype's strings").clone();
                let d = self.new_node(NodeKind::Doctype, doc)?;
                self.rare_mut(d).extra = Some(Box::new(Extra::Doctype(strings)));
                d
            }
            NodeKind::Fragment => self.new_node(NodeKind::Fragment, doc)?,
            NodeKind::Document => unreachable!("a document has no parent"),
        };
        if deep && kind.is_container() {
            let mut c = self.n(x).first();
            while c != 0 && self.cut.is_none() {
                let Some(cc) = self.copy_tree(c, doc, true) else { break };
                self.insert(copy, cc, 0);
                c = self.n(c).next;
            }
        }
        Some(copy)
    }
}

impl Dom {
    /// Whether `a` and `b` are equal as the DOM Standard has it: the
    /// same kind, name, attributes and data, and children equal in order.
    pub fn is_equal_node(&self, a: NodeId, b: NodeId) -> bool {
        let (ra, rb) = (a.index(), b.index());
        let (mut x, mut y) = (ra, rb);
        loop {
            if !self.equal_alone(x, y) || self.child_count(x) != self.child_count(y) {
                return false;
            }
            (x, y) = (self.next_in(x, ra), self.next_in(y, rb));
            match (x, y) {
                (0, 0) => return true,
                (0, _) | (_, 0) => return false,
                _ => {}
            }
        }
    }

    fn child_count(&self, x: u32) -> usize {
        self.children(NodeId::at(x)).count()
    }

    /// Equal leaving the children aside.
    fn equal_alone(&self, x: u32, y: u32) -> bool {
        let (a, b) = (NodeId::at(x), NodeId::at(y));
        let kind = self.kind_of(x);
        if kind != self.kind_of(y) {
            return false;
        }
        match kind {
            NodeKind::Element => {
                if self.element_ns(a) != self.element_ns(b) || self.prefix(a) != self.prefix(b) || self.local_name(a) != self.local_name(b) {
                    return false;
                }
                let n = self.attributes(a).count();
                n == self.attributes(b).count()
                    && self.attributes(a).all(|p| self.attributes(b).any(|q| q.ns == p.ns && q.local == p.local && q.value == p.value))
            }
            NodeKind::Text | NodeKind::Comment => self.text(a) == self.text(b),
            NodeKind::ProcessingInstruction => self.pi_target(a) == self.pi_target(b) && self.text(a) == self.text(b),
            NodeKind::Doctype => self.doctype(a) == self.doctype(b),
            NodeKind::Document | NodeKind::Fragment => true,
        }
    }
}
