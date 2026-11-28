//! A loaded document's script keeps running: a response that arrives
//! after the window's load runs its handler, and a timer set at load
//! fires, both while a wait drives the page and between requests, with
//! the page styled again for what they changed.

mod common;

use std::net::TcpStream;
use std::time::{Duration, Instant};

use common::{Host, JS, executable, open_at, respond, site};

const PAGE: &str = r#"<!doctype html><title>Live</title><p id=out>start</p><script>
function log(s) { document.getElementById('out').appendChild(document.createTextNode(' ' + s)); }
addEventListener('load', function () {
  setTimeout(function () { log('timer-fired'); document.body.appendChild(document.createElement('button')).textContent = 'Late button'; }, 300);
  var x = new XMLHttpRequest(); x.open('GET', '/slow');
  x.onload = function () { log('xhr-' + x.responseText); }; x.send();
});
</script>"#;

fn route(s: &mut TcpStream, path: &str, _: &str) -> bool {
    match path {
        "/page" => respond(s, "200 OK", "Content-Type: text/html\r\n", PAGE.as_bytes()),
        "/slow" => {
            std::thread::sleep(Duration::from_millis(500));
            respond(s, "200 OK", JS, b"late");
        }
        _ => return false,
    }
    true
}

fn page_of(opened: &str) -> String {
    opened.split_whitespace().nth(1).unwrap().to_owned()
}

fn waits_for_what_script_does_after_load(h: &mut Host, origin: &str, how: &str) {
    let (opened, error) = open_at(h, &format!("{origin}/page"));
    assert!(!error, "{how}: {opened}");
    let page = page_of(&opened);
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    assert!(read.contains("start") && !read.contains("xhr-late"), "{how}: {read}");
    let t0 = Instant::now();
    let waited = h.call("wait", &format!(r#"{{"page":"{page}","until_text":"xhr-late","timeout_ms":5000}}"#));
    assert!(t0.elapsed() < Duration::from_secs(4), "{how}: {waited} after {:?}", t0.elapsed());
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    for want in ["timer-fired", "xhr-late", "Late button"] {
        assert!(read.contains(want), "{how}: {want} in {read}");
    }
    let log = h.call("requests", &format!(r#"{{"page":"{page}"}}"#));
    assert!(log.contains(&format!("xhr GET {origin}/slow 200")), "{how}: {log}");
}

/// A wait drives the page's script past its load until the text its
/// response handler adds is there.
#[test]
fn a_wait_drives_the_script_past_the_load() {
    let origin = site(route);
    let mut h = Host::start();
    waits_for_what_script_does_after_load(&mut h, &origin, "in the host's process");
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-live-{}", std::process::id()));
    let (_child, mut h) = executable(&dir, &[]);
    waits_for_what_script_does_after_load(&mut h, &origin, "in a content process");
}

/// With no request from the agent, the session's thread still wakes for
/// the page's timer and its response, and runs them.
#[test]
fn the_script_runs_between_requests() {
    let origin = site(route);
    let mut h = Host::start();
    let (opened, error) = open_at(&mut h, &format!("{origin}/page"));
    assert!(!error, "{opened}");
    let page = page_of(&opened);
    std::thread::sleep(Duration::from_millis(1500));
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    for want in ["timer-fired", "xhr-late", "Late button"] {
        assert!(read.contains(want), "{want} in {read}");
    }
}
