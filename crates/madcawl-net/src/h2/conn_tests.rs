use super::core::{PREFACE, code};
use super::io::{READ_BUDGET, Read as Burst, read_some};
use super::{Conn, Exchange, idempotent};
use crate::error::NetError;
use crate::http1::{BodySink, RawHead};
use crate::sock::{Bounds, Tcp};
use crate::stream::Stream;
use grpcx_h2::frame::{self, FLAG_END_HEADERS, TYPE_HEADERS, TYPE_PING, TYPE_RST_STREAM, TYPE_SETTINGS};
use grpcx_h2::hpack::encode_header_block;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

#[test]
fn only_idempotent_methods_go_again_after_a_loss() {
    assert!(idempotent("GET") && idempotent("PUT") && !idempotent("POST") && !idempotent("PATCH"));
}

/// A connection to a server on plain TCP that runs `script` on its end.
fn connect(script: impl FnOnce(TcpStream) + Send + 'static) -> Conn {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || script(listener.accept().unwrap().0));
    let tcp = TcpStream::connect(addr).unwrap();
    Conn::start(Stream::Plain(Tcp::new(tcp, Bounds::idle(Duration::from_secs(5))))).unwrap()
}

fn settings(pairs: &[(u16, u32)]) -> Vec<u8> {
    let mut p = Vec::new();
    frame::encode_settings(pairs, &mut p);
    let mut f = Vec::new();
    frame::encode_frame(TYPE_SETTINGS, 0, 0, &p, &mut f);
    f
}

/// Reads the client's frames until one of type `ty`; its stream id.
fn read_until(tcp: &mut TcpStream, ty: u8) -> u32 {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut at = 0;
    loop {
        if at == 0 && buf.len() >= PREFACE.len() {
            at = PREFACE.len();
        }
        while at > 0
            && let Ok(Some((f, used))) = frame::try_decode_frame(&buf[at..], 1 << 20)
        {
            at += used;
            if f.ty == ty {
                return f.stream_id;
            }
        }
        let n = tcp.read(&mut chunk).unwrap();
        assert!(n > 0, "the client closed");
        buf.extend_from_slice(&chunk[..n]);
    }
}

fn get(deadline: Instant) -> Exchange<'static> {
    let fields = vec![(":method".into(), b"GET".to_vec()), (":path".into(), b"/".to_vec())];
    Exchange { method: "GET", fields, body: None, io: Duration::from_secs(10), deadline, cancel: None, max_body: 1 << 20 }
}

/// Tells when the head came; takes the body.
struct Heads(Sender<()>, usize);

impl BodySink for Heads {
    fn head(&mut self, _: &RawHead) -> Result<bool, NetError> {
        self.1 += 1;
        let _ = self.0.send(());
        Ok(true)
    }

    fn body(&mut self, _: &[u8]) -> Result<(), NetError> {
        Ok(())
    }
}

fn until(what: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !what() {
        assert!(Instant::now() < end, "the condition never came true");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_refused_stream_after_its_head_does_not_go_again() {
    let (go_tx, go_rx) = channel::<()>();
    let conn = connect(move |mut tcp| {
        tcp.write_all(&settings(&[])).unwrap();
        let sid = read_until(&mut tcp, TYPE_HEADERS);
        let mut block = Vec::new();
        encode_header_block(&[(":status".into(), b"200".to_vec())], &mut block);
        let mut out = Vec::new();
        frame::encode_frame(TYPE_HEADERS, FLAG_END_HEADERS, sid, &block, &mut out);
        tcp.write_all(&out).unwrap();
        go_rx.recv().unwrap();
        out.clear();
        frame::encode_frame(TYPE_RST_STREAM, 0, sid, &code::REFUSED_STREAM.to_be_bytes(), &mut out);
        tcp.write_all(&out).unwrap();
        let _ = tcp.read(&mut [0u8; 64]);
    });
    let mut sink = Heads(go_tx, 0);
    let f = conn.exchange(&get(Instant::now() + Duration::from_secs(10)), &mut sink).unwrap_err();
    assert_eq!(sink.1, 1);
    assert!(!f.retry, "the head already went to the sink: {f:?}");
}

#[test]
fn closing_a_connection_sends_its_waiting_requests_elsewhere() {
    // one stream at a time, and the server never answers the first
    let conn = connect(|mut tcp| {
        tcp.write_all(&settings(&[(0x3, 1)])).unwrap();
        while tcp.read(&mut [0u8; 4096]).is_ok_and(|n| n > 0) {}
    });
    until(|| conn.shared.lock().core.peer_streams == 1);
    std::thread::scope(|s| {
        let first = s.spawn(|| {
            let (tx, _rx) = channel();
            conn.exchange(&get(Instant::now() + Duration::from_secs(4)), &mut Heads(tx, 0))
        });
        until(|| conn.shared.lock().core.stream(1).is_some());
        let waiting = s.spawn(|| {
            let started = Instant::now();
            let (tx, _rx) = channel();
            let r = conn.exchange(&get(started + Duration::from_secs(20)), &mut Heads(tx, 0));
            (r, started.elapsed())
        });
        until(|| conn.shared.lock().queue.len() == 1);
        conn.close();
        let (r, took) = waiting.join().unwrap();
        let f = r.unwrap_err();
        assert!(f.retry, "{f:?}");
        assert!(took < Duration::from_secs(2), "woken by the close, not by the open stream's end: {took:?}");
        assert!(first.join().unwrap().is_err());
    });
}

#[test]
fn reading_stops_at_the_budget_when_the_socket_never_runs_dry() {
    let mut rbuf = vec![0u8; 32 << 10];
    let mut fed = 0;
    let r = read_some(|b| Ok(b.len()), &mut rbuf, |bytes| {
        fed += bytes.len();
        true
    });
    assert_eq!(r.unwrap(), Burst::More);
    assert!((READ_BUDGET..READ_BUDGET + rbuf.len()).contains(&fed), "{fed}");
    let mut left = 3;
    let r = read_some(
        |b| {
            left -= 1;
            if left == 0 {
                return Err(std::io::ErrorKind::WouldBlock.into());
            }
            Ok(b.len())
        },
        &mut rbuf,
        |_| true,
    );
    assert_eq!(r.unwrap(), Burst::Drained);
}

#[test]
fn a_server_that_sends_without_pause_still_gets_its_answers() {
    let (acked_tx, acked_rx) = channel();
    let stop = Arc::new(AtomicBool::new(false));
    let flooding = stop.clone();
    let conn = connect(move |mut tcp| {
        let mut first = settings(&[]);
        frame::encode_frame(TYPE_PING, 0, 0, &[7; 8], &mut first);
        tcp.write_all(&first).unwrap();
        // frames of an unknown type, which the client reads and ignores
        let mut junk = Vec::new();
        for _ in 0..64 {
            frame::encode_frame(0xfa, 0, 0, &[0; 16_000], &mut junk);
        }
        let mut w = tcp.try_clone().unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        std::thread::spawn(move || {
            while !flooding.load(Ordering::SeqCst) && Instant::now() < end && w.write_all(&junk).is_ok() {}
        });
        read_until(&mut tcp, TYPE_PING);
        let _ = acked_tx.send(());
        while tcp.read(&mut [0u8; 4096]).is_ok_and(|n| n > 0) {}
    });
    let acked = acked_rx.recv_timeout(Duration::from_secs(5));
    stop.store(true, Ordering::SeqCst);
    conn.close();
    acked.expect("the PING was answered while the server kept sending");
}
