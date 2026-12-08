//! The client side of one HTTP/2 connection with no I/O: bytes from the
//! server go in through `feed`, frames for the server collect in `out`,
//! and requests open, read and close their streams through it. Frames
//! and HPACK are `grpcx-h2`'s; streams, flow control and the limits are
//! here.
//!
//! Every buffer has a bound. A stream holds at most `STREAM_WINDOW`
//! bytes the requester has not taken, since its window is given back
//! only as the requester takes them, and all streams together at most
//! `CONN_WINDOW`, the connection's window being given back the same way;
//! a header block may grow to `MAX_BLOCK` and decode to `MAX_HEAD`.

use crate::error::NetError;
use crate::http1::{MAX_HEAD, RawHead};
use grpcx_h2::frame::{self, FLAG_END_HEADERS, FLAG_END_STREAM, TYPE_CONTINUATION, TYPE_DATA, TYPE_HEADERS};
use grpcx_h2::frame::{SETTINGS_ENABLE_PUSH, SETTINGS_INITIAL_WINDOW_SIZE, TYPE_GOAWAY, TYPE_RST_STREAM};
use grpcx_h2::frame::{TYPE_SETTINGS, TYPE_WINDOW_UPDATE};
use grpcx_h2::hpack::{DynamicTable, encode_header_block};
use std::collections::HashMap;

pub const PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";
/// what each stream may have in flight towards us
pub const STREAM_WINDOW: u32 = 256 << 10;
/// what all streams together may have in flight towards us
pub const CONN_WINDOW: u32 = 4 << 20;
/// the frame size we accept, the protocol's default
pub const MAX_FRAME: usize = 16_384;
/// a header block with its continuations, before decoding
pub const MAX_BLOCK: usize = MAX_HEAD;
/// streams open at once, whatever the server allows
pub const MAX_STREAMS: usize = 256;
/// the streams a server may take before its SETTINGS say how many
pub const ASSUMED_STREAMS: usize = 100;
pub(super) const DEFAULT_WINDOW: i64 = 65_535;
pub(super) const MAX_WINDOW: i64 = (1 << 31) - 1;
pub(super) const SETTINGS_MAX_CONCURRENT_STREAMS: u16 = 0x3;
pub(super) const SETTINGS_MAX_FRAME_SIZE: u16 = 0x5;
const SETTINGS_MAX_HEADER_LIST_SIZE: u16 = 0x6;

pub mod code {
    pub const NO_ERROR: u32 = 0x0;
    pub const PROTOCOL: u32 = 0x1;
    pub const FLOW_CONTROL: u32 = 0x3;
    pub const STREAM_CLOSED: u32 = 0x5;
    pub const FRAME_SIZE: u32 = 0x6;
    pub const REFUSED_STREAM: u32 = 0x7;
    pub const CANCEL: u32 = 0x8;
    pub const COMPRESSION: u32 = 0x9;
    pub const ENHANCE_YOUR_CALM: u32 = 0xb;
}

/// Why a stream ended before its response did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cut {
    /// the server never processed the request: a GOAWAY that stops
    /// below it, or REFUSED_STREAM; it may go again elsewhere
    Unprocessed,
    /// RST_STREAM from the server
    Reset(u32),
    /// what the server sent broke the stream; it was reset
    Failed(NetError),
}

#[derive(Default)]
pub struct Stream {
    pub head: Option<RawHead>,
    pub(super) head_taken: bool,
    pub(super) interim: usize,
    /// body bytes the requester has not taken yet
    pub body: Vec<u8>,
    /// END_STREAM came
    pub end: bool,
    pub cut: Option<Cut>,
    /// what the server may still send on it
    pub(super) recv_window: i64,
    /// taken but not yet given back to the server
    pub(super) unacked: u32,
    pub(super) send: Vec<u8>,
    pub(super) sent: usize,
    /// END_STREAM still to go out after `send`
    pub(super) fin: bool,
    pub(super) send_window: i64,
    /// counts towards the concurrent streams
    pub(super) counted: bool,
    pub(super) received: u64,
    pub(super) length: Option<u64>,
    pub(super) bodyless: bool,
}

impl Stream {
    /// Whether the requester has seen everything it will get.
    pub fn finished(&self) -> bool {
        (self.end && self.body.is_empty()) || self.cut.is_some()
    }
}

pub struct Core {
    pub(super) inbuf: Vec<u8>,
    /// frames for the server, in order
    pub out: Vec<u8>,
    pub(super) table: DynamicTable,
    pub(super) streams: HashMap<u32, Stream>,
    pub(super) next_id: u32,
    pub(super) open: usize,
    pub(super) peer_streams: usize,
    pub(super) peer_window: i64,
    pub(super) peer_frame: usize,
    pub(super) conn_send: i64,
    pub(super) conn_recv: i64,
    pub(super) conn_unacked: u32,
    /// a header block waiting for its CONTINUATION frames: stream, bytes,
    /// END_STREAM
    pub(super) pending_block: Option<(u32, Vec<u8>, bool)>,
    pub(super) settings_seen: bool,
    /// the last stream id of the server's GOAWAY
    pub goaway: Option<u32>,
    /// the connection failed; nothing more goes in or out
    pub error: Option<NetError>,
    /// streams with news for their requester since this was last emptied
    pub touched: Vec<u32>,
}

