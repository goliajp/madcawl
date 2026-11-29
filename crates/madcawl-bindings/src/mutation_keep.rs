//! What keeps a mutation observer alive (`mutation.rs`): the wrappers of
//! the nodes it is registered on, each holding the observer's wrapper as
//! a member, and while it is pending, a handle of its own.

use madcawl_dom::NodeId;
use madcawl_js::{Engine, Member, Root};

use crate::host::DomHost;
use crate::mutation::MutationSide;
use crate::side::{SideData, SideRef};

impl<E: Engine> DomHost<E> {
    /// The wrapper of `observer` as a member of `n`'s wrapper.
    pub(crate) fn keep_member(&mut self, e: &mut E, n: NodeId, observer: SideRef) -> Member<E> {
        let node = self.wrap(e, n);
        let obs = self.wrap_side(e, observer);
        let m = Member::of(e, node.get(), obs.get());
        e.release(obs);
        e.release(node);
        m
    }

    /// `n` has a new wrapper, `node`: its registrations' observers that
    /// are alive become its members.
    pub(crate) fn keep_observers_again(&mut self, e: &mut E, n: NodeId, node: E::Value) {
        let Some(list) = self.mutations.regs.get(&n.index()) else { return };
        let lost: Vec<SideRef> = list.iter().filter(|r| r.source.is_none() && r.keep.get().is_none()).map(|r| r.observer).collect();
        for observer in lost {
            let Some(obs) = self.live_side_wrapper(e, observer) else { continue };
            let m = Member::of(e, node, obs.get());
            e.release(obs);
            let list = self.mutations.regs.get_mut(&n.index()).into_iter().flatten();
            if let Some(r) = list.into_iter().find(|r| r.observer == observer && r.source.is_none()) {
                r.keep = m;
            }
        }
    }

    /// `n`'s wrapper died, and the members it held with it.
    pub(crate) fn forget_kept_observers(&mut self, n: NodeId) {
        for r in self.mutations.regs.get_mut(&n.index()).into_iter().flatten() {
            r.keep.forget();
        }
    }

    /// Side object `r`'s wrapper died: if it is an observer, no wrapper of
    /// a node it observes held it, and its registrations go. Its records
    /// go with it.
    pub(crate) fn forget_observer(&mut self, r: SideRef) {
        let observer = matches!(&self.sides.get(r).data, SideData::Mutation(m) if matches!(**m, MutationSide::Observer(..)));
        if !observer || self.mutations.regs.is_empty() {
            return;
        }
        for mut reg in self.take_registrations(|reg| reg.observer == r) {
            // a member of a wrapper that died too, or none
            reg.keep.forget();
        }
    }

    /// Hold `observer` until the next notification; false when its wrapper
    /// is gone, as no script can reach it then.
    pub(crate) fn make_pending(&mut self, e: &mut E, observer: SideRef) -> bool {
        if self.mutations.pending.iter().any(|(o, _)| *o == observer) {
            return true;
        }
        let Some(w) = self.live_side_wrapper(e, observer) else { return false };
        self.mutations.pending.push((observer, Root::new(w)));
        true
    }

    /// The number of observer `r`, in the order observers were made.
    pub(crate) fn observer_number(&self, r: SideRef) -> u64 {
        let SideData::Mutation(m) = &self.sides.get(r).data else { unreachable!("an observer") };
        let MutationSide::Observer(_, n) = &**m else { unreachable!("an observer") };
        *n
    }
}
