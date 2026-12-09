use super::output::{Color, pixel};
use crate::{Error, Limits};

macro_rules! fixture {
    ($name:literal) => {
        (
            $name,
            include_bytes!(concat!("../../tests/fixtures/jpeg/", $name, ".jpg")).as_slice(),
            include_bytes!(concat!("../../tests/fixtures/jpeg/", $name, ".imageio.rgb")).as_slice(),
        )
    };
}

/// Each fixture is 53x35, made from the same synthetic picture by `sips` (ImageIO's encoder; it writes
/// restart intervals), `cjpeg` (other sampling factors, RGB) and `jpegtran` (lossless rewrites as
/// progressive and with restart intervals), all at their stated settings. `.imageio.rgb` is ImageIO's decode
/// of the same file (`sips -s format bmp`). The hash is FNV-1a of the BGRA pixels libjpeg-turbo 3.2.1's
/// `djpeg` gives with its defaults; then the largest per-channel difference from ImageIO and the mean
/// difference in thousandths, both measured between djpeg and ImageIO.
fn fixtures() -> [Fixture; 14] {
    let refs = [
        (fixture!("sips_q80"), 0xa7cbfaf8faf4e376, 76, 1300),
        (fixture!("sips_q100"), 0x0d005c51a9effba5, 3, 222),
        (fixture!("sips_gray"), 0xc22e730c6c8d738a, 1, 71),
        (fixture!("c444"), 0xea8e2659f84f9543, 21, 1453),
        (fixture!("c422"), 0xd841f3b8610c0f40, 20, 1647),
        (fixture!("c440"), 0xb02a1be9ae51d886, 89, 2272),
        (fixture!("c411"), 0x20314461bb332e3e, 59, 7228),
        (fixture!("codd"), 0x2e6312f8d6390ff4, 107, 6054),
        (fixture!("c311"), 0xa4134beb4981764a, 0, 0),
        (fixture!("crgb"), 0x7df8a417abc93e56, 2, 407),
        (fixture!("prog"), 0xa7cbfaf8faf4e376, 76, 1300),
        (fixture!("prog_gray"), 0xc22e730c6c8d738a, 1, 71),
        (fixture!("restart"), 0xa7cbfaf8faf4e376, 76, 1300),
        (fixture!("prog_restart"), 0xea8e2659f84f9543, 19, 1431),
    ];
    refs.map(|((n, jpg, rgb), h, max, mean)| (n, jpg, rgb, h, max, mean))
}

/// name, jpeg, ImageIO's pixels, libjpeg-turbo's hash, largest and mean distance to ImageIO
type Fixture = (&'static str, &'static [u8], &'static [u8], u64, u8, u64);

fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |h, &c| (h ^ u64::from(c)).wrapping_mul(0x100000001b3))
}

fn decode(bytes: &[u8]) -> Result<crate::Image, Error> {
    crate::decode(bytes, Limits::default())
}

#[test]
fn matches_libjpeg_turbo_exactly_and_imageio_within_its_distance() {
    for (name, jpg, imageio, hash, max, mean) in fixtures() {
        assert_eq!(crate::size(jpg), Ok((53, 35)), "{name}");
        let img = decode(jpg).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!((img.width, img.height), (53, 35), "{name}");
        let (mut worst, mut sum) = (0u8, 0u64);
        for (px, rgb) in img.data.as_chunks::<4>().0.iter().zip(imageio.as_chunks::<3>().0) {
            assert_eq!(px[3], 255);
            for (a, b) in [px[2], px[1], px[0]].iter().zip(rgb) {
                worst = worst.max(a.abs_diff(*b));
                sum += u64::from(a.abs_diff(*b));
            }
        }
        let mean_milli = sum * 1000 / imageio.len() as u64;
        eprintln!("{name}: vs ImageIO max {worst} mean {mean_milli}/1000, hash {:016x}", fnv(&img.data));
        assert_eq!(fnv(&img.data), hash, "{name} differs from libjpeg-turbo");
        assert!(worst <= max && mean_milli <= mean, "{name}: {worst} {mean_milli}");
    }
}

