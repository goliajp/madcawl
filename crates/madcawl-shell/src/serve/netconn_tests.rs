use super::*;

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::os::unix::net::UnixListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

fn by() -> Instant {
    Instant::now() + Duration::from_secs(10)
}

fn get(url: &str) -> Frame {
    Frame::new(kind::FETCH).str(tag::URL, url)
}

/// Reads until each of `ids` has ended; the frames that ended them.
fn ends(conn: &mut NetConn, ids: &[u64]) -> Vec<Frame> {
    let mut out = Vec::new();
    while out.len() < ids.len() {
        let f = conn.next(by()).unwrap().expect("a frame in time");
        if matches!(f.kind, kind::END | kind::ERROR) {
            assert!(ids.contains(&f.get_num(tag::ID).unwrap()), "{f:?}");
            out.push(f);
        }
    }
    out
}

#[test]
fn fetches_past_the_limit_wait_in_order_and_a_refused_one_goes_first_again() {
    let (mine, mut peer) = UnixStream::pair().unwrap();
    let mut conn = NetConn::over(mine, Vec::new(), 3);
    // the service: answers the oldest fetch once three are in flight, and
    // the first time refuses it for want of room
    let service = std::thread::spawn(move || {
        let (mut open, mut seen, mut most, mut refused) = (Vec::new(), Vec::new(), 0, false);
        let mut buf = Vec::new();
        while seen.len() < 11 {
            let f = read_frame(&mut peer, &mut buf, by()).unwrap().unwrap();
            let id = f.get_num(tag::ID).unwrap();
            if f.kind == kind::COOKIE_GET {
                Frame::new(kind::COOKIES).num(tag::ID, id).write_to(&mut peer).unwrap();
                continue;
            }
            seen.push((id, f.get_str(tag::URL).unwrap().to_owned()));
            open.push(id);
            most = most.max(open.len());
            if open.len() == 3 || seen.len() == 11 {
                if !refused {
                    refused = true;
                    let busy = Frame::new(kind::ERROR).num(tag::ID, open.remove(0)).str(tag::MESSAGE, "too many requests in flight");
                    busy.num(tag::BUSY, 1).write_to(&mut peer).unwrap();
                }
                let n = if seen.len() == 11 { open.len() } else { 1 };
                for id in open.drain(..n) {
                    Frame::new(kind::HEAD).num(tag::ID, id).num(tag::STATUS, 200).write_to(&mut peer).unwrap();
                    Frame::new(kind::END).num(tag::ID, id).write_to(&mut peer).unwrap();
                }
            }
        }
        (seen, most)
    });
    let mut ids = Vec::new();
    for i in 0..5 {
        ids.push(conn.fetch(get(&format!("https://a.test/module-{i}.js"))).unwrap());
        ids.push(conn.fetch(get(&format!("https://a.test/fetch-{i}"))).unwrap());
    }
    conn.fetch(Frame::new(kind::COOKIE_GET).str(tag::URL, "https://a.test/")).unwrap();
    let ended = ends(&mut conn, &ids);
    assert!(ended.iter().all(|f| f.kind == kind::END), "{ended:?}");
    let (seen, most) = service.join().unwrap();
    assert_eq!(most, 3, "never more than the limit in flight");
    // the refused fetch was sent again ahead of those that waited
    let order: Vec<u64> = seen.iter().map(|(id, _)| *id).collect();
    let mut expected = vec![ids[0], ids[1], ids[2], ids[0]];
    expected.extend(&ids[3..]);
    assert_eq!(order, expected);
    assert!(seen.iter().any(|(_, u)| u.contains("module")) && seen.iter().any(|(_, u)| u.contains("fetch")));
}

#[test]
fn only_past_the_queue_does_a_request_fail_and_a_gone_documents_requests_leave_it() {
    let (mine, _peer) = UnixStream::pair().unwrap();
    let mut conn = NetConn::over(mine, Vec::new(), 1);
    conn.caps = (8, 100);
    let first = conn.fetch(get("https://a.test/0")).unwrap();
    let queued: Vec<u64> = (0..8).map(|i| conn.fetch(get(&format!("https://a.test/w{i}"))).unwrap()).collect();
    assert!(!conn.has_frame());
    let over = conn.fetch(get("https://a.test/over")).unwrap();
    assert!(conn.has_frame(), "the refusal is ready without reading");
    let f = conn.next(Instant::now()).unwrap().unwrap();
    assert_eq!((f.kind, f.get_num(tag::ID), f.get_str(tag::MESSAGE)), (kind::ERROR, Some(over), Some(TOO_MANY)));
    conn.drop_waiting(|id| id != first && queued.contains(&id));
    let big = || get("https://a.test/upload").bytes(tag::BODY, &[0; 51]);
    conn.fetch(big()).unwrap();
    assert!(!conn.has_frame());
    let refused = conn.fetch(big()).unwrap();
    assert_eq!(conn.next(Instant::now()).unwrap().unwrap().get_num(tag::ID), Some(refused), "the bodies' budget holds too");
}

