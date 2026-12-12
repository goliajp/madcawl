//! What bounds a loaded document's running script: its document stays
//! readable until a new one commits, a failed navigation keeps it, the
//! requests it made go with it, neither a task that never ends nor a
//! hundred queued at once keep the agent's requests waiting, and between
//! requests a busy page is woken about once a second while an idle one
//! uses no CPU, and one whose script keeps allocating ends its process
//! at the memory cap with no request coming.

mod common;

use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use common::{Host, JS, executable, executable_to, open_at, respond, site, usage};

const LIVE: &str = r#"<!doctype html><title>Live</title><p id=out>start</p><script>
addEventListener('load', function () {
  document.getElementById('out').textContent = 'loaded-live';
  var x = new XMLHttpRequest(); x.open('GET', '/never'); x.send();
});
</script>"#;
const SPIN: &str = "<!doctype html><p id=out>spin</p><script>
function busy() { var t = Date.now(); while (Date.now() - t < 50) {} }
addEventListener('load', function () {
  setInterval(function () { for (;;) {} }, 0);
  setTimeout(function () { for (var i = 0; i < 100; i++) setTimeout(busy, 0); }, 500);
});</script>";
const TICK: &str = "<!doctype html><p id=n>0</p><script>
var n = 0; addEventListener('load', function () { setInterval(function () { document.getElementById('n').textContent = 'ticks:' + (++n); }, 0); });</script>";
const IDLE: &str = "<!doctype html><p id=out>idle</p><script>window.kept = { a: [1, 2, 3] };</script>";
const ALLOC: &str = "<!doctype html><p>alloc</p><script>
var keep = []; setInterval(function () { keep.push(new Array(4 << 20).fill(1)); }, 50);</script>";

fn route(s: &mut TcpStream, path: &str, _: &str) -> bool {
    let html = "Content-Type: text/html\r\n";
    match path {
        "/live" => respond(s, "200 OK", html, LIVE.as_bytes()),
        "/spin" => respond(s, "200 OK", html, SPIN.as_bytes()),
        "/tick" => respond(s, "200 OK", html, TICK.as_bytes()),
        "/idle" => respond(s, "200 OK", html, IDLE.as_bytes()),
        "/alloc" => respond(s, "200 OK", html, ALLOC.as_bytes()),
        "/never" => {
            std::thread::sleep(Duration::from_secs(20));
            respond(s, "200 OK", JS, b"late");
        }
        "/slow" => {
            std::thread::sleep(Duration::from_millis(1500));
            respond(s, "200 OK", html, b"<p>the new page</p>");
        }
        _ => return false,
    }
    true
}

fn page_of(opened: &str) -> String {
    opened.split_whitespace().nth(1).unwrap().to_owned()
}

