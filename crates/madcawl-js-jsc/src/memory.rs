//! The framework allocator's free memory, given back to the system when
//! the host says rather than from the allocator's own thread. That thread
//! wakes ten times a second for as long as script keeps allocating and
//! for ten seconds after, so a page whose timer fires once a second
//! would wake its process ten times a second. Two of the entry points
//! of `private.rs`, both optional: without them that thread keeps
//! running and [`return_memory`] does nothing. Script that runs long
//! gives memory back as it runs, from the watchdog's callback
//! ([`while_script_runs`]): left until the script returns, the memory
//! its garbage freed stays committed (about 23 MiB more after a page's
//! timer allocated 40 MiB of garbage a turn, measured).

use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicU64, Ordering};

use crate::private::{HOLD_SCAVENGER, SCAVENGE, lookup};

/// The give-back entry point once the allocator's thread is held, null
/// before.
static GIVE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

static RETURNS: AtomicU64 = AtomicU64::new(0);

type Call = unsafe extern "C" fn();

/// Stop the allocator's own thread for the rest of the process, so that
/// free memory goes back only through [`return_memory`]; nothing
/// changes when the system lacks either entry point (the startup check
/// logs which). Called before the first isolate: a running thread is
/// waited for until it stops.
pub fn hold_memory_returns() {
    let (hold, give) = (lookup(HOLD_SCAVENGER), lookup(SCAVENGE));
    if hold.is_null() || give.is_null() || !GIVE.load(Ordering::Acquire).is_null() {
        return;
    }
    // SAFETY: the exported function, of no arguments; it counts one
    // suspension of the thread and waits until the thread is gone
    unsafe { std::mem::transmute::<*mut c_void, Call>(hold)() };
    GIVE.store(give, Ordering::Release);
}

/// Give the allocator's free memory back now, on this thread (any
/// thread: the call takes the allocator's own locks); nothing unless
/// [`hold_memory_returns`] stopped the allocator's thread.
pub fn return_memory() {
    let give = GIVE.load(Ordering::Acquire);
    if !give.is_null() {
        // SAFETY: the exported function, of no arguments, which takes the
        // allocator's own locks
        unsafe { std::mem::transmute::<*mut c_void, Call>(give)() };
        RETURNS.fetch_add(1, Ordering::Relaxed);
    }
}

/// How many times [`return_memory`] has given memory back in this
/// process, those from running script included.
pub fn memory_returns() -> u64 {
    RETURNS.load(Ordering::Relaxed)
}

/// The watchdog's callbacks between two returns while script runs: one
/// each [`crate::private::WATCH_INTERVAL`] of script CPU time, so a
/// return every 50 ms of it, half the allocator thread's own period.
const RUNNING_EVERY: u32 = 5;

static RUNNING: AtomicU32 = AtomicU32::new(0);

/// Called from the watchdog's callback, on the thread that runs script,
/// once per interval of its CPU time.
pub(crate) fn while_script_runs() {
    if RUNNING.fetch_add(1, Ordering::Relaxed) % RUNNING_EVERY == RUNNING_EVERY - 1 {
        return_memory();
    }
}
