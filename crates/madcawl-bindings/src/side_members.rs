//! A side object's members, freeing the side objects no one counts, and
//! giving back what every side object holds when the host closes.

use madcawl_js::{Engine, HostRef, Owned};

use crate::host::DomHost;
use crate::side::SideRef;

impl<E: Engine> DomHost<E> {
    /// `r`'s wrapper is gone: on an engine that keeps members beside the
    /// wrapper, so are its members.
    pub(crate) fn drop_side_members(&mut self, r: SideRef) {
        if !E::PLACES_WRAPPERS {
            return;
        }
        let deps = self.signal_edges.remove(&r).into_iter().flatten().map(|(_, m)| m);
        for mut m in self.details.remove(&r).into_iter().chain(self.target_edges.remove(&r)).chain(deps) {
            m.forget();
        }
        self.forget_fixed(r);
        self.forget_owned(r, false);
        self.streams.forget(r);
        for mut l in self.side_listeners.remove(&r).unwrap_or_default() {
            l.callback.forget();
        }
        self.forget_observer(r);
        self.forget_box_observer(r);
    }

    /// Give back every side object's preserved wrapper edge, its members
    /// and the nodes it holds: the host is closing.
    pub(crate) fn close_sides(&mut self, e: &mut E) {
        self.close_fixed(e);
        self.close_owned(e);
        let deps = std::mem::take(&mut self.signal_edges).into_values().flatten().map(|(_, m)| m);
        let edges = std::mem::take(&mut self.target_edges).into_values().chain(std::mem::take(&mut self.list_edges).into_values()).chain(deps);
        for mut m in std::mem::take(&mut self.details).into_values().chain(edges) {
            m.close(e);
        }
        for mut l in std::mem::take(&mut self.side_listeners).into_values().flatten() {
            l.callback.close(e);
        }
        let mut held = Vec::new();
        for s in self.sides.map.values_mut() {
            s.data.release(&mut held);
            if s.wrapper & 1 != 0 {
                s.wrapper &= !1;
                // SAFETY: the count the preserved edge held
                e.release(unsafe { Owned::from_raw(E::wrapper_value(s.wrapper)) });
            }
        }
        for x in held {
            self.let_go_held(x);
        }
    }

    /// Free the side objects no one counts, give back what they held,
    /// and pass on the candidates; whether anything changed.
    pub(crate) fn settle_sides(&mut self, e: &mut E) -> bool {
        let mut held = Vec::new();
        let zero = std::mem::take(&mut self.sides.zero);
        let changed = !zero.is_empty();
        for addr in zero {
            let live = self.sides.map.get(&addr).is_some_and(|s| s.count() == 0);
            if live {
                self.forget_list(SideRef::at(addr));
                self.forget_owned(SideRef::at(addr), true);
            }
            if live && let Some(mut s) = self.sides.map.remove(&addr) {
                s.data.release(&mut held);
                if let Some(mut d) = self.details.remove(&SideRef::at(addr)) {
                    d.clear(e);
                }
                self.streams.free(e, SideRef::at(addr));
                for mut l in self.side_listeners.remove(&SideRef::at(addr)).unwrap_or_default() {
                    l.callback.clear(e);
                }
                e.forget(HostRef::new(addr).expect("nonzero"));
            }
        }
        for x in held {
            self.let_go_held(x);
        }
        for addr in std::mem::take(&mut self.sides.suspects) {
            if self.sides.map.contains_key(&addr) {
                e.suspect(HostRef::new(addr).expect("nonzero"));
            }
        }
        changed
    }
}
