//! Fixtures under tests/fixtures/webp were written by libwebp's cwebp 1.6.0 from PAM images of the
//! pattern functions below; lossy references are dwebp 1.6.0's RGBA output. The raw ALPH variants are
//! the lossy_alpha file with its ALPH chunk replaced by the alpha pattern stored uncompressed under
//! each filter.

use super::alpha;
use crate::{Error, Limits, decode, premultiply, size};

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/webp/", $name))
    };
}

fn photo(x: u32, y: u32, alpha: bool) -> [u8; 4] {
    let r = (x * 3 + y * 2 + (x * y) % 7) & 255;
    let g = ((x * 5) ^ (y * 3)) & 255;
    let b = (x * x + y * 7) & 255;
    let a = match alpha {
        false => 255,
        true if (x + 2 * y).is_multiple_of(9) => 0,
        true => 255 - ((x + y) & 127),
    };
    [r as u8, g as u8, b as u8, a as u8]
}

fn palette(x: u32, y: u32, n: u32) -> [u8; 4] {
    let i = (x / 3 + y / 2 + (x * y) % 5) % n;
    let a = if i.is_multiple_of(3) { 255 } else { ((i * 29) & 255) | 1 };
    [
        ((i * 37 + 11) & 255) as u8,
        ((i * 91 + 7) & 255) as u8,
        ((i * 53 + 200) & 255) as u8,
        a as u8,
    ]
}

fn big(x: u32, y: u32) -> [u8; 4] {
    if x < 96 && y < 80 {
        photo(x, y, true)
    } else if y < 80 {
        palette(x, y, 6)
    } else if x < 96 {
        [x as u8, y as u8, 0, 255]
    } else {
        let v = ((u64::from(x) * 1103515245 + u64::from(y) * 12345) >> 16) as u8;
        [v, v ^ 0x55, v.wrapping_mul(3), 255]
    }
}

fn lossy_alpha(x: u32, y: u32) -> u8 {
    if x > y { ((x * 7 + y * 3) & 255) as u8 } else { 255 }
}

fn expect(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let [r, g, b, a] = f(x, y);
            premultiply(r, g, b, a)
        })
        .collect()
}

fn check_exact(bytes: &[u8], w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) {
    assert_eq!(size(bytes), Ok((w, h)));
    let img = decode(bytes, Limits::default()).expect("decodes");
    assert_eq!((img.width, img.height), (w, h));
    let want = expect(w, h, f);
    let first = img.data.iter().zip(&want).position(|(a, b)| a != b);
    assert!(first.is_none(), "first difference at pixel {}", first.unwrap_or(0) / 4);
}

#[test]
fn lossless_photo_with_alpha() {
    check_exact(fixture!("ll_photo_alpha.webp"), 64, 48, |x, y| photo(x, y, true));
}

#[test]
fn lossless_photo_fast_settings() {
    check_exact(fixture!("ll_photo_fast.webp"), 64, 48, |x, y| photo(x, y, true));
}

#[test]
fn lossless_photo_opaque() {
    check_exact(fixture!("ll_photo.webp"), 64, 48, |x, y| photo(x, y, false));
}

#[test]
fn lossless_inside_vp8x_with_an_icc_chunk() {
    check_exact(fixture!("ll_icc.webp"), 64, 48, |x, y| photo(x, y, false));
}

#[test]
fn lossless_larger_mixed_image() {
    check_exact(fixture!("ll_big.webp"), 192, 160, big);
}

#[test]
fn palettes_with_and_without_bundling() {
    check_exact(fixture!("ll_pal2.webp"), 40, 30, |x, y| palette(x, y, 2));
    check_exact(fixture!("ll_pal4.webp"), 40, 30, |x, y| palette(x, y, 4));
    check_exact(fixture!("ll_pal11.webp"), 40, 30, |x, y| palette(x, y, 11));
    check_exact(fixture!("ll_pal100.webp"), 40, 30, |x, y| palette(x, y, 100));
}

#[test]
fn animation_gives_its_first_frame_on_a_transparent_canvas() {
    check_exact(fixture!("anim.webp"), 40, 40, |x, y| {
        if (10..30).contains(&x) && (20..36).contains(&y) {
            palette(x - 10, y - 20, 4)
        } else {
            [0; 4]
        }
    });
}

// the payload of the first chunk named `tag`
fn chunk<'a>(file: &'a [u8], tag: &[u8]) -> &'a [u8] {
    let mut i = 12;
    loop {
        let n = u32::from_le_bytes(file[i + 4..i + 8].try_into().expect("4 bytes")) as usize;
        if &file[i..i + 4] == tag {
            return &file[i + 8..i + 8 + n];
        }
        i += if &file[i..i + 4] == b"VP8X" { 18 } else { 8 + n + (n & 1) };
    }
}

#[test]
fn alpha_planes_compressed_and_raw_under_each_filter() {
    let want: Vec<u8> = (0..33).flat_map(|y| (0..45).map(move |x| lossy_alpha(x, y))).collect();
    let files: [&[u8]; 5] = [
        fixture!("lossy_alpha.webp"),
        fixture!("lossy_alpha_raw0.webp"),
        fixture!("lossy_alpha_raw1.webp"),
        fixture!("lossy_alpha_raw2.webp"),
        fixture!("lossy_alpha_raw3.webp"),
    ];
    for (i, f) in files.iter().enumerate() {
        assert_eq!(alpha::decode(chunk(f, b"ALPH"), 45, 33), Ok(want.clone()), "file {i}");
    }
    assert_eq!(chunk(files[0], b"ALPH")[0] & 3, 1, "the cwebp file codes alpha losslessly");
}

pub(super) const ALL: [&[u8]; 20] = [
    fixture!("ll_photo_alpha.webp"),
    fixture!("ll_photo_fast.webp"),
    fixture!("ll_photo.webp"),
    fixture!("ll_icc.webp"),
    fixture!("ll_big.webp"),
    fixture!("ll_pal2.webp"),
    fixture!("ll_pal4.webp"),
    fixture!("ll_pal11.webp"),
    fixture!("ll_pal100.webp"),
    fixture!("anim.webp"),
    fixture!("lossy_alpha.webp"),
    fixture!("lossy_alpha_raw0.webp"),
    fixture!("lossy_alpha_raw1.webp"),
    fixture!("lossy_alpha_raw2.webp"),
    fixture!("lossy_alpha_raw3.webp"),
    fixture!("lossy_q75.webp"),
    fixture!("lossy_simple.webp"),
    fixture!("lossy_nofilter.webp"),
    fixture!("lossy_big.webp"),
    fixture!("lossy_q100.webp"),
];

#[test]
fn a_cut_file_is_truncated() {
    for (i, f) in ALL.iter().enumerate() {
        for cut in [12, 16, 20, 25, 30, f.len() / 3, f.len() / 2, f.len() - 1] {
            assert_eq!(decode(&f[..cut], Limits::default()), Err(Error::Truncated), "file {i} cut {cut}");
        }
    }
}

#[test]
fn damaged_files_never_panic() {
    let limits = Limits {
        max_side: 4096,
        max_pixels: 1 << 20,
    };
    for f in ALL {
        let step = (f.len() / 1500).max(1);
        for i in (0..f.len()).step_by(step) {
            let mut v = f.to_vec();
            v[i] ^= 1 << (i % 8);
            let _ = size(&v);
            let _ = decode(&v, limits);
            v[i] = 0xff;
            let _ = decode(&v, limits);
            let _ = decode(&f[..i], limits);
        }
    }
}
