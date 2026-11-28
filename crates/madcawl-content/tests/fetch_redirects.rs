//! fetch() of documents loaded over the network, through the network
//! service: `redirect: "error"` fails at the first redirect before the
//! next hop goes out, and a response that passed the CORS check on a hop
//! to another origin stays a CORS response when a redirect brings it back
//! to the page's origin. In the host's own process and in a content
//! process; the sites are small servers on 127.0.0.1.

mod common;

use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use common::{Host, executable, open_at, respond};

/// The request's path and its `Origin` header.
fn read_head(s: &mut TcpStream) -> Option<(String, String)> {
    let mut buf = Vec::new();
    let mut b = [0u8; 4096];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = s.read(&mut b).ok().filter(|&n| n > 0)?;
        buf.extend_from_slice(&b[..n]);
    }
    let head = String::from_utf8_lossy(&buf).into_owned();
    let path = head.split_whitespace().nth(1)?.to_owned();
    let origin = head.lines().find_map(|l| l.strip_prefix("Origin:").or_else(|| l.strip_prefix("origin:"))).unwrap_or("").trim().to_owned();
    Some((path, origin))
}

/// A site on 127.0.0.1 answering with `f`; its origin.
fn serve(f: impl Fn(&str, &str, &mut TcpStream) + Send + Sync + 'static) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let f = Arc::new(f);
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let f = f.clone();
            std::thread::spawn(move || {
                if let Some((path, origin)) = read_head(&mut s) {
                    f(&path, &origin, &mut s);
                }
            });
        }
    });
    format!("http://{addr}")
}

const PAGE: &str = r#"<!doctype html><title>Fetch</title><p id=out></p><script>
function log(s) { document.getElementById('out').appendChild(document.createTextNode('|' + s)); }
fetch('/hop', { redirect: 'error' }).then(function () { log('hop read'); }, function (x) { log('hop ' + x.name); });
fetch(OTHER + '/bounce').then(function (r) { log('bounce ' + r.type + ' ' + r.redirected + ' ' + r.headers.get('x-secret') + ' ' + r.headers.get('content-type')); },
  function () { log('bounce error'); });
</script><script src=/wait.js></script>"#;

/// The page's site; and how many requests reached the other origin's
/// `/never`, where the page's `/hop` redirects.
fn sites() -> (String, Arc<AtomicUsize>) {
    let never = Arc::new(AtomicUsize::new(0));
    let reached = never.clone();
    let served = Arc::new(AtomicUsize::new(0));
    let page_origin = Arc::new(std::sync::OnceLock::<String>::new());
    let back_to = page_origin.clone();
    let other = serve(move |path, origin, s| match path {
        "/bounce" => {
            let to = format!("Access-Control-Allow-Origin: {origin}\r\nLocation: {}/back\r\n", back_to.get().unwrap());
            respond(s, "302 Found", &to, b"");
        }
        _ => {
            reached.fetch_add(1, Ordering::SeqCst);
            respond(s, "200 OK", "Access-Control-Allow-Origin: *\r\n", b"reached");
        }
    });
    let hop = format!("Location: {other}/never\r\n");
    let page = PAGE.replace("OTHER", &format!("'{other}'"));
    let origin = serve(move |path, _, s| match path {
        "/fetch" => respond(s, "200 OK", "Content-Type: text/html\r\n", page.as_bytes()),
        "/hop" => {
            respond(s, "302 Found", &hop, b"");
            served.fetch_add(1, Ordering::SeqCst);
        }
        "/back" => {
            // the hop back carries `Origin: null`, the redirect having tainted it
            respond(s, "200 OK", "Access-Control-Allow-Origin: *\r\nContent-Type: text/plain\r\nX-Secret: 1\r\n", b"back");
            served.fetch_add(1, Ordering::SeqCst);
        }
        "/wait.js" => {
            let t0 = Instant::now();
            while served.load(Ordering::SeqCst) < 2 && t0.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(10));
            }
            std::thread::sleep(Duration::from_millis(300));
            respond(s, "200 OK", "Content-Type: text/javascript\r\n", b"log('waited')");
        }
        _ => respond(s, "404 Not Found", "", b""),
    });
    page_origin.set(origin.clone()).unwrap();
    (origin, never)
}

fn check(h: &mut Host, how: &str) {
    let (origin, never) = sites();
    let (opened, error) = open_at(h, &format!("{origin}/fetch"));
    assert!(!error, "{how}: {opened}");
    let page = opened.split_whitespace().nth(1).unwrap().to_owned();
    let text = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    for want in ["|hop TypeError", "|bounce cors true null text/plain", "|waited"] {
        assert!(text.contains(want), "{how}: {want} in {text}");
    }
    assert_eq!(never.load(Ordering::SeqCst), 0, "{how}: the redirect of a request with redirect error is not followed");
}

#[test]
fn fetch_redirect_modes_and_cors_tainting_hold_through_the_network_service() {
    let mut h = Host::start();
    check(&mut h, "in the host's process");
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-fetch-{}", std::process::id()));
    let (_child, mut h) = executable(&dir, &[]);
    check(&mut h, "in a content process");
}
