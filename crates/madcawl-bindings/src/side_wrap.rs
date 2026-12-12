//! A side object's wrapper (`side.rs`): made when script first needs
//! it, placed in no tree, and let go of once found dead.

use madcawl_js::{Engine, Owned, Tree};

use crate::host::DomHost;
use crate::side::SideRef;

impl<E: Engine> DomHost<E> {
    /// The wrapper of side object `r`, made if it has none or the one it
    /// has is dead, with a count for the caller.
    pub(crate) fn wrap_side(&mut self, e: &mut E, r: SideRef) -> Owned<E::Value> {
        self.wrap_side_in(e, r, self.realm)
    }

    /// [`DomHost::wrap_side`], a wrapper it has to make made in `realm`.
    pub(crate) fn wrap_side_in(&mut self, e: &mut E, r: SideRef, realm: E::Realm) -> Owned<E::Value> {
        let w = self.sides.get(r).wrapper;
        if w != 0 {
            if let Some(v) = e.wrapper_upgrade(w & !1) {
                return v;
            }
            self.side_wrapper_gone(e, r);
        }
        let obj = r.host_ref();
        let v = e.new_wrapper(realm, self.sides.get(r).data.class::<E>(), obj);
        let word = E::wrapper_word(v.get());
        self.sides.get_mut(r).wrapper = word;
        self.sides.inc(r);
        if E::PLACES_WRAPPERS {
            if !self.place_side(e, r) {
                self.unplaced_sides.push(r);
            }
            self.keep_target(e, r, v.get());
            self.keep_child_list(e, r, v.get());
            self.keep_owned(e, r, v.get());
            self.keep_dependents(e, r, v.get());
        }
        v
    }

    /// The wrapper of side object `r` with a count, when `r` is still a
    /// side object and its wrapper lives; one found dead is let go of.
    pub(crate) fn live_side_wrapper(&mut self, e: &mut E, r: SideRef) -> Option<Owned<E::Value>> {
        let w = self.sides.of(r.host_ref()).map_or(0, |r| self.sides.get(r).wrapper);
        if w == 0 {
            return None;
        }
        let v = e.wrapper_upgrade(w & !1);
        if v.is_none() {
            self.side_wrapper_gone(e, r);
        }
        v
    }

    /// Place the wrapper of `r` in no tree: it lives while script holds
    /// it. `false` when the engine could not place it now.
    fn place_side(&mut self, e: &mut E, r: SideRef) -> bool {
        let word = self.sides.get(r).wrapper & !1;
        let mut refused = Vec::new();
        if !e.place_wrappers(Tree::New, &[word], &mut refused) {
            return false;
        }
        if !refused.is_empty() {
            self.side_wrapper_gone(e, r);
        }
        true
    }

    /// Place the side wrappers the engine could not place before.
    pub(crate) fn place_sides(&mut self, e: &mut E) {
        for r in std::mem::take(&mut self.unplaced_sides) {
            let live = self.sides.map.get(&r.0).is_some_and(|s| s.wrapper != 0);
            if live && !self.place_side(e, r) {
                self.unplaced_sides.push(r);
            }
        }
    }

    /// The wrapper of `r` is gone or refused: clear its word and its count.
    fn side_wrapper_gone(&mut self, e: &mut E, r: SideRef) {
        self.drop_side_members(r);
        let w = std::mem::take(&mut self.sides.get_mut(r).wrapper);
        if w & 1 != 0 {
            // SAFETY: the count the preserved edge held
            e.release(unsafe { Owned::from_raw(E::wrapper_value(w & !1)) });
        }
        self.sides.dec(r);
    }
}
