//! A navigation does not wait behind the requests of the document it
//! leaves, even when they fill what the network service runs of the
//! page's connection and never end on their own.

mod common;

use std::io::Read;
use std::net::TcpStream;
use std::time::{Duration, Instant};

use common::{Host, open_at, respond, site};

const HTML: &str = "Content-Type: text/html\r\n";

/// `/busy` starts 40 fetches of `/hang` once it has loaded, which answers only once its
/// client goes or after 20 s; `/next` answers at once.
fn route(s: &mut TcpStream, path: &str, _: &str) -> bool {
    match path {
        "/busy" => {
            let page = "<!doctype html><title>Busy</title><script>setTimeout(() => { for (let i = 0; i < 40; i++) fetch('/hang?' + i) }, 100)</script><h1>Busy</h1>";
            respond(s, "200 OK", HTML, page.as_bytes());
        }
        p if p.starts_with("/hang") => {
            s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
            let _ = s.read(&mut [0u8; 64]);
        }
        "/next" => respond(s, "200 OK", HTML, b"<!doctype html><title>Next</title><h1>Next page</h1>"),
        _ => return false,
    }
    true
}

#[test]
fn a_navigation_goes_out_past_the_old_documents_requests() {
    let origin = site(route);
    let mut h = Host::start();
    let (opened, error) = open_at(&mut h, &format!("{origin}/busy"));
    assert!(!error, "{opened}");
    let page = opened.split_whitespace().nth(1).unwrap().to_owned();
    let t0 = Instant::now();
    loop {
        let log = h.call("requests", &format!(r#"{{"page":"{page}"}}"#));
        if log.contains("in flight") || t0.elapsed() > Duration::from_secs(5) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let t0 = Instant::now();
    let args = format!(r#"{{"page":"{page}","action":"navigate","value":"{origin}/next"}}"#);
    let (text, error) = h.call_any("act", &args);
    assert!(!error && text.contains("Next page"), "{text}");
    assert!(t0.elapsed() < Duration::from_secs(8), "took {:?}", t0.elapsed());
}
