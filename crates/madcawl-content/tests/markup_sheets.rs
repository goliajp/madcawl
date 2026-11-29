//! The stylesheets in a scripted document's markup are asked for as the
//! parser meets them, while a script after them is still awaited; each
//! is handed to the page as it comes, so its link's `sheet` is there by
//! its `load` (`error` and no sheet for a 404), and the window's `load`
//! waits for a slow one. Two links to one `href` in different CORS modes
//! get a request and a response each. In the host's own process and in
//! a content process; two sites on 127.0.0.1, two origins.

mod common;

use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use common::{Host, executable, open_at, respond};

const CSS: &str = "Content-Type: text/css\r\n";

/// The request's path and `Origin` header.
fn read_head(s: &mut TcpStream) -> Option<(String, String)> {
    let mut buf = Vec::new();
    let mut b = [0u8; 4096];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = s.read(&mut b).ok().filter(|&n| n > 0)?;
        buf.extend_from_slice(&b[..n]);
    }
    let head = String::from_utf8_lossy(&buf).to_ascii_lowercase();
    let origin = head.lines().find_map(|l| l.strip_prefix("origin:")).unwrap_or("").trim().to_owned();
    Some((head.split_whitespace().nth(1)?.to_owned(), origin))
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

/// Each link logs its event and what its sheet's rules read; the window
/// logs its `load` last, then writes the log out. The script after the
/// links is answered only once the slow sheet was asked for.
const PAGE: &str = r#"<!doctype html><title>Markup sheets</title>
<link rel=stylesheet href="/slow.css" id=s><link rel=stylesheet href="/missing.css" id=m>
<link rel=stylesheet href="B/x.css" id=n><link rel=stylesheet href="B/x.css" crossorigin id=c>
<p id=p>p</p><p id=out></p><script>
var out = [], $ = function (i) { return document.getElementById(i) };
function rules(s) { try { return s.cssRules.length } catch (x) { return x.name } }
function log(s) { out.push(s) }
function color() { return getComputedStyle($('p')).color }
$('s').onload = function () { log('s load ' + rules($('s').sheet) + ' ' + document.readyState + ' ' + color()) };
$('m').onerror = function () { log('m error ' + $('m').sheet) };
$('m').onload = function () { log('m load') };
$('n').onload = function () { log('n load ' + rules($('n').sheet)) };
$('c').onload = function () { log('c load ' + rules($('c').sheet)) };
addEventListener('load', function () {
  log('window load ' + document.readyState + ' ' + ($('s').sheet !== null) + ' ' + color());
  $('out').textContent = ' |' + out.join(' |') + ' |done';
});
</script><script src="/blocking.js"></script>"#;

fn check(h: &mut Host, how: &str) {
    let b = serve(|path, origin, s| match (path, origin) {
        ("/x.css", "") => respond(s, "200 OK", CSS, b"p { }"),
        ("/x.css", o) => respond(s, "200 OK", &format!("Access-Control-Allow-Origin: {o}\r\n{CSS}"), b"a { } b { }"),
        _ => respond(s, "404 Not Found", CSS, b""),
    });
    let asked = Arc::new(AtomicBool::new(false));
    let page = PAGE.replace("\"B/", &format!("\"{b}/"));
    let a = serve(move |path, _, s| match path {
        "/page" => respond(s, "200 OK", "Content-Type: text/html\r\n", page.as_bytes()),
        "/slow.css" => {
            asked.store(true, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(400));
            respond(s, "200 OK", CSS, b"#p { color: rgb(0, 0, 255) }");
        }
        "/blocking.js" => {
            let start = Instant::now();
            while !asked.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(3) {
                std::thread::sleep(Duration::from_millis(5));
            }
            let js = format!("log('script ran, sheet asked {}')", asked.load(Ordering::SeqCst));
            respond(s, "200 OK", "Content-Type: text/javascript\r\n", js.as_bytes());
        }
        _ => respond(s, "404 Not Found", CSS, b""),
    });
    let (opened, error) = open_at(h, &format!("{a}/page"));
    assert!(!error, "{how}: {opened}");
    let id = opened.split_whitespace().nth(1).unwrap().to_owned();
    let waited = h.call("wait", &format!(r#"{{"page":"{id}","until_text":"|done","timeout_ms":10000}}"#));
    let read = h.call("read", &format!(r#"{{"page":"{id}"}}"#));
    let want = ["|script ran, sheet asked true", "|m error null", "|n load SecurityError", "|c load 2", "|window load complete true rgb\\(0, 0, 255\\) |done"];
    for w in want {
        assert!(read.contains(w), "{how}: {w} in {read}\n{waited}");
    }
    assert!(read.contains("|s load 1 interactive rgb\\(0, 0, 255\\)") || read.contains("|s load 1 loading rgb\\(0, 0, 255\\)"), "{how}: {read}");
    assert!(!read.contains("m load"), "{how}: {read}");
    let log = h.call("requests", &format!(r#"{{"page":"{id}"}}"#));
    assert_eq!(log.matches(&format!("stylesheet GET {b}/x.css 200")).count(), 2, "{how}: {log}");
    assert!(log.contains(&format!("stylesheet GET {a}/missing.css 404")), "{how}: {log}");
}

#[test]
fn markup_stylesheets_load_before_the_window_and_by_href_and_cors_mode() {
    check(&mut Host::start(), "in the host's process");
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-markup-sheets-{}", std::process::id()));
    let (_child, mut h) = executable(&dir, &[]);
    check(&mut h, "in a content process");
}
