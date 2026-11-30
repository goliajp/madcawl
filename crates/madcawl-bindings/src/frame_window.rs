//! A child navigable's window members (`frames.rs`), the `length` of
//! every window, the iframe's `contentWindow` and `contentDocument`, and
//! the stand-in script gets for a window of another origin: an object of
//! the realm of the window whose script reaches it, one for each such
//! pair, whose accessors answer what the standard lets other origins
//! read (`window`, `self`, `frames`, `parent`, `top`, `opener`,
//! `closed`, `length`), with `postMessage` (`window_messages.rs`);
//! reading, writing or defining any other member throws a SecurityError.
//! A child window's `parent` and `top` are accessors that give such a
//! stand-in once the window above is of another origin. `location`,
//! `focus`, `blur` and `close` are not done yet.

use madcawl_dom::NodeId;
use madcawl_js::{Ctx, Engine, HostFn, Owned, Root};

use crate::convert::{plain, throw_dom};
use crate::host::DomHost;
use crate::window::put;
use crate::window_messages::{pack, unpack};

/// The stand-in's members, in the order of its getters.
const STUB_MEMBERS: [&str; 8] = ["window", "self", "frames", "parent", "top", "opener", "closed", "length"];

impl<E: Engine> DomHost<E> {
    /// Put window `w`'s members on its global, before any script of its
    /// own runs.
    pub(crate) fn install_frame_window(&mut self, e: &mut E, w: u64) {
        let f = &self.frames.live[&w];
        let (realm, el, doc) = (f.realm, f.element.id(), f.doc.id());
        let global = e.global(realm);
        let g = global.get();
        for name in ["window", "self", "frames"] {
            put(e, self, g, name, g);
        }
        for (name, get) in [("parent", member_abi::<E, 3> as HostFn), ("top", member_abi::<E, 4>)] {
            let get = self.window_fn(e, realm, name, 0, get, pack(w, w));
            let ok = e.define_accessor(realm, g, name, get.get(), E::undefined(), false);
            assert!(ok, "defining {name} on a child window");
            e.release(get);
        }
        let values = [("frameElement", self.wrap(e, el)), ("document", self.wrap(e, doc))];
        for (name, v) in values {
            put(e, self, g, name, v.get());
            e.release(v);
        }
        put(e, self, g, "opener", E::null());
        let ok = e.define_interfaces(self, realm, g, Self::INTERFACES);
        assert!(ok, "putting the interface objects on a child window");
        self.install_functions(e, realm, g, w);
        self.install_tree_members(e, realm, g, w);
        e.release(global);
    }

    /// `length` of window `w` on its global of `realm`, how many child
    /// navigables its document has, and its messaging members.
    pub(crate) fn install_tree_members(&mut self, e: &mut E, realm: E::Realm, global: E::Value, w: u64) {
        let get = self.window_fn(e, realm, "length", 0, member_abi::<E, 7>, pack(w, w));
        let ok = e.define_accessor(realm, global, "length", get.get(), E::undefined(), false);
        assert!(ok, "defining length on a global object");
        e.release(get);
        self.install_messaging(e, realm, global, w);
    }

    fn child_count(&self, w: u64) -> usize {
        self.frames.live.values().filter(|f| f.parent == w).count()
    }

    /// The iframe's document, when its origin is its parent's.
    pub(crate) fn content_document(&self, el: NodeId) -> Option<NodeId> {
        let f = &self.frames.live[self.frames.by_element.get(&el.index())?];
        f.same_origin.then(|| f.doc.id())
    }

    /// The iframe's window as its parent's script reaches it: its
    /// WindowProxy, or the stand-in when its origin is another.
    pub(crate) fn content_window(&mut self, e: &mut E, el: NodeId) -> Option<Owned<E::Value>> {
        let w = *self.frames.by_element.get(&el.index())?;
        let f = &self.frames.live[&w];
        if f.same_origin {
            return Some(self.window_value(e, w));
        }
        let parent = f.parent;
        Some(self.stand_in(e, w, parent))
    }

    /// The stand-in for window `w` that script of window `viewer` gets,
    /// made in `viewer`'s realm and the same object while both live;
    /// frozen, so its script can leave nothing there.
    pub(crate) fn stand_in(&mut self, e: &mut E, w: u64, viewer: u64) -> Owned<E::Value> {
        if let Some(s) = self.frames.messages.stand_ins.get(&(w, viewer)) {
            return e.retain(s.get());
        }
        let realm = self.realm_of(viewer).expect("a live window");
        let data = pack(w, viewer);
        let o = e.new_object(realm);
        let getters: [HostFn; 8] = [
            member_abi::<E, 0>, member_abi::<E, 0>, member_abi::<E, 0>, member_abi::<E, 3>,
            member_abi::<E, 4>, member_abi::<E, 5>, member_abi::<E, 6>, member_abi::<E, 7>,
        ];
        for (name, get) in STUB_MEMBERS.into_iter().zip(getters) {
            let get = self.window_fn(e, realm, name, 0, get, data);
            let ok = e.define_accessor(realm, o.get(), name, get.get(), E::undefined(), true);
            assert!(ok, "defining {name} on a window's stand-in");
            e.release(get);
        }
        let post = self.window_fn(e, realm, "postMessage", 1, crate::window_messages::stand_in_post_abi::<E>, data);
        put(e, self, o.get(), "postMessage", post.get());
        let deny = self.window_fn(e, realm, "deny", 1, deny_abi::<E>, data);
        let guard = e.new_cross_origin_object(realm, o.get(), deny.get());
        for v in [post, deny, o] {
            e.release(v);
        }
        if !E::is_thrown(guard.get()) {
            let kept = Root::new(e.retain(guard.get()));
            self.frames.messages.stand_ins.insert((w, viewer), kept);
        }
        guard
    }
}

/// Any member of a window of another origin besides those the standard
/// lets it reach.
fn deny<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: u64, _: E::Value, _: &[E::Value]) -> Owned<E::Value> {
    let _thrown = throw_dom(e, h, "SecurityError", "a window of another origin");
    E::thrown()
}

// SAFETY: called as a host function made for E and DomHost<E>
unsafe extern "C" fn deny_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op_data(ctx, this, argv, argc, deny::<E>) }
}

/// Member `I` of `STUB_MEMBERS` of window `w` as script of window
/// `viewer` reaches it, both packed in `data`; `length` (7), and
/// `parent` and `top` of a child window, are a window's own too. A
/// window that is gone is closed and has no parent.
fn member<E: Engine, const I: usize>(e: &mut E, h: &mut DomHost<E>, data: u64, _: E::Value, _: &[E::Value]) -> Owned<E::Value> {
    let (w, viewer) = unpack(data);
    let parent = h.frames.live.get(&w).map_or(0, |f| f.parent);
    match I {
        7 => plain::<E>(E::number(h.child_count(w) as f64)),
        6 => plain::<E>(E::boolean(!h.is_window(w))),
        5 => plain::<E>(E::null()),
        _ if !h.is_window(w) => plain::<E>(E::null()),
        4 => h.window_seen_by(e, 0, viewer),
        3 => h.window_seen_by(e, parent, viewer),
        _ => h.window_seen_by(e, w, viewer),
    }
}

// SAFETY: called as a host function made for E and DomHost<E>
unsafe extern "C" fn member_abi<E: Engine, const I: usize>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op_data(ctx, this, argv, argc, member::<E, I>) }
}
