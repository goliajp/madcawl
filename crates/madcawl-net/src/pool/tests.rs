use super::{Checkout, Key, Pool, PoolLimits, Route};
use crate::error::NetError;
use crate::h2;
use crate::http1::{BodySink, RawHead};
use crate::sock::{Bounds, Tcp};
use crate::stream::Stream;
use grpcx_h2::frame::{self, TYPE_GOAWAY, TYPE_HEADERS, TYPE_SETTINGS};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

const PREFACE: usize = 24;

fn key(tls: bool, host: &str) -> Key {
    Key { tls, host: host.into(), port: 443 }
}

fn soon() -> Instant {
    Instant::now() + Duration::from_millis(300)
}

fn until(what: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !what() {
        assert!(Instant::now() < end, "the condition never came true");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// An HTTP/2 connection to a server on plain TCP that sends `first`
/// after its SETTINGS and then runs `rest`.
fn h2_conn(first: Vec<u8>, rest: impl FnOnce(TcpStream) + Send + 'static) -> h2::Conn {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let mut tcp = listener.accept().unwrap().0;
        let mut out = Vec::new();
        frame::encode_frame(TYPE_SETTINGS, 0, 0, &[], &mut out);
        out.extend_from_slice(&first);
        tcp.write_all(&out).unwrap();
        rest(tcp);
    });
    let tcp = TcpStream::connect(addr).unwrap();
    h2::Conn::start(Stream::Plain(Tcp::new(tcp, Bounds::idle(Duration::from_secs(5))))).unwrap()
}

fn read_to_end(mut tcp: TcpStream) {
    while tcp.read(&mut [0u8; 4096]).is_ok_and(|n| n > 0) {}
}

/// Reads the client's frames until a HEADERS.
fn read_until_headers(tcp: &mut TcpStream) {
    let (mut buf, mut at) = (Vec::new(), PREFACE);
    loop {
        while buf.len() >= PREFACE
            && let Ok(Some((f, used))) = frame::try_decode_frame(&buf[at..], 1 << 20)
        {
            at += used;
            if f.ty == TYPE_HEADERS {
                return;
            }
        }
        let mut chunk = [0u8; 4096];
        let n = tcp.read(&mut chunk).unwrap();
        assert!(n > 0, "the client closed");
        buf.extend_from_slice(&chunk[..n]);
    }
}

struct Discard;

impl BodySink for Discard {
    fn head(&mut self, _: &RawHead) -> Result<bool, NetError> {
        Ok(true)
    }

    fn body(&mut self, _: &[u8]) -> Result<(), NetError> {
        Ok(())
    }
}

fn held(pool: &Pool, key: &Key) -> h2::Held {
    match pool.route(key, soon(), None) {
        Ok(Route::H2(c)) => c,
        _ => panic!("the origin has an HTTP/2 connection"),
    }
}

#[test]
fn an_http2_connection_handed_to_a_request_is_not_closed_as_idle() {
    let pool = Pool::new(PoolLimits { max_total: 1, ..PoolLimits::default() });
    let (a, b) = (key(true, "a"), key(false, "b"));
    pool.adopt(&a, h2_conn(Vec::new(), read_to_end));
    let conn = held(&pool, &a);
    assert!(matches!(pool.checkout(&b, soon(), None, false), Err(NetError::Deadline)));
    assert!(conn.usable(), "still a's, for the stream it is about to open");
    drop(conn);
    assert!(matches!(pool.checkout(&b, soon(), None, false), Ok(Checkout::Slot(_, None))));
    assert_eq!(pool.h2_count(), 0, "idle again, it closed for b's");
}

#[test]
fn a_draining_http2_connection_counts_until_it_ends() {
    let pool = Pool::new(PoolLimits { max_total: 1, ..PoolLimits::default() });
    let (a, b) = (key(true, "a"), key(false, "b"));
    let (seen_tx, seen_rx) = channel();
    let (end_tx, end_rx) = channel::<()>();
    pool.adopt(
        &a,
        h2_conn(Vec::new(), move |mut tcp| {
            read_until_headers(&mut tcp);
            seen_tx.send(()).unwrap();
            let _ = end_rx.recv();
        }),
    );
    let conn = held(&pool, &a);
    std::thread::scope(|s| {
        let request = s.spawn(|| {
            let fields = vec![(":method".into(), b"GET".to_vec()), (":path".into(), b"/".to_vec())];
            let deadline = Instant::now() + Duration::from_secs(10);
            let x = h2::Exchange { method: "GET", fields, body: None, io: Duration::from_secs(10), deadline, cancel: None, max_body: 1 << 20 };
            conn.exchange(&x, &mut Discard)
        });
        seen_rx.recv().unwrap();
        conn.close();
        assert!(matches!(pool.route(&b, soon(), None), Ok(Route::H1)));
        assert_eq!((pool.h2_count(), pool.total()), (0, 1), "out of the map, still open");
        assert!(matches!(pool.checkout(&b, soon(), None, false), Err(NetError::Deadline)));
        end_tx.send(()).unwrap();
        assert!(request.join().unwrap().is_err());
    });
    drop(conn);
    until(|| pool.total() == 0);
    assert!(matches!(pool.checkout(&b, soon(), None, false), Ok(Checkout::Slot(_, None))));
}

#[test]
fn a_connection_sent_away_before_adoption_is_not_routed_to() {
    let pool = Pool::new(PoolLimits::default());
    let a = key(true, "a");
    let mut goaway = Vec::new();
    frame::encode_frame(TYPE_GOAWAY, 0, 0, &[0; 8], &mut goaway);
    let conn = h2_conn(goaway, read_to_end);
    until(|| !conn.usable());
    pool.adopt(&a, conn);
    assert_eq!(pool.h2_count(), 0);
    until(|| pool.total() == 0);
}

#[test]
fn requests_waiting_for_room_take_it_in_arrival_order() {
    let pool = Pool::new(PoolLimits { max_total: 1, ..PoolLimits::default() });
    let (x, y, z) = (key(false, "x"), key(false, "y"), key(false, "z"));
    let Ok(Checkout::Slot(held, None)) = pool.checkout(&x, soon(), None, true) else { panic!("x takes the only room") };
    std::thread::scope(|s| {
        // the slot stays taken until the thread is joined
        let first = s.spawn(|| pool.checkout(&y, Instant::now() + Duration::from_secs(10), None, false));
        until(|| pool.waiting() == 1);
        drop(held);
        // arrives while y, woken, has not taken the room yet: behind it
        let later = pool.checkout(&z, soon(), None, false);
        assert!(matches!(later, Err(NetError::Deadline)), "z took the room y waited for");
        assert!(matches!(first.join().unwrap(), Ok(Checkout::Slot(..))));
    });
}
