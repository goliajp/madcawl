//! The framework entry points the adapter uses that the system exports
//! but the SDK headers do not declare, looked up by name. Each is one
//! of the list the architecture allows; [`check`] says which are
//! missing, so that a content process refuses to start when a required
//! one is, instead of failing later.
//!
//! Required:
//! - `JSContextGroupSetExecutionTimeLimit`: the watchdog that stops
//!   running script when another thread asks ([`install_watchdog`]).
//! - `JSObjectSetPrivateProperty`: a property script cannot see, on a
//!   wrapper, that holds its members ([`set_private_property`]).
//!
//! Optional, the adapter works without them:
//! - `JSObjectGetProxyTarget`: whether an object is a proxy, so that a
//!   console note describes it without running a trap ([`proxy_target`]);
//!   without it console notes and the text of uncaught exceptions
//!   describe every object that is no error, node or event as "an object".
//! - `bmalloc::api::disableScavenger` and `bmalloc::api::scavenge`: the
//!   framework allocator's free memory given back when the host says
//!   (`memory.rs`); without them the allocator's own thread gives it back,
//!   waking ten times a second while script allocates.

use std::ffi::{CStr, c_void};
use std::sync::atomic::Ordering;

use crate::ffi::{JSContextGroupRef, JSContextRef, JSObjectRef, JSStringRef, JSValueRef};
use crate::halt::{ABORT, Flags, TERMINATE, TIMED};

type ShouldTerminate = unsafe extern "C" fn(JSContextRef, *mut c_void) -> bool;
type SetTimeLimit = unsafe extern "C" fn(JSContextGroupRef, f64, Option<ShouldTerminate>, *mut c_void);

const SET_TIME_LIMIT: &CStr = c"JSContextGroupSetExecutionTimeLimit";
const SET_PRIVATE_PROPERTY: &CStr = c"JSObjectSetPrivateProperty";
type SetPrivateProperty = unsafe extern "C" fn(JSContextRef, JSObjectRef, JSStringRef, JSValueRef) -> bool;
const PROXY_TARGET: &CStr = c"JSObjectGetProxyTarget";
pub(crate) const HOLD_SCAVENGER: &CStr = c"_ZN7bmalloc3api16disableScavengerEv";
pub(crate) const SCAVENGE: &CStr = c"_ZN7bmalloc3api8scavengeEv";
/// The target of a proxy (also a revoked one) or of the global object's
/// proxy, null for any other object.
pub(crate) type ProxyTarget = unsafe extern "C" fn(JSObjectRef) -> JSObjectRef;

/// Whether the adapter can run script without an entry point.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    Required,
    /// The adapter works without it.
    Optional,
}

/// Every entry point of the list, each with its mark.
const ENTRIES: [(&CStr, Need); 5] = [
    (SET_TIME_LIMIT, Need::Required),
    (SET_PRIVATE_PROPERTY, Need::Required),
    (PROXY_TARGET, Need::Optional),
    (HOLD_SCAVENGER, Need::Optional),
    (SCAVENGE, Need::Optional),
];

/// How often running script looks at the interrupt flags, in seconds of
/// the thread's CPU time: the bound on how long a stop request waits,
/// and the unit of the time limit.
pub(crate) const WATCH_INTERVAL: f64 = 0.01;

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const std::ffi::c_char) -> *mut c_void;
}

const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

pub(crate) fn lookup(name: &CStr) -> *mut c_void {
    // SAFETY: a lookup by name in the images loaded
    unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) }
}

/// The entry points of the list the system does not export.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Missing {
    /// Needed to run script at all: a content process without one
    /// refuses to start.
    pub required: Vec<&'static str>,
    /// The adapter works without them, with what each gives missing.
    pub optional: Vec<&'static str>,
}

/// Which of the entry points of the list the system does not export.
pub fn check() -> Missing {
    missing_in(lookup)
}

