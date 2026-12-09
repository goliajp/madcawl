//! Hand-built GIFs and LZW streams: the codes are written down here, so the expected pixels do not come
//! from the decoder.

use super::lzw::Lzw;
use crate::{Error, Limits, decode, premultiply, size};

const TABLE: [u8; 12] = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120];

fn color(i: u8) -> [u8; 4] {
    let c = &TABLE[usize::from(i) * 3..];
    premultiply(c[0], c[1], c[2], 255)
}

/// Codes and their widths, packed least significant bit first.
fn pack(codes: &[(u16, u8)]) -> Vec<u8> {
    let (mut out, mut acc, mut n) = (Vec::new(), 0u32, 0u8);
    for &(code, width) in codes {
        acc |= u32::from(code) << n;
        n += width;
        while n >= 8 {
            out.push(acc as u8);
            acc >>= 8;
            n -= 8;
        }
    }
    if n > 0 {
        out.push(acc as u8);
    }
    out
}

/// Each index as a literal after a clear code, so every code is `min + 1` bits wide; `end` closes it.
fn literals(min: u8, indices: &[u8], end: bool) -> Vec<(u16, u8)> {
    let (clear, w) = (1u16 << min, min + 1);
    let mut codes: Vec<_> = indices.iter().flat_map(|&i| [(clear, w), (u16::from(i), w)]).collect();
    if end {
        codes.push((clear + 1, w));
    }
    codes
}

/// A GIF with a four-color global table and one frame (left, top, width, height) of the given LZW bytes.
fn gif(
    sig: &[u8; 6],
    screen: (u16, u16),
    frame: (u16, u16, u16, u16),
    interlaced: bool,
    min: u8,
    lzw: &[u8],
) -> Vec<u8> {
    let mut b = sig.to_vec();
    for v in [screen.0, screen.1] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&[0x81, 0, 0]);
    b.extend_from_slice(&TABLE);
    b.push(0x2c);
    for v in [frame.0, frame.1, frame.2, frame.3] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.push(if interlaced { 0x40 } else { 0 });
    b.push(min);
    for part in lzw.chunks(255) {
        b.push(part.len() as u8);
        b.extend_from_slice(part);
    }
    b.extend_from_slice(b"\x00\x3b");
    b
}

#[test]
fn interlaced_frames_one_to_four_rows_high() {
    // the rows in the order an interlaced frame stores them
    let orders: [&[u32]; 4] = [&[0], &[0, 1], &[0, 2, 1], &[0, 2, 1, 3]];
    for (h, order) in (1u16..).zip(orders) {
        let idx = |x: u32, y: u32| ((x + 3 * y + 1) % 4) as u8;
        let stored: Vec<u8> = order.iter().flat_map(|&y| [idx(0, y), idx(1, y)]).collect();
        let b = gif(b"GIF89a", (2, h), (0, 0, 2, h), true, 2, &pack(&literals(2, &stored, true)));
        let img = decode(&b, Limits::default()).expect("decode");
        let want: Vec<u8> = (0..u32::from(h)).flat_map(|y| [color(idx(0, y)), color(idx(1, y))]).flatten().collect();
        assert_eq!(img.data, want, "height {h}");
    }
}

#[test]
fn a_gif87a_or_a_first_frame_larger_than_the_screen_sets_the_canvas() {
    let lzw = pack(&literals(2, &[0, 1, 2, 3], true));
    let frame = [color(0), color(1), color(2), color(3)].as_flattened().to_vec();
    // GIF87a: the frame's size, the offset dropped
    let b = gif(b"GIF87a", (20, 15), (3, 2, 2, 2), false, 2, &lzw);
    assert_eq!(size(&b), Ok((2, 2)));
    assert_eq!(decode(&b, Limits::default()).map(|i| i.data), Ok(frame.clone()));
    // the same as GIF89a: the logical screen, the frame at its offset
    let b = gif(b"GIF89a", (20, 15), (3, 2, 2, 2), false, 2, &lzw);
    assert_eq!(size(&b), Ok((20, 15)));
    let img = decode(&b, Limits::default()).expect("decode");
    assert_eq!(img.data[(2 * 20 + 3) * 4..][..8], frame[..8]);
    // taller than the screen in one direction only
    let b = gif(b"GIF89a", (4, 1), (1, 0, 1, 4), false, 2, &lzw);
    assert_eq!(size(&b), Ok((1, 4)));
    assert_eq!(decode(&b, Limits::default()).map(|i| i.data), Ok(frame));
}

#[test]
fn a_huge_first_frame_is_refused_by_its_canvas() {
    let lzw = pack(&literals(2, &[0; 64], true));
    let b = gif(b"GIF89a", (1, 16384), (0, 0, 65535, 1), false, 2, &lzw);
    assert_eq!(size(&b), Ok((65535, 1)));
    assert_eq!(decode(&b, Limits::default()), Err(Error::TooLarge));
    let b = gif(b"GIF89a", (1, 1), (0, 0, 65535, 65535), true, 2, &lzw);
    assert_eq!(size(&b), Ok((65535, 65535)));
    assert_eq!(decode(&b, Limits::default()), Err(Error::TooLarge));
    let wide = Limits { max_side: 65535, max_pixels: 1 << 20 };
    assert_eq!(decode(&b, wide), Err(Error::TooLarge));
}