pub(super) fn update(sid: u32, inc: u32, out: &mut Vec<u8>) {
    frame::encode_frame(TYPE_WINDOW_UPDATE, 0, sid, &inc.to_be_bytes(), out);
}

impl Default for Core {
    fn default() -> Self {
        Self::new()
    }
}

impl Core {
    /// A connection whose preface, SETTINGS and connection window are
    /// already in `out`.
    pub fn new() -> Self {
        let mut out = PREFACE.to_vec();
        let mut settings = Vec::new();
        frame::encode_settings(
            &[
                (SETTINGS_ENABLE_PUSH, 0),
                (SETTINGS_INITIAL_WINDOW_SIZE, STREAM_WINDOW),
                (SETTINGS_MAX_HEADER_LIST_SIZE, MAX_HEAD as u32),
            ],
            &mut settings,
        );
        frame::encode_frame(TYPE_SETTINGS, 0, 0, &settings, &mut out);
        update(0, CONN_WINDOW - DEFAULT_WINDOW as u32, &mut out);
        Core {
            inbuf: Vec::new(),
            out,
            table: DynamicTable::new(4096),
            streams: HashMap::new(),
            next_id: 1,
            open: 0,
            peer_streams: ASSUMED_STREAMS,
            peer_window: DEFAULT_WINDOW,
            peer_frame: MAX_FRAME,
            conn_send: DEFAULT_WINDOW,
            conn_recv: i64::from(CONN_WINDOW),
            conn_unacked: 0,
            pending_block: None,
            settings_seen: false,
            goaway: None,
            error: None,
            touched: Vec::new(),
        }
    }

    /// Whether a new stream may open now; false for good once the
    /// connection failed, got a GOAWAY or ran out of stream ids.
    pub fn can_open(&self) -> bool {
        self.accepts() && self.open < self.peer_streams.min(MAX_STREAMS)
    }

    /// Whether streams will ever open here again.
    pub fn accepts(&self) -> bool {
        self.error.is_none() && self.goaway.is_none() && self.next_id < (1 << 31) - 2
    }

    pub fn stream(&self, sid: u32) -> Option<&Stream> {
        self.streams.get(&sid)
    }

    pub fn is_idle(&self) -> bool {
        self.streams.is_empty()
    }

    /// Opens a stream with `fields` (pseudo-headers first, names in lower
    /// case) and `body`; check `can_open` first.
    pub fn open(&mut self, fields: &[(String, Vec<u8>)], body: Option<&[u8]>, bodyless: bool) -> u32 {
        let sid = self.next_id;
        self.next_id += 2;
        let mut block = Vec::new();
        encode_header_block(fields, &mut block);
        let body = body.filter(|b| !b.is_empty());
        let mut first = true;
        let mut chunks = block.chunks(self.peer_frame).peekable();
        if block.is_empty() {
            let flags = FLAG_END_HEADERS | if body.is_none() { FLAG_END_STREAM } else { 0 };
            frame::encode_frame(TYPE_HEADERS, flags, sid, &[], &mut self.out);
        }
        while let Some(chunk) = chunks.next() {
            let mut flags = if chunks.peek().is_none() { FLAG_END_HEADERS } else { 0 };
            let ty = if first { TYPE_HEADERS } else { TYPE_CONTINUATION };
            if first && body.is_none() {
                flags |= FLAG_END_STREAM;
            }
            frame::encode_frame(ty, flags, sid, chunk, &mut self.out);
            first = false;
        }
        let st = Stream {
            recv_window: i64::from(STREAM_WINDOW),
            send: body.map(<[u8]>::to_vec).unwrap_or_default(),
            fin: body.is_some(),
            send_window: self.peer_window,
            counted: true,
            bodyless,
            ..Stream::default()
        };
        self.streams.insert(sid, st);
        self.open += 1;
        sid
    }

    /// The final response head, once.
    pub fn take_head(&mut self, sid: u32) -> Option<RawHead> {
        let st = self.streams.get_mut(&sid)?;
        if st.head_taken || st.cut.is_some() {
            return None;
        }
        let head = st.head.clone()?;
        st.head_taken = true;
        Some(head)
    }

