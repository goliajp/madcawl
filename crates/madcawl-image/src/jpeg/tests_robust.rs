//! damaged data, table edge cases and the work budget, each checked against libjpeg-turbo 3.2.1: a hash
//! is FNV-1a of the BGRA pixels its `djpeg` writes for the same bytes (CMYK through libjpeg's CMYK output
//! and the c*k/255 conversion browsers apply)

use super::huffman::{Huffman, Spec};
use crate::Limits;

macro_rules! jpg {
    ($name:literal) => {
        include_bytes!(concat!("../../tests/fixtures/jpeg/", $name, ".jpg")).as_slice()
    };
}

fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |h, &c| (h ^ u64::from(c)).wrapping_mul(0x100000001b3))
}

fn hash(bytes: &[u8]) -> (u32, u32, u64) {
    let img = crate::decode(bytes, Limits::default()).unwrap_or_else(|e| panic!("{e:?}"));
    (img.width, img.height, fnv(&img.data))
}

fn spec(counts: &[u8]) -> Spec {
    let mut c = [0u8; 16];
    c[..counts.len()].copy_from_slice(counts);
    let total = counts.iter().map(|&n| usize::from(n)).sum();
    Spec {
        counts: c,
        values: (0..total).map(|v| v as u8).collect(),
    }
}

#[test]
fn overfull_code_counts_are_malformed() {
    for counts in [&[0, 5][..], &[3], &[2], &[1, 1, 1, 1, 1, 1, 1, 1, 1, 2], &[1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2]] {
        assert!(Huffman::new(&spec(counts), false).is_err(), "{counts:?}");
    }
    // the last code of length 10 is 1022, one short of all ones
    assert!(Huffman::new(&spec(&[1, 1, 1, 1, 1, 1, 1, 1, 1, 1]), false).is_ok());
    assert!(Huffman::new(&spec(&[0, 3]), false).is_ok());
    assert!(Huffman::new(&spec(&[0, 0, 0, 0, 17]), true).is_err(), "a DC symbol above 15");
    assert!(Huffman::new(&spec(&[0, 0, 0, 0, 16]), true).is_ok());
}

#[test]
fn a_table_no_scan_uses_is_not_checked() {
    // an AC table in slot 3 with three codes of length 1, before the frame
    let c444 = jpg!("c444");
    let mut b = c444[..2].to_vec();
    b.extend_from_slice(&[0xff, 0xc4, 0, 0x16, 0x13, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3]);
    b.extend_from_slice(&c444[2..]);
    assert_eq!(hash(&b), (53, 35, 0xea8e2659f84f9543));
}

/// The offsets of each DHT segment's count bytes and table class.
fn dht_counts(jpg: &[u8]) -> Vec<usize> {
    let mut at = Vec::new();
    let mut i = 2;
    while i + 4 <= jpg.len() && jpg[i] == 0xff && jpg[i + 1] != 0xda {
        let len = usize::from(u16::from_be_bytes([jpg[i + 2], jpg[i + 3]]));
        if jpg[i + 1] == 0xc4 {
            let mut t = i + 4;
            while t + 17 <= i + 2 + len {
                at.push(t + 1);
                t += 17 + jpg[t + 1..t + 17].iter().map(|&n| usize::from(n)).sum::<usize>();
            }
        }
        i += 2 + len;
    }
    at
}

#[test]
fn never_panics_on_mutated_huffman_counts() {
    let mut seed = 0x2545f4914f6cdd1du64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for jpg in [jpg!("c444"), jpg!("prog"), jpg!("restart"), jpg!("prog_restart"), jpg!("sips_gray"), jpg!("ycck")] {
        let tables = dht_counts(jpg);
        assert!(!tables.is_empty());
        for round in 0..400 {
            let mut b = jpg.to_vec();
            let at = tables[(next() % tables.len() as u64) as usize];
            let (i, j) = ((next() % 16) as usize, (next() % 16) as usize);
            if round % 2 == 0 {
                // any count: the segment's symbols no longer line up with its length
                b[at + i] = next() as u8;
            } else if b[at + i] > 0 {
                // one symbol moved to another length, the total kept: overfull and incomplete codes
                b[at + i] -= 1;
                b[at + j] = b[at + j].wrapping_add(1);
            }
            let _ = crate::decode(&b, Limits::default());
        }
    }
}

