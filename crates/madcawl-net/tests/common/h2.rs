//! A local HTTP/2 server over TLS (ALPN `h2`) with `grpcx-h2`'s frames
//! and HPACK. Each connection runs on its own thread, which reads with a
//! short timeout so it can also send what the handlers decided; each
//! request's handler runs on a thread of its own, so a handler may wait
//! (for other requests, for the test) without stopping the connection.
//! It keeps to the client's flow control windows and records what the
//! tests look at.

use super::{ServerTls, tls_session};
use grpcx_h2::frame::{self, FLAG_ACK, FLAG_END_HEADERS, FLAG_END_STREAM, RawFrame};
use grpcx_h2::frame::{TYPE_CONTINUATION, TYPE_DATA, TYPE_GOAWAY, TYPE_HEADERS, TYPE_PING, TYPE_RST_STREAM};
use grpcx_h2::frame::{TYPE_SETTINGS, TYPE_WINDOW_UPDATE};
use grpcx_h2::hpack::{DynamicTable, decode_header_block, encode_header_block};
use std::collections::HashMap;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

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
                let _ = tls_session(tcp, &[b"h2"], None, |t| Conn::new(n, h, st, max_streams).run(t));
            });
        }
    });
    Server { addr, stats }
}

#[derive(Default)]
struct Stream {
    block: Vec<u8>,
    req: Option<Req>,
    window: i64,
    /// response body still to send, and whether its end goes with it
    out: Vec<u8>,
    sent: usize,
    responding: bool,
}

struct Conn {
    n: usize,
    handler: Handler,
    stats: Arc<Stats>,
    max_streams: Option<u32>,
    table: DynamicTable,
    streams: HashMap<u32, Stream>,
    initial: i64,
    conn_window: i64,
    tx: Sender<(u32, Act)>,
    rx: Receiver<(u32, Act)>,
    open: usize,
}

impl Conn {
    fn new(n: usize, handler: Handler, stats: Arc<Stats>, max_streams: Option<u32>) -> Self {
        let (tx, rx) = channel();
        Conn { n, handler, stats, max_streams, table: DynamicTable::new(4096), streams: HashMap::new(), initial: 65_535, conn_window: 65_535, tx, rx, open: 0 }
    }

    fn run(mut self, t: &mut ServerTls) -> io::Result<()> {
        let mut out = Vec::new();
        let mut settings = Vec::new();
        if let Some(m) = self.max_streams {
            frame::encode_settings(&[(0x3, m)], &mut settings);
        }
        frame::encode_frame(TYPE_SETTINGS, 0, 0, &settings, &mut out);
        t.write_all(&out)?;
        t.tcp.set_read_timeout(Some(Duration::from_millis(5)))?;
        let mut buf = Vec::new();
        let mut chunk = [0u8; 16384];
        let mut preface = false;
        loop {
            match t.read(&mut chunk) {
                Ok(0) => return Ok(()),
                Ok(k) => buf.extend_from_slice(&chunk[..k]),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(e) => return Err(e),
            }
            if !preface {
                if buf.len() < PREFACE.len() {
                    continue;
                }
                assert_eq!(&buf[..PREFACE.len()], PREFACE, "client preface");
                buf.drain(..PREFACE.len());
                preface = true;
            }
            let mut out = Vec::new();
            while let Some((f, used)) = frame::try_decode_frame(&buf, 1 << 20).map_err(|e| io::Error::other(format!("{e:?}")))? {
                buf.drain(..used);
                self.frame(f, &mut out);
            }
            while let Ok((sid, act)) = self.rx.try_recv() {
                if !self.act(sid, act, &mut out) {
                    t.write_all(&out)?;
                    return Ok(());
                }
            }
            self.send_data(&mut out);
            if !out.is_empty() {
                t.write_all(&out)?;
            }
        }
    }

