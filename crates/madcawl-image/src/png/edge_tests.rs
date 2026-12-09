//! Hand-built PNGs for the edges of the format: their image data is a stored (uncompressed) zlib stream, so
//! the expected pixels are written down directly.

use super::tests::{chunk, fixtures, png};
use crate::{Error, Limits, decode, premultiply};

// a zlib stream of one stored deflate block
fn zlib(raw: &[u8]) -> Vec<u8> {
    let n = raw.len() as u16;
    let mut z = vec![0x78, 0x01, 0x01];
    z.extend_from_slice(&n.to_le_bytes());
    z.extend_from_slice(&(!n).to_le_bytes());
    z.extend_from_slice(raw);
    let (mut a, mut b) = (1u32, 0u32);
    for &v in raw {
        a = (a + u32::from(v)) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    z
}

// a 1x4 8-bit gray image, rows 10, 20, 30, 40, each with filter 0
const GRAY_ROWS: [u8; 8] = [0, 10, 0, 20, 0, 30, 0, 40];

fn gray(v: u8) -> [u8; 4] {
    [v, v, v, 255]
}

#[test]
fn zero_length_idat_chunks_are_part_of_the_run() {
    let z = zlib(&GRAY_ROWS);
    let mut body = chunk(b"IDAT", &[]);
    body.extend(chunk(b"IDAT", &z[..9]));
    body.extend(chunk(b"IDAT", &[]));
    body.extend(chunk(b"IDAT", &z[9..]));
    let img = decode(&png(1, 4, 8, 0, &body), Limits::default()).expect("decode");
    assert_eq!(img.data, [gray(10), gray(20), gray(30), gray(40)].as_flattened());
}

#[test]
fn another_chunk_inside_the_idat_run_ends_the_image_data() {
    // as libpng: "not enough image data" once a chunk other than IDAT follows an unfinished IDAT run; the
    // IDAT after it is not read
    let z = zlib(&GRAY_ROWS);
    // header, block header and the first two rows
    let mut body = chunk(b"IDAT", &z[..11]);
    body.extend(chunk(b"tEXt", b"Comment\0between"));
    body.extend(chunk(b"IDAT", &z[11..]));
    let img = decode(&png(1, 4, 8, 0, &body), Limits::default()).expect("partial");
    assert_eq!(img.data, [gray(10), gray(20), [0; 4], [0; 4]].as_flattened());
    // the same with not one row before the other chunk
    let mut body = chunk(b"IDAT", &z[..8]);
    body.extend(chunk(b"tEXt", b"Comment\0between"));
    body.extend(chunk(b"IDAT", &z[8..]));
    assert_eq!(decode(&png(1, 4, 8, 0, &body), Limits::default()), Err(Error::Malformed));
}

#[test]
fn image_data_ending_early_gives_the_rows_so_far() {
    let z = zlib(&GRAY_ROWS);
    // IEND after two rows
    let img = decode(&png(1, 4, 8, 0, &chunk(b"IDAT", &z[..11])), Limits::default()).expect("partial");
    assert_eq!(img.data, [gray(10), gray(20), [0; 4], [0; 4]].as_flattened());
    // the file cut inside the IDAT, after three rows: the bytes so far count
    let b = png(1, 4, 8, 0, &chunk(b"IDAT", &z));
    let cut = 33 + 8 + 13;
    let img = decode(&b[..cut], Limits::default()).expect("partial");
    assert_eq!(img.data, [gray(10), gray(20), gray(30), [0; 4]].as_flattened());
    // cut before the first row is complete
    assert_eq!(decode(&b[..cut - 5], Limits::default()), Err(Error::Truncated));
    // cut inside IHDR
    assert_eq!(decode(&b[..20], Limits::default()), Err(Error::Truncated));
}

#[test]
fn a_gray_trns_key_is_masked_to_the_bit_depth() {
    // 2-bit gray, samples 0 1 2 3 in one row; the key 0x0101 is 1 at two bits, as libpng reads it
    let mut body = chunk(b"tRNS", &[1, 1]);
    body.extend(chunk(b"IDAT", &zlib(&[0, 0b0001_1011])));
    let img = decode(&png(4, 1, 2, 0, &body), Limits::default()).expect("decode");
    assert_eq!(img.data, [gray(0), [0; 4], gray(170), gray(255)].as_flattened());
}

#[test]
fn a_low_depth_palette_reads_indices_past_it_as_opaque_black_and_cuts_a_longer_trns() {
    // 2-bit indices 0 1 2 3 over a two-color palette; tRNS has four entries
    let mut body = chunk(b"PLTE", &[200, 100, 50, 10, 20, 30]);
    body.extend(chunk(b"tRNS", &[128, 0, 77, 66]));
    body.extend(chunk(b"IDAT", &zlib(&[0, 0b0001_1011])));
    let img = decode(&png(4, 1, 2, 3, &body), Limits::default()).expect("decode");
    let want = [premultiply(200, 100, 50, 128), [0; 4], [0, 0, 0, 255], [0, 0, 0, 255]];
    assert_eq!(img.data, want.as_flattened());
}

#[test]
fn an_ancillary_chunk_with_a_bad_crc_is_skipped_and_a_critical_one_is_fatal() {
    let all = fixtures("png");
    let get = |n: &str| all.iter().find(|(m, _)| m == n).expect("fixture").1.clone();
    for name in ["c0_d8_i0_13x11_t.png", "c3_d4_i0_13x11.png"] {
        let b = get(name);
        let full = decode(&b, Limits::default()).expect("full");
        // the first chunk after IHDR is gAMA, the next teXt: their CRCs end at 33 + 16 and 33 + 16 + 27
        assert_eq!(&b[37..41], b"gAMA");
        assert_eq!(&b[53..57], b"teXt");
        let mut bad = b.clone();
        bad[33 + 15] ^= 1;
        bad[33 + 16 + 26] ^= 1;
        assert_eq!(decode(&bad, Limits::default()).as_ref(), Ok(&full), "{name}");
    }
    // a gray image's tRNS with a bad CRC: as if it were absent
    let mut body = chunk(b"tRNS", &[0, 1]);
    let at = body.len() - 1;
    body[at] ^= 1;
    body.extend(chunk(b"IDAT", &zlib(&[0, 0b0001_1011])));
    let img = decode(&png(4, 1, 2, 0, &body), Limits::default()).expect("decode");
    assert_eq!(img.data, [gray(0), gray(85), gray(170), gray(255)].as_flattened());
    // PLTE is critical
    let mut body = chunk(b"PLTE", &[200, 100, 50]);
    let at = body.len() - 1;
    body[at] ^= 1;
    body.extend(chunk(b"IDAT", &zlib(&[0, 0])));
    assert_eq!(decode(&png(1, 1, 8, 3, &body), Limits::default()), Err(Error::Malformed));
}
