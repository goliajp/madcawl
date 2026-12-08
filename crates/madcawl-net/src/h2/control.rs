//! The frames that change a connection's or a stream's state without
//! carrying a response: SETTINGS, WINDOW_UPDATE, RST_STREAM, GOAWAY,
//! and DATA's flow control.

use super::core::{Core, Cut, MAX_WINDOW, Stream, SETTINGS_MAX_CONCURRENT_STREAMS, SETTINGS_MAX_FRAME_SIZE, SETTINGS_NO_RFC7540_PRIORITIES, code};
use super::core::MAX_FRAME;
use super::hpack;
use crate::error::NetError;
use crate::http1::MAX_HEAD;
use grpcx_h2::frame::{self, SETTINGS_ENABLE_PUSH, SETTINGS_INITIAL_WINDOW_SIZE, TYPE_SETTINGS};

/// A connection error: the code for the GOAWAY and why.
pub type Fault = (u32, &'static str);

/// Content-length as the server sent it; more than one differing value,
/// or one that is not a number, is malformed.
pub(super) fn content_length(fields: &[(String, Vec<u8>)]) -> Result<Option<u64>, ()> {
    let mut found = None;
    for (_, v) in fields.iter().filter(|(n, _)| n == "content-length") {
        for part in v.split(|&b| b == b',') {
            let n: u64 = std::str::from_utf8(part).map_err(|_| ())?.trim().parse().map_err(|_| ())?;
            if found.is_some_and(|f| f != n) {
                return Err(());
            }
            found = Some(n);
        }
    }
    Ok(found)
}

impl Core {
    pub(super) fn decode_block(&mut self, block: &[u8]) -> Result<hpack::Block, Fault> {
        hpack::decode(block, &mut self.table, MAX_HEAD).map_err(|_| (code::COMPRESSION, "header block does not decode"))
    }

    pub(super) fn settings(&mut self, payload: &[u8]) -> Result<(), Fault> {
        let pairs = frame::parse_settings(payload).map_err(|_| (code::FRAME_SIZE, "SETTINGS of a bad length"))?;
        for (id, value) in pairs {
            match id {
                SETTINGS_ENABLE_PUSH if value != 0 => return Err((code::PROTOCOL, "a server enabled push")),
                SETTINGS_MAX_CONCURRENT_STREAMS => self.peer_streams = value as usize,
                SETTINGS_INITIAL_WINDOW_SIZE => {
                    if i64::from(value) > MAX_WINDOW {
                        return Err((code::FLOW_CONTROL, "initial window over 2^31-1"));
                    }
                    let delta = i64::from(value) - self.peer_window;
                    self.peer_window = i64::from(value);
                    for st in self.streams.values_mut() {
                        st.send_window += delta;
                        if st.send_window > MAX_WINDOW {
                            return Err((code::FLOW_CONTROL, "a stream window over 2^31-1"));
                        }
                    }
                }
                SETTINGS_MAX_FRAME_SIZE => {
                    if !(MAX_FRAME as u32..1 << 24).contains(&value) {
                        return Err((code::PROTOCOL, "max frame size out of range"));
                    }
                    self.peer_frame = value as usize;
                }
                SETTINGS_NO_RFC7540_PRIORITIES if value > 1 => {
                    return Err((code::PROTOCOL, "no-rfc7540-priorities other than 0 or 1"));
                }
                _ => {}
            }
        }
        self.settings_seen = true;
        frame::encode_frame(TYPE_SETTINGS, frame::FLAG_ACK, 0, &[], &mut self.out);
        Ok(())
    }

    pub(super) fn window_update(&mut self, sid: u32, payload: &[u8]) -> Result<(), Fault> {
        let raw: [u8; 4] = payload.try_into().map_err(|_| (code::FRAME_SIZE, "WINDOW_UPDATE of a bad length"))?;
        let inc = i64::from(u32::from_be_bytes(raw) & 0x7fff_ffff);
        if sid == 0 {
            if inc == 0 {
                return Err((code::PROTOCOL, "connection window update of 0"));
            }
            self.conn_send += inc;
            if self.conn_send > MAX_WINDOW {
                return Err((code::FLOW_CONTROL, "connection window over 2^31-1"));
            }
            return Ok(());
        }
        if sid >= self.next_id {
            return Err((code::PROTOCOL, "WINDOW_UPDATE on an idle stream"));
        }
        let Some(st) = self.streams.get_mut(&sid) else { return Ok(()) };
        st.send_window += inc;
        if inc == 0 {
            self.fail_stream(sid, code::PROTOCOL, NetError::Http("http/2: stream window update of 0".into()));
        } else if st.send_window > MAX_WINDOW {
            self.fail_stream(sid, code::FLOW_CONTROL, NetError::Http("http/2: stream window over 2^31-1".into()));
        }
        Ok(())
    }

    pub(super) fn rst_stream(&mut self, sid: u32, payload: &[u8]) -> Result<(), Fault> {
        let raw: [u8; 4] = payload.try_into().map_err(|_| (code::FRAME_SIZE, "RST_STREAM of a bad length"))?;
        if sid == 0 || sid >= self.next_id {
            return Err((code::PROTOCOL, "RST_STREAM on stream 0 or an idle stream"));
        }
        let c = u32::from_be_bytes(raw);
        let Some(st) = self.streams.get_mut(&sid) else { return Ok(()) };
        st.send = Vec::new();
        st.fin = false;
        if !(st.end && c == code::NO_ERROR) && st.cut.is_none() {
            st.cut = Some(if c == code::REFUSED_STREAM { Cut::Unprocessed } else { Cut::Reset(c) });
        }
        self.uncount(sid);
        self.touched.push(sid);
        Ok(())
    }

    pub(super) fn goaway_frame(&mut self, payload: &[u8]) -> Result<(), Fault> {
        if payload.len() < 8 {
            return Err((code::FRAME_SIZE, "GOAWAY of a bad length"));
        }
        let last = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) & 0x7fff_ffff;
        let last = self.goaway.map_or(last, |g| g.min(last));
        self.goaway = Some(last);
        let above: Vec<u32> = self.streams.iter().filter(|(s, st)| **s > last && st.cut.is_none()).map(|(s, _)| *s).collect();
        for sid in above {
            if let Some(st) = self.streams.get_mut(&sid) {
                st.cut = Some(Cut::Unprocessed);
            }
            self.uncount(sid);
            self.touched.push(sid);
        }
        Ok(())
    }

    /// DATA on `sid`, `len` bytes counting padding, `body` without it.
    pub(super) fn data(&mut self, sid: u32, len: usize, body: &[u8], end: bool) -> Result<(), Fault> {
        if sid == 0 {
            return Err((code::PROTOCOL, "DATA on stream 0"));
        }
        self.conn_recv -= len as i64;
        if self.conn_recv < 0 {
            return Err((code::FLOW_CONTROL, "DATA past the connection window"));
        }
        let Some(st) = self.streams.get_mut(&sid) else {
            if sid.is_multiple_of(2) || sid >= self.next_id {
                return Err((code::PROTOCOL, "DATA on a stream never opened"));
            }
            self.credit(len as u32);
            return Ok(());
        };
        let padding = (len - body.len()) as u32;
        st.recv_window -= len as i64;
        if st.cut.is_some() {
            self.credit(len as u32);
            return Ok(());
        }
        let broken = if st.head.is_none() {
            Some((code::PROTOCOL, "DATA before the response head"))
        } else if st.end {
            Some((code::STREAM_CLOSED, "DATA after the end of the stream"))
        } else if st.recv_window < 0 {
            Some((code::FLOW_CONTROL, "DATA past the stream window"))
        } else {
            None
        };
        if let Some((c, why)) = broken {
            self.credit(len as u32);
            self.fail_stream(sid, c, NetError::Http(format!("http/2: {why}")));
            return Ok(());
        }
        st.body.extend_from_slice(body);
        st.received += body.len() as u64;
        st.unacked += padding;
        // nobody takes padding: its share of the stream window goes back
        // here, or a body of padding alone would never give it back
        self.give_back(sid);
        self.credit(padding);
        self.touched.push(sid);
        if end {
            self.end_stream(sid);
        }
        Ok(())
    }

    /// END_STREAM came on `sid`.
    pub(super) fn end_stream(&mut self, sid: u32) {
        let Some(st) = self.streams.get_mut(&sid) else { return };
        st.end = true;
        let status = st.head.as_ref().map_or(0, |h| h.status);
        let short = st.length.is_some_and(|l| l != st.received) && !st.bodyless && !matches!(status, 204 | 304);
        let sending = st.fin;
        self.touched.push(sid);
        if short {
            let err = NetError::Http("http/2: body length differs from content-length".into());
            self.fail_stream(sid, code::PROTOCOL, err);
        } else if !sending {
            self.uncount(sid);
        }
    }

    pub(super) fn stream_mut(&mut self, sid: u32) -> Option<&mut Stream> {
        self.streams.get_mut(&sid)
    }

    pub(super) fn next_id(&self) -> u32 {
        self.next_id
    }

    pub(super) fn pending_block(&mut self) -> &mut Option<(u32, Vec<u8>, bool)> {
        &mut self.pending_block
    }

    pub(super) fn malformed(&mut self, sid: u32, err: NetError) {
        self.fail_stream(sid, code::PROTOCOL, err);
    }

    pub(super) fn set_length(&mut self, sid: u32, length: Option<u64>) {
        if let Some(st) = self.streams.get_mut(&sid) {
            st.length = length;
        }
    }

    pub(super) fn count_interim(&mut self, sid: u32) -> usize {
        self.streams.get_mut(&sid).map_or(0, |st| {
            st.interim += 1;
            st.interim
        })
    }
}
