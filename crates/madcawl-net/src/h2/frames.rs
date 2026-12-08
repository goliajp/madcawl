//! What each frame from the server does to the connection's streams.

use super::control::{Fault, content_length};
use super::core::{Core, MAX_BLOCK, code};
use super::hpack::Block;
use crate::error::NetError;
use crate::http1::{MAX_INTERIM, RawHead};
use grpcx_h2::frame::{self, FLAG_ACK, FLAG_END_HEADERS, FLAG_END_STREAM, RawFrame};
use grpcx_h2::frame::{TYPE_CONTINUATION, TYPE_DATA, TYPE_GOAWAY, TYPE_HEADERS, TYPE_PING, TYPE_PRIORITY};
use grpcx_h2::frame::{TYPE_PUSH_PROMISE, TYPE_RST_STREAM, TYPE_SETTINGS, TYPE_WINDOW_UPDATE};

/// Headers HTTP/2 does without (RFC 9113 §8.2.2); a response carrying
/// them is malformed.
const CONNECTION_SPECIFIC: &[&str] = &["connection", "keep-alive", "proxy-connection", "transfer-encoding", "upgrade"];

/// RFC 9218 §7.1; only a client may send it.
const TYPE_PRIORITY_UPDATE: u8 = 0x10;

fn bad(why: &str) -> NetError {
    NetError::Http(format!("http/2: {why}"))
}

impl Core {
    pub(super) fn handle(&mut self, f: RawFrame) -> Result<(), Fault> {
        if let Some((sid, ..)) = self.pending_block()
            && (f.ty != TYPE_CONTINUATION || f.stream_id != *sid)
        {
            return Err((code::PROTOCOL, "a frame inside a header block"));
        }
        if !self.settings_seen && (f.ty != TYPE_SETTINGS || f.flags & FLAG_ACK != 0) {
            return Err((code::PROTOCOL, "the server's preface is not SETTINGS"));
        }
        let control = matches!(f.ty, TYPE_SETTINGS | TYPE_PING | TYPE_GOAWAY);
        if control && f.stream_id != 0 {
            return Err((code::PROTOCOL, "a connection frame on a stream"));
        }
        match f.ty {
            TYPE_SETTINGS if f.flags & FLAG_ACK != 0 => {
                if !f.payload.is_empty() {
                    return Err((code::FRAME_SIZE, "SETTINGS ack with a payload"));
                }
                Ok(())
            }
            TYPE_SETTINGS => self.settings(&f.payload),
            TYPE_PING => {
                if f.payload.len() != 8 {
                    return Err((code::FRAME_SIZE, "PING of a bad length"));
                }
                if f.flags & FLAG_ACK == 0 {
                    frame::encode_frame(TYPE_PING, FLAG_ACK, 0, &f.payload, &mut self.out);
                }
                Ok(())
            }
            TYPE_GOAWAY => self.goaway_frame(&f.payload),
            TYPE_WINDOW_UPDATE => self.window_update(f.stream_id, &f.payload),
            TYPE_RST_STREAM => self.rst_stream(f.stream_id, &f.payload),
            TYPE_PUSH_PROMISE => Err((code::PROTOCOL, "PUSH_PROMISE with push disabled")),
            TYPE_PRIORITY if f.stream_id == 0 => Err((code::PROTOCOL, "PRIORITY on stream 0")),
            // a stream error by RFC 9113 §6.3, which §5.4.1 lets us treat
            // as one of the connection
            TYPE_PRIORITY if f.payload.len() != 5 => Err((code::FRAME_SIZE, "PRIORITY of a bad length")),
            TYPE_DATA => {
                let body = frame::payload_body(TYPE_DATA, f.flags, &f.payload).map_err(|_| (code::PROTOCOL, "bad DATA padding"))?;
                self.data(f.stream_id, f.payload.len(), body, f.flags & FLAG_END_STREAM != 0)
            }
            TYPE_HEADERS => {
                if f.stream_id == 0 || f.stream_id.is_multiple_of(2) {
                    return Err((code::PROTOCOL, "HEADERS on stream 0 or a server stream"));
                }
                let body = frame::payload_body(TYPE_HEADERS, f.flags, &f.payload).map_err(|_| (code::PROTOCOL, "bad HEADERS padding"))?;
                let end = f.flags & FLAG_END_STREAM != 0;
                if f.flags & FLAG_END_HEADERS != 0 {
                    return self.block(f.stream_id, body, end);
                }
                *self.pending_block() = Some((f.stream_id, body.to_vec(), end));
                Ok(())
            }
            TYPE_CONTINUATION => {
                let Some((sid, mut block, end)) = self.pending_block().take() else {
                    return Err((code::PROTOCOL, "CONTINUATION without HEADERS"));
                };
                if block.len() + f.payload.len() > MAX_BLOCK {
                    return Err((code::ENHANCE_YOUR_CALM, "header block over its size limit"));
                }
                block.extend_from_slice(&f.payload);
                if f.flags & FLAG_END_HEADERS != 0 {
                    return self.block(sid, &block, end);
                }
                *self.pending_block() = Some((sid, block, end));
                Ok(())
            }
            // a server's PRIORITY_UPDATE is a protocol error (RFC 9218 §7.1)
            TYPE_PRIORITY_UPDATE => Err((code::PROTOCOL, "PRIORITY_UPDATE from a server")),
            // PRIORITY is advisory and unknown types are ignored (§5.5)
            _ => Ok(()),
        }
    }

