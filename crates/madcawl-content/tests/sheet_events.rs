//! Every stylesheet link of a scripted document gets its `load` or
//! `error`, once each time it is connected: two links to one sheet share
//! its request; a link met after its sheet came or failed, in the markup
//! or put in by script, gets its event at once without a second request,
//! and none when it left the document before; an alternative style sheet
//! is fetched, loads and stays out of the cascade until script enables
//! it; a `data:` sheet loads without a request, and one that does not
//! decode fails, as does a scheme not fetched and a link past the caps.

mod common;

use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use common::{Host, open_at, respond, site};

const CSS: &str = "Content-Type: text/css\r\n";
const HTML: &str = "Content-Type: text/html\r\n";

static ACKED: AtomicBool = AtomicBool::new(false);

/// The parser waits on `/wait.js` until the page said `/a.css` loaded
/// and `/missing.css` failed, then meets two more links to them; after
/// the window's `load`, script links them, and a `data:` sheet, again.
const PAGE: &str = r#"<!doctype html><title>Sheet events</title>
<link rel=stylesheet href=/a.css id=a1><link rel=stylesheet href=/a.css id=a2>
<link rel="alternate stylesheet" href=/a.css id=alt><link rel="alternate stylesheet" title=x href=/alt.css id=alt2>
<link rel=stylesheet href=/missing.css id=m1>
<link rel=stylesheet href="data:text/css,%23p%7Bcolor:rgb(0,0,255)%7D" id=d1>
<link rel=stylesheet href="data:text/css;base64,cCB7IH0gcSB7IH0=" id=d2>
<link rel=stylesheet href="data:text/css;base64,cCB7I" id=d3><link rel=stylesheet href="ftp://x.test/f.css" id=f>
<p id=p>p</p><p id=q>q</p><p id=out></p><script>
var out = [], seen = {}, $ = function (i) { return document.getElementById(i) };
function rules(s) { try { return s ? s.cssRules.length : 'none' } catch (x) { return x.name } }
function color(i) { return getComputedStyle($(i)).color }
function watch(el) {
  el.addEventListener('load', function () { out.push(el.id + ' load ' + rules(el.sheet)); settle(el.id) });
  el.addEventListener('error', function () { out.push(el.id + ' error ' + el.sheet); settle(el.id) });
}
function settle(id) {
  seen[id] = true;
  if (seen.a1 && seen.m1 && !seen.acked) { seen.acked = true; fetch('/ack') }
}
['a1', 'a2', 'alt', 'alt2', 'm1', 'd1', 'd2', 'd3', 'f'].forEach(function (i) { watch($(i)) });
</script><script src=/wait.js></script>
<link rel=stylesheet href=/a.css id=a3><link rel=stylesheet href=/missing.css id=m2>
<script>watch($('a3')); watch($('m2'))</script><script>
function link(h, id) {
  var l = document.createElement('link'); l.rel = 'stylesheet'; l.href = h; l.id = id; watch(l); return l;
}
addEventListener('load', function () {
  out.push('window load ' + color('p') + ' ' + color('q') + ' ' + $('alt2').sheet.disabled);
  $('alt2').sheet.disabled = false;
  out.push('enabled ' + color('q'));
  setTimeout(function () {
    var n = 0, again = link('/a.css', 'again'), back = false;
    function one() { if (++n == 5) setTimeout(done, 100) }
    [link('/a.css', 'late0'), link('/missing.css', 'late1'), link('data:text/css,q{}', 'late2')].forEach(function (l) {
      l.addEventListener(l.id == 'late1' ? 'error' : 'load', one);
      document.head.appendChild(l);
    });
    again.addEventListener('load', function () {
      one();
      if (!back) { back = true; again.remove(); document.head.appendChild(again) }
    });
    document.head.appendChild(again);
    var gone = link('/a.css', 'gone'); document.head.appendChild(gone); gone.remove();
    document.head.appendChild(link('', 'empty'));
  }, 50);
});
function done() { $('out').textContent = ' |' + out.join(' |') + ' |done' }
</script>"#;

fn route(s: &mut TcpStream, path: &str, _: &str) -> bool {
    match path {
        "/page" => respond(s, "200 OK", HTML, PAGE.as_bytes()),
        "/a.css" => respond(s, "200 OK", CSS, b"a { } b { } c { }"),
        "/alt.css" => respond(s, "200 OK", CSS, b"#q { color: rgb(255, 0, 0) }"),
        "/missing.css" => respond(s, "404 Not Found", CSS, b""),
        "/ack" => {
            ACKED.store(true, Ordering::SeqCst);
            respond(s, "200 OK", "Content-Type: text/plain\r\n", b"");
        }
        "/wait.js" => {
            let start = Instant::now();
            while !ACKED.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(5));
            }
            let js = format!("out.push('waited {}')", ACKED.load(Ordering::SeqCst));
            respond(s, "200 OK", "Content-Type: text/javascript\r\n", js.as_bytes());
        }
        _ => return false,
    }
    true
}

