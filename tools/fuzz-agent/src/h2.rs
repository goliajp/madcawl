//! The HTTP/2 target: a mutated stream of server bytes fed to the client
//! side of a connection (`madcawl_net::h2::Core`) with four requests open,
//! one of them still sending a body. Fed whole and in chunks it must
//! leave the same connection and streams; either way no stream may hold
//! more than its window, all of them together no more than the
//! connection's, and the frames queued for the server in answer to its
//! own stay within `MAX_REPLIES` and the answers to one frame, however
//! long the input.

use grpcx_h2::frame::{self, FLAG_ACK, FLAG_END_HEADERS, FLAG_END_STREAM, FLAG_PADDED};
use grpcx_h2::hpack::encode_header_block;
use madcawl_net::h2::{CONN_WINDOW, Core, Cut, MAX_REPLIES, STREAM_WINDOW};

use crate::wpt::{Feed, Rng};

pub const PIECES: &[&[u8]] = &[
    b"\x00\x00\x00\x00\x00\x00\x00\x00\x01",
    b"\x00\x00\x04\x08\x00\x00\x00\x00\x00",
    b"\x00\x00\x08\x07\x00\x00\x00\x00\x00",
    b"\x00\x00\x04\x03\x00\x00\x00\x00\x03",
    b"\x00\x40\x00\x00\x00\x00\x00\x00\x01",
    b"\x00\x00\x00\x09\x04\x00\x00\x00\x01",
    b"\x00\x00\x00\x01\x05\x00\x00\x00\x03",
    b"\x88",
    b"\x40\x01x\x7f\x80\x1f",
    b"\x3f\xe1\x1f",
    b"\xbe",
    b"\x7f\xff\xff\xff",
    b"\x00\x00\x00\x00",
    b"\x08",
];

fn block(fields: &[(&str, &str)]) -> Vec<u8> {
    let list: Vec<(String, Vec<u8>)> = fields.iter().map(|(n, v)| ((*n).into(), v.as_bytes().to_vec())).collect();
    let mut b = Vec::new();
    encode_header_block(&list, &mut b);
    b
}

fn settings(pairs: &[(u16, u32)], out: &mut Vec<u8>) {
    let mut p = Vec::new();
    frame::encode_settings(pairs, &mut p);
    frame::encode_frame(frame::TYPE_SETTINGS, 0, 0, &p, out);
}

pub fn corpus() -> Vec<Vec<u8>> {
    let ok = block(&[(":status", "200"), ("content-length", "5"), ("content-type", "text/plain")]);
    let mut a = Vec::new();
    settings(&[(0x3, 2), (0x4, 1 << 20), (0x5, 20_000)], &mut a);
    frame::encode_frame(frame::TYPE_SETTINGS, FLAG_ACK, 0, &[], &mut a);
    frame::encode_frame(frame::TYPE_HEADERS, FLAG_END_HEADERS, 1, &ok, &mut a);
    frame::encode_frame(frame::TYPE_DATA, FLAG_END_STREAM, 1, b"hello", &mut a);

    let mut b = Vec::new();
    settings(&[], &mut b);
    let head = block(&[(":status", "200"), ("x-a", "1"), ("x-b", &"b".repeat(300))]);
    frame::encode_frame(frame::TYPE_HEADERS, 0, 3, &head[..10], &mut b);
    frame::encode_frame(frame::TYPE_CONTINUATION, FLAG_END_HEADERS, 3, &head[10..], &mut b);
    frame::encode_frame(frame::TYPE_DATA, FLAG_PADDED, 3, b"\x03body\x00\x00\x00", &mut b);
    frame::encode_frame(frame::TYPE_HEADERS, FLAG_END_HEADERS | FLAG_END_STREAM, 3, &block(&[("grpc-status", "0")]), &mut b);

    let mut c = Vec::new();
    settings(&[(0x4, 0)], &mut c);
    frame::encode_frame(frame::TYPE_PING, 0, 0, &[1, 2, 3, 4, 5, 6, 7, 8], &mut c);
    frame::encode_frame(frame::TYPE_WINDOW_UPDATE, 0, 0, &1000u32.to_be_bytes(), &mut c);
    frame::encode_frame(frame::TYPE_WINDOW_UPDATE, 0, 7, &70_000u32.to_be_bytes(), &mut c);
    frame::encode_frame(frame::TYPE_RST_STREAM, 0, 5, &7u32.to_be_bytes(), &mut c);
    frame::encode_frame(frame::TYPE_GOAWAY, 0, 0, &[0, 0, 0, 3, 0, 0, 0, 0], &mut c);

    let mut d = Vec::new();
    settings(&[], &mut d);
    frame::encode_frame(frame::TYPE_HEADERS, FLAG_END_HEADERS, 1, &block(&[(":status", "103"), ("link", "</a>")]), &mut d);
    frame::encode_frame(frame::TYPE_HEADERS, FLAG_END_HEADERS, 1, &block(&[(":status", "404")]), &mut d);
    for _ in 0..4 {
        frame::encode_frame(frame::TYPE_DATA, 0, 1, &[b'x'; 16_384], &mut d);
    }
    frame::encode_frame(frame::TYPE_DATA, FLAG_END_STREAM, 1, &[], &mut d);

    // the dynamic table: one 200-byte entry added, then referred to (62)
    // over and over
    let mut e = Vec::new();
    settings(&[], &mut e);
    let mut dyn_block = vec![0x88, 0x40, 0x01, b'x', 0x7f, 200 - 127];
    dyn_block.extend(std::iter::repeat_n(b'v', 200));
    dyn_block.extend(std::iter::repeat_n(0xbe, 64));
    frame::encode_frame(frame::TYPE_HEADERS, FLAG_END_HEADERS, 5, &dyn_block, &mut e);
    frame::encode_frame(frame::TYPE_HEADERS, FLAG_END_HEADERS | FLAG_END_STREAM, 7, &[0x88, 0xbe, 0x20], &mut e);
    // a server that pings as much as an input may hold; inputs stop at
    // 64 KiB, so one PING ack per PING stays just under `MAX_REPLIES`
    // (the unit tests take the flood past it)
    let mut f = Vec::new();
    settings(&[], &mut f);
    for i in 0..(MAX_REPLIES - 9) / 17 {
        frame::encode_frame(frame::TYPE_PING, 0, 0, &(i as u64).to_be_bytes(), &mut f);
    }
    vec![a, b, c, d, e, f]
}