    fn frame(&mut self, f: RawFrame, out: &mut Vec<u8>) {
        match f.ty {
            TYPE_SETTINGS if f.flags & FLAG_ACK == 0 => {
                for (id, v) in frame::parse_settings(&f.payload).unwrap() {
                    if id == 0x4 {
                        let delta = i64::from(v) - self.initial;
                        self.initial = i64::from(v);
                        self.streams.values_mut().for_each(|s| s.window += delta);
                    }
                }
                frame::encode_frame(TYPE_SETTINGS, FLAG_ACK, 0, &[], out);
            }
            TYPE_PING if f.flags & FLAG_ACK == 0 => frame::encode_frame(TYPE_PING, FLAG_ACK, 0, &f.payload, out),
            TYPE_WINDOW_UPDATE => {
                let inc = i64::from(u32::from_be_bytes(f.payload[..4].try_into().unwrap()) & 0x7fff_ffff);
                match f.stream_id {
                    0 => self.conn_window += inc,
                    sid => {
                        if let Some(s) = self.streams.get_mut(&sid) {
                            s.window += inc;
                        }
                    }
                }
            }
            TYPE_RST_STREAM => {
                if self.streams.remove(&f.stream_id).is_some() {
                    self.open -= 1;
                }
            }
            TYPE_HEADERS | TYPE_CONTINUATION => {
                let initial = self.initial;
                let s = self.streams.entry(f.stream_id).or_insert_with(|| Stream { window: initial, ..Stream::default() });
                if f.ty == TYPE_HEADERS {
                    s.block.extend_from_slice(frame::payload_body(TYPE_HEADERS, f.flags, &f.payload).unwrap());
                    self.open += 1;
                    self.stats.max_open.fetch_max(self.open, Ordering::SeqCst);
                } else {
                    s.block.extend_from_slice(&f.payload);
                }
                if f.flags & FLAG_END_HEADERS != 0 {
                    let fields = decode_header_block(&std::mem::take(&mut s.block), &mut self.table).unwrap();
                    let get = |n: &str| fields.iter().find(|(k, _)| k == n).map(|(_, v)| String::from_utf8_lossy(v).into_owned()).unwrap_or_default();
                    s.req = Some(Req {
                        conn: self.n,
                        stream: f.stream_id,
                        method: get(":method"),
                        path: get(":path"),
                        authority: get(":authority"),
                        headers: fields.iter().filter(|(n, _)| !n.starts_with(':')).cloned().collect(),
                        body: Vec::new(),
                    });
                }
                if f.flags & FLAG_END_STREAM != 0 {
                    self.dispatch(f.stream_id);
                }
            }
            TYPE_DATA => {
                let body = frame::payload_body(TYPE_DATA, f.flags, &f.payload).unwrap().to_vec();
                if !f.payload.is_empty() {
                    let inc = (f.payload.len() as u32).to_be_bytes();
                    frame::encode_frame(TYPE_WINDOW_UPDATE, 0, 0, &inc, out);
                    frame::encode_frame(TYPE_WINDOW_UPDATE, 0, f.stream_id, &inc, out);
                }
                if let Some(r) = self.streams.get_mut(&f.stream_id).and_then(|s| s.req.as_mut()) {
                    r.body.extend_from_slice(&body);
                }
                if f.flags & FLAG_END_STREAM != 0 {
                    self.dispatch(f.stream_id);
                }
            }
            _ => {}
        }
    }

    /// The whole request is in: its handler runs on a thread of its own.
    fn dispatch(&mut self, sid: u32) {
        let Some(req) = self.streams.get(&sid).and_then(|s| s.req.clone()) else { return };
        self.stats.requests.lock().unwrap().push(req.clone());
        let (h, tx) = (self.handler.clone(), self.tx.clone());
        std::thread::spawn(move || {
            let _ = tx.send((sid, h(&req)));
        });
    }

    /// False once the connection is to close.
    fn act(&mut self, sid: u32, act: Act, out: &mut Vec<u8>) -> bool {
        match act {
            Act::Respond { status, headers, body } => {
                let mut fields = vec![(":status".to_string(), status.to_string().into_bytes())];
                fields.extend(headers.into_iter().map(|(n, v)| (n, v.into_bytes())));
                let mut block = Vec::new();
                encode_header_block(&fields, &mut block);
                let flags = FLAG_END_HEADERS | if body.is_empty() { FLAG_END_STREAM } else { 0 };
                frame::encode_frame(TYPE_HEADERS, flags, sid, &block, out);
                match self.streams.get_mut(&sid) {
                    Some(s) if !body.is_empty() => {
                        s.out = body;
                        s.responding = true;
                    }
                    Some(_) => {
                        self.streams.remove(&sid);
                        self.open -= 1;
                    }
                    None => {}
                }
                true
            }
            Act::Reset(code) => {
                frame::encode_frame(TYPE_RST_STREAM, 0, sid, &code.to_be_bytes(), out);
                if self.streams.remove(&sid).is_some() {
                    self.open -= 1;
                }
                true
            }
            Act::Goaway(last) => {
                let mut p = last.to_be_bytes().to_vec();
                p.extend_from_slice(&0u32.to_be_bytes());
                frame::encode_frame(TYPE_GOAWAY, 0, 0, &p, out);
                false
            }
        }
    }

    /// Response bodies within both windows.
    fn send_data(&mut self, out: &mut Vec<u8>) {
        let mut done = Vec::new();
        for (&sid, s) in self.streams.iter_mut().filter(|(_, s)| s.responding) {
            loop {
                let rest = s.out.len() - s.sent;
                let n = (rest as i64).min(s.window).min(self.conn_window).min(16384);
                if n <= 0 {
                    let mut stalled = self.stats.stalled_at.lock().unwrap();
                    if stalled.is_none() && s.window <= 0 {
                        *stalled = Some(s.sent);
                    }
                    break;
                }
                let n = n as usize;
                let end = n == rest;
                frame::encode_frame(TYPE_DATA, if end { FLAG_END_STREAM } else { 0 }, sid, &s.out[s.sent..s.sent + n], out);
                s.sent += n;
                s.window -= n as i64;
                self.conn_window -= n as i64;
                if end {
                    done.push(sid);
                    break;
                }
            }
        }
        for sid in done {
            self.streams.remove(&sid);
            self.open -= 1;
        }
    }
}
