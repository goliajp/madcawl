//! The wrappers of a host class that is a named property map
//! (`DOMStringMap`, `Storage`): a framework class of their own, whose
//! property callbacks run before the wrapper's own properties and its
//! prototypes are looked at. A read of a name the host supports gets
//! its value, a write to any name goes to the host's setter, a delete of
//! a supported name to its deleter, and the names are listed with the
//! wrapper's own keys. Without `[LegacyOverrideBuiltIns]` a name the
//! prototype chain has is not visible: the callbacks leave it to the
//! framework's ordinary lookup and delete, and the names leave it out.
//!
//! The framework gives a property a callback answers the attributes
//! read-only and not enumerable, and has no callback for defining one:
//! `Object.getOwnPropertyDescriptor` on a supported name says so (the
//! standard has it writable and enumerable), though `Object.keys`,
//! `for-in` and `JSON.stringify` list the names; `Object.defineProperty`
//! puts an own property beside the names, which a supported name hides.

use std::any::TypeId;

use madcawl_js::{Ctx, NamedDeleter, NamedGetter, NamedNames, NamedSetter};

use crate::ffi::{self, JSClassDefinition, JSContextRef, JSObjectRef, JSPropertyNameAccumulatorRef, JSStringRef, JSValueRef};
use crate::frame::{self, Frame};
use crate::isolate::Jsc;
use crate::objects::WrapRec;
use crate::value::{FALSE, THROWN, Value};

type Thunk = unsafe fn(*mut Jsc, *mut (), MapCalls, Which, u64, u64, u64) -> u64;

/// The named getter, setter, deleter and names of a host class, and how
/// to call them with a context for its host type.
#[derive(Clone, Copy)]
pub(crate) struct MapCalls {
    get: NamedGetter,
    set: NamedSetter,
    delete: NamedDeleter,
    names: NamedNames,
    override_builtins: bool,
    thunk: Thunk,
    host_type: TypeId,
}

#[derive(Clone, Copy)]
enum Which {
    Get,
    Set,
    Delete,
    Names,
}

impl MapCalls {
    pub(crate) fn of<H: 'static>(get: NamedGetter, set: NamedSetter, delete: NamedDeleter, names: NamedNames, override_builtins: bool) -> MapCalls {
        MapCalls { get, set, delete, names, override_builtins, thunk: thunk::<H>, host_type: TypeId::of::<H>() }
    }

    /// Whether `name` is hidden from the map on `obj`: an object on its
    /// prototype chain has it and the class does not override builtins.
    /// The lookup is the standard's [[HasProperty]], which runs a proxy's
    /// trap on the chain.
    fn hidden(self, ctx: JSContextRef, obj: JSObjectRef, name: JSStringRef) -> bool {
        if self.override_builtins {
            return false;
        }
        // SAFETY: a live wrapper and string on the framework's stack
        unsafe {
            let proto = ffi::JSObjectGetPrototype(ctx, obj);
            ffi::JSValueIsObject(ctx, proto) && ffi::JSObjectHasProperty(ctx, proto as JSObjectRef, name)
        }
    }

    /// Call `which` on wrapper `obj` with the frame's engine and host.
    fn invoke(self, f: Frame, which: Which, obj: JSObjectRef, name: u64, value: u64) -> Value {
        // SAFETY: the frame's pointers, the host type checked by `target`
        Value(unsafe { (self.thunk)(f.engine, f.host, self, which, obj as u64, name, value) })
    }
}

/// # Safety
/// `engine` and `host` are the frame's, `host` of type `H`.
unsafe fn thunk<H: 'static>(engine: *mut Jsc, host: *mut (), c: MapCalls, which: Which, this: u64, name: u64, value: u64) -> u64 {
    // SAFETY: the caller's; the outer engine call is suspended in the
    // framework and does not use either until this returns
    unsafe {
        let mut ctx = Ctx::new(&mut *engine, &mut *host.cast::<H>(), 0);
        match which {
            Which::Get => (c.get)(&mut ctx, this, name),
            Which::Set => (c.set)(&mut ctx, this, name, value),
            Which::Delete => (c.delete)(&mut ctx, this, name),
            Which::Names => (c.names)(&mut ctx, this),
        }
    }
}

/// The property callbacks of a map wrapper class.
pub(crate) fn add_callbacks(def: &mut JSClassDefinition) {
    def.get_property = Some(get);
    def.set_property = Some(set);
    def.delete_property = Some(delete);
    def.get_property_names = Some(names);
}

/// The frame and the calls of wrapper `obj`, when its host may be asked:
/// inside a call that took the host, not being stopped, its realm alive.
fn target(obj: JSObjectRef) -> Option<(Frame, MapCalls)> {
    let f = frame::try_current()?;
    // SAFETY: the frame's engine, suspended in the framework
    let e = unsafe { &*f.engine };
    // SAFETY: the private data of a map class's object is its record
    let rec = unsafe { &*ffi::JSObjectGetPrivate(obj).cast::<WrapRec>() };
    if e.halted() || rec.orphan || rec.gone {
        return None;
    }
    let calls = *e.classes.maps.get(&rec.id.0)?;
    assert_eq!(calls.host_type, f.host_type, "one host type per isolate");
    Some((f, calls))
}

