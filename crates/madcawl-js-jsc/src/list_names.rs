//! The supported names a list wrapper's names callback adds after its
//! indices (`lists.rs`).

use crate::ffi::{self, JSContextRef, JSObjectRef, JSPropertyNameAccumulatorRef};
use crate::lists::{OWN_LOOKUP, target};
use crate::value::{THROWN, Value};

/// The host's supported names that neither `obj` nor a prototype has.
///
/// # Safety
/// The framework's arguments to a names callback.
pub(crate) unsafe fn supported_names(ctx: JSContextRef, obj: JSObjectRef, acc: JSPropertyNameAccumulatorRef) {
    let Some((f, c)) = target(obj) else { return };
    let Some((names, thunk)) = c.names else { return };
    // SAFETY: the frame's pointers, the host type checked
    let r = Value(unsafe { thunk(f.engine, f.host, names, obj as u64) });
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
    let outer = OWN_LOOKUP.replace(obj);
    // SAFETY: the new array of strings the host made, which `r` holds;
    // reading it runs no script. The lookup of a name on the wrapper
    // asks no host while OWN_LOOKUP is it, and may run a proxy's trap on
    // the chain
    unsafe {
        let len_name = ffi::JSStringCreateWithUTF8CString(c"length".as_ptr());
        let len = ffi::JSValueToNumber(ctx, ffi::JSObjectGetProperty(ctx, array, len_name, std::ptr::null_mut()), std::ptr::null_mut());
        ffi::JSStringRelease(len_name);
        for i in 0..len as u32 {
            let item = ffi::JSObjectGetPropertyAtIndex(ctx, array, i, std::ptr::null_mut());
            let s = ffi::JSValueToStringCopy(ctx, item, std::ptr::null_mut());
            if !ffi::JSObjectHasProperty(ctx, obj, s) {
                ffi::JSPropertyNameAccumulatorAddName(acc, s);
            }
            ffi::JSStringRelease(s);
        }
    }
    OWN_LOOKUP.set(outer);
    // SAFETY: the frame's engine; no borrow of it is held across the
    // lookups above
    unsafe { &mut *f.engine }.unprotect(r);
}