#[test]
fn extended_huffman_frames_decode_like_baseline() {
    let (_, jpg, _, hash, _, _) = fixtures()[3];
    let sof = jpg.windows(2).position(|w| w == [0xff, 0xc0]).unwrap_or(0);
    let mut ext = jpg.to_vec();
    ext[sof + 1] = 0xc1;
    assert_eq!(decode(&ext).map(|i| fnv(&i.data)), Ok(hash));
}

#[test]
fn refuses_arithmetic_twelve_bit_and_lossless() {
    for jpg in [
        include_bytes!("../../tests/fixtures/jpeg/arith.jpg").as_slice(),
        include_bytes!("../../tests/fixtures/jpeg/p12.jpg").as_slice(),
        include_bytes!("../../tests/fixtures/jpeg/lossless.jpg").as_slice(),
    ] {
        assert_eq!(crate::size(jpg), Ok((53, 35)));
        assert_eq!(decode(jpg), Err(Error::Unsupported));
    }
}

#[test]
fn a_file_cut_inside_its_scan_shows_gray_where_data_is_missing_as_libjpeg_does() {
    // hashes of djpeg's output for the same cut files, which it decodes with a warning
    let (_, q80, ..) = fixtures()[0];
    let (_, c444, ..) = fixtures()[3];
    for (jpg, hash) in [(&q80[..1400], 0xb20c139cd4f9b36a), (&c444[..1200], 0x5697407368af838b)] {
        let img = decode(jpg).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(img.data[img.data.len() - 4..], [128, 128, 128, 255]);
        assert_eq!(fnv(&img.data), hash);
    }
    let (_, prog, ..) = fixtures()[10];
    let img = decode(&prog[..prog.len() / 2]).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!((img.width, img.height), (53, 35));
}

#[test]
fn a_file_cut_before_its_first_scan_is_truncated() {
    for (name, jpg, ..) in fixtures() {
        let sos = jpg.windows(2).position(|w| w == [0xff, 0xda]).unwrap_or(0);
        for cut in [3, sos / 2, sos, sos + 5] {
            assert_eq!(decode(&jpg[..cut]), Err(Error::Truncated), "{name} cut at {cut}");
        }
        assert_eq!(crate::size(&jpg[..3]), Err(Error::Truncated));
    }
}

#[test]
fn converts_adobe_cmyk_and_ycck_as_browsers_do() {
    assert_eq!(pixel(Color::Cmyk, &[255, 255, 255, 255]), [255, 255, 255, 255]);
    assert_eq!(pixel(Color::Cmyk, &[200, 100, 50, 0]), [0, 0, 0, 255]);
    assert_eq!(pixel(Color::Cmyk, &[200, 100, 50, 128]), [25, 50, 100, 255]);
    // YCCK carries the inverted CMY as YCbCr: Y 0 is inverted cyan, magenta and yellow all 255, white
    assert_eq!(pixel(Color::Ycck, &[0, 128, 128, 255]), [255, 255, 255, 255]);
    assert_eq!(pixel(Color::Ycck, &[255, 128, 128, 255]), [0, 0, 0, 255]);
    assert_eq!(pixel(Color::Gray, &[77, 0, 0, 0]), [77, 77, 77, 255]);
}

#[test]
fn never_panics_on_cut_or_flipped_bytes() {
    let mut seed = 0x9e3779b97f4a7c15u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for (_, jpg, ..) in fixtures() {
        for cut in (0..jpg.len()).step_by(13) {
            let _ = decode(&jpg[..cut]);
            let _ = crate::size(&jpg[..cut]);
        }
        for _ in 0..300 {
            let mut b = jpg.to_vec();
            for _ in 0..1 + next() % 4 {
                let at = (next() % b.len() as u64) as usize;
                b[at] ^= 1 << (next() % 8);
            }
            let _ = decode(&b);
        }
    }
}

#[test]
fn many_empty_scans_end_within_the_work_budget() {
    let (_, prog, ..) = fixtures()[10];
    let sos = prog.windows(2).position(|w| w == [0xff, 0xda]).unwrap_or(0);
    let mut b = prog[..sos].to_vec();
    // a DC refinement scan of all three components with no data, repeated
    let scan = [0xff, 0xda, 0, 12, 3, 1, 0, 2, 0, 3, 0, 0, 0, 0x10];
    for _ in 0..200_000 {
        b.extend_from_slice(&scan);
    }
    b.extend_from_slice(&[0xff, 0xd9]);
    assert!(decode(&b).is_ok());
}
