//! The allocator's own thread, which gives free memory back ten times a
//! second while script allocates, is gone soon after it is held and
//! stays gone while script keeps allocating; held, script that runs long
//! gives memory back as it runs. One test in this binary: holding the
//! thread is for the rest of the process.

use std::time::{Duration, Instant};

use madcawl_js::{ClassDef, Engine, Host, HostRef, ModuleRequest, Owned, ScriptOrigin};
use madcawl_js_jsc::{Jsc, Value};
use madcawl_str::DomString;

const THREAD: &str = "libpas scavenger";

struct NoHost;

impl Host<Jsc> for NoHost {
    fn class_of(&self, _: HostRef) -> &'static ClassDef<Jsc, Self> {
        unreachable!("no host objects")
    }

    fn report_exception(&mut self, e: &mut Jsc, x: Owned<Value>) {
        e.release(x);
        panic!("the script threw");
    }

    fn load_imported_module(&mut self, _: &mut Jsc, _: &ModuleRequest<'_>, _: ()) {}
}

unsafe extern "C" {
    fn getpid() -> i32;
    fn proc_pidinfo(pid: i32, flavor: i32, arg: u64, buffer: *mut u8, size: i32) -> i32;
    fn clock_gettime_nsec_np(clock: u32) -> u64;
}

/// This thread's CPU time.
fn thread_cpu() -> Duration {
    const CLOCK_THREAD_CPUTIME_ID: u32 = 16;
    // SAFETY: a clock id the system defines
    Duration::from_nanos(unsafe { clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) })
}

/// The names of this process's threads.
fn thread_names() -> Vec<String> {
    // flavors 28 (absent from the SDK's header) and 15; proc_threadinfo
    // is 112 bytes, pth_name the 64 at 48
    const PROC_PIDLISTTHREADIDS: i32 = 28;
    const PROC_PIDTHREADID64INFO: i32 = 15;
    // SAFETY: getpid has no preconditions
    let pid = unsafe { getpid() };
    let mut ids = vec![0u64; 256];
    // SAFETY: the buffer is as long as the size passed
    let got = unsafe { proc_pidinfo(pid, PROC_PIDLISTTHREADIDS, 0, ids.as_mut_ptr().cast(), (ids.len() * 8) as i32) };
    assert!(got > 0 && (got as usize) / 8 < ids.len(), "the thread list: {got}");
    ids.truncate(got as usize / 8);
    let mut names = Vec::new();
    for id in ids {
        let mut b = [0u8; 112];
        // SAFETY: the buffer is as long as the size passed
        if unsafe { proc_pidinfo(pid, PROC_PIDTHREADID64INFO, id, b.as_mut_ptr(), 112) } == 112 {
            let name = &b[48..];
            names.push(String::from_utf8_lossy(&name[..name.iter().position(|&c| c == 0).unwrap_or(64)]).into_owned());
        }
    }
    names
}

fn allocators() -> usize {
    thread_names().iter().filter(|n| n.contains(THREAD)).count()
}

fn churn(e: &mut Jsc, realm: madcawl_js_jsc::Realm) {
    let url = DomString::from_wtf8(b"churn.js");
    let src = DomString::from_wtf8(b"var a = []; for (var i = 0; i < 20000; i++) a.push({ k: 'x' + i }); a = null; 0");
    let r = e.evaluate(&mut NoHost, realm, &src, &ScriptOrigin { url: &url, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()), "the script ran");
    e.release(r);
}

#[test]
fn held_the_allocator_thread_is_gone_and_stays_gone() {
    assert!(madcawl_js_jsc::missing_entry_points().optional.is_empty(), "this system exports both entry points");
    let mut e = Jsc::new();
    let realm = e.new_realm();
    // the probe sees the thread before it is held, so a blind one fails here
    let deadline = Instant::now() + Duration::from_secs(5);
    while allocators() == 0 {
        assert!(Instant::now() < deadline, "no allocator thread while script allocates: {:?}", thread_names());
        churn(&mut e, realm);
        std::thread::sleep(Duration::from_millis(20));
    }
    madcawl_js_jsc::hold_memory_returns();
    // held, the thread is stopped; it leaves the thread list a moment later
    let deadline = Instant::now() + Duration::from_secs(1);
    while allocators() != 0 {
        assert!(Instant::now() < deadline, "the allocator thread is still there: {:?}", thread_names());
        std::thread::sleep(Duration::from_millis(5));
    }
    for _ in 0..10 {
        churn(&mut e, realm);
        madcawl_js_jsc::return_memory();
        std::thread::sleep(Duration::from_millis(30));
    }
    assert_eq!(allocators(), 0, "{:?}", thread_names());
    long_script_gives_memory_back_as_it_runs(&mut e, realm);
}

// a fixed amount of allocation, far more than 200 ms of CPU; the
// watchdog asks every 10 ms of it and every fifth time gives back
fn long_script_gives_memory_back_as_it_runs(e: &mut Jsc, realm: madcawl_js_jsc::Realm) {
    let url = DomString::from_wtf8(b"long.js");
    let src = DomString::from_wtf8(
        b"var a = [], n = 0; for (var i = 0; i < 20000000; i++) { a.push({ k: i }); if (a.length === 10000) { n += a.length; a = []; } } n",
    );
    let (returns, cpu) = (madcawl_js_jsc::memory_returns(), thread_cpu());
    let r = e.evaluate(&mut NoHost, realm, &src, &ScriptOrigin { url: &url, line: 1, column: 0 });
    let (returns, cpu) = (madcawl_js_jsc::memory_returns() - returns, thread_cpu() - cpu);
    assert!(!Jsc::is_thrown(r.get()), "the script ended normally");
    e.release(r);
    assert!(cpu >= Duration::from_millis(250), "the script ran {cpu:?} of CPU, too little to judge");
    // one per 50 ms of script CPU, less a margin for the timer's slack
    let least = (cpu.as_millis() / 100) as u64;
    assert!(returns >= least, "{returns} give-backs in {cpu:?} of script CPU, at least {least} expected");
    assert_eq!(allocators(), 0, "{:?}", thread_names());
}
