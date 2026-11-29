//! Iframes of other sites, in a page the executable loads: a document is
//! fetched as a navigation of its iframe, over the page's connection,
//! which the network process lets through and records apart from the
//! page's own origin, and goes without the cookies of a site other than
//! the top-level page's, a third party's, nor with that site's own
//! below a document of another site. The site is a small server on
//! 127.0.0.1, also reached as `localhost`, another site, and on other
//! ports, other origins.

mod common;

use std::net::TcpStream;
use std::sync::{Mutex, OnceLock};

use common::{executable, open_at, respond, site};

/// The `Cookie` header the last request for `/other` came with.
static OTHER_COOKIE: Mutex<Option<String>> = Mutex::new(None);
/// The `Cookie` headers of the requests for `/bank-mid` and `/bank-inner`.
static BANK_COOKIES: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The page of `/many`, its iframes' URLs written in.
static MANY: OnceLock<String> = OnceLock::new();

/// A page of another site whose iframe's document, of the bank's site,
/// has an iframe of that site in turn.
const EVIL: &str = r#"<!doctype html><title>Evil</title><p id=out>log:</p><script>
function log(s) { document.getElementById('out').appendChild(document.createTextNode('|' + s)); }
var f = document.createElement('iframe'); f.src = 'http://127.0.0.1:' + location.port + '/bank-mid'; document.body.appendChild(f);
addEventListener('load', () => log('load'));</script>"#;

const CROSS: &str = r#"<!doctype html><title>Cross</title><p id=out>log:</p><script>
function log(s) { document.getElementById('out').appendChild(document.createTextNode('|' + s)); }
var f = document.createElement('iframe'); f.src = 'http://localhost:' + location.port + '/other';
f.onload = () => log('frame:' + f.contentDocument); document.body.appendChild(f);
addEventListener('load', () => log('load'));</script>"#;

const HTML: &str = "Content-Type: text/html\r\n";

fn route(s: &mut TcpStream, path: &str, cookie: &str) -> bool {
    match path {
        "/cross" => respond(s, "200 OK", HTML, CROSS.as_bytes()),
        "/mark" => respond(s, "200 OK", "Content-Type: text/html\r\nSet-Cookie: mark=1; Path=/\r\n", b"<p>marked</p>"),
        "/other" => {
            *OTHER_COOKIE.lock().unwrap() = Some(cookie.trim().to_owned());
            respond(s, "200 OK", HTML, b"<p>other</p>");
        }
        "/bank-mark" => respond(s, "200 OK", "Content-Type: text/html\r\nSet-Cookie: bank=1; SameSite=Strict; Path=/\r\n", b"<p>bank</p>"),
        "/evil" => respond(s, "200 OK", HTML, EVIL.as_bytes()),
        "/bank-mid" | "/bank-inner" => {
            BANK_COOKIES.lock().unwrap().push(cookie.trim().to_owned());
            respond(s, "200 OK", HTML, if path == "/bank-mid" { b"<iframe src=/bank-inner></iframe>" } else { b"<p>inner</p>" });
        }
        "/many" => respond(s, "200 OK", HTML, MANY.get().unwrap().as_bytes()),
        // not `/other`: the tests run in parallel and this one must not write its cookie
        "/plain" => respond(s, "200 OK", HTML, b"<p>plain</p>"),
        "/after" => respond(s, "200 OK", "Content-Type: text/plain\r\n", b"after"),
        _ => return false,
    }
    true
}

fn page_of(opened: &str) -> String {
    opened.split_whitespace().nth(1).unwrap().to_owned()
}

#[test]
fn an_iframe_of_another_site_is_its_own_navigation_without_that_site_s_cookies() {
    let origin = site(route);
    let other = origin.replace("127.0.0.1", "localhost");
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-frame-{}", std::process::id()));
    let (_child, mut h) = executable(&dir, &[]);
    let (opened, error) = open_at(&mut h, &format!("{other}/mark"));
    assert!(!error, "{opened}");
    let (opened, error) = open_at(&mut h, &format!("{origin}/cross"));
    assert!(!error, "{opened}");
    let page = page_of(&opened);
    let text = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    let log = h.call("requests", &format!(r#"{{"page":"{page}"}}"#));
    assert!(text.contains("log:|frame:null|load"), "loaded, not reached, before the window's load: {text}\n{log}");
    assert!(log.lines().any(|l| l.contains("frame") && l.contains(&format!("{other}/other"))), "in the request log: {log}");
    assert_eq!(OTHER_COOKIE.lock().unwrap().take().as_deref(), Some(""), "a third party's cookie stays");
    let (opened, error) = open_at(&mut h, &format!("{other}/other"));
    assert!(!error, "{opened}");
    assert_eq!(OTHER_COOKIE.lock().unwrap().take().as_deref(), Some("mark=1"), "the cookie is there for the site itself");
}

#[test]
fn a_site_s_document_below_another_site_s_gets_no_cookies_of_its_own_site() {
    let origin = site(route);
    let evil = origin.replace("127.0.0.1", "localhost");
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-nest-{}", std::process::id()));
    let (_child, mut h) = executable(&dir, &[]);
    let (opened, error) = open_at(&mut h, &format!("{origin}/bank-mark"));
    assert!(!error, "{opened}");
    let (opened, error) = open_at(&mut h, &format!("{evil}/evil"));
    assert!(!error, "{opened}");
    let text = h.call("read", &format!(r#"{{"page":"{}"}}"#, page_of(&opened)));
    assert!(text.contains("log:|load"), "{text}");
    let got = std::mem::take(&mut *BANK_COOKIES.lock().unwrap());
    assert_eq!(got, ["", ""], "neither the bank's iframe in the other site's page nor the bank's iframe in it");
}

#[test]
fn many_iframes_of_other_origins_leave_the_page_its_own_requests() {
    let origin = site(route);
    let frames: String = (0..20).map(|_| format!("<iframe src='{}/plain'></iframe>", site(route))).collect();
    let page = format!(r#"<!doctype html><title>Many</title><p id=out>log:</p>{frames}<script>
function log(s) {{ document.getElementById('out').appendChild(document.createTextNode('|' + s)); }}
addEventListener('load', () => fetch('/after').then(r => r.text()).then(log, x => log(x.name)));</script>"#);
    MANY.set(page).unwrap();
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-many-{}", std::process::id()));
    let (_child, mut h) = executable(&dir, &[]);
    let (opened, error) = open_at(&mut h, &format!("{origin}/many"));
    assert!(!error, "{opened}");
    let page = page_of(&opened);
    h.call("wait", &format!(r#"{{"page":"{page}","until_text":"log:|","timeout_ms":5000}}"#));
    let text = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    assert!(text.contains("log:|after"), "the page's own origin is still its own after twenty others: {text}");
}