/// `r` given to the framework: a thrown one put in its exception slot,
/// a counted value given up to the stack that holds it until the
/// framework has it.
///
/// # Safety
/// `exception` is the framework's exception slot.
unsafe fn answer(e: &mut Jsc, r: Value, exception: *mut JSValueRef) -> JSValueRef {
    if r == THROWN {
        let Some(x) = e.exception.take() else { return crate::objects::halted(exception) };
        // SAFETY: the caller's
        unsafe { *exception = x.raw() };
        e.unprotect(x);
        return std::ptr::null();
    }
    e.unprotect(r);
    r.raw()
}

/// The frame and calls of `obj` when `name` is a visible name of it. The
/// chain's lookup may run a proxy's trap, so the target is found again
/// after it.
fn visible(ctx: JSContextRef, obj: JSObjectRef, name: JSStringRef) -> Option<(Frame, MapCalls)> {
    let (_, c) = target(obj)?;
    if c.hidden(ctx, obj, name) {
        return None;
    }
    target(obj)
}

unsafe extern "C" fn get(ctx: JSContextRef, obj: JSObjectRef, name: JSStringRef, exception: *mut JSValueRef) -> JSValueRef {
    let Some((f, c)) = visible(ctx, obj, name) else { return std::ptr::null() };
    // SAFETY: a live string; the value stays on this stack, which the
    // collector scans, through the call
    let s = unsafe { ffi::JSValueMakeString(ctx, name) };
    let r = c.invoke(f, Which::Get, obj, s as u64, 0);
    if r == crate::value::ABSENT {
        return std::ptr::null();
    }
    // SAFETY: the frame's engine and the framework's exception slot
    unsafe { answer(&mut *f.engine, r, exception) }
}

unsafe extern "C" fn set(ctx: JSContextRef, obj: JSObjectRef, name: JSStringRef, value: JSValueRef, exception: *mut JSValueRef) -> bool {
    let Some((f, c)) = target(obj) else { return false };
    // SAFETY: as in get
    let s = unsafe { ffi::JSValueMakeString(ctx, name) };
    let r = c.invoke(f, Which::Set, obj, s as u64, Value::from_ref(value).0);
    // SAFETY: as in get
    unsafe { answer(&mut *f.engine, r, exception) };
    true
}

unsafe extern "C" fn delete(ctx: JSContextRef, obj: JSObjectRef, name: JSStringRef, exception: *mut JSValueRef) -> bool {
    let Some((f, c)) = visible(ctx, obj, name) else { return false };
    // SAFETY: as in get
    let s = unsafe { ffi::JSValueMakeString(ctx, name) };
    let r = c.invoke(f, Which::Delete, obj, s as u64, 0);
    // SAFETY: as in get
    let v = unsafe { answer(&mut *f.engine, r, exception) };
    // false lets the framework delete an own property of the name
    !v.is_null() && Value::from_ref(v) != FALSE
}

unsafe extern "C" fn names(ctx: JSContextRef, obj: JSObjectRef, acc: JSPropertyNameAccumulatorRef) {
    let Some((f, c)) = target(obj) else { return };
    let r = c.invoke(f, Which::Names, obj, 0, 0);
    if r == THROWN {
        // SAFETY: the frame's engine, suspended in the framework
        let e = unsafe { &mut *f.engine };
        // the framework has no exception slot here: the names stay unlisted
        if let Some(x) = e.exception.take() {
            e.unprotect(x);
        }
        return;
    }
    let array = r.raw() as JSObjectRef;
    // SAFETY: the new array of strings the host made, which `r` holds;
    // reading it runs no script
    unsafe {
        let len_name = ffi::JSStringCreateWithUTF8CString(c"length".as_ptr());
        let len = ffi::JSValueToNumber(ctx, ffi::JSObjectGetProperty(ctx, array, len_name, std::ptr::null_mut()), std::ptr::null_mut());
        ffi::JSStringRelease(len_name);
        for i in 0..len as u32 {
            let item = ffi::JSObjectGetPropertyAtIndex(ctx, array, i, std::ptr::null_mut());
            let s = ffi::JSValueToStringCopy(ctx, item, std::ptr::null_mut());
            if !c.hidden(ctx, obj, s) {
                ffi::JSPropertyNameAccumulatorAddName(acc, s);
            }
            ffi::JSStringRelease(s);
        }
    }
    // SAFETY: as above; no borrow of it is held across the chain's
    // lookups, which may run script
    unsafe { &mut *f.engine }.unprotect(r);
}
