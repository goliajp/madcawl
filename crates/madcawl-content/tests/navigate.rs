//! Navigations a page's script asks for are followed: a reload after a
//! cookie it set, in place of the current history entry or as a new
//! one, while a wait drives the page and between requests; never to a
//! local file, and no more than a few in a row without the agent
//! navigating. The site is a small server on 127.0.0.1.

mod common;

use std::net::TcpStream;
use std::time::Duration;

use common::{Host, executable, open_at, respond, site};
use madcawl_mcp::json;

const HTML: &str = "Content-Type: text/html\r\n";

/// Reloads itself once its load has fired, after a cookie that tells
/// the next load it has.
const ONCE: &str = r#"<!doctype html><title>Once</title><p id=out>first</p><script>
addEventListener('load', function () { setTimeout(function () {
  if (document.cookie.indexOf('seen=1') < 0) { document.cookie = 'seen=1; path=/'; location.reload(); }
  else document.getElementById('out').textContent = 'reloaded';
}, 50); });
</script>"#;

fn route(s: &mut TcpStream, path: &str, cookie: &str) -> bool {
    match path {
        "/once" => respond(s, "200 OK", HTML, ONCE.as_bytes()),
        "/start" => respond(s, "200 OK", HTML, b"<p>start</p>"),
        "/replace" => respond(s, "200 OK", HTML, b"<p>replace</p><script>addEventListener('load', () => location.replace('/end'))</script>"),
        "/assign" => respond(s, "200 OK", HTML, b"<p>assign</p><script>addEventListener('load', () => setTimeout(() => location.assign('/end'), 0))</script>"),
        "/end" => respond(s, "200 OK", HTML, format!("<p>end {}</p>", cookie.trim()).as_bytes()),
        "/file" => respond(s, "200 OK", HTML, b"<p>stays</p><script>addEventListener('load', () => location.href = 'file:///etc/hosts')</script>"),
        "/forever" => respond(s, "200 OK", HTML, b"<p>forever</p><script>addEventListener('load', () => location.reload())</script>"),
        _ => return false,
    }
    true
}

fn page_of(opened: &str) -> String {
    opened.split_whitespace().nth(1).unwrap().to_owned()
}

fn reloads_after_its_cookie(h: &mut Host, origin: &str, how: &str) {
    let (opened, error) = open_at(h, &format!("{origin}/once"));
    assert!(!error, "{how}: {opened}");
    let page = page_of(&opened);
    let waited = h.call("wait", &format!(r#"{{"page":"{page}","until_text":"reloaded","timeout_ms":5000}}"#));
    assert!(!waited.contains("not stable"), "{how}: {waited}");
    let log = h.call("requests", &format!(r#"{{"page":"{page}"}}"#));
    assert!(log.contains("script: navigation: reload"), "{how}: {log}");
    assert_eq!(log.matches(&format!("document GET {origin}/once 200")).count(), 2, "{how}: {log}");
}

/// A reload script asks for after setting a cookie loads the page again
/// with the cookie, in the host's process and in a content process.
#[test]
fn a_reload_after_a_cookie_loads_the_page_again() {
    let origin = site(route);
    let mut h = Host::start();
    reloads_after_its_cookie(&mut h, &origin, "in the host's process");
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-nav-{}", std::process::id()));
    let (_child, mut h) = executable(&dir, &[]);
    reloads_after_its_cookie(&mut h, &origin, "in a content process");
}

/// With no request from the agent, the reload and the new document's
/// script still run.
#[test]
fn a_reload_goes_on_between_requests() {
    let origin = site(route);
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-navbg-{}", std::process::id()));
    let (_child, mut h) = executable(&dir, &[]);
    let (opened, error) = open_at(&mut h, &format!("{origin}/once"));
    assert!(!error, "{opened}");
    let page = page_of(&opened);
    std::thread::sleep(Duration::from_millis(2500));
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    assert!(read.contains("reloaded"), "{read}");
}

/// `location.replace` takes the place of the current history entry, and
/// `location.assign` adds one after it, as going back shows.
#[test]
fn replace_takes_the_entry_and_assign_adds_one() {
    let origin = site(route);
    let mut h = Host::start();
    for (path, back_to) in [("replace", "start"), ("assign", "assign")] {
        let (opened, error) = open_at(&mut h, &format!("{origin}/start"));
        assert!(!error, "{opened}");
        let page = page_of(&opened);
        let to = json::s(&format!("{origin}/{path}")).to_json();
        h.call("act", &format!(r#"{{"page":"{page}","action":"navigate","value":{to},"timeout_ms":3000}}"#));
        let waited = h.call("wait", &format!(r#"{{"page":"{page}","until_text":"end","timeout_ms":3000}}"#));
        assert!(!waited.contains("not stable"), "{path}: {waited}");
        let back = h.call("act", &format!(r#"{{"page":"{page}","action":"back","timeout_ms":3000}}"#));
        assert!(back.contains(&format!("{origin}/{back_to}")), "{path}: back goes to /{back_to}: {back}");
        h.call("close", &format!(r#"{{"page":"{page}"}}"#));
    }
}

/// A page from the network is not led to a local file by its script.
#[test]
fn script_never_leads_a_page_to_a_local_file() {
    let origin = site(route);
    let mut h = Host::start();
    let (opened, error) = open_at(&mut h, &format!("{origin}/file"));
    assert!(!error, "{opened}");
    let page = page_of(&opened);
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    assert!(read.contains("stays"), "{read}");
    let log = h.call("requests", &format!(r#"{{"page":"{page}"}}"#));
    assert!(log.contains("script: navigation not followed: assign file:///etc/hosts: `file:` URLs are not followed from script"), "{log}");
}

/// A page that reloads itself forever stops after a few, and the
/// agent's own navigation starts the count again.
#[test]
fn a_page_that_reloads_forever_stops() {
    let origin = site(route);
    let mut h = Host::start();
    let (opened, error) = open_at(&mut h, &format!("{origin}/forever"));
    assert!(!error, "{opened}");
    let page = page_of(&opened);
    h.call("wait", &format!(r#"{{"page":"{page}","timeout_ms":3000}}"#));
    let log = h.call("requests", &format!(r#"{{"page":"{page}","limit":100}}"#));
    assert_eq!(log.matches(&format!("document GET {origin}/forever 200")).count(), 9, "{log}");
    assert!(log.contains("script: navigation not followed: reload: script led the page through 8 navigations in a row"), "{log}");
    let to = json::s(&format!("{origin}/forever")).to_json();
    h.call("act", &format!(r#"{{"page":"{page}","action":"navigate","value":{to},"timeout_ms":3000}}"#));
    h.call("wait", &format!(r#"{{"page":"{page}","timeout_ms":3000}}"#));
    let log = h.call("requests", &format!(r#"{{"page":"{page}","limit":100}}"#));
    assert_eq!(log.matches(&format!("document GET {origin}/forever 200")).count(), 18, "{log}");
}
