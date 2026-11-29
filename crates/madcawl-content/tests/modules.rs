//! Module scripts of documents loaded over the network: their graphs go
//! through the network service as CORS requests, a module of another
//! origin runs only when its response allows it, and one that does not
//! fires `error` at its script element; in the host's own process and in
//! a content process. The sites are small servers on 127.0.0.1.

mod common;

use std::net::TcpStream;
use std::sync::OnceLock;

use common::{Host, JS, executable, open_at, respond, site};

static OTHER: OnceLock<String> = OnceLock::new();

const PAGE: &str = r#"<!doctype html><title>Modules</title><p id=out></p>
<script>function log(s) { document.getElementById('out').appendChild(document.createTextNode('|' + s)); }</script>
<script type=module src=/main.js></script><script type=module src="OTHER/closed.js" id=closed></script>
<script>for (const s of document.querySelectorAll('script[id]')) s.addEventListener('error', () => log('error ' + s.id))</script>"#;

fn route(s: &mut TcpStream, path: &str, _: &str) -> bool {
    let other = OTHER.get().expect("the other site");
    match path {
        "/page" => respond(s, "200 OK", "Content-Type: text/html\r\n", PAGE.replace("OTHER", other).as_bytes()),
        "/main.js" => {
            let main = format!("import {{ v }} from '{other}/open.js'; import {{ w }} from './same.js'; log('main ' + v + ' ' + w)");
            respond(s, "200 OK", JS, main.as_bytes());
        }
        "/same.js" => respond(s, "200 OK", JS, b"export const w = 'same'"),
        _ => return false,
    }
    true
}

fn other_route(s: &mut TcpStream, path: &str, _: &str) -> bool {
    match path {
        "/open.js" => respond(s, "200 OK", "Content-Type: text/javascript\r\nAccess-Control-Allow-Origin: *\r\n", b"export const v = 'open'"),
        "/closed.js" => respond(s, "200 OK", JS, b"log('closed ran')"),
        _ => return false,
    }
    true
}

fn check(h: &mut Host, origin: &str, how: &str) {
    let (opened, error) = open_at(h, &format!("{origin}/page"));
    assert!(!error, "{how}: {opened}");
    let page = opened.split_whitespace().nth(1).unwrap().to_owned();
    let text = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    assert!(text.contains("|main open same|error closed") && !text.contains("closed ran"), "{how}: {text}");
    let log = h.call("requests", &format!(r#"{{"page":"{page}"}}"#));
    let other = OTHER.get().unwrap();
    for want in [format!("module GET {origin}/main.js 200"), format!("module GET {other}/open.js 200"), format!("module GET {origin}/same.js 200")] {
        assert!(log.contains(&want), "{how}: {want} in {log}");
    }
}

/// A module graph is fetched through the network service; a module of
/// another origin without `Access-Control-Allow-Origin` does not run.
#[test]
fn module_graphs_go_through_the_network_service_with_cors() {
    OTHER.get_or_init(|| site(other_route));
    let origin = site(route);
    let mut h = Host::start();
    check(&mut h, &origin, "in the host's process");
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-modules-{}", std::process::id()));
    let (_child, mut h) = executable(&dir, &[]);
    check(&mut h, &origin, "in a content process");
}
