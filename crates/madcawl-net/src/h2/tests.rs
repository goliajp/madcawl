use super::core::{Core, Cut, MAX_BLOCK, MAX_REPLIES, MAX_STREAMS, STREAM_WINDOW, code};
use crate::error::NetError;
use grpcx_h2::frame::{FLAG_END_HEADERS, FLAG_END_STREAM, FLAG_PADDED, TYPE_CONTINUATION, TYPE_DATA, TYPE_GOAWAY, TYPE_HEADERS};
use grpcx_h2::frame::{TYPE_PING, TYPE_PRIORITY, TYPE_PUSH_PROMISE, TYPE_SETTINGS, TYPE_WINDOW_UPDATE, encode_frame, try_decode_frame};
use grpcx_h2::hpack::encode_header_block;

fn req() -> Vec<(String, Vec<u8>)> {
    vec![(":method".into(), b"GET".to_vec()), (":path".into(), b"/".to_vec())]
}

/// A connection past the server's SETTINGS, with `n` streams open.
fn ready(n: usize) -> (Core, Vec<u32>) {
    let mut c = Core::new();
    let mut f = Vec::new();
    encode_frame(TYPE_SETTINGS, 0, 0, &[], &mut f);
    c.feed(&f);
    let sids = (0..n).map(|_| c.open(&req(), None, false)).collect();
    c.out.clear();
    (c, sids)
}

fn headers(sid: u32, fields: &[(&str, &str)], end: bool) -> Vec<u8> {
    let list: Vec<(String, Vec<u8>)> = fields.iter().map(|(n, v)| (n.to_string(), v.as_bytes().to_vec())).collect();
    let mut block = Vec::new();
    encode_header_block(&list, &mut block);
    let mut f = Vec::new();
    encode_frame(TYPE_HEADERS, FLAG_END_HEADERS | if end { FLAG_END_STREAM } else { 0 }, sid, &block, &mut f);
    f
}

fn data(sid: u32, body: &[u8], end: bool) -> Vec<u8> {
    let mut f = Vec::new();
    encode_frame(TYPE_DATA, if end { FLAG_END_STREAM } else { 0 }, sid, body, &mut f);
    f
}

fn frame_types(out: &[u8]) -> Vec<(u8, u32)> {
    let mut at = 0;
    let mut v = Vec::new();
    while let Ok(Some((f, used))) = try_decode_frame(&out[at..], 1 << 24) {
        v.push((f.ty, f.stream_id));
        at += used;
    }
    v
}

#[test]
fn our_settings_turn_off_rfc7540_priorities() {
    let c = Core::new();
    let (f, _) = try_decode_frame(&c.out[super::core::PREFACE.len()..], 1 << 24).unwrap().unwrap();
    assert_eq!(f.ty, TYPE_SETTINGS);
    let pairs = grpcx_h2::frame::parse_settings(&f.payload).unwrap();
    assert!(pairs.contains(&(0x9, 1)), "{pairs:?}");
}

#[test]
fn the_server_must_start_with_settings() {
    let mut c = Core::new();
    c.out.clear();
    c.feed(&headers(1, &[(":status", "200")], true));
    assert!(c.error.is_some());
    assert!(frame_types(&c.out).iter().any(|(t, _)| *t == TYPE_GOAWAY));
}

#[test]
fn a_response_comes_in_head_then_body() {
    let (mut c, s) = ready(1);
    c.feed(&headers(s[0], &[(":status", "200"), ("content-length", "5")], false));
    c.feed(&data(s[0], b"hello", true));
    let head = c.take_head(s[0]).unwrap();
    assert_eq!((head.status, head.header("content-length")), (200, Some(&b"5"[..])));
    let mut body = Vec::new();
    c.take_body(s[0], &mut body);
    assert_eq!(body, b"hello");
    assert!(c.stream(s[0]).unwrap().finished());
    assert!(c.can_open());
}

#[test]
fn goaway_marks_only_the_streams_above_its_last() {
    let (mut c, s) = ready(3);
    let mut f = Vec::new();
    encode_frame(TYPE_GOAWAY, 0, 0, &[0, 0, 0, 3, 0, 0, 0, 0], &mut f);
    c.feed(&f);
    assert_eq!(c.stream(s[0]).unwrap().cut, None);
    assert_eq!(c.stream(s[1]).unwrap().cut, None);
    assert_eq!(c.stream(s[2]).unwrap().cut, Some(Cut::Unprocessed));
    assert!(!c.accepts() && c.error.is_none());
}

