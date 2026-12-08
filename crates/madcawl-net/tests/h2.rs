//! HTTP/2 against a local server over TLS that chose `h2` by ALPN:
//! requests share one connection, wait for streams past the server's
//! limit, a slow reader holds back the server through flow control,
//! GOAWAY and REFUSED_STREAM send a request again once, other resets fail
//! only their stream, and a server that picks HTTP/1.1 (or nothing) is
//! spoken to as before.

mod common;

use common::h2::{Act, Handler, Req, ok, serve_h2, serve_h2_with};
use common::{CA, reply, serve_tls, serve_tls_alpn};
use madcawl_net::fetch::{Config, Destination, Request, Sink};
use madcawl_net::pool::PoolLimits;
use madcawl_net::h2::{STREAM_WINDOW, code};
use madcawl_net::trust::TrustSource;
use madcawl_net::{Client, NetError, Response, Url};
use std::sync::mpsc::channel;
use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, Instant};

fn client_config() -> Config {
    Config { trust: TrustSource::Anchors(vec![CA.to_vec()]), io_timeout: Duration::from_secs(5), ..Config::default() }
}

fn client() -> Client {
    Client::new(client_config())
}

fn get(c: &Client, url: &str) -> Result<Response, NetError> {
    c.fetch(&Request::get(Url::parse(url).unwrap()))
}

fn handler(f: impl Fn(&Req) -> Act + Send + Sync + 'static) -> Handler {
    Arc::new(f)
}

#[test]
fn requests_at_once_share_one_connection() {
    let barrier = Arc::new(Barrier::new(6));
    let b = barrier.clone();
    let s = serve_h2(
        handler(move |r| {
            if r.path.starts_with("/many") {
                // answered only once all six are in, so they were in flight together
                b.wait();
            }
            ok(format!("{} {} {}", r.method, r.path, r.authority).as_bytes())
        }),
        None,
    );
    let c = Arc::new(client());
    assert_eq!(get(&c, &s.url("/first")).unwrap().body, format!("GET /first localhost:{}", s.addr.port()).as_bytes());
    let threads: Vec<_> = (0..6)
        .map(|i| {
            let (c, url) = (c.clone(), s.url(&format!("/many/{i}")));
            std::thread::spawn(move || get(&c, &url))
        })
        .collect();
    for (i, t) in threads.into_iter().enumerate() {
        let r = t.join().unwrap().unwrap();
        assert_eq!((r.status, r.reason.as_str()), (200, ""));
        assert!(r.body.ends_with(format!("/many/{i} localhost:{}", s.addr.port()).as_bytes()));
    }
    assert_eq!(s.connections(), 1);
    assert_eq!(s.max_open(), 6);
    assert_eq!(c.pool().h2_count(), 1);
    let req = s.stats.requests.lock().unwrap()[0].clone();
    assert_eq!(req.header("accept-encoding").as_deref(), Some("gzip, deflate, br"));
    assert!(req.header("host").is_none(), "Host goes as :authority");
}

#[test]
fn requests_past_the_stream_limit_wait_for_a_stream() {
    let s = serve_h2(
        handler(|r| {
            std::thread::sleep(Duration::from_millis(if r.path == "/warm" { 0 } else { 60 }));
            ok(r.path.as_bytes())
        }),
        Some(2),
    );
    let c = Arc::new(client());
    get(&c, &s.url("/warm")).unwrap();
    let threads: Vec<_> = (0..7)
        .map(|i| {
            let (c, url) = (c.clone(), s.url(&format!("/q/{i}")));
            std::thread::spawn(move || get(&c, &url).map(|r| r.body))
        })
        .collect();
    for (i, t) in threads.into_iter().enumerate() {
        assert_eq!(t.join().unwrap().unwrap(), format!("/q/{i}").as_bytes());
    }
    assert_eq!((s.connections(), s.max_open()), (1, 2));
}

/// Holds the first body chunk until told to go on.
struct Slow {
    first: Option<std::sync::mpsc::Receiver<()>>,
    body: Vec<u8>,
}

impl Sink for Slow {
    fn head(&mut self, _: &Response) -> Result<(), NetError> {
        Ok(())
    }

