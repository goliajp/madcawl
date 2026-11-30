//! The window's view members of CSSOM View: `innerWidth` and
//! `innerHeight`, `outerWidth` and `outerHeight`, and
//! `devicePixelRatio`, read from the viewport the embedder gives
//! (`media.rs`) at each read. A windowless page has no window chrome, so
//! its outer size is its inner size. They are accessors on the global;
//! the standard's [Replaceable] (a page's assignment shadows the member)
//! is not acted on.

use madcawl_js::{Bound, Ctx, Engine, HostFn};

use crate::convert::run;
use crate::host::DomHost;
use crate::impls::screen::whole;

/// The accessors' names, in the order of `value`'s index.
const NAMES: [&str; 5] = ["innerWidth", "innerHeight", "outerWidth", "outerHeight", "devicePixelRatio"];

fn value<E: Engine, const I: usize>(e: &mut E, h: &mut DomHost<E>, _: E::Value, _: &[E::Value]) -> madcawl_js::Owned<E::Value> {
    let d = &h.media.device;
    let v = match I {
        0 | 2 => f64::from(whole(d.width)),
        1 | 3 => f64::from(whole(d.height)),
        _ => d.scale,
    };
    run(e, h, |_, _| Ok(v))
}

// SAFETY: called as a host function made for E and DomHost<E>
unsafe extern "C" fn value_abi<E: Engine, const I: usize>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op(ctx, this, argv, argc, value::<E, I>) }
}

impl<E: Engine> DomHost<E> {
    /// Define the view members' accessors on `global`.
    pub(crate) fn install_view(&mut self, e: &mut E, global: E::Value) {
        let getters: [HostFn; 5] = [value_abi::<E, 0>, value_abi::<E, 1>, value_abi::<E, 2>, value_abi::<E, 3>, value_abi::<E, 4>];
        for (name, get) in NAMES.into_iter().zip(getters) {
            // SAFETY: every function here reads its context as E and DomHost<E>
            let bound = unsafe { Bound::<HostFn, E, DomHost<E>>::host_fn(get) };
            let get = e.new_function(self.realm, name, 0, bound, 0);
            let ok = e.define_accessor(self.realm, global, name, get.get(), E::undefined(), false);
            assert!(ok, "defining {name} on the global object");
            e.release(get);
        }
    }
}