#[test]
fn a_body_longer_or_shorter_than_its_content_length_fails_the_stream() {
    let (mut c, s) = ready(1);
    c.feed(&headers(s[0], &[(":status", "200"), ("content-length", "3")], false));
    c.feed(&data(s[0], b"four", true));
    assert!(matches!(c.stream(s[0]).unwrap().cut, Some(Cut::Failed(NetError::Http(_)))));
    assert!(c.error.is_none(), "a stream error only");
}

#[test]
fn malformed_heads_fail_the_stream() {
    for fields in [
        &[("content-type", "x"), (":status", "200")][..],
        &[(":status", "200"), ("Content-Type", "x")][..],
        &[(":status", "200"), ("connection", "close")][..],
        &[(":status", "2x0")][..],
        &[(":path", "/")][..],
    ] {
        let (mut c, s) = ready(1);
        c.feed(&headers(s[0], fields, true));
        assert!(matches!(c.stream(s[0]).unwrap().cut, Some(Cut::Failed(_))), "{fields:?}");
        assert!(c.error.is_none());
    }
}

#[test]
fn data_past_the_stream_window_fails_the_stream() {
    let (mut c, s) = ready(1);
    c.feed(&headers(s[0], &[(":status", "200")], false));
    let chunk = vec![0u8; 16_384];
    for _ in 0..STREAM_WINDOW as usize / chunk.len() {
        c.feed(&data(s[0], &chunk, false));
    }
    assert_eq!(c.stream(s[0]).unwrap().cut, None);
    assert_eq!(c.stream(s[0]).unwrap().body.len(), STREAM_WINDOW as usize, "held, not given back");
    c.feed(&data(s[0], b"x", false));
    assert!(matches!(c.stream(s[0]).unwrap().cut, Some(Cut::Failed(_))));
}

#[test]
fn the_window_goes_back_as_the_requester_takes_bytes() {
    let (mut c, s) = ready(1);
    c.feed(&headers(s[0], &[(":status", "200")], false));
    let chunk = vec![0u8; 16_384];
    for _ in 0..(STREAM_WINDOW / 2) as usize / chunk.len() {
        c.feed(&data(s[0], &chunk, false));
    }
    c.out.clear();
    let mut body = Vec::new();
    c.take_body(s[0], &mut body);
    assert!(frame_types(&c.out).contains(&(TYPE_WINDOW_UPDATE, s[0])));
}

#[test]
fn a_header_block_past_its_limit_ends_the_connection() {
    let (mut c, s) = ready(1);
    let mut f = Vec::new();
    encode_frame(TYPE_HEADERS, 0, s[0], &[0u8; 16_000], &mut f);
    for _ in 0..=MAX_BLOCK / 16_000 {
        encode_frame(TYPE_CONTINUATION, 0, s[0], &[0u8; 16_000], &mut f);
    }
    c.feed(&f);
    assert!(c.error.is_some());
}

#[test]
fn push_is_refused() {
    let (mut c, s) = ready(1);
    let mut f = Vec::new();
    encode_frame(TYPE_PUSH_PROMISE, FLAG_END_HEADERS, s[0], &[0, 0, 0, 2], &mut f);
    c.feed(&f);
    assert!(c.error.is_some());
}

#[test]
fn closing_an_unfinished_stream_resets_it_and_frees_its_place() {
    let (mut c, s) = ready(1);
    c.close(s[0]);
    assert!(c.is_idle());
    assert!(frame_types(&c.out).iter().any(|(t, sid)| *t == 0x3 && *sid == s[0]));
    // a late frame for it is ignored
    c.feed(&data(s[0], b"late", true));
    assert!(c.error.is_none());
}