    /// A whole header block for `sid`: decoded always, so the table stays
    /// in step, then a response head, an interim response or trailers.
    fn block(&mut self, sid: u32, block: &[u8], end: bool) -> Result<(), Fault> {
        let decoded = self.decode_block(block)?;
        if sid >= self.next_id() {
            return Err((code::PROTOCOL, "HEADERS on a stream never opened"));
        }
        let Some(st) = self.stream_mut(sid) else { return Ok(()) };
        if st.cut.is_some() {
            return Ok(());
        }
        if st.end {
            // half-closed (remote): only WINDOW_UPDATE, PRIORITY and
            // RST_STREAM may come (RFC 9113 §5.1)
            self.fail_stream(sid, code::STREAM_CLOSED, bad("HEADERS after the end of the stream"));
            return Ok(());
        }
        let has_head = st.head.is_some();
        let fields = match decoded {
            Block::Fields(f) => f,
            Block::TooLarge => {
                self.malformed(sid, NetError::TooLarge("response head"));
                return Ok(());
            }
        };
        if has_head {
            // trailers: they must end the stream and are not passed on
            if !end {
                self.malformed(sid, bad("trailers that do not end the stream"));
            } else {
                self.end_stream(sid);
            }
            return Ok(());
        }
        let status = match response_status(&fields) {
            Ok(s) => s,
            Err(why) => {
                self.malformed(sid, bad(why));
                return Ok(());
            }
        };
        if (100..200).contains(&status) {
            if status == 101 || end {
                self.malformed(sid, bad("a bad interim response"));
            } else if self.count_interim(sid) > MAX_INTERIM {
                self.malformed(sid, NetError::Http("too many interim responses".into()));
            }
            return Ok(());
        }
        let Ok(length) = content_length(&fields) else {
            self.malformed(sid, bad("bad content-length"));
            return Ok(());
        };
        let headers = fields.into_iter().filter(|(n, _)| !n.starts_with(':')).collect();
        let head = RawHead { status, reason: String::new(), headers };
        if let Some(st) = self.stream_mut(sid) {
            st.head = Some(head);
        }
        self.set_length(sid, length);
        self.touched.push(sid);
        if end {
            self.end_stream(sid);
        }
        Ok(())
    }
}

/// The `:status` of a response header list that is well formed: that one
/// pseudo-header first, names in lower case, none HTTP/2 does without.
fn response_status(fields: &[(String, Vec<u8>)]) -> Result<u16, &'static str> {
    let mut status = None;
    let mut regular = false;
    for (name, value) in fields {
        if name.bytes().any(|b| b.is_ascii_uppercase()) || name.is_empty() {
            return Err("a header name not in lower case");
        }
        if let Some(pseudo) = name.strip_prefix(':') {
            if pseudo != "status" || status.is_some() || regular {
                return Err("a bad pseudo-header");
            }
            let digits = std::str::from_utf8(value).ok().filter(|v| v.len() == 3 && v.bytes().all(|b| b.is_ascii_digit()));
            status = Some(digits.and_then(|d| d.parse::<u16>().ok()).filter(|s| *s >= 100).ok_or("a bad :status")?);
        } else {
            regular = true;
            if CONNECTION_SPECIFIC.contains(&name.as_str()) || (name == "te" && value != b"trailers") {
                return Err("a connection-specific header");
            }
        }
    }
    status.ok_or("no :status")
}
