//! The fixtures are written by tests/fixtures/generate.py from the formulas `h` and `pal` repeated here,
//! so the expected pixels come from the formulas, not from the decoder.

use torajs_flate::cpu::CpuFeatures;
use torajs_flate::crc32::crc32;

use crate::{Error, Limits, decode, premultiply, size};

pub(crate) fn h(x: u32, y: u32, k: u32) -> u32 {
    (x * 4099 + y * 1931 + k * 7919 + x * y * 13 + 977) & 0xffff
}

pub(crate) fn pal(i: u32) -> [u8; 3] {
    [((i * 29 + 3) & 255) as u8, ((i * 71 + 5) & 255) as u8, ((i * 113 + 7) & 255) as u8]
}

/// Every fixture in a directory under tests/fixtures, by name.
pub(crate) fn fixtures(dir: &str) -> Vec<(String, Vec<u8>)> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(dir);
    let mut all: Vec<_> = std::fs::read_dir(path)
        .expect("fixture directory")
        .map(|e| {
            let e = e.expect("fixture entry");
            (e.file_name().into_string().expect("utf-8 name"), std::fs::read(e.path()).expect("fixture"))
        })
        .collect();
    all.sort();
    all
}

/// Truncations at every length and a flipped bit at every byte must not panic; `fix` repairs checksums
/// after a flip so the damage reaches past them.
pub(crate) fn no_panic(bytes: &[u8], fix: fn(&mut [u8])) {
    for n in 0..bytes.len() {
        let _ = decode(&bytes[..n], Limits::default());
        let _ = size(&bytes[..n]);
    }
    for i in 0..bytes.len() {
        let mut b = bytes.to_vec();
        b[i] ^= 1 << (i % 8);
        fix(&mut b);
        let _ = decode(&b, Limits::default());
    }
}

fn expected(name: &str) -> (u32, u32, Vec<u8>) {
    let parts: Vec<&str> = name.trim_end_matches(".png").split('_').collect();
    let num = |p: &str| p[1..].parse::<u32>().expect("number");
    let (color, depth) = (num(parts[0]), num(parts[1]));
    let (w, ht) = parts[3].split_once('x').expect("size");
    let (w, ht): (u32, u32) = (w.parse().expect("width"), ht.parse().expect("height"));
    let trns = parts.get(4) == Some(&"t");
    let mask = (1u32 << depth) - 1;
    let to8 = |v: u32| match depth {
        16 => (v >> 8) as u8,
        8 => v as u8,
        _ => (v * 255 / mask) as u8,
    };
    let plen = if depth < 8 { 1 << depth } else { 200 };
    let mut out = Vec::new();
    for y in 0..ht {
        for x in 0..w {
            let s: Vec<u32> = (0..4).map(|k| h(x, y, k) & mask).collect();
            let key = |n: u32| trns && (0..n).all(|k| s[k as usize] == h(1, 0, k) & mask);
            let [r, g, b, a] = match color {
                0 => [to8(s[0]), to8(s[0]), to8(s[0]), if key(1) { 0 } else { 255 }],
                2 => [to8(s[0]), to8(s[1]), to8(s[2]), if key(3) { 0 } else { 255 }],
                3 if s[0] >= plen => [0, 0, 0, 255],
                3 => {
                    let [r, g, b] = pal(s[0]);
                    let a = if trns && s[0] < (plen / 2).max(1) { ((s[0] * 67 + 11) & 255) as u8 } else { 255 };
                    [r, g, b, a]
                }
                4 => [to8(s[0]), to8(s[0]), to8(s[0]), to8(s[1])],
                _ => [to8(s[0]), to8(s[1]), to8(s[2]), to8(s[3])],
            };
            out.extend_from_slice(&premultiply(r, g, b, a));
        }
    }
    (w, ht, out)
}

#[test]
fn every_color_type_depth_and_interlace_decodes_to_the_known_pixels() {
    let all = fixtures("png");
    assert!(all.len() >= 60, "{} fixtures", all.len());
    for (name, bytes) in &all {
        let (w, ht, want) = expected(name);
        assert_eq!(size(bytes), Ok((w, ht)), "{name}");
        let img = decode(bytes, Limits::default()).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!((img.width, img.height), (w, ht), "{name}");
        assert!(img.data == want, "{name}: pixels differ");
    }
}