#[test]
fn padding_alone_gives_the_stream_window_back() {
    let (mut c, s) = ready(1);
    c.feed(&headers(s[0], &[(":status", "200")], false));
    // 255 bytes of padding and no body, four windows' worth
    let mut padded = vec![255u8];
    padded.extend_from_slice(&[0u8; 255]);
    for _ in 0..4 * STREAM_WINDOW as usize / padded.len() {
        let mut f = Vec::new();
        encode_frame(TYPE_DATA, FLAG_PADDED, s[0], &padded, &mut f);
        c.feed(&f);
    }
    assert_eq!(c.stream(s[0]).unwrap().cut, None);
    assert!(c.error.is_none());
    assert!(frame_types(&c.out).contains(&(TYPE_WINDOW_UPDATE, s[0])));
}

#[test]
fn a_ping_flood_ends_at_the_bound_however_it_is_fed() {
    let mut flood = Vec::new();
    for _ in 0..2 * MAX_REPLIES / 17 {
        encode_frame(TYPE_PING, 0, 0, &[7u8; 8], &mut flood);
    }
    let (mut c, _) = ready(0);
    c.feed(&flood);
    assert!(c.error.is_some());
    assert!(c.out.len() <= MAX_REPLIES + 64, "{} bytes queued", c.out.len());
    // the I/O thread setting the count back after a complete write lets
    // a server that reads ping as often as it likes
    let (mut c, _) = ready(0);
    for piece in flood.chunks(17 * 100) {
        c.feed(piece);
        c.out.clear();
        c.replies = 0;
    }
    assert!(c.error.is_none());
}

#[test]
fn the_requests_own_headers_do_not_count_as_replies() {
    let (mut c, _) = ready(0);
    for i in 0..MAX_STREAMS.min(100) {
        let cookie = format!("{i}{}", "c".repeat(8000)).into_bytes();
        c.open(&[(":method".to_string(), b"GET".to_vec()), ("cookie".to_string(), cookie)], None, false);
    }
    assert!(c.out.len() > 2 * MAX_REPLIES);
    let mut f = Vec::new();
    encode_frame(TYPE_PING, 0, 0, &[1u8; 8], &mut f);
    c.feed(&f);
    assert!(c.error.is_none());
}

#[test]
fn priority_of_a_bad_length_ends_the_connection() {
    let (mut c, s) = ready(1);
    let mut f = Vec::new();
    encode_frame(TYPE_PRIORITY, 0, s[0], &[0, 0, 0, 0, 16], &mut f);
    c.feed(&f);
    assert!(c.error.is_none());
    f.clear();
    encode_frame(TYPE_PRIORITY, 0, s[0], &[0, 0, 0, 0], &mut f);
    c.feed(&f);
    assert!(c.error.is_some());
}

#[test]
fn headers_after_the_end_of_the_stream_fail_it() {
    let (mut c, s) = ready(1);
    c.feed(&headers(s[0], &[(":status", "200")], true));
    assert!(c.stream(s[0]).unwrap().end);
    c.out.clear();
    c.feed(&headers(s[0], &[("x-late", "1")], true));
    assert!(matches!(c.stream(s[0]).unwrap().cut, Some(Cut::Failed(_))));
    let rst = code::STREAM_CLOSED.to_be_bytes();
    assert!(c.out.ends_with(&rst), "reset with STREAM_CLOSED");
}

#[test]
fn no_rfc7540_priorities_above_1_ends_the_connection() {
    for (value, fails) in [(0u32, false), (1, false), (2, true)] {
        let mut c = Core::new();
        let mut f = Vec::new();
        encode_frame(TYPE_SETTINGS, 0, 0, &[0, 0x9, 0, 0, 0, value as u8], &mut f);
        c.out.clear();
        c.feed(&f);
        assert_eq!(c.error.is_some(), fails, "value {value}");
        if fails {
            assert!(c.out.ends_with(&code::PROTOCOL.to_be_bytes()), "GOAWAY with PROTOCOL_ERROR");
        }
    }
}

#[test]
fn a_priority_update_from_the_server_ends_the_connection() {
    let (mut c, s) = ready(1);
    let mut f = Vec::new();
    let mut payload = s[0].to_be_bytes().to_vec();
    payload.extend_from_slice(b"u=1");
    encode_frame(0x10, 0, 0, &payload, &mut f);
    c.feed(&f);
    assert!(c.error.is_some());
    assert!(c.out.ends_with(&code::PROTOCOL.to_be_bytes()), "GOAWAY with PROTOCOL_ERROR");
}
