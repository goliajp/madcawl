//! A page's `navigator.userAgent` is the User-Agent its document's
//! request carried. The site is a small server on 127.0.0.1.

mod common;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use common::Host;
use madcawl_mcp::json;

const PAGE: &str = "<!doctype html><title>UA</title><p id=out></p><script>
document.getElementById('out').textContent = 'ua[' + navigator.userAgent + ']';
</script>";

/// A site that answers one request with `PAGE` and sends its
/// User-Agent header; its origin.
fn site(sent: mpsc::Sender<String>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut buf = Vec::new();
        let mut b = [0u8; 4096];
        while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = s.read(&mut b).unwrap();
            assert_ne!(n, 0, "the request ended before its head did");
            buf.extend_from_slice(&b[..n]);
        }
        let req = String::from_utf8(buf).unwrap();
        let ua = req.lines().find_map(|l| l.strip_prefix("User-Agent: ")).unwrap_or("").to_owned();
        let head = format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n", PAGE.len());
        s.write_all(head.as_bytes()).unwrap();
        s.write_all(PAGE.as_bytes()).unwrap();
        sent.send(ua).unwrap();
    });
    format!("http://{addr}")
}

#[test]
fn navigator_user_agent_is_the_user_agent_the_document_request_carried() {
    let (tx, rx) = mpsc::channel();
    let origin = site(tx);
    let mut h = Host::start();
    let opened = h.call("open", &format!("{{\"path\":{}}}", json::s(&format!("{origin}/")).to_json()));
    let page = opened.split_whitespace().nth(1).unwrap().to_owned();
    let text = h.call("read", &format!(r#"{{"page":"{page}"}}"#));
    let sent = rx.recv().unwrap();
    assert_eq!(sent, madcawl_net::USER_AGENT);
    // the Markdown view escapes brackets and parentheses
    let shown: String = format!("ua[{sent}]").chars().flat_map(|c| if "[]()".contains(c) { vec!['\\', c] } else { vec![c] }).collect();
    assert!(text.contains(&shown), "{text}");
}
