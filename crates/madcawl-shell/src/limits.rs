//! Limits a command run as a subprocess puts on itself, and what it leaves behind when one is reached.
//!
//! Memory is counted by the process's allocator ([`Counted`], the binary's global allocator): the bytes
//! the program holds that were allocated after [`limit_memory`]. An address-space rlimit does not serve:
//! on macOS it counts the whole reserved address space, which an empty process already has hundreds of
//! GiB of, and the DOM's arenas reserve more than they use. Memory the system frameworks allocate for
//! themselves (CoreText's caches, ImageIO's buffers) is not counted.
//!
//! CPU time is `RLIMIT_CPU`: at the soft limit the kernel sends `SIGXCPU`, and the handler ends the
//! process; the hard limit, two seconds later, kills it if that fails.
//!
//! Either way the process removes the files it registered with [`remove_on_limit`] and exits with
//! [`EXIT_MEMORY`] or [`EXIT_CPU`].

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::ffi::{c_char, c_void};
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering::*};

/// The exit code when the memory limit is reached.
pub const EXIT_MEMORY: u8 = 3;
/// The exit code when the CPU time limit is reached.
pub const EXIT_CPU: u8 = 4;

#[repr(C)]
struct Rlimit {
    cur: u64,
    max: u64,
}

const RLIMIT_CPU: i32 = 0;
const SIGXCPU: i32 = 24;

unsafe extern "C" {
    fn setrlimit(resource: i32, rlp: *const Rlimit) -> i32;
    fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    fn write(fd: i32, buf: *const c_void, n: usize) -> isize;
    fn unlink(path: *const c_char) -> i32;
    fn _exit(code: i32) -> !;
}

/// The most bytes held at once; 0 is no limit, and nothing is counted
static LIMIT: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicIsize = AtomicIsize::new(0);
/// Set once the outputs are being put in place: a limit reached then is let pass
static FINISHING: AtomicBool = AtomicBool::new(false);

const SLOTS: usize = 4;
const PATH_MAX: usize = 1024;

// paths as C strings; a slot is written before the count that publishes it
struct Paths(UnsafeCell<[[u8; PATH_MAX]; SLOTS]>);
// SAFETY: one thread writes a slot, and only before publishing it; readers read published slots only
unsafe impl Sync for Paths {}
static PATHS: Paths = Paths(UnsafeCell::new([[0; PATH_MAX]; SLOTS]));
static REGISTERED: AtomicUsize = AtomicUsize::new(0);

/// Registers `path` to be removed if a limit is reached; call it before the file is created. At most four
/// paths, each under 1024 bytes.
pub fn remove_on_limit(path: &Path) -> io::Result<()> {
    let b = path.as_os_str().as_encoded_bytes();
    let i = REGISTERED.load(Relaxed);
    if b.len() >= PATH_MAX || b.contains(&0) || i == SLOTS {
        return Err(io::Error::other("an output path too long to register"));
    }
    // SAFETY: slot `i` is not published yet, and only this call writes slots
    unsafe {
        let slot = &mut (*PATHS.0.get())[i];
        slot[..b.len()].copy_from_slice(b);
        slot[b.len()] = 0;
    }
    REGISTERED.store(i + 1, Release);
    Ok(())
}

/// Lets a limit reached from here on pass: the outputs are complete and being renamed into place.
pub fn finishing() {
    FINISHING.store(true, SeqCst);
    LIMIT.store(0, SeqCst);
}

// removes the registered files and exits; allocates nothing, so it can run in the allocator or a handler
fn exceeded(code: u8, msg: &str) -> ! {
    let n = REGISTERED.load(Acquire);
    // SAFETY: published slots are complete C strings; write and unlink are async-signal-safe
    unsafe {
        for i in 0..n {
            unlink((*PATHS.0.get())[i].as_ptr().cast());
        }
        write(2, msg.as_ptr().cast(), msg.len());
        _exit(code as i32)
    }
}

extern "C" fn on_xcpu(_: i32) {
    if !FINISHING.load(SeqCst) {
        exceeded(EXIT_CPU, "madcawl-shell: the CPU time limit was reached\n");
    }
}

/// Limits the bytes held from here on to `bytes`.
pub fn limit_memory(bytes: usize) {
    LIVE.store(0, SeqCst);
    LIMIT.store(bytes, SeqCst);
}

/// Limits the process's CPU time to `secs` seconds.
pub fn limit_cpu(secs: u64) -> io::Result<()> {
    // SAFETY: the handler only reads atomics and published slots, and calls async-signal-safe functions
    unsafe { signal(SIGXCPU, on_xcpu) };
    let r = Rlimit {
        cur: secs,
        max: secs + 2,
    };
    // SAFETY: `r` is a valid rlimit for the call
    if unsafe { setrlimit(RLIMIT_CPU, &r) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn take(n: usize) {
    let limit = LIMIT.load(Relaxed);
    if limit != 0 && LIVE.fetch_add(n as isize, Relaxed) + n as isize > limit as isize {
        exceeded(EXIT_MEMORY, "madcawl-shell: the memory limit was reached\n");
    }
}

fn give(n: usize) {
    if LIMIT.load(Relaxed) != 0 {
        LIVE.fetch_sub(n as isize, Relaxed);
    }
}

/// The system allocator, counting the bytes held while a memory limit is set.
pub struct Counted;

// SAFETY: every call is passed to the system allocator as it came
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        take(l.size());
        // SAFETY: as the caller promises
        unsafe { System.alloc(l) }
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        take(l.size());
        // SAFETY: as the caller promises
        unsafe { System.alloc_zeroed(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        give(l.size());
        // SAFETY: as the caller promises
        unsafe { System.dealloc(p, l) }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        if new > l.size() {
            take(new - l.size());
        } else {
            give(l.size() - new);
        }
        // SAFETY: as the caller promises
        unsafe { System.realloc(p, l, new) }
    }
}