    fn body(&mut self, chunk: &[u8]) -> Result<(), NetError> {
        if let Some(rx) = self.first.take() {
            rx.recv_timeout(Duration::from_secs(10)).unwrap();
        }
        self.body.extend_from_slice(chunk);
        Ok(())
    }
}

#[test]
fn a_slow_reader_holds_the_server_back_by_flow_control() {
    let big: Vec<u8> = (0..3 << 20).map(|i: u32| (i % 251) as u8).collect();
    let body = big.clone();
    let s = serve_h2(handler(move |_| ok(&body)), None);
    let c = client();
    let (tx, rx) = channel();
    let stats = s.stats.clone();
    let watcher = std::thread::spawn(move || {
        // the server stops at the stream's window while the sink holds
        for _ in 0..1000 {
            if let Some(at) = *stats.stalled_at.lock().unwrap() {
                tx.send(()).unwrap();
                return at;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the server never ran out of window");
    });
    let mut sink = Slow { first: Some(rx), body: Vec::new() };
    c.fetch_into(&Request::get(Url::parse(&s.url("/big")).unwrap()), &mut sink).unwrap();
    let stalled = watcher.join().unwrap();
    // the window is given back as the requester takes bytes, half a
    // window at a time: the first chunk may already have given some back
    let w = STREAM_WINDOW as usize;
    assert!((w..=2 * w).contains(&stalled), "stalled after {stalled} bytes");
    assert!(sink.body == big, "the whole body, in order");
}

#[test]
fn a_goaway_sends_an_unprocessed_request_again_once() {
    let seen = Arc::new(Mutex::new(0));
    let n = seen.clone();
    let s = serve_h2(
        handler(move |r| {
            let mut n = n.lock().unwrap();
            *n += 1;
            match r.path.as_str() {
                "/again" if *n == 2 => Act::Goaway(r.stream - 2),
                "/never" => Act::Goaway(0),
                _ => ok(r.path.as_bytes()),
            }
        }),
        None,
    );
    let c = client();
    assert_eq!(get(&c, &s.url("/warm")).unwrap().body, b"/warm");
    assert_eq!(get(&c, &s.url("/again")).unwrap().body, b"/again");
    assert_eq!(s.connections(), 2, "once more, on a new connection");
    assert!(matches!(get(&c, &s.url("/never")), Err(NetError::Http(_))));
    assert_eq!(s.connections(), 3, "and only once");
}

#[test]
fn a_reset_fails_its_stream_and_refused_goes_again() {
    let refused = Arc::new(Mutex::new(false));
    let r2 = refused.clone();
    let s = serve_h2(
        handler(move |r| match r.path.as_str() {
            "/reset" => Act::Reset(0x2),
            "/refused" if !std::mem::replace(&mut *r2.lock().unwrap(), true) => Act::Reset(code::REFUSED_STREAM),
            _ => ok(r.path.as_bytes()),
        }),
        None,
    );
    let c = client();
    let e = get(&c, &s.url("/reset")).unwrap_err();
    assert!(matches!(&e, NetError::Http(m) if m.contains("reset")), "{e:?}");
    assert_eq!(get(&c, &s.url("/after")).unwrap().body, b"/after");
    assert_eq!(get(&c, &s.url("/refused")).unwrap().body, b"/refused");
    assert_eq!(s.connections(), 1, "a stream reset leaves the connection");
}

#[test]
fn a_post_body_goes_out_in_data_frames() {
    let s = serve_h2(handler(|r| ok(format!("{} {}", r.method, r.body.len()).as_bytes())), None);
    let c = client();
    let mut req = Request::get(Url::parse(&s.url("/post")).unwrap());
    req.method = "POST".into();
    req.body = Some(vec![7u8; 200_000]);
    assert_eq!(c.fetch(&req).unwrap().body, b"POST 200000");
    let seen = s.stats.requests.lock().unwrap()[0].clone();
    assert!(seen.body.iter().all(|&b| b == 7));
}

#[test]
fn each_request_asks_for_its_destinations_priority() {
    let s = serve_h2(handler(|r| ok(r.path.as_bytes())), None);
    let c = client();
    for (path, d) in [("/doc", Destination::Document), ("/img", Destination::Image), ("/css", Destination::Style), ("/xhr", Destination::Empty)] {
        let mut req = Request::get(Url::parse(&s.url(path)).unwrap());
        req.destination = d;
        c.fetch(&req).unwrap();
    }
    let mut own = Request::get(Url::parse(&s.url("/own")).unwrap());
    own.headers.push(("Priority".into(), b"u=7".to_vec()));
    c.fetch(&own).unwrap();
    let seen = s.stats.requests.lock().unwrap().clone();
    let got: Vec<_> = seen.iter().map(|r| (r.path.as_str(), r.header("priority"), r.headers.iter().filter(|(n, _)| n == "priority").count())).collect();
    let want = [
        ("/doc", Some("u=0, i".to_owned()), 1),
        ("/img", Some("u=5, i".to_owned()), 1),
        ("/css", Some("u=0".to_owned()), 1),
        ("/xhr", None, 0),
        ("/own", Some("u=7".to_owned()), 1),
    ];
    assert_eq!(got, want);
}

#[test]
fn a_server_that_picks_http1_or_nothing_gets_http1() {
    let h1 = serve_tls_alpn(Arc::new(|r: &common::Req| Some(reply(200, &[], r.target.as_bytes()))), &[b"http/1.1"]);
    let none = serve_tls(Arc::new(|r: &common::Req| Some(reply(200, &[], r.target.as_bytes()))));
    let c = client();
    for f in [&h1, &none] {
        assert_eq!(get(&c, &f.https("/a")).unwrap().body, b"/a");
        assert_eq!(get(&c, &f.https("/b")).unwrap().body, b"/b");
        assert_eq!(f.connections(), 1, "kept alive as HTTP/1.1");
        assert_eq!(f.requests()[0].header("host"), Some(format!("localhost:{}", f.addr.port())));
        assert_eq!(f.requests()[0].header("priority"), None, "the priority header is for HTTP/2 only");
    }
    assert_eq!(c.pool().h2_count(), 0);
}

#[test]
fn the_first_requests_to_a_new_origin_open_one_connection() {
    let barrier = Arc::new(Barrier::new(6));
    let b = barrier.clone();
    let s = serve_h2(
        handler(move |r| {
            b.wait();
            ok(r.path.as_bytes())
        }),
        None,
    );
    let c = Arc::new(client());
    let threads: Vec<_> = (0..6)
        .map(|i| {
            let (c, url) = (c.clone(), s.url(&format!("/{i}")));
            std::thread::spawn(move || get(&c, &url).map(|r| r.body))
        })
        .collect();
    for (i, t) in threads.into_iter().enumerate() {
        assert_eq!(t.join().unwrap().unwrap(), format!("/{i}").as_bytes());
    }
    assert_eq!(s.connections(), 1, "the others waited for the first one's ALPN");
    assert_eq!(c.pool().total(), 1);
}

#[test]
fn idle_http2_connections_count_towards_the_idle_bound() {
    let (a, b) = (serve_h2(handler(|r| ok(r.path.as_bytes())), None), serve_h2(handler(|r| ok(r.path.as_bytes())), None));
    let limits = PoolLimits { max_idle: 1, ..PoolLimits::default() };
    let c = Client::new(Config { pool: limits, ..client_config() });
    get(&c, &a.url("/a")).unwrap();
    assert_eq!(c.pool().h2_count(), 1);
    get(&c, &b.url("/b")).unwrap();
    assert_eq!(c.pool().h2_count(), 1, "a's idle connection closed for b's");
    get(&c, &b.url("/b2")).unwrap();
    assert_eq!(b.connections(), 1);
    get(&c, &a.url("/a2")).unwrap();
    assert_eq!(a.connections(), 2);
}

#[test]
fn a_server_that_sends_new_connections_away_at_once_ends_the_request_early() {
    // whether the client reads the GOAWAY before it routes the request
    // again is a race; each round is a fresh client, so some rounds take
    // the path where the new connection is already unusable
    let s = serve_h2_with(handler(|r| ok(r.path.as_bytes())), None, true);
    for round in 0..20 {
        let c = Client::new(Config { request_timeout: Duration::from_secs(10), ..client_config() });
        let (before, start) = (s.connections(), Instant::now());
        assert!(matches!(get(&c, &s.url("/")), Err(NetError::Http(_))));
        let opened = s.connections() - before;
        assert!(opened <= 2, "round {round}: {opened} connections");
        assert!(start.elapsed() < Duration::from_secs(5), "round {round}: {:?}", start.elapsed());
    }
}
