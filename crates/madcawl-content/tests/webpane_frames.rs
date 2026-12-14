//! A hidden pane's animation frames stop: the document asks for no
//! frame while its pane is hidden, so nothing wakes the content process
//! for them, and they run again once it is shown.

#[path = "../../madcawl-shell/tests/display_end/mod.rs"]
mod display_end;
mod common;

use std::net::TcpStream;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use madcawl_shell::rusage::{thread_change, threads_of, usage_of};
use madcawl_wire::input::visible;
use common::{respond, site};
use display_end::{Host, attach, display_end, open_pane};

const EXE: &str = env!("CARGO_BIN_EXE_madcawl-content");

/// A page that asks for an animation frame from every frame, and tells
/// the site of its first four and of one more than two seconds after
/// the last.
const PAGE: &str = r#"<!doctype html><div id=b>0</div><script>
var n = 0, last = 0;
function step(t) {
  n++; document.getElementById('b').textContent = n;
  if (n <= 4 || t - last > 2000) fetch('/tick');
  last = t; requestAnimationFrame(step);
}
requestAnimationFrame(step);
</script>"#;

/// A page that asks for an animation frame from every frame.
const LOOP: &str = "<!doctype html><script>function step() { requestAnimationFrame(step); } requestAnimationFrame(step);</script>";

/// The frames the page has told of.
static TICKS: AtomicUsize = AtomicUsize::new(0);

fn route(s: &mut TcpStream, path: &str, _: &str) -> bool {
    match path {
        "/raf" => respond(s, "200 OK", "Content-Type: text/html\r\n", PAGE.as_bytes()),
        "/tick" => {
            TICKS.fetch_add(1, Ordering::SeqCst);
            respond(s, "204 No Content", "", b"");
        }
        _ => return false,
    }
    true
}

/// Process `pid`'s CPU time and wakeups.
fn cpu(pid: i32) -> (u64, u64) {
    let u = usage_of(pid).unwrap();
    (u.cpu_ns, u.interrupt_wakeups)
}

/// Runs what is ready after `wait`; how many tasks ran.
fn run_after(page: &mut dyn madcawl_shell::serve::scripts::ScriptPage, wait: Duration) -> usize {
    std::thread::sleep(wait);
    page.run(1000, Instant::now() + Duration::from_millis(50)).1
}

#[test]
fn stopped_frames_leave_nothing_to_wake_the_page_for() {
    let mut page = madcawl_content::open(LOOP.as_bytes(), madcawl_bindings::Encoding::Utf8, "https://a.test/raf", None, None, (1280.0, 800.0));
    let (loaded, _) = page.run(1000, Instant::now() + Duration::from_millis(50));
    assert!(loaded);
    assert!(run_after(&mut *page, Duration::from_millis(150)) > 0, "frames run");
    assert!(page.due().is_some_and(|d| d <= Duration::from_millis(100)), "the next frame is due");
    page.set_frames_stopped(true);
    assert_eq!(page.due(), None, "nothing is due while frames are stopped");
    assert_eq!(run_after(&mut *page, Duration::from_millis(250)), 0, "no frame ran");
    page.set_frames_stopped(false);
    assert!(page.due().is_some(), "the waiting frame is due again");
    assert!(run_after(&mut *page, Duration::from_millis(150)) > 0, "frames run again");
    let mut dom = madcawl_dom::Dom::new();
    page.swap_dom(&mut dom);
    page.close(&mut dom);
}

#[test]
fn a_hidden_pane_with_an_animation_loop_wakes_nothing_and_runs_again_once_shown() {
    let origin = site(route);
    let h = Host::start("raf", &["--net"]);
    let mut d = display_end(&h);
    let (opened, ch) = open_pane(&mut d, &format!("{origin}/raf"), (200, 200), 100);
    let mut pane = attach(ch, (200, 200), 100, 2);
    pane.commit(None);
    // the process's CPU time and wakeups, what happened to its threads,
    // and the frames told of, in `ms`
    let window = |ms| {
        let (before, threads, ticks) = (cpu(opened.pid), threads_of(opened.pid).unwrap(), TICKS.load(Ordering::SeqCst));
        std::thread::sleep(Duration::from_millis(ms));
        let after = cpu(opened.pid);
        let change = thread_change(&threads, &threads_of(opened.pid).unwrap());
        (after.0 - before.0, after.1 - before.1, change, TICKS.load(Ordering::SeqCst) - ticks)
    };
    let shown = window(3000);
    eprintln!("shown, 3 s: {} ns, {} wakeups, {} frames", shown.0, shown.1, shown.3);
    assert!(shown.1 > 0 && shown.3 > 0, "a shown pane runs its frames");
    pane.ch.send(&visible(false));
    let _settle = window(5000);
    // the threads the system and the engine started for the commit and
    // the fetches end idle some seconds later, a wakeup each; nothing
    // else may wake the process, and no thread that stays may run.
    // threads are told apart by id, not counted: the system starts a
    // thread for a message from outside the process, with no wakeup of
    // its own, and one starting while another ends leaves the count as
    // it was. CPU time of a thread that ends is printed only
    for _ in 0..2 {
        let (ns, wakeups, change, frames) = window(5000);
        eprintln!("hidden, 5 s: {ns} ns, {wakeups} wakeups, {change:?}");
        let quiet = wakeups <= change.ended && change.ran.is_empty() && frames == 0;
        assert!(quiet, "the content process woke while its pane was hidden");
    }
    let ticks = TICKS.load(Ordering::SeqCst);
    pane.ch.send(&visible(true));
    let deadline = Instant::now() + Duration::from_secs(3);
    while TICKS.load(Ordering::SeqCst) == ticks {
        assert!(Instant::now() < deadline, "frames run again once the pane is shown");
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(pane);
}
