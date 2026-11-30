//! A page that observes its elements' intersections and sizes gets its
//! first entries from the content process's frame clock, gets new ones
//! when script changes the boxes, and leaves the process idle once
//! nothing changes.

mod common;

use std::net::TcpStream;
use std::time::Duration;

use common::{executable, open_at, respond, site, usage};

const OBSERVED: &str = r#"<!doctype html><style>body { margin: 0 } #a { height: 50px } #far { margin-top: 5000px; height: 10px }</style>
<div id=a></div><div id=far></div><p id=out>waiting</p><script>
var log = [];
function show() { document.getElementById('out').textContent = log.join(' '); }
new IntersectionObserver(function (es) {
  es.forEach(function (e) { log.push('io:' + e.target.id + ':' + e.isIntersecting); }); show();
}).observe(document.getElementById('a'));
new IntersectionObserver(function (es) {
  es.forEach(function (e) { log.push('io:' + e.target.id + ':' + e.isIntersecting); }); show();
}).observe(document.getElementById('far'));
new ResizeObserver(function (es) {
  es.forEach(function (e) { log.push('ro:' + e.target.id + ':' + e.contentRect.height); }); show();
}).observe(document.getElementById('a'));
addEventListener('load', function () {
  setTimeout(function () { document.getElementById('a').style.height = '70px'; }, 300);
});
</script>"#;

fn route(s: &mut TcpStream, path: &str, _: &str) -> bool {
    match path {
        "/observed" => respond(s, "200 OK", "Content-Type: text/html\r\n", OBSERVED.as_bytes()),
        _ => return false,
    }
    true
}

#[test]
fn observers_get_their_entries_on_the_frame_clock_and_leave_an_unchanged_page_idle() {
    let origin = site(route);
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-observers-{}", std::process::id()));
    let (child, mut h) = executable(&dir, &[]);
    let (opened, error) = open_at(&mut h, &format!("{origin}/observed"));
    assert!(!error, "{opened}");
    let page = opened.split_whitespace().nth(1).unwrap().to_owned();
    let waited = h.call("wait", &format!(r#"{{"page":"{page}","until_text":"ro:a:70","timeout_ms":5000}}"#));
    assert!(!waited.contains("timed out"), "{waited}");
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    for want in ["io:a:true", "io:far:false", "ro:a:50", "ro:a:70"] {
        assert!(read.contains(want), "{want} in {read}");
    }
    let pids = child.content_pids();
    let pid: i32 = pids.trim().parse().unwrap_or_else(|_| panic!("one content process: {pids}"));
    std::thread::sleep(Duration::from_millis(500));
    let (cpu0, woke0) = usage(pid);
    std::thread::sleep(Duration::from_secs(3));
    let (cpu1, woke1) = usage(pid);
    eprintln!("observed, unchanged: {:?} CPU, {} wakeups in 3 s", cpu1 - cpu0, woke1 - woke0);
    assert!(cpu1 - cpu0 < Duration::from_millis(20), "observed, unchanged: {:?} CPU in 3 s", cpu1 - cpu0);
    assert!(woke1 - woke0 < 30, "observed, unchanged: {} wakeups in 3 s", woke1 - woke0);
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    assert_eq!(read.matches("ro:a:").count(), 2, "no entry without a change: {read}");
}
