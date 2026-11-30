//! The Objective-C runtime and the Metal calls the compositor makes,
//! declared by hand: `objc_msgSend` cast to each method's C signature.
//! Every object the compositor keeps it owns (a `new…`, `alloc`/`init`
//! or `retain` result) and releases once; everything else is
//! autoreleased into a pool the caller of [`Pool::new`] drains.

#![allow(non_snake_case)]

use std::ffi::{CStr, CString, c_char, c_void};

pub type Id = *mut c_void;
pub type Sel = *const c_void;

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {}

#[link(name = "Metal", kind = "framework")]
unsafe extern "C" {
    pub fn MTLCreateSystemDefaultDevice() -> Id;
}

pub const NIL: Id = std::ptr::null_mut();

/// The selector named by `name`, which ends in a NUL.
pub fn sel(name: &str) -> Sel {
    debug_assert!(name.ends_with('\0'));
    // SAFETY: `name` is NUL-terminated; selectors live for the process
    unsafe { sel_registerName(name.as_ptr().cast()) }
}

pub fn class(name: &str) -> Id {
    debug_assert!(name.ends_with('\0'));
    // SAFETY: as for `sel`
    unsafe { objc_getClass(name.as_ptr().cast()) }
}

/// The address of `objc_msgSend`, for a cast to a method's signature.
pub fn msg_send() -> *const c_void {
    objc_msgSend as *const c_void
}

/// Sends a message: `send!(obj, "sel:with:", a => T, b => U; Ret)`. The
/// caller promises the receiver answers the selector with these types.
macro_rules! send {
    ($obj:expr, $sel:literal $(, $a:expr => $t:ty)* ; $ret:ty) => {{
        let f: unsafe extern "C" fn($crate::objc::Id, $crate::objc::Sel $(, $t)*) -> $ret =
            std::mem::transmute($crate::objc::msg_send());
        f($obj, $crate::objc::sel(concat!($sel, "\0")) $(, $a)*)
    }};
}
pub(crate) use send;

/// An autorelease pool, drained when dropped.
pub struct Pool(*mut c_void);

impl Pool {
    pub fn new() -> Pool {
        // SAFETY: pushing a pool has no precondition
        Pool(unsafe { objc_autoreleasePoolPush() })
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // SAFETY: the pool was pushed on this thread and pools are popped in order
        unsafe { objc_autoreleasePoolPop(self.0) }
    }
}

/// An object the compositor owns, released when dropped.
pub struct Owned(pub Id);

// SAFETY: Metal objects may be used from any thread, one at a time
unsafe impl Send for Owned {}

impl Owned {
    /// Takes `id` owned, or an error naming `what` when it is nil.
    pub fn new(id: Id, what: &str) -> Result<Owned, String> {
        match id.is_null() {
            true => Err(format!("{what} failed")),
            false => Ok(Owned(id)),
        }
    }

    /// Takes a reference to `id`, which someone else owns.
    ///
    /// # Safety
    /// `id` is a live object.
    pub unsafe fn retain(id: Id) -> Owned {
        // SAFETY: as the caller promises
        Owned(unsafe { send!(id, "retain"; Id) })
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the object is owned and released once
        unsafe { send!(self.0, "release"; ()) }
    }
}

/// An autoreleased `NSString` of `s`.
pub fn ns_string(s: &str) -> Id {
    let c = CString::new(s).expect("no NUL in the string");
    // SAFETY: `c` is a NUL-terminated UTF-8 string, copied by the call
    unsafe { send!(class("NSString\0"), "stringWithUTF8String:", c.as_ptr() => *const c_char; Id) }
}

/// What an `NSError` says.
///
/// # Safety
/// `err` is nil or a live `NSError`.
pub unsafe fn error_text(err: Id) -> String {
    if err.is_null() {
        return "no error given".into();
    }
    // SAFETY: as the caller promises; the description outlives the copy made of it
    unsafe {
        let d = send!(err, "localizedDescription"; Id);
        let p = send!(d, "UTF8String"; *const c_char);
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MTLOrigin {
    pub x: usize,
    pub y: usize,
    pub z: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MTLSize {
    pub width: usize,
    pub height: usize,
    pub depth: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MTLRegion {
    pub origin: MTLOrigin,
    pub size: MTLSize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MTLClearColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

pub const BGRA8_UNORM: usize = 80;
pub const R8_UNORM: usize = 10;
pub const STORAGE_SHARED: usize = 0;
pub const USAGE_SHADER_READ: usize = 1;
pub const USAGE_RENDER_TARGET: usize = 4;
pub const LOAD_CLEAR: usize = 2;
pub const STORE_STORE: usize = 1;
pub const PRIMITIVE_TRIANGLE: usize = 3;
pub const BLEND_ONE: usize = 1;
pub const BLEND_ONE_MINUS_SOURCE_ALPHA: usize = 5;
pub const COMMAND_BUFFER_ERROR: usize = 5;