fn open_live(h: &mut Host, origin: &str) -> String {
    let (opened, error) = open_at(h, &format!("{origin}/live"));
    assert!(!error, "{opened}");
    let page = page_of(&opened);
    h.call("wait", &format!(r#"{{"page":"{page}","until_text":"loaded-live","timeout_ms":3000}}"#));
    page
}

fn navigate(h: &mut Host, page: &str, to: &str, timeout_ms: u32) -> String {
    let args = format!(r#"{{"page":"{page}","action":"navigate","value":"{to}","timeout_ms":{timeout_ms}}}"#);
    h.call_any("act", &args).0
}

#[test]
fn the_old_document_stays_readable_until_a_new_one_commits() {
    let origin = site(route);
    let mut h = Host::start();
    let page = open_live(&mut h, &origin);
    let acted = navigate(&mut h, &page, &format!("{origin}/slow"), 200);
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    assert!(read.contains("loaded-live"), "while {acted}: {read}");
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let acted = navigate(&mut h, &page, &format!("http://{closed}/"), 3000);
    assert!(acted.contains("the load failed"), "{acted}");
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    assert!(read.contains("loaded-live"), "after {acted}: {read}");
    let waited = h.call("wait", &format!(r#"{{"page":"{page}","timeout_ms":500}}"#));
    assert!(!waited.contains("/never"), "the old document's request is let go: {waited}");
}

#[test]
fn a_file_navigation_lets_the_old_documents_requests_go() {
    let origin = site(route);
    let mut h = Host::start();
    let page = open_live(&mut h, &origin);
    let file = h.dir.join("plain.html");
    std::fs::write(&file, "<p>a local page</p>").unwrap();
    let acted = navigate(&mut h, &page, &format!("file://{}", file.display()), 1000);
    assert!(acted.contains("the page is now file:"), "{acted}");
    let waited = h.call("wait", &format!(r#"{{"page":"{page}","until_text":"a local page","timeout_ms":500}}"#));
    assert!(!waited.contains("in flight"), "{waited}");
}

/// The count the tick page shows.
fn ticks(h: &mut Host, page: &str) -> u32 {
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    let t = read.split("ticks:").nth(1).unwrap_or_else(|| panic!("no ticks in {read}"));
    t.split(|c: char| !c.is_ascii_digit()).next().unwrap().parse().unwrap()
}

fn content_pid(child: &common::Child) -> i32 {
    let pids = child.content_pids();
    assert_eq!(pids.lines().count(), 1, "{pids}");
    pids.trim().parse().unwrap()
}

#[test]
fn a_task_that_never_ends_or_a_hundred_queued_do_not_keep_the_agents_requests_waiting() {
    let origin = site(route);
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-spin-{}", std::process::id()));
    let (child, mut h) = executable(&dir, &["--script-ms", "300", "--hang-secs", "5"]);
    let (opened, error) = open_at(&mut h, &format!("{origin}/spin"));
    assert!(!error, "{opened}");
    let page = page_of(&opened);
    let pid = content_pid(&child);
    for _ in 0..6 {
        std::thread::sleep(Duration::from_millis(400));
        let t0 = Instant::now();
        let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
        assert!(read.contains("spin"), "{read}");
        assert!(t0.elapsed() < Duration::from_millis(1000), "a read took {:?}", t0.elapsed());
    }
    assert_eq!(content_pid(&child), pid, "the same content process");
}

#[test]
fn between_requests_a_busy_page_wakes_about_once_a_second_and_an_idle_one_not_at_all() {
    let origin = site(route);
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-quiet-{}", std::process::id()));
    let (child, mut h) = executable(&dir, &[]);
    let (opened, error) = open_at(&mut h, &format!("{origin}/idle"));
    assert!(!error, "{opened}");
    let pid = content_pid(&child);
    std::thread::sleep(Duration::from_millis(500));
    let (cpu0, woke0) = usage(pid);
    std::thread::sleep(Duration::from_secs(3));
    let (cpu1, woke1) = usage(pid);
    eprintln!("idle: {:?} CPU, {} wakeups in 3 s", cpu1 - cpu0, woke1 - woke0);
    assert!(cpu1 - cpu0 < Duration::from_millis(20), "idle: {:?} CPU in 3 s", cpu1 - cpu0);
    assert!(woke1 - woke0 < 30, "idle: {} wakeups in 3 s", woke1 - woke0);
    let page = page_of(&opened);
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    assert!(read.contains("idle"), "{read}");

    let (opened, error) = open_at(&mut h, &format!("{origin}/tick"));
    assert!(!error, "{opened}");
    let page = page_of(&opened);
    let before = ticks(&mut h, &page);
    let (cpu0, woke0) = usage(pid);
    std::thread::sleep(Duration::from_secs(3));
    let (cpu1, woke1) = usage(pid);
    let after = ticks(&mut h, &page);
    eprintln!("tick: {:?} CPU, {} wakeups, {before} to {after} ticks in 3 s", cpu1 - cpu0, woke1 - woke0);
    assert!((2..=5).contains(&(after - before)), "about one tick a second: {before} then {after}");
    assert!(cpu1 - cpu0 < Duration::from_millis(100), "tick: {:?} CPU in 3 s", cpu1 - cpu0);
    // a few wakeups per tick; the engine allocator's own thread, if it ran, would add ten a second
    assert!(woke1 - woke0 < 30, "tick: {} wakeups in 3 s", woke1 - woke0);
}

#[test]
fn a_page_allocating_between_requests_ends_its_process_at_the_memory_cap() {
    let origin = site(route);
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-cap-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("stderr");
    let (child, mut h) = executable_to(&dir, &["--memory-cap-mib", "128"], std::fs::File::create(&log).unwrap().into());
    let (opened, error) = open_at(&mut h, &format!("{origin}/alloc"));
    assert!(!error, "{opened}");
    let pid = content_pid(&child).to_string();
    let t0 = Instant::now();
    // 32 MiB a turn, a turn a second: past the cap within a few seconds
    while child.content_pids().lines().any(|p| p == pid) {
        assert!(t0.elapsed() < Duration::from_secs(20), "the content process still runs past its cap with no request");
        std::thread::sleep(Duration::from_millis(100));
    }
    // the host tells the cap's exit status from any other end
    let ended = "the content process ended while idle (it went over its memory cap)";
    let t0 = Instant::now();
    while !std::fs::read_to_string(&log).unwrap().contains(ended) {
        let text = std::fs::read_to_string(&log).unwrap();
        assert!(t0.elapsed() < Duration::from_secs(5), "the host saw no exit at the cap: {text}");
        std::thread::sleep(Duration::from_millis(50));
    }
}
