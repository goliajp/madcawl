//! The process's peak resident memory and CPU time, from `getrusage`,
//! and its physical footprint: from macOS's `proc_pid_rusage`, with the
//! other counters of a process macOS keeps (`macos`), and on Linux the
//! resident set from `/proc`.

#[repr(C)]
struct Timeval {
    sec: i64,
    usec: i64,
}

#[repr(C)]
struct Rusage {
    utime: Timeval,
    stime: Timeval,
    maxrss: i64,
    rest: [i64; 13],
}

unsafe extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

const RUSAGE_SELF: i32 = 0;

fn usage() -> Rusage {
    let mut u = Rusage {
        utime: Timeval { sec: 0, usec: 0 },
        stime: Timeval { sec: 0, usec: 0 },
        maxrss: 0,
        rest: [0; 13],
    };
    // getrusage only writes into the struct, which has the C layout on
    // both 64-bit targets (an 8-byte-aligned timeval is 16 bytes)
    let r = unsafe { getrusage(RUSAGE_SELF, &mut u) };
    assert_eq!(r, 0, "getrusage(RUSAGE_SELF) does not fail");
    u
}

/// The user and system CPU time this process has used so far.
pub fn cpu_time() -> std::time::Duration {
    let u = usage();
    let us = |t: &Timeval| t.sec as u64 * 1_000_000 + t.usec as u64;
    std::time::Duration::from_micros(us(&u.utime) + us(&u.stime))
}

/// Peak resident set size of this process so far, in bytes.
pub fn peak_rss() -> u64 {
    let u = usage();
    // macOS reports bytes, Linux kibibytes
    if cfg!(target_os = "macos") {
        u.maxrss as u64
    } else {
        u.maxrss as u64 * 1024
    }
}

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

/// This process's resident set, in bytes: on Linux, which keeps no
/// footprint as macOS does, what stands for it.
#[cfg(target_os = "linux")]
pub fn footprint() -> u64 {
    const SC_PAGESIZE: i32 = 30;
    unsafe extern "C" {
        fn sysconf(name: i32) -> i64;
    }
    let statm = std::fs::read_to_string("/proc/self/statm").expect("/proc/self/statm");
    // size, then resident, in pages
    let pages: u64 = statm
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .expect("the resident pages in /proc/self/statm");
    // SAFETY: sysconf has no preconditions
    pages * unsafe { sysconf(SC_PAGESIZE) } as u64
}
