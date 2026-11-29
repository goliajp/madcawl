//! A window's EventTarget members, `addEventListener`,
//! `removeEventListener` and `dispatchEvent`, as host functions with
//! the window's id as their data word: the lists and the dispatch are
//! a node's (`listeners.rs`, `event.rs`), and an event dispatched at a
//! window has the window alone as its path.

use madcawl_js::{Ctx, Engine, Owned};

use crate::convert::{Thrown, arg, need, run, side};
use crate::event::Target;
use crate::generated::EventClass;
use crate::host::DomHost;
use crate::shell;

type Value<E> = <E as Engine>::Value;

/// A window's listener list: a window that is gone keeps none.
fn listener<E: Engine>(e: &mut E, h: &mut DomHost<E>, w: u64, args: &[Value<E>], add: bool) -> Result<(), Thrown> {
    let ty = crate::convert::atom(e, h, arg::<E>(args, 0))?;
    let cb = crate::convert::callback_or_null(e, arg::<E>(args, 1))?;
    let o = crate::listeners::options(e, h, arg::<E>(args, 2), add)?;
    let Some(cb) = cb else { return Ok(()) };
    if !h.window_alive(w) {
        return Ok(());
    }
    if add {
        crate::listeners::add(e, h, Target::Window(w), ty, cb, &o);
    } else {
        h.remove_listener(e, Target::Window(w), ty, o.capture, cb);
    }
    Ok(())
}

fn add_listener<E: Engine>(e: &mut E, h: &mut DomHost<E>, w: u64, _: Value<E>, args: &[Value<E>]) -> Owned<Value<E>> {
    run(e, h, |e, h| listener(e, h, w, args, true))
}

fn remove_listener<E: Engine>(e: &mut E, h: &mut DomHost<E>, w: u64, _: Value<E>, args: &[Value<E>]) -> Owned<Value<E>> {
    run(e, h, |e, h| listener(e, h, w, args, false))
}

/// The event's checks are the dispatch's own; at a window that is gone
/// no listener is left to call.
fn dispatch<E: Engine>(e: &mut E, h: &mut DomHost<E>, w: u64, _: Value<E>, args: &[Value<E>]) -> Owned<Value<E>> {
    run(e, h, |e, h| {
        need(e, args, 1)?;
        let r = side(e, h, arg::<E>(args, 0), &EventClass::<E>::DEF)?;
        crate::impls::event_target::dispatch_event(e, h, Target::Window(w), r)
    })
}

// SAFETY: called as a host function made for E and DomHost<E>
pub(crate) unsafe extern "C" fn add_listener_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { shell::op_data(ctx, this, argv, argc, add_listener::<E>) }
}

// SAFETY: as add_listener_abi
pub(crate) unsafe extern "C" fn remove_listener_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { shell::op_data(ctx, this, argv, argc, remove_listener::<E>) }
}

// SAFETY: as add_listener_abi
pub(crate) unsafe extern "C" fn dispatch_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { shell::op_data(ctx, this, argv, argc, dispatch::<E>) }
}
