//! Fixtures under tests/fixtures/webp were written by libwebp's cwebp 1.6.0 from PAM images of the
//! pattern functions below; lossy references are dwebp 1.6.0's RGBA output. The raw ALPH variants are
//! the lossy_alpha file with its ALPH chunk replaced by the alpha pattern stored uncompressed under
//! each filter. lossy_partitions was written through libwebp 1.6.0's WebPEncode with `partitions = 3`
//! (eight token partitions), which cwebp does not expose.

use super::alpha;
use crate::{Error, Limits, decode, premultiply, size};

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/webp/",
            $name
        ))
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
    let a = if i.is_multiple_of(3) {
        255
    } else {
        ((i * 29) & 255) | 1
    };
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
    if x > y {
        ((x * 7 + y * 3) & 255) as u8
    } else {
        255
    }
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
    assert!(
        first.is_none(),
        "first difference at pixel {}",
        first.unwrap_or(0) / 4
    );
}

#[test]
fn lossless_photo_with_alpha() {
    check_exact(fixture!("ll_photo_alpha.webp"), 64, 48, |x, y| {
        photo(x, y, true)
    });
}

#[test]
fn lossless_photo_fast_settings() {
    check_exact(fixture!("ll_photo_fast.webp"), 64, 48, |x, y| {
        photo(x, y, true)
    });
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
    check_exact(fixture!("ll_pal100.webp"), 40, 30, |x, y| {
        palette(x, y, 100)
    });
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
        i += if &file[i..i + 4] == b"VP8X" {
            18
        } else {
            8 + n + (n & 1)
        };
    }
}

#[test]
fn alpha_planes_compressed_and_raw_under_each_filter() {
    let want: Vec<u8> = (0..33)
        .flat_map(|y| (0..45).map(move |x| lossy_alpha(x, y)))
        .collect();
    let files: [&[u8]; 5] = [
        fixture!("lossy_alpha.webp"),
        fixture!("lossy_alpha_raw0.webp"),
        fixture!("lossy_alpha_raw1.webp"),
        fixture!("lossy_alpha_raw2.webp"),
        fixture!("lossy_alpha_raw3.webp"),
    ];
    for (i, f) in files.iter().enumerate() {
        assert_eq!(
            alpha::decode(chunk(f, b"ALPH"), 45, 33),
            Ok(want.clone()),
            "file {i}"
        );
    }
    assert_eq!(
        chunk(files[0], b"ALPH")[0] & 3,
        1,
        "the cwebp file codes alpha losslessly"
    );
}

const ALL: [&[u8]; 22] = [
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
    fixture!("lossy_q0.webp"),
    fixture!("lossy_partitions.webp"),
];

#[test]
fn a_cut_file_is_truncated() {
    for (i, f) in ALL.iter().enumerate() {
        for cut in [12, 16, 20, 25, 30, f.len() / 3, f.len() / 2, f.len() - 1] {
            assert_eq!(
                decode(&f[..cut], Limits::default()),
                Err(Error::Truncated),
                "file {i} cut {cut}"
            );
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

// largest difference of any channel from dwebp's straight RGBA, premultiplied the same way
fn max_diff_from_dwebp(file: &[u8], reference: &[u8]) -> u8 {
    let img = decode(file, Limits::default()).expect("decodes");
    assert_eq!(img.data.len(), reference.len());
    let want = reference
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| premultiply(p[0], p[1], p[2], p[3]));
    img.data
        .iter()
        .zip(want)
        .map(|(&a, b)| a.abs_diff(b))
        .max()
        .unwrap_or(0)
}

#[test]
fn lossy_matches_libwebp() {
    let cases: [(&str, &[u8], &[u8]); 8] = [
        (
            "q75",
            fixture!("lossy_q75.webp"),
            fixture!("lossy_q75.rgba"),
        ),
        (
            "simple filter",
            fixture!("lossy_simple.webp"),
            fixture!("lossy_simple.rgba"),
        ),
        (
            "no filter",
            fixture!("lossy_nofilter.webp"),
            fixture!("lossy_nofilter.rgba"),
        ),
        (
            "big",
            fixture!("lossy_big.webp"),
            fixture!("lossy_big.rgba"),
        ),
        (
            "q100",
            fixture!("lossy_q100.webp"),
            fixture!("lossy_q100.rgba"),
        ),
        ("q0", fixture!("lossy_q0.webp"), fixture!("lossy_q0.rgba")),
        (
            "alpha",
            fixture!("lossy_alpha.webp"),
            fixture!("lossy_alpha.rgba"),
        ),
        (
            "eight partitions",
            fixture!("lossy_partitions.webp"),
            fixture!("lossy_partitions.rgba"),
        ),
    ];
    let mut worst = Vec::new();
    for (name, file, reference) in cases {
        worst.push((name, max_diff_from_dwebp(file, reference)));
    }
    println!("max difference from dwebp: {worst:?}");
    assert!(worst.iter().all(|&(_, d)| d == 0), "{worst:?}");
}

#[test]
fn lossy_with_raw_alpha_matches_libwebp() {
    let reference = fixture!("lossy_alpha.rgba");
    for f in [
        fixture!("lossy_alpha_raw0.webp"),
        fixture!("lossy_alpha_raw1.webp"),
        fixture!("lossy_alpha_raw2.webp"),
        fixture!("lossy_alpha_raw3.webp"),
    ] {
        assert_eq!(max_diff_from_dwebp(f, reference), 0);
    }
}

/// FNV-1a, to pin decoded pixels without storing them.
fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

#[test]
fn decoded_pixels_are_pinned() {
    let got: Vec<u64> = ALL
        .iter()
        .map(|f| fnv(&decode(f, Limits::default()).expect("decodes").data))
        .collect();
    assert_eq!(got, PINNED);
}

const PINNED: [u64; 22] = [
    0x634a5b991ac46aa9,
    0x634a5b991ac46aa9,
    0x4ebd5ed5e6337b1c,
    0x4ebd5ed5e6337b1c,
    0xdaa6bcbae2fdd64d,
    0x145b4b9f49640069,
    0x4a69de64a0456cf9,
    0x7e5b4bd9eb4e9fee,
    0x8ab9e31750ebf3ae,
    0x9d93b7a48f7ee1b9,
    0x108f0e6034f9b8ef,
    0x108f0e6034f9b8ef,
    0x108f0e6034f9b8ef,
    0x108f0e6034f9b8ef,
    0x108f0e6034f9b8ef,
    0x9e526f7677127ef6,
    0x250be662c43fb7a2,
    0x19d536188bbb0e58,
    0xff4a9964983eceeb,
    0x36090276a2eebd19,
    0x824e26a5baf6bb0c,
    0xbd5d01b23e581851,
];
