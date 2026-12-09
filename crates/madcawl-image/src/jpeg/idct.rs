//! the integer inverse DCT of libjpeg's jidctint.c (the "islow" method), with its dequantization and its
//! range limiting, so samples match libjpeg-turbo's default output bit for bit

const CONST_BITS: u32 = 13;
const PASS1_BITS: u32 = 2;

const FIX_0_298631336: i64 = 2446;
const FIX_0_390180644: i64 = 3196;
const FIX_0_541196100: i64 = 4433;
const FIX_0_765366865: i64 = 6270;
const FIX_0_899976223: i64 = 7373;
const FIX_1_175875602: i64 = 9633;
const FIX_1_501321110: i64 = 12299;
const FIX_1_847759065: i64 = 15137;
const FIX_1_961570560: i64 = 16069;
const FIX_2_053119869: i64 = 16819;
const FIX_2_562915447: i64 = 20995;
const FIX_3_072711026: i64 = 25172;

fn descale(x: i64, n: u32) -> i64 {
    (x + (1 << (n - 1))) >> n
}

/// One 1-D pass over eight values; returns the eight outputs before descaling.
fn butterfly(v: [i64; 8]) -> [i64; 8] {
    let z1 = (v[2] + v[6]) * FIX_0_541196100;
    let tmp2 = z1 - v[6] * FIX_1_847759065;
    let tmp3 = z1 + v[2] * FIX_0_765366865;
    let tmp0 = (v[0] + v[4]) << CONST_BITS;
    let tmp1 = (v[0] - v[4]) << CONST_BITS;
    let (tmp10, tmp13, tmp11, tmp12) = (tmp0 + tmp3, tmp0 - tmp3, tmp1 + tmp2, tmp1 - tmp2);

    let (t0, t1, t2, t3) = (v[7], v[5], v[3], v[1]);
    let z1 = t0 + t3;
    let z2 = t1 + t2;
    let z3 = t0 + t2;
    let z4 = t1 + t3;
    let z5 = (z3 + z4) * FIX_1_175875602;
    let (t0, t1, t2, t3) = (
        t0 * FIX_0_298631336,
        t1 * FIX_2_053119869,
        t2 * FIX_3_072711026,
        t3 * FIX_1_501321110,
    );
    let z1 = -z1 * FIX_0_899976223;
    let z2 = -z2 * FIX_2_562915447;
    let z3 = -z3 * FIX_1_961570560 + z5;
    let z4 = -z4 * FIX_0_390180644 + z5;
    let (t0, t1, t2, t3) = (t0 + z1 + z3, t1 + z2 + z4, t2 + z2 + z3, t3 + z1 + z4);
    [
        tmp10 + t3,
        tmp11 + t2,
        tmp12 + t1,
        tmp13 + t0,
        tmp13 - t0,
        tmp12 - t1,
        tmp11 - t2,
        tmp10 - t3,
    ]
}

/// libjpeg's post-IDCT range limit: the value is taken modulo 1024 as a signed 10-bit number, then
/// clamped after adding the 128 level shift.
fn limit(x: i64) -> u8 {
    let m = (x & 1023) as i32;
    let s = if m >= 512 { m - 1024 } else { m };
    (s + 128).clamp(0, 255) as u8
}

/// Dequantizes and transforms one block into `out` (eight rows `stride` apart).
pub(super) fn idct(coef: &[i16; 64], quant: &[u16; 64], out: &mut [u8], stride: usize) {
    // libjpeg holds the quantization table in 16-bit signed integers and the workspace in `int`
    let mut ws = [0i32; 64];
    for col in 0..8 {
        let q = |r: usize| i64::from(coef[r * 8 + col]) * i64::from(quant[r * 8 + col] as i16);
        if (1..8).all(|r| coef[r * 8 + col] == 0) {
            let dc = (q(0) << PASS1_BITS) as i32;
            for r in 0..8 {
                ws[r * 8 + col] = dc;
            }
            continue;
        }
        let o = butterfly([q(0), q(1), q(2), q(3), q(4), q(5), q(6), q(7)]);
        for r in 0..8 {
            ws[r * 8 + col] = descale(o[r], CONST_BITS - PASS1_BITS) as i32;
        }
    }
    for row in 0..8 {
        let w = &ws[row * 8..row * 8 + 8];
        let dst = &mut out[row * stride..row * stride + 8];
        if w[1..].iter().all(|&x| x == 0) {
            dst.fill(limit(descale(i64::from(w[0]), PASS1_BITS + 3)));
            continue;
        }
        let o = butterfly([0, 1, 2, 3, 4, 5, 6, 7].map(|i| i64::from(w[i])));
        for (d, &x) in dst.iter_mut().zip(&o) {
            *d = limit(descale(x, CONST_BITS + PASS1_BITS + 3));
        }
    }
}