    /// Moves the body bytes in hand to `out` and gives the windows back
    /// as they reach half their size.
    pub fn take_body(&mut self, sid: u32, out: &mut Vec<u8>) {
        let Some(st) = self.streams.get_mut(&sid) else { return };
        let n = st.body.len() as u32;
        out.append(&mut st.body);
        st.unacked += n;
        if !st.end && st.cut.is_none() && st.unacked >= STREAM_WINDOW / 2 {
            update(sid, st.unacked, &mut self.out);
            st.recv_window += i64::from(st.unacked);
            st.unacked = 0;
        }
        self.credit(n);
    }

    /// Gives `n` bytes of the connection's window back, in batches.
    pub(super) fn credit(&mut self, n: u32) {
        self.conn_unacked += n;
        if self.conn_unacked >= CONN_WINDOW / 4 && self.error.is_none() {
            update(0, self.conn_unacked, &mut self.out);
            self.conn_recv += i64::from(self.conn_unacked);
            self.conn_unacked = 0;
        }
    }

    pub(super) fn uncount(&mut self, sid: u32) {
        if let Some(st) = self.streams.get_mut(&sid)
            && st.counted
        {
            st.counted = false;
            self.open -= 1;
        }
    }

    /// The requester is done with `sid`: a stream still open is reset,
    /// and what it held goes back to the connection's window.
    pub fn close(&mut self, sid: u32) {
        let Some(st) = self.streams.get(&sid) else { return };
        let open = st.cut.is_none() && (!st.end || st.fin || st.sent < st.send.len());
        let held = st.body.len() as u32;
        if open && self.error.is_none() {
            frame::encode_frame(TYPE_RST_STREAM, 0, sid, &code::CANCEL.to_be_bytes(), &mut self.out);
        }
        self.uncount(sid);
        self.streams.remove(&sid);
        self.credit(held);
    }

    /// Request body bytes into `out` within both windows and the server's
    /// frame size, up to about `budget` bytes in all.
    pub fn fill(&mut self, budget: usize) {
        let mut left = budget;
        let mut done = Vec::new();
        for (&sid, st) in self.streams.iter_mut().filter(|(_, s)| s.fin && s.cut.is_none()) {
            while left > 0 {
                let rest = st.send.len() - st.sent;
                let n = (rest as i64).min(st.send_window).min(self.conn_send).min(self.peer_frame as i64).min(left as i64);
                if n <= 0 && rest > 0 {
                    break;
                }
                let n = n.max(0) as usize;
                let last = n == rest;
                let flags = if last { FLAG_END_STREAM } else { 0 };
                frame::encode_frame(TYPE_DATA, flags, sid, &st.send[st.sent..st.sent + n], &mut self.out);
                st.sent += n;
                st.send_window -= n as i64;
                self.conn_send -= n as i64;
                left = left.saturating_sub(n.max(1));
                if last {
                    st.fin = false;
                    st.send = Vec::new();
                    st.sent = 0;
                    if st.end {
                        done.push(sid);
                    }
                    break;
                }
            }
        }
        for sid in done {
            self.uncount(sid);
        }
    }

    /// Whether request body bytes wait for window or room.
    pub fn has_body_to_send(&self) -> bool {
        self.streams.values().any(|s| s.fin && s.cut.is_none())
    }

    /// The connection failed: `err` for every stream, and a GOAWAY with
    /// `code` for the server.
    pub fn fail(&mut self, code: u32, err: NetError) {
        if self.error.is_some() {
            return;
        }
        let mut payload = [0u8; 8];
        payload[4..].copy_from_slice(&code.to_be_bytes());
        frame::encode_frame(TYPE_GOAWAY, 0, 0, &payload, &mut self.out);
        self.error = Some(err);
        self.touched.extend(self.streams.keys());
    }

    /// A stream error: the stream is reset with `code` and its requester
    /// gets `err`.
    pub(super) fn fail_stream(&mut self, sid: u32, code: u32, err: NetError) {
        let Some(st) = self.streams.get_mut(&sid) else { return };
        if st.cut.is_none() {
            st.cut = Some(Cut::Failed(err));
            st.send = Vec::new();
            st.fin = false;
            frame::encode_frame(TYPE_RST_STREAM, 0, sid, &code.to_be_bytes(), &mut self.out);
        }
        self.uncount(sid);
        self.touched.push(sid);
    }

    /// The server's bytes; on a connection error `error` is set and a
    /// GOAWAY is queued.
    pub fn feed(&mut self, bytes: &[u8]) {
        if self.error.is_some() {
            return;
        }
        self.inbuf.extend_from_slice(bytes);
        let mut at = 0;
        while self.error.is_none() {
            match frame::try_decode_frame(&self.inbuf[at..], MAX_FRAME) {
                Ok(Some((f, used))) => {
                    at += used;
                    if let Err((c, why)) = self.handle(f) {
                        self.fail(c, NetError::Http(format!("http/2: {why}")));
                    }
                }
                Ok(None) => break,
                Err(_) => self.fail(code::FRAME_SIZE, NetError::Http("http/2: frame over the size limit".into())),
            }
        }
        self.inbuf.drain(..at);
    }
}