#[test]
fn damaged_restart_intervals_lose_only_themselves_as_in_libjpeg() {
    let r = jpg!("restart");
    // its RST0..RST4 markers are at 948, 1162, 1558, 1845 and 2048
    let cut = [&r[..1300], &r[1340..]].concat();
    let no_rst1 = [&r[..1162], &r[1164..]].concat();
    let mut rst1_as_rst0 = r.to_vec();
    rst1_as_rst0[1163] = 0xd0;
    let mut rst2_as_rst6 = r.to_vec();
    rst2_as_rst6[1559] = 0xd6;
    let p = jpg!("prog_restart");
    let prog_cut = [&p[..593], &p[598..]].concat();
    for (name, b, h) in [
        ("bytes cut inside interval 2", cut, 0xc7159c89099e8a0f),
        ("RST1 deleted: interval 2 reads empty", no_rst1, 0x785838e4075d9b63),
        ("RST0 where RST1 belongs: skipped to RST2", rst1_as_rst0, 0x785838e4075d9b63),
        ("RST6 where RST2 belongs: taken", rst2_as_rst6, 0xa7cbfaf8faf4e376),
        ("progressive AC scan cut inside an interval", prog_cut, 0xd99ba522d0260916),
    ] {
        assert_eq!(hash(&b), (53, 35, h), "{name}");
    }
}

/// An extra 0xff before every 0xff of the entropy-coded data: fill bytes before markers and `ff ff 00`
/// for each stuffed data byte, which libjpeg reads as one 0xff.
fn with_fill_bytes(jpg: &[u8]) -> Vec<u8> {
    let sos = jpg.windows(2).position(|w| w == [0xff, 0xda]).unwrap_or(0);
    let start = sos + 2 + usize::from(u16::from_be_bytes([jpg[sos + 2], jpg[sos + 3]]));
    let mut b = jpg[..start].to_vec();
    for &c in &jpg[start..jpg.len() - 2] {
        if c == 0xff {
            b.push(0xff);
        }
        b.push(c);
    }
    b.extend_from_slice(&jpg[jpg.len() - 2..]);
    b
}

#[test]
fn fill_bytes_before_a_stuffed_ff_or_a_marker_change_nothing() {
    assert_eq!(hash(&with_fill_bytes(jpg!("restart"))), (53, 35, 0xa7cbfaf8faf4e376));
    assert_eq!(hash(&with_fill_bytes(jpg!("c444"))), (53, 35, 0xea8e2659f84f9543));
}

#[test]
fn a_bad_code_without_restarts_reads_as_symbol_0_and_decoding_goes_on() {
    // ff 00 ff 00 ff 00 is a run of ones no table has; the hash is libjpeg-turbo's C code
    // (JSIMD_FORCENONE=1); its NEON inverse DCT wraps the out-of-range coefficients that follow
    // differently and gives 0x69864e64a8cac2e9
    let c = jpg!("c444");
    let b = [&c[..1000], &[0xff, 0, 0xff, 0, 0xff, 0][..], &c[1000..]].concat();
    assert_eq!(hash(&b), (53, 35, 0x5a707bd16bdee85c));
}

#[test]
fn adobe_cmyk_and_ycck_from_libjpeg_match_it() {
    // written by libjpeg from inverted CMYK samples, with its Adobe APP14 (transform 0 and 2); the YCCK
    // file samples Y and K 2x2 and the chroma 1x1
    assert_eq!(hash(jpg!("cmyk")), (53, 35, 0xee15e986e29a2699));
    assert_eq!(hash(jpg!("ycck")), (53, 35, 0xd458aec615d0f60c));
}