/// The most one frame from the server can queue in answer: a reset, two
/// window updates and a GOAWAY.
const ONE_FRAME: usize = 64;

/// A stream: its id, its head's status, the body bytes taken, whether it
/// ended, and how it was cut short.
type StreamOutcome = (u32, Option<u16>, usize, bool, Option<String>);

/// What the connection and each stream came to.
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    failed: bool,
    goaway: Option<u32>,
    streams: Vec<StreamOutcome>,
}

fn pieces(input: &[u8], feed: Feed) -> Vec<&[u8]> {
    match feed {
        Feed::Whole => vec![input],
        Feed::Bytewise => input.chunks(1).collect(),
        Feed::Chunks { seed, max } => {
            let mut rng = Rng(seed | 1);
            let mut out = Vec::new();
            let mut at = 0;
            while at < input.len() {
                let n = (1 + (rng.next() as usize % max)).min(input.len() - at);
                out.push(&input[at..at + n]);
                at += n;
            }
            out
        }
    }
}

pub fn run(input: &[u8], feed: Feed) -> Outcome {
    let mut c = Core::new();
    let get = vec![(":method".to_string(), b"GET".to_vec()), (":path".to_string(), b"/".to_vec())];
    let sids = [c.open(&get, None, false), c.open(&get, Some(&[7u8; 100_000]), false), c.open(&get, None, true), c.open(&get, None, false)];
    let start = c.out.len();
    for p in pieces(input, feed) {
        c.feed(p);
        let held: Vec<usize> = sids.iter().filter_map(|s| c.stream(*s)).map(|st| st.body.len()).collect();
        assert!(held.iter().all(|&n| n <= STREAM_WINDOW as usize), "a stream holds more than its window: {held:?}");
        assert!(held.iter().sum::<usize>() <= CONN_WINDOW as usize, "the streams hold more than the connection window");
        let replies = c.out.len() - start;
        assert!(replies <= MAX_REPLIES + ONE_FRAME, "{replies} bytes queued in answer to {} in", input.len());
    }
    let streams = sids
        .iter()
        .map(|&sid| {
            let end = c.stream(sid).is_some_and(|s| s.end);
            let head = c.take_head(sid).map(|h| h.status);
            let mut body = Vec::new();
            c.take_body(sid, &mut body);
            let cut = c.stream(sid).and_then(|s| s.cut.as_ref()).map(|k| match k {
                Cut::Unprocessed => "unprocessed".to_string(),
                Cut::Reset(code) => format!("reset {code}"),
                Cut::Failed(e) => format!("failed {e}"),
            });
            (sid, head, body.len(), end, cut)
        })
        .collect();
    c.fill(1 << 16);
    for sid in sids {
        c.close(sid);
    }
    assert!(c.is_idle());
    Outcome { failed: c.error.is_some(), goaway: c.goaway, streams }
}
