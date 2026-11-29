//! A stylesheet a loaded document's script links is fetched and reaches
//! the computed styles that script reads, and the page's own styles; its
//! link then gets `load` with its `sheet` there, and one whose fetch
//! failed `error` with none.

mod common;

use std::net::TcpStream;

use common::{Host, open_at, respond, site};

const PAGE: &str = r#"<!doctype html><title>Late</title><p id=a>start</p><p id=b class=gone>hidden later</p><p id=c>c</p><p id=d>d</p><script>
addEventListener('load', function () {
  setTimeout(function () {
    var l = document.createElement('link'); l.rel = 'stylesheet'; l.href = '/late.css';
    l.onload = function () { document.getElementById('c').textContent = 'loaded ' + getComputedStyle(document.getElementById('a')).color + ' rules ' + l.sheet.cssRules.length; };
    document.head.appendChild(l);
    var m = document.createElement('link'); m.rel = 'stylesheet'; m.href = '/missing.css';
    m.addEventListener('error', function () { document.getElementById('d').textContent = 'missing failed ' + m.sheet; });
    document.head.appendChild(m);
    (function check() {
      var c = getComputedStyle(document.getElementById('a')).color;
      if (c === 'rgb(0, 0, 255)') document.getElementById('a').textContent = 'blue now'; else setTimeout(check, 20);
    })();
  }, 50);
});
</script>"#;

fn route(s: &mut TcpStream, path: &str, _: &str) -> bool {
    match path {
        "/page" => respond(s, "200 OK", "Content-Type: text/html\r\n", PAGE.as_bytes()),
        "/late.css" => respond(s, "200 OK", "Content-Type: text/css\r\n", b"#a { color: rgb(0, 0, 255) } .gone { display: none }"),
        _ => return false,
    }
    true
}

#[test]
fn a_stylesheet_script_links_reaches_its_computed_styles() {
    let origin = site(route);
    let mut h = Host::start();
    let (opened, error) = open_at(&mut h, &format!("{origin}/page"));
    assert!(!error, "{opened}");
    let page = opened.split_whitespace().nth(1).unwrap().to_owned();
    let waited = h.call("wait", &format!(r#"{{"page":"{page}","until_text":"blue now","timeout_ms":5000}}"#));
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    assert!(read.contains("blue now") && !read.contains("hidden later"), "{waited}\n{read}");
    let waited = h.call("wait", &format!(r#"{{"page":"{page}","until_text":"missing failed","timeout_ms":5000}}"#));
    let read = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    assert!(read.contains("missing failed") && read.contains(r"loaded rgb\(0, 0, 255\) rules 2") && read.contains("missing failed null"), "{waited}\n{read}");
    let log = h.call("requests", &format!(r#"{{"page":"{page}"}}"#));
    assert!(log.contains(&format!("stylesheet GET {origin}/late.css 200")), "{log}");
}
