//! A request's admission is given back before its last frame goes out,
//! so a client that sends its next request on reading END is never
//! refused for want of room.

use madcawl_net::wire::{Frame, kind, tag};
use madcawl_net::{Client, Config};
use madcawl_netd::{ServerLimits, serve};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Arc;
use std::time::Duration;

fn origin() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let mut buf = Vec::new();
            let mut b = [0u8; 4096];
            while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                match s.read(&mut b) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => buf.extend_from_slice(&b[..n]),
                }
            }
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\nok");
        }
    });
    format!("http://{addr}/")
}

#[test]
fn the_next_request_sent_on_reading_end_is_admitted() {
    let url = origin();
    let path = std::env::temp_dir().join(format!("mcnetd-admit-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let l = UnixListener::bind(&path).unwrap();
    let limits = ServerLimits { clients: 1, in_flight: 1, ..ServerLimits::default() };
    std::thread::spawn(move || serve(l, Arc::new(Client::new(Config::default())), limits));
    let mut s = UnixStream::connect(&path).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    for id in 1..=200u64 {
        Frame::new(kind::FETCH).num(tag::ID, id).str(tag::URL, &url).write_to(&mut s).unwrap();
        loop {
            let f = Frame::read_from(&mut s).unwrap().expect("a frame");
            assert_eq!(f.get_num(tag::ID), Some(id));
            assert_ne!(f.kind, kind::ERROR, "request {id}: {f:?}");
            if f.kind == kind::END {
                break;
            }
        }
    }
    let _ = std::fs::remove_file(&path);
}