#[test]
fn alpha_is_premultiplied() {
    let all = fixtures("png");
    let (_, bytes) = all.iter().find(|(n, _)| n == "c6_d8_i0_13x11.png").expect("fixture");
    let img = decode(bytes, Limits::default()).expect("decode");
    // pixel (0, 0) is stored as RGBA (209, 192, 175, 158)
    assert_eq!(img.data[..4], [108, 119, 129, 158]);
}

// the ends of the chunks that hold image data
fn idat_ends(b: &[u8]) -> Vec<usize> {
    let (mut at, mut ends) = (8, Vec::new());
    while at + 12 <= b.len() {
        let n = u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize;
        if &b[at + 4..at + 8] == b"IDAT" {
            ends.push(at + 12 + n);
        }
        at += 12 + n;
    }
    ends
}

/// A decode of a cut-short file: an error before any row, or rows matching the full image with the rest
/// transparent. Returns how many pixels differ from the full image.
pub(crate) fn check_partial(name: &str, n: usize, got: &Result<crate::Image, Error>, full: &crate::Image) -> usize {
    let img = match got {
        Ok(img) => img,
        Err(e) => panic!("{name} at {n}: {e:?}"),
    };
    assert_eq!((img.width, img.height), (full.width, full.height), "{name} at {n}");
    let (a, b) = (img.data.as_chunks::<4>().0, full.data.as_chunks::<4>().0);
    for (i, (p, q)) in a.iter().zip(b).enumerate() {
        assert!(p == q || *p == [0; 4], "{name} at {n}: pixel {i} is {p:?}, full image has {q:?}");
    }
    a.iter().zip(b).filter(|(p, q)| p != q).count()
}

#[test]
fn a_cut_short_file_gives_the_rows_so_far() {
    // a file shorter than the signature is not recognised as PNG at all
    const SIG: usize = 8;
    let mut partial = 0;
    for (name, bytes) in fixtures("png") {
        let full = decode(&bytes, Limits::default()).expect("full");
        // an error until the first row is in, then never again, with ever fewer pixels missing
        let first_ok = (0..bytes.len()).find(|&n| decode(&bytes[..n], Limits::default()).is_ok()).expect("some");
        assert!(first_ok > 33 + 12, "{name}: an image before its first IDAT, at {first_ok}");
        for n in SIG..first_ok {
            assert_eq!(decode(&bytes[..n], Limits::default()), Err(Error::Truncated), "{name} at {n}");
        }
        let mut missing = usize::MAX;
        for n in first_ok..bytes.len() {
            let got = decode(&bytes[..n], Limits::default());
            let m = check_partial(&name, n, &got, &full);
            assert!(m <= missing, "{name} at {n}: {m} pixels missing, {missing} before");
            missing = m;
            partial += usize::from(m > 0);
        }
        assert_eq!(missing, 0, "{name}: the full file less its last byte still decodes in full");
    }
    assert!(partial > 1000, "{partial} partial decodes");
}

pub(crate) fn fix_crcs(b: &mut [u8]) {
    let mut at = 8;
    while at + 12 <= b.len() {
        let n = u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize;
        let Some(end) = (at + 8).checked_add(n).filter(|&e| e + 4 <= b.len()) else {
            return;
        };
        let crc = crc32(CpuFeatures::portable(), &b[at + 4..end]);
        b[end..end + 4].copy_from_slice(&crc.to_be_bytes());
        at = end + 4;
    }
}

pub(crate) fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut c = (data.len() as u32).to_be_bytes().to_vec();
    c.extend_from_slice(kind);
    c.extend_from_slice(data);
    let crc = crc32(CpuFeatures::portable(), &c[4..]);
    c.extend_from_slice(&crc.to_be_bytes());
    c
}

pub(crate) fn png(w: u32, ht: u32, depth: u8, color: u8, body: &[u8]) -> Vec<u8> {
    let mut ihdr = w.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&ht.to_be_bytes());
    ihdr.extend_from_slice(&[depth, color, 0, 0, 0]);
    let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
    b.extend(chunk(b"IHDR", &ihdr));
    b.extend_from_slice(body);
    b.extend(chunk(b"IEND", &[]));
    b
}

