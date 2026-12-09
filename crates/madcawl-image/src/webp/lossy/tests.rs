use super::bool::BoolDecoder;
use super::residual::{BANDS, CAT_PROBS};
use super::tables::{AC_Q, COEFF_PROBS, COEFF_UPDATE_PROBS};
use crate::{Limits, decode};

// the boolean encoder of RFC 6386 section 7.3
struct Encoder {
    out: Vec<u8>,
    range: u32,
    bottom: u32,
    bit_count: i32,
}

impl Encoder {
    fn new() -> Encoder {
        Encoder {
            out: Vec::new(),
            range: 255,
            bottom: 0,
            bit_count: 24,
        }
    }

    fn carry(&mut self) {
        for b in self.out.iter_mut().rev() {
            if *b == 255 {
                *b = 0;
            } else {
                *b += 1;
                return;
            }
        }
    }

    fn put(&mut self, prob: u8, bit: bool) {
        let split = 1 + (((self.range - 1) * u32::from(prob)) >> 8);
        if bit {
            self.bottom = self.bottom.wrapping_add(split);
            self.range -= split;
        } else {
            self.range = split;
        }
        while self.range < 128 {
            self.range <<= 1;
            if self.bottom & (1 << 31) != 0 {
                self.carry();
            }
            self.bottom <<= 1;
            self.bit_count -= 1;
            if self.bit_count == 0 {
                self.out.push((self.bottom >> 24) as u8);
                self.bottom &= (1 << 24) - 1;
                self.bit_count = 8;
            }
        }
    }

    fn literal(&mut self, v: u32, n: u32) {
        for i in (0..n).rev() {
            self.put(128, (v >> i) & 1 != 0);
        }
    }

    fn finish(mut self) -> Vec<u8> {
        let c = self.bit_count;
        let mut v = self.bottom;
        if v & (1 << (32 - c)) != 0 {
            self.carry();
        }
        v <<= c & 7;
        for _ in 0..c >> 3 {
            v <<= 8;
        }
        for _ in 0..4 {
            self.out.push((v >> 24) as u8);
            v <<= 8;
        }
        self.out
    }
}

#[test]
fn the_test_encoder_round_trips() {
    let mut enc = Encoder::new();
    let mut seq = Vec::new();
    let mut x = 12345u32;
    for _ in 0..5000 {
        x = x.wrapping_mul(1103515245).wrapping_add(12345);
        let prob = (x >> 8) as u8 | 1;
        let bit = (x >> 20) % 256 >= u32::from(prob);
        enc.put(prob, bit);
        seq.push((prob, bit));
    }
    let data = enc.finish();
    let mut br = BoolDecoder::new(&data);
    for (i, &(prob, bit)) in seq.iter().enumerate() {
        assert_eq!(br.bit(prob), bit, "bit {i}");
    }
}

// the largest coefficient token, DCT_CAT6, read so that its dequantized value, wrapped to 16 bits as
// libwebp stores it, lands as far from zero as it can
fn extreme(q: i32) -> i32 {
    (67..=2114)
        .max_by_key(|v| ((v * q) as i16).unsigned_abs())
        .expect("a range")
}

// one block's tokens: every position from `first` holds `v` with the given signs
fn block(e: &mut Encoder, probs: &[[[u8; 11]; 3]; 8], ctx: usize, first: usize, v: i32) {
    let mut p = &probs[BANDS[first]][ctx];
    for n in first..16 {
        e.put(p[0], true);
        e.put(p[1], true);
        e.put(p[2], true);
        e.put(p[3], true);
        e.put(p[6], true);
        e.put(p[8], true);
        e.put(p[10], true);
        let extra = v - 67;
        for (k, &pr) in CAT_PROBS[3].iter().enumerate() {
            e.put(pr, (extra >> (10 - k)) & 1 != 0);
        }
        e.put(128, n % 3 == 0);
        p = &probs[BANDS[n + 1]][2];
    }
}

// a 16x16 key frame at quantizer index 127, predicted 16x16, whose every coefficient is a DCT_CAT6
// token chosen to dequantize to a value near the 16-bit limits, so the transforms see extreme input
fn extreme_frame() -> Vec<u8> {
    let mut e = Encoder::new();
    e.put(128, false); // colour space
    e.put(128, false); // clamping
    e.put(128, false); // no segments
    e.put(128, false); // normal filter
    e.literal(63, 6);
    e.literal(0, 3);
    e.put(128, false); // no filter deltas
    e.literal(0, 2); // one token partition
    e.literal(127, 7);
    for _ in 0..5 {
        e.put(128, false); // no quantizer deltas
    }
    e.put(128, false); // refresh entropy probabilities
    for p in COEFF_UPDATE_PROBS
        .as_flattened()
        .as_flattened()
        .as_flattened()
    {
        e.put(*p, false);
    }
    e.put(128, false); // no skip flag
    e.put(145, true); // 16x16 DC prediction
    e.put(156, false);
    e.put(163, false);
    e.put(142, false); // chroma DC prediction
    let first = e.finish();

    let ac = i32::from(AC_Q[127]);
    let y2_ac = ((ac * 155) / 100).max(8);
    let mut t = Encoder::new();
    // the second-order block first; each later block sees full neighbours only inside the macroblock
    block(&mut t, &COEFF_PROBS[1], 0, 0, extreme(y2_ac));
    for y in 0..4 {
        for x in 0..4 {
            block(
                &mut t,
                &COEFF_PROBS[0],
                usize::from(x > 0) + usize::from(y > 0),
                1,
                extreme(ac),
            );
        }
    }
    for _ in 0..2 {
        for y in 0..2 {
            for x in 0..2 {
                block(
                    &mut t,
                    &COEFF_PROBS[2],
                    usize::from(x > 0) + usize::from(y > 0),
                    0,
                    extreme(ac),
                );
            }
        }
    }
    let tokens = t.finish();

    let tag = 1 << 4 | (first.len() as u32) << 5;
    let mut vp8 = tag.to_le_bytes()[..3].to_vec();
    vp8.extend_from_slice(&[0x9d, 0x01, 0x2a, 16, 0, 16, 0]);
    vp8.extend_from_slice(&first);
    vp8.extend_from_slice(&tokens);
    let mut file = b"RIFF".to_vec();
    file.extend_from_slice(&(12 + vp8.len() as u32).to_le_bytes());
    file.extend_from_slice(b"WEBPVP8 ");
    file.extend_from_slice(&(vp8.len() as u32).to_le_bytes());
    file.extend_from_slice(&vp8);
    file
}

#[test]
fn extreme_coefficients_at_the_largest_quantizer_decode() {
    let img = decode(&extreme_frame(), Limits::default()).expect("decodes");
    assert_eq!(
        (img.width, img.height, img.data.len()),
        (16, 16, 16 * 16 * 4)
    );
}