#[test]
fn tiny_and_unusual_sampling_matches_libjpeg() {
    // 4:2:0 too narrow for fancy upsampling (chroma 2 samples or fewer across) and just wide enough;
    // then Y sampled 3x2, 4x2, 2x3 and 1x4 over 1x1 (1x2 for the last) chroma
    for (jpg, size, h) in [
        (jpg!("s1x1"), (1, 1), 0x4d25077f9dcd5758),
        (jpg!("s2x5"), (2, 5), 0xd36a708dc4ebecf5),
        (jpg!("s3x7"), (3, 7), 0x3c1187169e463368),
        (jpg!("s5x2"), (5, 2), 0x3c96e3a55892afce),
        (jpg!("c321"), (53, 35), 0x6a2c59fbded876fd),
        (jpg!("c421"), (53, 35), 0x44730917e6b187f8),
        (jpg!("c231"), (53, 35), 0x3de054e7ee0711e5),
        (jpg!("c142"), (53, 35), 0x4efae0c4e675792f),
    ] {
        assert_eq!(hash(jpg), (size.0, size.1, h), "{size:?} {h:x}");
    }
}

#[test]
fn sixteen_bit_and_out_of_range_quantization_values_match_libjpeg() {
    // c444 with its tables rewritten as 16-bit: the same pixels
    assert_eq!(hash(jpg!("dqt16")), (53, 35, 0xea8e2659f84f9543));
    // and with values 0, 33000, 40000 and 65535, which libjpeg holds as signed 16-bit; the hash is its C
    // code's (NEON gives 0x2049aff41847f928)
    assert_eq!(hash(jpg!("dqt_extreme")), (53, 35, 0x10e916c2ccb4c28e));
}

#[test]
fn a_short_jfif_segment_does_not_count_as_jfif() {
    // crgb (components R, G, B) with its Adobe segment replaced by APP0 "JFIF": 14 bytes make it YCbCr,
    // 13 are ignored and the component ids make it RGB
    let rgb = jpg!("crgb");
    let app0 = |n: usize| {
        let mut b = vec![0xff, 0xd8, 0xff, 0xe0, 0, n as u8 + 2];
        b.extend_from_slice(&b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"[..n]);
        b.extend_from_slice(&rgb[18..]);
        b
    };
    assert_eq!(hash(&app0(14)), (53, 35, 0xd2dd00465332e6a1));
    assert_eq!(hash(&app0(13)), (53, 35, 0x7df8a417abc93e56));
}

#[test]
fn ac_refinement_scans_of_long_eob_runs_stop_at_the_work_budget() {
    // a 1024x1024 progressive gray frame and 2000 AC refinement scans of coefficients 1..63, each a single
    // EOB run over all 16384 blocks: 12 bytes that each cost 16384 * 63 coefficient visits
    let mut b = vec![0xff, 0xd8, 0xff, 0xdb, 0, 67, 0];
    b.extend_from_slice(&[1; 64]);
    b.extend_from_slice(&[0xff, 0xc2, 0, 11, 8, 4, 0, 4, 0, 1, 1, 0x11, 0]);
    // AC table 0: the one symbol 0xe0 (EOB run of 2^14 plus 14 bits) as code 0
    b.extend_from_slice(&[0xff, 0xc4, 0, 20, 0x10, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xe0]);
    for _ in 0..2000 {
        b.extend_from_slice(&[0xff, 0xda, 0, 8, 1, 1, 0, 1, 63, 0x10, 0, 0]);
    }
    b.extend_from_slice(&[0xff, 0xd9]);
    let (img, scans) = super::decode_counting(&b, Limits::default()).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!((img.width, img.height), (1024, 1024));
    let budget = 16384 * 640 + b.len() * 64;
    assert_eq!(scans, budget / (16384 * 63));
    assert!(scans < 20);
}

#[test]
fn many_scans_of_a_real_progressive_file_fit_the_budget() {
    // every scan of each progressive fixture is decoded (their hashes are checked elsewhere); here the
    // margin: the same scans repeated twice over still fit
    let prog = jpg!("prog");
    let sos = prog.windows(2).position(|w| w == [0xff, 0xda]).unwrap_or(0);
    let scans = &prog[sos..prog.len() - 2];
    let b = [&prog[..sos], scans, scans, scans, &[0xff, 0xd9][..]].concat();
    let (_, n) = super::decode_counting(&b, Limits::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let (_, once) = super::decode_counting(prog, Limits::default()).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(n, 3 * once);
}

