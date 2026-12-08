use super::{Checkout, Key, Pool, PoolLimits, Route};
use crate::error::NetError;
use crate::h2;
use crate::sock::{Bounds, Tcp};
use crate::stream::Stream;
use grpcx_h2::frame::{self, TYPE_SETTINGS};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

fn key(tls: bool, host: &str) -> Key {
    Key { tls, host: host.into(), port: 443 }
}

fn soon() -> Instant {
    Instant::now() + Duration::from_millis(300)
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
