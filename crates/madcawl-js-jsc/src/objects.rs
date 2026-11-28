//! The framework classes the adapter makes objects of, their records,
//! and their callbacks.
//!
//! - A *function* object calls a host function ([`FnKind::Host`]) or
//!   runs a host microtask ([`FnKind::Micro`]); its prototype is the
//!   realm's `Function.prototype`, so `call`, `apply` and `bind` work.
//! - An *interface* object (`Node`, `Element`) throws when called or
//!   constructed, as an interface without a constructor does.
//! - A *wrapper* stands for a host object. Its record outlives it until
//!   the host is told it died, so a wrapper word the host keeps is
//!   always safe to read.

use std::any::TypeId;
use std::ffi::c_void;

use madcawl_js::{ClassId, HostFn, HostRef};

use crate::ffi::{self, JSClassDefinition, JSClassRef, JSContextRef, JSObjectRef, JSValueRef};
use crate::frame;
use crate::isolate::{Jsc, Shared};
use crate::value::{THROWN, UNDEFINED, Value};

/// Calls host function `f` with a context made for the host type it
/// was instantiated for.
pub(crate) type Thunk = unsafe fn(*mut Jsc, *mut (), HostFn, u64, u64, *const u64, usize) -> u64;
/// Hands an exception nothing caught to the host.
pub(crate) type Report = unsafe fn(*mut Jsc, *mut (), Value);

pub(crate) enum FnKind {
    /// `realm` and `generation` name the realm the function was made in.
    Host { f: HostFn, data: u64, thunk: Thunk, realm: u32, generation: u32 },
    /// `job(arg)`, both counted until it ran.
    Micro { job: Value, arg: Value, realm: u32, generation: u32 },
    Ran,
}

pub(crate) struct FnRec {
    pub kind: FnKind,
    pub host_type: TypeId,
}

pub(crate) struct WrapRec {
    pub obj: HostRef,
    /// The class table, as `&'static ClassDef<Jsc, H>` for `host_type`.
    pub def: *const (),
    pub id: ClassId,
    pub host_type: TypeId,
    pub js: Value,
    /// The slot of the realm it belongs to: the one it was made in, or
    /// the one its host object moved to (`move_wrapper`).
    pub realm: u32,
    /// That realm was detached: its host is gone, and nothing about the
    /// wrapper reaches a host again.
    pub gone: bool,
    /// Finalized: its notice is queued.
    pub dead: bool,
    /// Refused by `wrapper_upgrade`: the host let go of it already, and
    /// it no longer reaches its host object.
    pub orphan: bool,
    /// Protected: in an anchored tree, or never placed. Otherwise kept by
    /// its tree's group alone, and read through `weak`.
    pub strong: bool,
    /// A protected `WeakRef` to the wrapper once it was placed in a
    /// detached tree, 0 before: what tells a wrapper the collector found
    /// dead from a live one before its finalizer runs.
    pub weak: Value,
    /// In a group (`groups.rs`).
    pub grouped: bool,
    /// The object the wrapper's members are kept in, 0 before the first
    /// (`members.rs`); held by the wrapper.
    pub container: Value,
    /// The container's slots, uncounted.
    pub members: Vec<Value>,
    pub shared: *const Shared,
}

pub(crate) struct Classes {
    pub func: JSClassRef,
    pub iface: JSClassRef,
    /// The class every wrapper's class derives from, with the finalizer.
    pub wrapper: JSClassRef,
    /// A class per host class, by id, named as the interface: the
    /// framework answers `Symbol.toStringTag` on a callback object with
    /// its class name, before the prototype chain is looked at.
    pub by_class: std::collections::HashMap<u16, JSClassRef>,
    /// The index getter and length of each host class whose wrappers
    /// answer indices (`lists.rs`), by id.
    pub lists: std::collections::HashMap<u16, crate::lists::ListCalls>,
    /// The named property calls of each host class whose wrappers are
    /// named property maps (`maps.rs`), by id.
    pub maps: std::collections::HashMap<u16, crate::maps::MapCalls>,
}

/// The property callbacks a host class's wrappers have, if any.
pub(crate) enum PropCalls {
    List(crate::lists::ListCalls),
    Map(crate::maps::MapCalls),
}

impl Classes {
    pub(crate) fn new() -> Classes {
        let make = |name: &'static std::ffi::CStr, f: fn(&mut JSClassDefinition)| {
            let mut def = JSClassDefinition::EMPTY;
            def.class_name = name.as_ptr();
            def.attributes = ffi::kJSClassAttributeNoAutomaticPrototype;
            f(&mut def);
            // SAFETY: a complete definition with static strings
            unsafe { ffi::JSClassCreate(&def) }
        };
        Classes {
            func: make(c"Function", |d| {
                d.call_as_function = Some(call_fn);
                d.finalize = Some(finalize_fn);
            }),
            iface: make(c"Function", |d| {
                d.call_as_function = Some(crate::iface::call);
                d.call_as_constructor = Some(crate::iface::construct);
                d.has_instance = Some(crate::iface::has_instance);
                d.finalize = Some(finalize_fn);
            }),
            wrapper: make(c"Object", |d| d.finalize = Some(finalize_wrapper)),
            by_class: std::collections::HashMap::new(),
            lists: std::collections::HashMap::new(),
            maps: std::collections::HashMap::new(),
        }
    }

    /// The class of the wrappers of host class `id`, called `name`; one
    /// with property callbacks when the class has `props`.
    pub(crate) fn wrapper_of(&mut self, id: u16, name: &str, props: Option<PropCalls>) -> JSClassRef {
        let base = self.wrapper;
        let (lists, maps) = (&mut self.lists, &mut self.maps);
        *self.by_class.entry(id).or_insert_with(|| {
            let name = std::ffi::CString::new(name).expect("an interface name has no NUL");
            let mut def = JSClassDefinition::EMPTY;
            def.class_name = name.as_ptr();
            def.attributes = ffi::kJSClassAttributeNoAutomaticPrototype;
            def.parent_class = base;
            match props {
                Some(PropCalls::List(calls)) => {
                    crate::lists::add_callbacks(&mut def);
                    lists.insert(id, calls);
                }
                Some(PropCalls::Map(calls)) => {
                    crate::maps::add_callbacks(&mut def);
                    maps.insert(id, calls);
                }
                None => {}
            }
            // SAFETY: a complete definition; the framework copies the name
            unsafe { ffi::JSClassCreate(&def) }
        })
    }

    pub(crate) fn release(&mut self) {
        for c in [self.func, self.iface, self.wrapper].into_iter().chain(self.by_class.drain().map(|(_, c)| c)) {
            // SAFETY: made here, no object of them is left
            unsafe { ffi::JSClassRelease(c) };
        }
    }
}

