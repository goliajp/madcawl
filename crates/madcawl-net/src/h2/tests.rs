use super::core::{Core, Cut, MAX_BLOCK, STREAM_WINDOW};
use crate::error::NetError;
use grpcx_h2::frame::{FLAG_END_HEADERS, FLAG_END_STREAM, TYPE_CONTINUATION, TYPE_DATA, TYPE_GOAWAY, TYPE_HEADERS};
use grpcx_h2::frame::{TYPE_PUSH_PROMISE, TYPE_SETTINGS, TYPE_WINDOW_UPDATE, encode_frame, try_decode_frame};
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
