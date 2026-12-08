//! A local HTTP/2 server over TLS (ALPN `h2`) with `grpcx-h2`'s frames
//! and HPACK. Each connection runs on its own thread, which reads with a
//! short timeout so it can also send what the handlers decided; each
//! request's handler runs on a thread of its own, so a handler may wait
//! (for other requests, for the test) without stopping the connection.
//! It keeps to the client's flow control windows and records what the
//! tests look at.

mod conn;

use super::tls_session;
use conn::Conn;
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Req {
    pub conn: usize,
    pub stream: u32,
    pub method: String,
    pub path: String,
    pub authority: String,
    pub headers: Vec<(String, Vec<u8>)>,
    pub body: Vec<u8>,
}

impl Req {
    pub fn header(&self, name: &str) -> Option<String> {
        self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| String::from_utf8_lossy(v).into_owned())
    }
}

pub enum Act {
    Respond { status: u16, headers: Vec<(String, String)>, body: Vec<u8> },
    /// RST_STREAM with this code
    Reset(u32),
    /// GOAWAY with this last stream id, then the connection closes
    Goaway(u32),
}

pub fn ok(body: &[u8]) -> Act {
    Act::Respond { status: 200, headers: Vec::new(), body: body.to_vec() }
}

pub type Handler = Arc<dyn Fn(&Req) -> Act + Send + Sync>;

#[derive(Default)]
pub struct Stats {
    pub accepted: AtomicUsize,
    /// the most streams open at once on one connection
    pub max_open: AtomicUsize,
    /// response bytes sent on a stream when its window ran out, first time
    pub stalled_at: Mutex<Option<usize>>,
    pub requests: Mutex<Vec<Req>>,
}

pub struct Server {
    pub addr: SocketAddr,
    pub stats: Arc<Stats>,
}

impl Server {
    pub fn url(&self, path: &str) -> String {
        format!("https://localhost:{}{path}", self.addr.port())
    }

    pub fn connections(&self) -> usize {
        self.stats.accepted.load(Ordering::SeqCst)
    }

    pub fn max_open(&self) -> usize {
        self.stats.max_open.load(Ordering::SeqCst)
    }
}

/// Serves HTTP/2; `max_streams` goes out as SETTINGS_MAX_CONCURRENT_STREAMS.
pub fn serve_h2(handler: Handler, max_streams: Option<u32>) -> Server {
    serve_h2_with(handler, max_streams, false)
}

/// `serve_h2`; with `goaway_first` each connection gets a GOAWAY of last
/// stream 0 right after the server's SETTINGS, and closes.
pub fn serve_h2_with(handler: Handler, max_streams: Option<u32>, goaway_first: bool) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let stats = Arc::new(Stats::default());
    let st = stats.clone();
    std::thread::spawn(move || {
        for tcp in listener.incoming() {
            let Ok(tcp) = tcp else { continue };
            let n = st.accepted.fetch_add(1, Ordering::SeqCst) + 1;
            let (h, st) = (handler.clone(), st.clone());
            std::thread::spawn(move || {
                tcp.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
                let _ = tls_session(tcp, &[b"h2"], None, |t| Conn::new(n, h, st, max_streams).run(t, goaway_first));
            });
        }
    });
    Server { addr, stats }
}
