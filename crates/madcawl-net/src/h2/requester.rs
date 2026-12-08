//! What the requests do to their streams: open one with its headers and
//! body, take the response as it comes, give the windows back, and close
//! it.

use super::core::{CONN_WINDOW, Core, STREAM_WINDOW, Stream, code, update};
use crate::http1::RawHead;
use grpcx_h2::frame::{self, FLAG_END_HEADERS, FLAG_END_STREAM, TYPE_CONTINUATION, TYPE_DATA, TYPE_HEADERS};
use grpcx_h2::frame::TYPE_RST_STREAM;
use grpcx_h2::hpack::encode_header_block;

impl Core {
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
        self.give_back(sid);
        self.credit(n);
    }

    /// Gives `sid`'s window back once half of it is used up by bytes the
    /// requester took or by padding, which nobody takes.
    pub(super) fn give_back(&mut self, sid: u32) {
        let Some(st) = self.streams.get_mut(&sid) else { return };
        if !st.end && st.cut.is_none() && st.unacked >= STREAM_WINDOW / 2 {
            update(sid, st.unacked, &mut self.out);
            st.recv_window += i64::from(st.unacked);
            st.unacked = 0;
        }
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
}