#[test]
fn rows_off_the_canvas_are_not_decoded() {
    // a code past the table follows the pixels the canvas shows: reading on would make it malformed
    let bad = |mut codes: Vec<(u16, u8)>| {
        codes.push((7, 3));
        pack(&codes)
    };
    // two of a hundred rows on the canvas
    let b = gif(b"GIF89a", (2, 100), (0, 98, 2, 100), false, 2, &bad(literals(2, &[0, 1, 2, 3], false)));
    let img = decode(&b, Limits::default()).expect("decode");
    assert_eq!(img.data[98 * 8..], *[color(0), color(1), color(2), color(3)].as_flattened());
    assert!(img.data[..98 * 8].iter().all(|&v| v == 0));
    // interlaced, sixteen rows with two on the canvas: rows 0 and 1 are the 1st and 9th stored
    let stored: Vec<u8> = (0..9u8).flat_map(|k| [(k / 4) % 4, (k / 4 + 1) % 4]).collect();
    let b = gif(b"GIF89a", (2, 16), (0, 14, 2, 16), true, 2, &bad(literals(2, &stored, false)));
    let img = decode(&b, Limits::default()).expect("decode");
    assert_eq!(img.data[14 * 8..], *[color(0), color(1), color(2), color(3)].as_flattened());
    // a frame wholly below or right of the canvas reads none of its data
    for frame in [(0, 5, 2, 2), (2, 0, 2, 2)] {
        let b = gif(b"GIF89a", (2, 2), frame, false, 2, &pack(&[(4, 3), (7, 3)]));
        assert_eq!(decode(&b, Limits::default()).map(|i| i.data), Ok(vec![0; 16]));
    }
}

#[test]
fn a_minimum_code_size_of_one_is_read() {
    // clear, 0, 1, 1, 0 in 2-bit codes; the last three each add a table entry
    let b = gif(b"GIF89a", (2, 2), (0, 0, 2, 2), false, 1, &pack(&[(2, 2), (0, 2), (1, 2), (1, 2), (0, 2), (3, 2)]));
    let want = [color(0), color(1), color(1), color(0)].as_flattened().to_vec();
    assert_eq!(decode(&b, Limits::default()).map(|i| i.data), Ok(want));
}

#[test]
fn a_cut_frame_gives_the_rows_so_far() {
    let lzw = pack(&literals(2, &[0, 1, 2, 3, 0, 1], true));
    let b = gif(b"GIF89a", (2, 3), (0, 0, 2, 3), false, 2, &lzw);
    // the one sub-block holds every 3-bit code; two bytes end inside the third clear, after two pixels
    let data = b.len() - 2 - lzw.len();
    let img = decode(&b[..data + 2], Limits::default()).expect("partial");
    assert_eq!(img.data, [color(0), color(1), [0; 4], [0; 4], [0; 4], [0; 4]].as_flattened());
    // not one row
    assert_eq!(decode(&b[..data + 1], Limits::default()), Err(Error::Truncated));
}

fn run(min: u8, codes: &[(u16, u8)]) -> (Vec<u8>, bool) {
    let mut lzw = Lzw::new(min);
    let mut out = Vec::new();
    lzw.feed(&pack(codes), &mut |i| {
        out.push(i);
        true
    })
    .expect("codes");
    (out, lzw.ended())
}

#[test]
fn lzw_kwkwk() {
    // clear, 1, then 6: the code being defined, 1 followed by its own first index
    assert_eq!(run(2, &[(4, 3), (1, 3), (6, 3), (5, 3)]), (vec![1, 1, 1], true));
    // twice in a row: 6 is [2, 2], 7 is [2, 2, 2], after which codes are four bits
    assert_eq!(run(2, &[(4, 3), (2, 3), (6, 3), (7, 3), (5, 4)]), (vec![2; 6], true));
}

#[test]
fn lzw_a_full_table_keeps_twelve_bit_codes_until_a_clear() {
    let (clear, end) = (256u16, 257u16);
    let lit = |i: usize| ((i * 7 + 3) % 256) as u16;
    // the encoder's view: 258 + n entries after n + 1 literals, the width one more bit at 512, 1024, 2048
    let width = |next: usize| {
        if next < 512 {
            9
        } else if next < 1024 {
            10
        } else if next < 2048 {
            11
        } else {
            12
        }
    };
    let mut codes = vec![(clear, 9)];
    let mut want = Vec::new();
    let mut next = 258;
    // after this many literals the table holds 4096 entries
    let n = 4096 - 258 + 1;
    for i in 0..n {
        codes.push((lit(i), width(next)));
        want.push(lit(i) as u8);
        if i > 0 {
            next += 1;
        }
    }
    assert_eq!(width(next), 12);
    // more literals with the table full: still twelve bits, nothing added
    for i in n..n + 5 {
        codes.push((lit(i), 12));
        want.push(lit(i) as u8);
    }
    // the last entry defined: the last two literals before the table filled
    codes.push((4095, 12));
    want.extend([lit(n - 2) as u8, lit(n - 1) as u8]);
    codes.extend([(clear, 12), (9, 9), (end, 9)]);
    want.push(9);
    assert_eq!(run(8, &codes), (want, true));
}
