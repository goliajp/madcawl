//! A linked stylesheet is fetched in the mode its `crossorigin` asks
//! for, through the network service: without it no-cors, its sheet's
//! rules kept from script once a hop went to another origin, a
//! redirect back home included; with it in cors mode, a sheet another
//! origin allows readable and one it does not a failed load, with
//! `error` and no sheet. In the host's own process and in a content
//! process; two sites on 127.0.0.1, two origins.

mod common;

use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, OnceLock};

use common::{Host, executable, open_at, respond};

const CSS: &str = "Content-Type: text/css\r\n";

/// The request's path, `Origin` and `Cookie` headers.
fn read_head(s: &mut TcpStream) -> Option<(String, String, String)> {
    let mut buf = Vec::new();
    let mut b = [0u8; 4096];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = s.read(&mut b).ok().filter(|&n| n > 0)?;
        buf.extend_from_slice(&b[..n]);
    }
    let head = String::from_utf8_lossy(&buf).to_ascii_lowercase();
    let field = |name: &str| head.lines().find_map(|l| l.strip_prefix(name)).unwrap_or("").trim().to_owned();
    Some((head.split_whitespace().nth(1)?.to_owned(), field("origin:"), field("cookie:")))
}

/// A site on 127.0.0.1 answering with `f`; its origin.
fn serve(f: impl Fn(&str, &str, &str, &mut TcpStream) + Send + Sync + 'static) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let f = Arc::new(f);
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let f = f.clone();
            std::thread::spawn(move || {
                if let Some((path, origin, cookie)) = read_head(&mut s) {
                    f(&path, &origin, &cookie, &mut s);
                }
            });
        }
    });
    format!("http://{addr}")
}

/// Links script adds once the page loaded: name, `crossorigin` (`-` for
/// none) and URL (`A`/`B` the two origins); each logs `load` with its
/// rule count or the error reading them threw, or `error` and its sheet;
/// then the two links of the markup.
const PAGE: &str = r#"<!doctype html><title>Cors sheets</title>
<link rel=stylesheet href="B/plain.css?m1" id=m1><link rel=stylesheet crossorigin href="B/plain.css?m2" id=m2><p id=out></p><script>
function log(s) { document.getElementById('out').appendChild(document.createTextNode(' |' + s)); }
function rules(s) { try { return s.cssRules.length } catch (x) { return x.name } }
var links = [['plain', '-', 'B/plain.css'], ['anon', 'anonymous', 'B/allow.css'], ['empty', '', 'B/allow.css?e'],
  ['refused', 'anonymous', 'B/plain.css?a'], ['star', 'use-credentials', 'B/star.css'], ['cred', 'use-credentials', 'B/cred.css'],
  ['self', '-', 'A/self.css'], ['away', '-', 'A/away.css'], ['back', '-', 'A/back.css'], ['corsback', 'anonymous', 'A/corsback.css']];
function done() { log('m1 ' + rules(document.getElementById('m1').sheet) + ' m2 ' + document.getElementById('m2').sheet); log('done'); }
addEventListener('load', function () { setTimeout(function () {
  var left = links.length;
  links.forEach(function (x) {
    var l = document.createElement('link'); l.rel = 'stylesheet'; if (x[1] !== '-') l.setAttribute('crossorigin', x[1]);
    l.href = x[2].replace('A/', A + '/').replace('B/', B + '/');
    l.onload = function () { log(x[0] + ' load ' + rules(l.sheet)); if (--left === 0) done(); };
    l.onerror = function () { log(x[0] + ' error ' + l.sheet); if (--left === 0) done(); };
    document.head.appendChild(l);
  });
}, 100); });
</script>"#;

fn check(h: &mut Host, how: &str) {
    let a_origin = Arc::new(OnceLock::<String>::new());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (home, log) = (a_origin.clone(), seen.clone());
    let b = serve(move |path, origin, cookie, s| {
        log.lock().unwrap().push(format!("{path} origin={origin} cookie={cookie}"));
        let allow = format!("Access-Control-Allow-Origin: {origin}\r\n{CSS}");
        let creds = format!("{allow}Access-Control-Allow-Credentials: true\r\n");
        let back = format!("Access-Control-Allow-Origin: {origin}\r\nLocation: {}/home.css\r\n", home.get().unwrap());
        match path.split('?').next().unwrap() {
            "/allow.css" => respond(s, "200 OK", &allow, b"a { } b { }"),
            "/star.css" => respond(s, "200 OK", &format!("Access-Control-Allow-Origin: *\r\n{CSS}"), b"a { }"),
            "/cred.css" => respond(s, "200 OK", &creds, b"a { } b { } c { }"),
            "/bounce" => respond(s, "302 Found", &back, b""),
            _ => respond(s, "200 OK", CSS, b"p { }"),
        }
    });
    let (page, to_b) = (PAGE.replace("\"B/", &format!("\"{b}/")).replace("<script>", &format!("<script>var A = location.origin, B = '{b}';")), b.clone());
    let a = serve(move |path, _, _, s| match path {
        "/page" => respond(s, "200 OK", "Content-Type: text/html\r\nSet-Cookie: k=1\r\n", page.as_bytes()),
        "/away.css" => respond(s, "302 Found", &format!("Location: {to_b}/plain.css?r\r\n"), b""),
        "/back.css" | "/corsback.css" => respond(s, "302 Found", &format!("Location: {to_b}/bounce\r\n"), b""),
        "/home.css" => respond(s, "200 OK", &format!("Access-Control-Allow-Origin: *\r\n{CSS}"), b"h { }"),
        _ => respond(s, "200 OK", CSS, b"s { } t { }"),
    });
    a_origin.set(a.clone()).unwrap();
    let (opened, error) = open_at(h, &format!("{a}/page"));
    assert!(!error, "{how}: {opened}");
    let id = opened.split_whitespace().nth(1).unwrap().to_owned();
    let waited = h.call("wait", &format!(r#"{{"page":"{id}","until_text":"|done","timeout_ms":10000}}"#));
    let read = h.call("read", &format!(r#"{{"page":"{id}"}}"#));
    let want = [
        "|m1 SecurityError m2 null",
        "|plain load SecurityError",
        "|anon load 2",
        "|empty load 2",
        "|refused error null",
        "|star error null",
        "|cred load 3",
        "|self load 2",
        "|away load SecurityError",
        "|back load SecurityError",
        "|corsback load 1",
    ];
    for w in want {
        assert!(read.contains(w), "{how}: {w} in {read}\n{waited}");
    }
    let seen = seen.lock().unwrap().join("\n");
    let origin = format!("origin={}", a.to_ascii_lowercase());
    for (path, line) in [("/allow.css ", format!("{origin} cookie=")), ("/cred.css ", format!("{origin} cookie=k=1")), ("/plain.css ", "origin= ".into())] {
        assert!(seen.lines().any(|l| l.starts_with(path) && l.contains(&line)), "{how}: {path} {line} in\n{seen}");
    }
}

#[test]
fn a_linked_sheet_is_fetched_in_the_mode_its_crossorigin_asks_and_read_as_its_response_allows() {
    check(&mut Host::start(), "in the host's process");
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-cors-sheets-{}", std::process::id()));
    let (_child, mut h) = executable(&dir, &[]);
    check(&mut h, "in a content process");
}
