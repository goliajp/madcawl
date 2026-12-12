//! Dependent abort signals, as `AbortSignal.any` makes them: a dependent
//! signal follows the signals it was made from, or theirs when they are
//! dependent themselves, and aborts with the first of them to abort.
//!
//! A source holds each dependent signal by a count and, on an engine
//! that places wrappers, the dependent's wrapper as a member of its own,
//! so a dependent that script let go of still fires its `abort` event at
//! the listeners on it; the dependent holds its sources by a count. Both
//! let go when the dependent aborts. A cycle of the two with nothing
//! else holding either is garbage the collector frees. The bound: a
//! signal that never aborts keeps every dependent signal made from it
//! that has not aborted, as long as it lives.

use madcawl_js::{Engine, Member};

use crate::event::{Held, Target};
use crate::host::DomHost;
use crate::side::SideRef;

fn side(h: &Held) -> SideRef {
    match h {
        Held::Side(r) => *r,
        _ => unreachable!("a signal holds signals"),
    }
}

impl<E: Engine> DomHost<E> {
    /// A signal following `signals`: aborted already, with the reason of
    /// the first of them that is.
    pub(crate) fn any_signal(&mut self, e: &mut E, signals: &[SideRef]) -> SideRef {
        let r = self.new_signal();
        if let Some(&a) = signals.iter().find(|&&s| self.signal(s).aborted) {
            let reason = self.reason(e, a);
            self.set_aborted(e, r, Some(reason.get()));
            e.release(reason);
            return r;
        }
        self.signal_mut(r).dependent = true;
        let mut sources: Vec<SideRef> = Vec::new();
        for &s in signals {
            let st = self.signal(s);
            let more: Vec<SideRef> = if st.dependent { st.sources.iter().map(side).collect() } else { vec![s] };
            for x in more {
                if !sources.contains(&x) {
                    sources.push(x);
                }
            }
        }
        let w = self.wrap_side(e, r);
        for s in sources {
            let to_source = self.hold_target(Target::Side(s));
            self.signal_mut(r).sources.push(to_source);
            let to_dependent = self.hold_target(Target::Side(r));
            self.signal_mut(s).dependents.push(to_dependent);
            if let Some(sw) = self.live_side_wrapper(e, s) {
                self.keep_dependent(e, s, sw.get(), r, w.get());
                e.release(sw);
            }
        }
        e.release(w);
        r
    }

    /// On an engine that places wrappers, keep `dependent`'s wrapper as
    /// a member of `source`'s wrapper `owner`.
    fn keep_dependent(&mut self, e: &mut E, source: SideRef, owner: E::Value, dependent: SideRef, w: E::Value) {
        if !E::PLACES_WRAPPERS {
            return;
        }
        let m = Member::of(e, owner, w);
        self.signal_edges.entry(source).or_default().push((dependent, m));
    }

    /// Signal `r` got wrapper `w`: it keeps the wrappers of its
    /// dependent signals that have one.
    pub(crate) fn keep_dependents(&mut self, e: &mut E, r: SideRef, w: E::Value) {
        let crate::side::SideData::Signal(s) = &self.sides.get(r).data else { return };
        if !E::PLACES_WRAPPERS || s.dependents.is_empty() {
            return;
        }
        let deps: Vec<SideRef> = s.dependents.iter().map(side).collect();
        for d in deps {
            if let Some(dw) = self.live_side_wrapper(e, d) {
                self.keep_dependent(e, r, w, d, dw.get());
                e.release(dw);
            }
        }
    }

    /// Signal `r` aborted: its dependent signals not aborted yet get its
    /// reason and are returned, each with a count for the caller; every
    /// dependent of `r` lets go of its sources.
    pub(crate) fn abort_dependents(&mut self, e: &mut E, r: SideRef) -> Vec<SideRef> {
        let deps: Vec<SideRef> = self.signal(r).dependents.iter().map(side).collect();
        let mut out = Vec::new();
        for d in deps {
            if !self.signal(d).aborted {
                let reason = self.reason(e, r);
                self.set_aborted(e, d, Some(reason.get()));
                e.release(reason);
                self.sides.inc(d);
                out.push(d);
            }
            self.leave_sources(e, d);
        }
        out
    }

    /// Dependent signal `d` stops following its sources: each lets go of
    /// it and of its wrapper, and it of each.
    fn leave_sources(&mut self, e: &mut E, d: SideRef) {
        for held in std::mem::take(&mut self.signal_mut(d).sources) {
            let s = side(&held);
            let list = &mut self.signal_mut(s).dependents;
            let at = list.iter().position(|x| side(x) == d).expect("a source holds its dependent");
            let back = list.remove(at);
            let edge = self.signal_edges.get_mut(&s).and_then(|v| v.iter().position(|(x, _)| *x == d).map(|i| v.remove(i).1));
            if let Some(mut m) = edge {
                // a member lives only while the source's wrapper does
                // (`drop_side_members` forgets them with it)
                match self.live_side_wrapper(e, s) {
                    Some(sw) => {
                        m.clear(e);
                        e.release(sw);
                    }
                    None => m.forget(),
                }
            }
            if self.signal_edges.get(&s).is_some_and(Vec::is_empty) {
                self.signal_edges.remove(&s);
            }
            self.let_go_held(back);
            self.let_go_held(held);
        }
    }
}