/// An HTTP server that answers each request after `delay`, counting the
/// most it held at once.
fn slow_origin(delay: Duration) -> (String, Arc<AtomicUsize>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let m = most.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let (now, most) = (now.clone(), m.clone());
            std::thread::spawn(move || {
                let n = now.fetch_add(1, Ordering::SeqCst) + 1;
                most.fetch_max(n, Ordering::SeqCst);
                let mut buf = Vec::new();
                let mut b = [0u8; 4096];
                while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut b) {
                        Ok(0) | Err(_) => break,
                        Ok(k) => buf.extend_from_slice(&b[..k]),
                    }
                }
                std::thread::sleep(delay);
                now.fetch_sub(1, Ordering::SeqCst);
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\nok");
            });
        }
    });
    (format!("http://{addr}"), most)
}

#[test]
fn more_module_and_fetch_requests_than_the_service_runs_at_once_all_load() {
    let (origin, most) = slow_origin(Duration::from_millis(30));
    let path = std::env::temp_dir().join(format!("mcnetconn-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let l = UnixListener::bind(&path).unwrap();
    let limits = ServerLimits { in_flight: 4, ..ServerLimits::default() };
    let client = Arc::new(madcawl_net::Client::new(madcawl_net::Config::default()));
    std::thread::spawn(move || madcawl_netd::serve(l, client, limits));
    let mut conn = NetConn::over(UnixStream::connect(&path).unwrap(), Vec::new(), limits.in_flight);
    let ids: Vec<u64> = (0..24)
        .map(|i| {
            let what = if i % 2 == 0 { "module" } else { "fetch" };
            conn.fetch(get(&format!("{origin}/{what}-{i}"))).unwrap()
        })
        .collect();
    let ended = ends(&mut conn, &ids);
    let _ = std::fs::remove_file(&path);
    assert!(ended.iter().all(|f| f.kind == kind::END), "{:?}", ended.iter().find(|f| f.kind != kind::END));
    assert!(most.load(Ordering::SeqCst) <= limits.in_flight);
}

#[test]
fn an_aborted_request_still_waiting_ends_without_being_sent() {
    let (mine, mut peer) = UnixStream::pair().unwrap();
    let mut conn = NetConn::over(mine, Vec::new(), 1);
    let sent = conn.fetch(get("https://a.test/0")).unwrap();
    let queued = conn.fetch(get("https://a.test/1").bytes(tag::BODY, &[1; 10])).unwrap();
    conn.abort_waiting(sent);
    assert!(!conn.has_frame(), "one sent runs to its end");
    conn.abort_waiting(queued);
    let f = conn.next(Instant::now()).unwrap().unwrap();
    assert_eq!((f.kind, f.get_num(tag::ID), f.get_str(tag::MESSAGE)), (kind::ERROR, Some(queued), Some(ABORTED)));
    assert_eq!(conn.waiting_bytes, 0);
    Frame::new(kind::END).num(tag::ID, sent).write_to(&mut peer).unwrap();
    assert_eq!(conn.next(by()).unwrap().unwrap().kind, kind::END);
    let mut buf = Vec::new();
    let first = read_frame(&mut peer, &mut buf, by()).unwrap().unwrap();
    assert_eq!(first.get_num(tag::ID), Some(sent));
    assert!(read_frame(&mut peer, &mut buf, Instant::now()).unwrap().is_none(), "the aborted one never went out");
}

#[test]
fn a_refusal_after_a_head_is_a_protocol_error() {
    let (mine, mut peer) = UnixStream::pair().unwrap();
    let mut conn = NetConn::over(mine, Vec::new(), 2);
    let id = conn.fetch(get("https://a.test/")).unwrap();
    Frame::new(kind::HEAD).num(tag::ID, id).num(tag::STATUS, 200).write_to(&mut peer).unwrap();
    Frame::new(kind::ERROR).num(tag::ID, id).num(tag::BUSY, 1).write_to(&mut peer).unwrap();
    assert_eq!(conn.next(by()).unwrap().unwrap().kind, kind::HEAD);
    assert_eq!(conn.next(by()).unwrap_err().kind(), io::ErrorKind::InvalidData);
}

#[test]
fn a_connection_that_takes_anothers_place_ends_its_requests_and_goes_on_with_its_ids() {
    let (old_s, _old_peer) = UnixStream::pair().unwrap();
    let mut old = NetConn::over(old_s, Vec::new(), 1);
    let running = old.fetch(get("https://a.test/0")).unwrap();
    let waiting = old.fetch(get("https://a.test/1")).unwrap();
    let over = {
        old.caps = (1, 100);
        old.fetch(get("https://a.test/2")).unwrap()
    };
    let (new_s, _new_peer) = UnixStream::pair().unwrap();
    let mut fresh = NetConn::over(new_s, Vec::new(), 1);
    fresh.succeed(old);
    let next = fresh.fetch(get("https://a.test/3")).unwrap();
    assert!(next > over, "ids go on: {next} after {over}");
    let mut ended = Vec::new();
    while let Some(f) = fresh.next(Instant::now()).unwrap() {
        assert_eq!(f.kind, kind::ERROR);
        ended.push(f.get_num(tag::ID).unwrap());
    }
    assert_eq!(ended, vec![over, running, waiting], "what the old one had read first, then each lost request");
}
