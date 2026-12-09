//! Fixtures from tests/fixtures/generate.py: frame indices are `h(x, y, k) % colors` in frame coordinates,
//! color `i` is `pal(i)`.

use crate::png::tests::{check_partial, fixtures, h, no_panic, pal};
use crate::{Error, Limits, decode, premultiply, size};

/// Canvas size, frame origin and size, color count, transparent index and the formula's `k`.
struct Spec {
    canvas: (u32, u32),
    frame: (u32, u32, u32, u32),
    colors: u32,
    transparent: Option<u32>,
}

fn spec(name: &str) -> Spec {
    let (canvas, frame, colors, transparent) = match name {
        "offset.gif" => ((20, 15), (3, 2, 10, 8), 16, Some(5)),
        "interlaced.gif" => ((7, 13), (0, 0, 7, 13), 4, None),
        "big_clear.gif" | "big_noclear.gif" => ((96, 96), (0, 0, 96, 96), 256, None),
        "noscreen.gif" => ((6, 5), (0, 0, 6, 5), 8, None),
        "extensions.gif" => ((5, 4), (0, 0, 5, 4), 4, None),
        "overhang.gif" => ((6, 6), (4, 3, 5, 5), 4, None),
        "interlaced_offset.gif" => ((12, 20), (2, 1, 9, 17), 32, Some(3)),
        _ => panic!("no spec for {name}"),
    };
    Spec { canvas, frame, colors, transparent }
}

fn expected(s: &Spec) -> Vec<u8> {
    let (l, t, fw, fh) = s.frame;
    let mut out = Vec::new();
    for y in 0..s.canvas.1 {
        for x in 0..s.canvas.0 {
            let inside = x >= l && y >= t && x - l < fw && y - t < fh;
            let i = if inside { Some(h(x - l, y - t, 0) % s.colors) } else { None };
            match i {
                Some(i) if Some(i) != s.transparent => {
                    let [r, g, b] = pal(i);
                    out.extend_from_slice(&premultiply(r, g, b, 255));
                }
                _ => out.extend_from_slice(&[0; 4]),
            }
        }
    }
    out
}

#[test]
fn the_first_frame_lands_on_a_transparent_canvas() {
    let all = fixtures("gif");
    assert_eq!(all.len(), 8);
    for (name, bytes) in &all {
        let s = spec(name);
        assert_eq!(size(bytes), Ok(s.canvas), "{name}");
        let img = decode(bytes, Limits::default()).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!((img.width, img.height), s.canvas, "{name}");
        assert!(img.data == expected(&s), "{name}: pixels differ");
    }
}

#[test]
fn a_cut_short_file_gives_the_rows_so_far() {
    // a file shorter than the signature is not recognised as GIF at all
    const SIG: usize = 6;
    let mut partial = 0;
    for (name, bytes) in fixtures("gif") {
        let full = decode(&bytes, Limits::default()).expect("full");
        let first_ok = (0..bytes.len()).find(|&n| decode(&bytes[..n], Limits::default()).is_ok()).expect("some");
        for n in SIG..first_ok {
            assert_eq!(decode(&bytes[..n], Limits::default()), Err(Error::Truncated), "{name} at {n}");
        }
        let mut missing = usize::MAX;
        for n in first_ok..bytes.len() {
            let m = check_partial(&name, n, &decode(&bytes[..n], Limits::default()), &full);
            assert!(m <= missing, "{name} at {n}: {m} pixels missing, {missing} before");
            missing = m;
            partial += usize::from(m > 0);
        }
        assert_eq!(missing, 0, "{name}");
    }
    assert!(partial > 100, "{partial} partial decodes");
}

// a 2x2 GIF89a with a four-color global table and one frame of the given LZW bytes
fn tiny(min: u8, global: bool, lzw: &[u8]) -> Vec<u8> {
    let mut b = b"GIF89a\x02\x00\x02\x00".to_vec();
    b.extend_from_slice(&[if global { 0x81 } else { 0 }, 0, 0]);
    if global {
        b.extend_from_slice(&[10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120]);
    }
    b.extend_from_slice(b"\x2c\0\0\0\0\x02\x00\x02\x00\x00");
    b.push(min);
    b.push(lzw.len() as u8);
    b.extend_from_slice(lzw);
    b.extend_from_slice(b"\x00\x3b");
    b
}

#[test]
fn lzw_codes() {
    // clear, 1, end in 3-bit codes: one pixel, the rest stays transparent
    let img = decode(&tiny(2, true, &[76, 1]), Limits::default()).expect("partial");
    assert_eq!(img.data, [60, 50, 40, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    // clear, 1, then 7 while the next free code is 6
    assert_eq!(decode(&tiny(2, true, &[0xcc, 1]), Limits::default()), Err(Error::Malformed));
    // clear, then a string code before any literal
    assert_eq!(decode(&tiny(2, true, &[52]), Limits::default()), Err(Error::Malformed));
    assert_eq!(decode(&tiny(0, true, &[76, 1]), Limits::default()), Err(Error::Malformed));
    assert_eq!(decode(&tiny(9, true, &[76, 1]), Limits::default()), Err(Error::Malformed));
    // no color table at all
    assert_eq!(decode(&tiny(2, false, &[76, 1]), Limits::default()), Err(Error::Malformed));
}

#[test]
fn oversized_screens_are_refused() {
    let mut b = tiny(2, true, &[76, 1]);
    b[6..10].copy_from_slice(&[0xff, 0xff, 0xff, 0xff]);
    assert_eq!(size(&b), Ok((65535, 65535)));
    assert_eq!(decode(&b, Limits::default()), Err(Error::TooLarge));
}

#[test]
fn no_input_panics() {
    for (_, bytes) in fixtures("gif") {
        no_panic(&bytes, |_| {});
    }
}