#[test]
fn a_bad_crc_is_malformed() {
    let all = fixtures("png");
    let (_, bytes) = all.iter().find(|(n, _)| n == "c2_d8_i0_13x11.png").expect("fixture");
    let mut b = bytes.clone();
    b[32] ^= 1; // the IHDR CRC
    assert_eq!(size(&b), Err(Error::Malformed));
    let mut b = bytes.clone();
    let idat = idat_ends(&b)[0];
    b[idat - 1] ^= 0x80;
    assert_eq!(decode(&b, Limits::default()), Err(Error::Malformed));
}

#[test]
fn oversized_images_are_refused_before_their_data_is_read() {
    let wide = png(100_000, 1, 8, 0, &[]);
    assert_eq!(size(&wide), Ok((100_000, 1)));
    assert_eq!(decode(&wide, Limits::default()), Err(Error::TooLarge));
    assert_eq!(decode(&png(16384, 16384, 8, 6, &[]), Limits::default()), Err(Error::TooLarge));
    let all = fixtures("png");
    let (_, bytes) = all.iter().find(|(n, _)| n == "c2_d8_i0_13x11.png").expect("fixture");
    let small = Limits { max_side: 12, max_pixels: 1 << 20 };
    assert_eq!(decode(bytes, small), Err(Error::TooLarge));
    assert_eq!(decode(bytes, Limits { max_side: 13, max_pixels: 142 }), Err(Error::TooLarge));
    assert!(decode(bytes, Limits { max_side: 13, max_pixels: 143 }).is_ok());
}

#[test]
fn broken_image_data() {
    let bad = fixtures("bad");
    let get = |n: &str| &bad.iter().find(|(m, _)| m == n).expect("fixture").1;
    // ten million inflated bytes for a 1x1 image: read only as far as the image needs
    let bomb = decode(get("bomb.png"), Limits::default()).expect("bomb");
    assert_eq!(bomb.data, [0, 0, 0, 255]);
    // a zlib stream with two of the four rows: those two, the rest transparent
    let short = decode(get("short.png"), Limits::default()).expect("short");
    assert_eq!(short.data, [[0, 0, 0, 255]; 8].as_flattened().iter().chain(&[0; 32]).copied().collect::<Vec<_>>());
    // IEND before the image data is complete: an error or the rows so far, as much as the cut stream gives
    let full = crate::Image { width: 4, height: 4, data: [[0, 0, 0, 255]; 16].as_flattened().to_vec() };
    match decode(get("early_iend.png"), Limits::default()) {
        Err(e) => assert_eq!(e, Error::Malformed),
        got => _ = check_partial("early_iend", 0, &got, &full),
    }
    assert_eq!(decode(get("filter5.png"), Limits::default()), Err(Error::Malformed));
    // a palette image without its palette, and an unknown critical chunk
    let idat = chunk(b"IDAT", &[0x78, 0x01, 0x63, 0x60, 0x00, 0x00, 0x00, 0x02, 0x00, 0x01]);
    assert_eq!(decode(&png(1, 1, 8, 3, &idat), Limits::default()), Err(Error::Malformed));
    let mut body = chunk(b"QUUX", &[]);
    body.extend(&idat);
    assert_eq!(decode(&png(1, 1, 8, 0, &body), Limits::default()), Err(Error::Unsupported));
    assert_eq!(decode(&png(1, 1, 8, 0, &idat), Limits::default()).map(|i| i.data), Ok(vec![0, 0, 0, 255]));
    assert_eq!(decode(&png(1, 1, 3, 0, &idat), Limits::default()), Err(Error::Malformed));
    assert_eq!(decode(&png(1, 1, 8, 1, &idat), Limits::default()), Err(Error::Malformed));
}

#[test]
fn an_apng_gives_its_default_image() {
    let all = fixtures("png");
    let get = |n: &str| &all.iter().find(|(m, _)| m == n).expect("fixture").1;
    let plain = decode(get("c2_d8_i0_13x11.png"), Limits::default()).expect("plain");
    assert_eq!(decode(get("c2_d8_i0_13x11_apng.png"), Limits::default()), Ok(plain));
}

#[test]
fn no_input_panics() {
    for (_, bytes) in fixtures("png").iter().chain(&fixtures("bad")) {
        no_panic(bytes, fix_crcs);
    }
}