/// The text of the page at `url` once it is done, and its request log.
fn done_text(h: &mut Host, url: &str) -> (String, String) {
    let (opened, error) = open_at(h, url);
    assert!(!error, "{opened}");
    let id = opened.split_whitespace().nth(1).unwrap().to_owned();
    let waited = h.call("wait", &format!(r#"{{"page":"{id}","until_text":"|done","timeout_ms":10000}}"#));
    let read = h.call("read", &format!(r#"{{"page":"{id}"}}"#));
    assert!(read.contains("|done"), "{waited}\n{read}");
    (read, h.call("requests", &format!(r#"{{"page":"{id}","limit":300}}"#)))
}

#[test]
fn every_stylesheet_link_gets_one_event_each_time_and_each_sheet_one_request() {
    let origin = site(route);
    let mut h = Host::start();
    let (read, log) = done_text(&mut h, &format!("{origin}/page"));
    let once = [
        "|a1 load 3",
        "|a2 load 3",
        "|alt load 3",
        "|alt2 load 1",
        "|m1 error null",
        "|d1 load 1",
        "|d2 load 2",
        "|d3 error null",
        "|f error null",
        "|waited true",
        "|a3 load 3",
        "|m2 error null",
        r"|window load rgb\(0, 0, 255\) rgb\(0, 0, 0\) true",
        r"|enabled rgb\(255, 0, 0\)",
        "|late0 load 3",
        "|late1 error null",
        "|late2 load 1",
    ];
    for w in once {
        assert_eq!(read.matches(w).count(), 1, "{w} once in {read}");
    }
    assert_eq!(read.matches("|again load 3").count(), 2, "{read}");
    assert!(!read.contains("gone") && !read.contains("empty"), "{read}");
    assert!(read.find("|waited").unwrap() < read.find("|a3 load").unwrap(), "{read}");
    assert_eq!(log.matches("stylesheet GET").count(), 3, "{log}");
    for (path, status) in [("a.css", 200), ("alt.css", 200), ("missing.css", 404)] {
        assert_eq!(log.matches(&format!("stylesheet GET {origin}/{path} {status}")).count(), 1, "{log}");
    }
}

/// `n` links to sheets of their own: the first 32 are fetched and load,
/// the rest fail without a request, up to the 128 the markup asks for;
/// those past that get no event by the window's `load`, and are fetched
/// as script's links after it.
fn capped(n: usize) -> String {
    let links: String = (0..n).map(|i| format!("<link rel=stylesheet href=/s{i}.css>")).collect();
    format!(
        "<!doctype html><title>Capped</title>{links}<p id=out></p><script>
var load = 0, error = 0, at = '';
function check() {{
  if (at && load + error == {n}) document.getElementById('out').textContent = at + ', then ' + load + ' load ' + error + ' error |done';
}}
document.querySelectorAll('link').forEach(function (l) {{
  l.onload = function () {{ load++; check() }}; l.onerror = function () {{ error++; check() }};
}});
addEventListener('load', function () {{ at = 'at load ' + load + ' load ' + error + ' error'; check() }});
</script>"
    )
}

/// After the window's `load`, script links 70 sheets of their own, then
/// 100 of a scheme not fetched and one with an empty `href`.
const LATE: &str = r#"<!doctype html><title>Late caps</title><p id=out></p><script>
var load = 0, error = 0;
function add(h) {
  var l = document.createElement('link'); l.rel = 'stylesheet'; l.href = h;
  l.onload = function () { load++ }; l.onerror = function () { error++ };
  document.head.appendChild(l);
}
addEventListener('load', function () {
  for (var i = 0; i < 70; i++) add('/l' + i + '.css');
  (function wait() {
    if (load + error < 70) return setTimeout(wait, 10);
    for (var i = 0; i < 100; i++) add('ftp://x.test/' + i + '.css');
    add('');
    (function quiet() {
      if (load + error < 128) return setTimeout(quiet, 10);
      setTimeout(function () { document.getElementById('out').textContent = load + ' load ' + error + ' error |done' }, 300);
    })();
  })();
});
</script>"#;

fn capped_route(s: &mut TcpStream, path: &str, _: &str) -> bool {
    match path {
        "/page" => respond(s, "200 OK", HTML, capped(34).as_bytes()),
        "/many" => respond(s, "200 OK", HTML, capped(130).as_bytes()),
        "/late" => respond(s, "200 OK", HTML, LATE.as_bytes()),
        p if p.ends_with(".css") => respond(s, "200 OK", CSS, b"p { }"),
        _ => return false,
    }
    true
}

#[test]
fn links_past_the_caps_fail_without_a_request_and_failures_are_kept_bounded() {
    let origin = site(capped_route);
    let mut h = Host::start();
    let (read, log) = done_text(&mut h, &format!("{origin}/page"));
    assert!(read.contains("at load 32 load 2 error, then 32 load 2 error |done"), "{read}");
    assert_eq!(log.matches("stylesheet GET").count(), 32, "{log}");
    let (read, log) = done_text(&mut h, &format!("{origin}/many"));
    assert!(read.contains("at load 32 load 96 error, then 34 load 96 error |done"), "{read}");
    assert_eq!(log.matches("stylesheet GET").count(), 34, "{log}");
    // 64 fetched; 6 past that and 58 of the other scheme fail; 42 more fail unrecorded, with no event
    let (read, log) = done_text(&mut h, &format!("{origin}/late"));
    assert!(read.contains("64 load 64 error |done"), "{read}");
    assert_eq!(log.matches("stylesheet GET").count(), 64, "{log}");
    assert!(!log.contains(&format!("stylesheet GET {origin}/late")), "{log}");
}