fn missing_in(find: impl Fn(&CStr) -> *mut c_void) -> Missing {
    let mut m = Missing::default();
    for (name, need) in ENTRIES.into_iter().filter(|(n, _)| find(n).is_null()) {
        let name = name.to_str().expect("an ASCII name");
        match need {
            Need::Required => m.required.push(name),
            Need::Optional => m.optional.push(name),
        }
    }
    m
}

/// What the adapter goes without while optional entry point `name`, of
/// [`Missing::optional`], is missing.
pub fn without_entry_point(name: &str) -> &'static str {
    if [HOLD_SCAVENGER, SCAVENGE].iter().any(|n| n.to_str() == Ok(name)) {
        "its allocator gives free memory back from a thread of its own, which wakes ten times a second while script \
         allocates"
    } else {
        "console notes and the text of uncaught exceptions describe every object that is no error, node or event as \
         \"an object\""
    }
}

/// The proxy-target entry point, `None` when the system does not
/// export it.
pub(crate) fn proxy_target() -> Option<ProxyTarget> {
    proxy_target_in(lookup)
}

fn proxy_target_in(find: impl Fn(&CStr) -> *mut c_void) -> Option<ProxyTarget> {
    let f = find(PROXY_TARGET);
    // SAFETY: the exported function of this signature
    (!f.is_null()).then(|| unsafe { std::mem::transmute::<*mut c_void, ProxyTarget>(f) })
}

// the framework arms its timer once per entry and asks once: armed
// again either way, so that script a stop did not end (script that
// caught the exception a host function threw while halted, the script
// a nested call returned to) is asked again. It asks on the thread
// that runs script, once per interval of that thread's CPU time, so a
// count of the calls is how long script has run
unsafe extern "C" fn should_terminate(_: JSContextRef, data: *mut c_void) -> bool {
    // SAFETY: the flags the isolate keeps alive while its group lives
    let flags = unsafe { &*data.cast::<Flags>() };
    arm(flags.group.load(Ordering::Relaxed) as JSContextGroupRef, data.cast());
    crate::memory::while_script_runs();
    let limit = flags.limit.load(Ordering::Relaxed);
    if limit != 0 && flags.ticks.fetch_add(1, Ordering::Relaxed) + 1 >= limit {
        flags.bits.fetch_or(ABORT | TIMED, Ordering::AcqRel);
    }
    let end = flags.bits.load(Ordering::Acquire) & (TERMINATE | ABORT) != 0;
    if end {
        flags.ended.store(true, Ordering::Relaxed);
    }
    end
}

fn arm(group: JSContextGroupRef, flags: *const Flags) {
    let f = lookup(SET_TIME_LIMIT);
    assert!(!f.is_null(), "the system JavaScriptCore exports {SET_TIME_LIMIT:?}");
    // SAFETY: the exported function of this signature; the flags outlive
    // the group (the isolate drops the group first)
    unsafe {
        let set: SetTimeLimit = std::mem::transmute::<*mut c_void, SetTimeLimit>(f);
        set(group, WATCH_INTERVAL, Some(should_terminate), flags.cast_mut().cast());
    }
}

/// Have script that runs in `group` stop within the interval once a
/// stop is asked for in `flags`.
pub(crate) fn install_watchdog(group: JSContextGroupRef, flags: *const Flags) {
    // SAFETY: the isolate's flags, alive
    unsafe { &*flags }.group.store(group as usize, Ordering::Relaxed);
    arm(group, flags);
}

/// Put `v` on wrapper `obj` (an object of a class with private data)
/// under `name`, where script sees no property.
pub(crate) fn set_private_property(ctx: JSContextRef, obj: crate::value::Value, name: JSStringRef, v: crate::value::Value) {
    let f = lookup(SET_PRIVATE_PROPERTY);
    assert!(!f.is_null(), "the system JavaScriptCore exports {SET_PRIVATE_PROPERTY:?}");
    // SAFETY: the exported function of this signature, on a live context,
    // object and value
    let ok = unsafe { std::mem::transmute::<*mut c_void, SetPrivateProperty>(f)(ctx, obj.0 as _, name, v.raw()) };
    assert!(ok, "a wrapper takes private properties");
}

