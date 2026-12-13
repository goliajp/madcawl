//! A node as a host object: the collector's callbacks and the wrapper
//! protocol.
//!
//! The counted edges out of a node are the DOM's (parent, children,
//! node document, template contents, inert document), its listeners,
//! the wrappers of its `childNodes`, `children`, `attributes` and
//! `Attr`s and of the observers registered on it (member handles), and
//! its wrapper when preserved. Each is
//! reported once. A node in a document is never entered, unless script
//! made the document, which only counts hold; leaving a document makes
//! a node a candidate.

use std::marker::PhantomData;

use madcawl_dom::{Edge, NodeId};
use madcawl_js::{Deadline, Engine, HostOps, HostRef, Owned, Step, Tracer, Unlinker};

use crate::host::DomHost;

pub struct NodeOps<E>(PhantomData<E>);

impl<E: Engine> NodeOps<E> {
    pub const OPS: HostOps<E, DomHost<E>> = HostOps {
        traverse: traverse::<E>,
        unlink: unlink::<E>,
        can_skip: can_skip::<E>,
        wrapper_needs_preserve: preserve::<E>,
        wrapper_died: died::<E>,
    };
}

fn traverse<E: Engine>(h: &DomHost<E>, obj: HostRef, t: &mut E::Tracer) {
    let n = h.node(obj);
    h.dom.host_edges(n, |edge| {
        let (Edge::Parent(m) | Edge::Child(m) | Edge::Document(m) | Edge::Contents(m) | Edge::Inert(m)) =
            edge;
        t.host(h.host_ref(m));
    });
    for l in h.listeners_of(n) {
        l.callback.trace(t);
    }
    for elements in [false, true] {
        if let Some(m) = h.list_edges.get(&(n.index(), elements)) {
            m.trace(t);
        }
    }
    h.trace_owned(n, t);
    for r in h.mutations.regs.get(&n.index()).into_iter().flatten() {
        r.keep.trace(t);
    }
    h.trace_kept_boxes(n, t);
    let w = h.dom.wrapper(n);
    if w & 1 != 0 {
        t.value(E::wrapper_value(w & !1));
    }
}

fn unlink<E: Engine>(h: &mut DomHost<E>, obj: HostRef, u: &mut E::Unlinker) {
    let n = h.node(obj);
    for mut l in h.take_listeners(n) {
        l.callback.unlink(u);
    }
    for elements in [false, true] {
        if let Some(mut m) = h.list_edges.remove(&(n.index(), elements)) {
            m.unlink(u);
        }
    }
    h.unlink_owned(n, u);
    for r in h.mutations.regs.get_mut(&n.index()).into_iter().flatten() {
        r.keep.unlink(u);
    }
    h.unlink_kept_boxes(n, u);
    let w = h.dom.wrapper(n);
    if w & 1 != 0 {
        h.dom.set_wrapper_preserved(n, false);
        // SAFETY: the count the preserved edge held on the wrapper
        u.release(unsafe { Owned::from_raw(E::wrapper_value(w & !1)) });
    }
    h.dom.unlink_node(n);
}

fn can_skip<E: Engine>(h: &DomHost<E>, obj: HostRef) -> bool {
    h.dom.in_kept_document(h.node(obj))
}

fn preserve<E: Engine>(h: &mut DomHost<E>, obj: HostRef) {
    let n = h.node(obj);
    h.dom.set_wrapper_preserved(n, true);
}

fn died<E: Engine>(h: &mut DomHost<E>, obj: HostRef) {
    let n = h.node(obj);
    h.dom.clear_wrapper(n);
    h.drop_members(n);
}

impl<E: Engine> DomHost<E> {
    /// What the host keeps of node `n`, freed, let go of.
    pub(crate) fn forget_node(&mut self, e: &mut E, n: NodeId) {
        self.forget_script(n);
        self.forget_observed(e, n);
        self.forget_observed_box(e, n);
        if !self.nonces.is_empty() {
            self.nonces.remove(&n.index());
        }
        if !self.frames.wrapped.is_empty() {
            self.frames.wrapped.remove(&n.index());
        }
        for mut l in self.take_listeners(n) {
            l.callback.clear(e);
        }
        e.forget(self.host_ref(n));
    }

    /// Run the cycle collector until `deadline`.
    pub fn collect(&mut self, e: &mut E, deadline: Deadline) -> Step {
        self.settle(e);
        let step = e.collect_cycles(self, deadline);
        self.collect_due = step == Step::More;
        self.settle(e);
        step
    }
}