/// # Safety
/// `engine` and `host` are the frame's, `host` of type `H`.
pub(crate) unsafe fn thunk<H: 'static>(
    engine: *mut Jsc,
    host: *mut (),
    f: HostFn,
    data: u64,
    this: u64,
    argv: *const u64,
    argc: usize,
) -> u64 {
    // SAFETY: the caller's; the outer engine call is suspended in the
    // framework and does not use either until this returns
    unsafe {
        let (e, h) = (&mut *engine, &mut *host.cast::<H>());
        let mut ctx = madcawl_js::Ctx::new(e, h, data);
        f(&mut ctx, this, argv, argc)
    }
}

/// # Safety
/// As for [`thunk`]; `exception` carries one count.
pub(crate) unsafe fn report<H: madcawl_js::Host<Jsc>>(engine: *mut Jsc, host: *mut (), exception: Value) {
    // SAFETY: the caller's
    let (e, h) = unsafe { (&mut *engine, &mut *host.cast::<H>()) };
    h.report_exception(e, Jsc::owned(exception));
}

unsafe extern "C" fn call_fn(
    ctx: JSContextRef,
    function: JSObjectRef,
    this: JSObjectRef,
    argc: usize,
    argv: *const JSValueRef,
    exception: *mut JSValueRef,
) -> JSValueRef {
    let f = frame::current();
    // SAFETY: the private data of a function object is its record
    let rec = unsafe { &mut *ffi::JSObjectGetPrivate(function).cast::<FnRec>() };
    // SAFETY: the frame's engine, suspended in the framework
    let e = unsafe { &mut *f.engine };
    match rec.kind {
        FnKind::Host { .. } if e.halted() => halted(exception),
        FnKind::Host { f: hf, data, thunk, realm, generation } => {
            assert_eq!(rec.host_type, f.host_type, "one host type per isolate");
            let this = if this.is_null() { UNDEFINED.0 } else { this as u64 };
            let saved = e.running.replace((realm, generation));
            // SAFETY: the frame's pointers; `JSValueRef` is the value word
            let r = Value(unsafe { thunk(f.engine, f.host, hf, data, this, argv.cast(), argc) });
            // SAFETY: as above
            let e = unsafe { &mut *f.engine };
            e.running = saved;
            if r == THROWN {
                let Some(x) = e.exception.take() else { return halted(exception) };
                // SAFETY: the framework's exception slot
                unsafe { *exception = x.raw() };
                e.unprotect(x);
                return std::ptr::null();
            }
            // the result stays on this stack, which the collector scans,
            // until the framework has it
            e.unprotect(r);
            r.raw()
        }
        FnKind::Micro { .. } => {
            crate::micro::run_job(e, ctx, rec, f.host, f.report);
            UNDEFINED.raw()
        }
        FnKind::Ran => UNDEFINED.raw(),
    }
}

/// What a host function gives script that is being ended: an exception,
/// so that script that ignores the result cannot go on as if the call
/// had worked. Script may catch it; the watchdog, armed again, ends that
/// script at its next look.
pub(crate) fn halted(exception: *mut JSValueRef) -> JSValueRef {
    // SAFETY: the framework's exception slot
    unsafe { *exception = UNDEFINED.raw() };
    std::ptr::null()
}

unsafe extern "C" fn finalize_fn(obj: JSObjectRef) {
    // SAFETY: the record made with the object, or none (an interface
    // object without a constructor); freed only here
    let rec = unsafe { ffi::JSObjectGetPrivate(obj).cast::<FnRec>() };
    if !rec.is_null() {
        // SAFETY: as above
        drop(unsafe { Box::from_raw(rec) });
    }
}

unsafe extern "C" fn finalize_wrapper(obj: JSObjectRef) {
    // SAFETY: the record made with the wrapper; it lives until the host
    // is told
    let rec = unsafe { &mut *ffi::JSObjectGetPrivate(obj).cast::<WrapRec>() };
    rec.dead = true;
    // SAFETY: the isolate's shared state outlives its heap
    unsafe { &*rec.shared }.notices.borrow_mut().push(rec);
}

/// A function object for `rec` in the context `ctx`, whose prototype
/// is `function_proto`; with a count.
pub(crate) fn make_function(e: &Jsc, ctx: JSContextRef, rec: FnRec, function_proto: Value) -> Value {
    let data = Box::into_raw(Box::new(rec)).cast::<c_void>();
    // SAFETY: the record is freed by the class's finalizer
    let obj = unsafe { ffi::JSObjectMake(ctx, e.classes.func, data) };
    let v = Value(obj as u64);
    e.protect(v);
    // SAFETY: a live object and prototype of the same isolate
    unsafe { ffi::JSObjectSetPrototype(ctx, obj, function_proto.raw()) };
    v
}