#[cfg(feature = "collect-now")]
const SYNC_GC: &CStr = c"JSSynchronousGarbageCollectForDebugging";
#[cfg(feature = "collect-now")]
type SyncGc = unsafe extern "C" fn(JSContextRef);

#[cfg(feature = "collect-now")]
impl crate::isolate::Jsc {
    /// A full collection and sweep now, finalizers run: for this crate's
    /// tests, which need one at a known moment. Built only with the
    /// `collect-now` feature, which nothing but those tests turns on: a
    /// page's collections the framework times itself, and the entry
    /// point is not among those [`check`] needs.
    pub fn collect_now(&mut self) {
        let f = lookup(SYNC_GC);
        assert!(!f.is_null(), "the system JavaScriptCore exports {SYNC_GC:?}");
        // SAFETY: the exported function of this signature, on a live context
        unsafe { std::mem::transmute::<*mut c_void, SyncGc>(f)(self.base) };
    }

    /// Behave from now on as on a system without the optional
    /// proxy-target entry point: for this crate's tests, as
    /// `collect_now`.
    pub fn forget_proxy_target(&mut self) {
        self.proxy_target = proxy_target_in(|_| std::ptr::null_mut());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The system's lookup, with `gone` absent.
    fn without(gone: &'static CStr) -> impl Fn(&CStr) -> *mut c_void {
        move |n| if n == gone { std::ptr::null_mut() } else { lookup(n) }
    }

    #[test]
    fn the_proxy_target_is_found_and_tells_a_proxy() {
        use crate::ffi;
        let f = proxy_target().expect("this system exports JSObjectGetProxyTarget");
        // SAFETY: a context of its own, released at the end; the objects
        // live on this stack while they are looked at
        unsafe {
            let group = ffi::JSContextGroupCreate();
            let ctx = ffi::JSGlobalContextCreateInGroup(group, std::ptr::null_mut());
            let src = ffi::JSStringCreateWithUTF8CString(c"[new Proxy({}, {}), {}]".as_ptr());
            let pair = ffi::JSEvaluateScript(ctx, src, std::ptr::null_mut(), std::ptr::null_mut(), 1, std::ptr::null_mut());
            ffi::JSStringRelease(src);
            let pair = ffi::JSValueToObject(ctx, pair, std::ptr::null_mut());
            let at = |i| ffi::JSValueToObject(ctx, ffi::JSObjectGetPropertyAtIndex(ctx, pair, i, std::ptr::null_mut()), std::ptr::null_mut());
            assert!(!f(at(0)).is_null(), "a proxy has a target");
            assert!(f(at(1)).is_null(), "a plain object has none");
            ffi::JSGlobalContextRelease(ctx);
            ffi::JSContextGroupRelease(group);
        }
    }

    #[test]
    fn an_absent_proxy_target_is_none_and_only_optional() {
        assert!(proxy_target_in(without(PROXY_TARGET)).is_none());
        assert_eq!(missing_in(without(PROXY_TARGET)), Missing { required: vec![], optional: vec!["JSObjectGetProxyTarget"] });
    }

    #[test]
    fn absent_allocator_entry_points_are_only_optional() {
        let m = missing_in(|n| if n == HOLD_SCAVENGER || n == SCAVENGE { std::ptr::null_mut() } else { lookup(n) });
        assert_eq!(m.required, Vec::<&str>::new());
        assert_eq!(m.optional.len(), 2, "{m:?}");
        assert!(m.optional.iter().all(|n| without_entry_point(n).contains("wakes ten times a second")), "{m:?}");
        assert!(without_entry_point("JSObjectGetProxyTarget").contains("an object"));
    }

    #[test]
    fn an_absent_required_entry_point_is_listed_as_required() {
        let m = missing_in(without(SET_PRIVATE_PROPERTY));
        assert_eq!(m, Missing { required: vec!["JSObjectSetPrivateProperty"], optional: vec![] });
        assert_eq!(missing_in(lookup), Missing::default());
    }
}
