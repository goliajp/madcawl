//! The inverse transforms in RFC 6386's integer form (section 14.3 and 14.4), as libwebp computes them.

/// The second-order (Walsh-Hadamard) transform: sixteen DC values to the first coefficient of each
/// luma block.
pub(super) fn wht(input: &[i16; 16], out: &mut [i16; 384]) {
    let mut tmp = [0i32; 16];
    for i in 0..4 {
        let a0 = i32::from(input[i]) + i32::from(input[12 + i]);
        let a1 = i32::from(input[4 + i]) + i32::from(input[8 + i]);
        let a2 = i32::from(input[4 + i]) - i32::from(input[8 + i]);
        let a3 = i32::from(input[i]) - i32::from(input[12 + i]);
        tmp[i] = a0 + a1;
        tmp[8 + i] = a0 - a1;
        tmp[4 + i] = a3 + a2;
        tmp[12 + i] = a3 - a2;
    }
    for i in 0..4 {
        let t = &tmp[i * 4..i * 4 + 4];
        let dc = t[0] + 3;
        let a0 = dc + t[3];
        let a1 = t[1] + t[2];
        let a2 = t[1] - t[2];
        let a3 = dc - t[3];
        let o = i * 64;
        out[o] = ((a0 + a1) >> 3) as i16;
        out[o + 16] = ((a3 + a2) >> 3) as i16;
        out[o + 32] = ((a0 - a1) >> 3) as i16;
        out[o + 48] = ((a3 - a2) >> 3) as i16;
    }
}

fn mul1(a: i32) -> i32 {
    ((a * 20091) >> 16) + a
}

fn mul2(a: i32) -> i32 {
    (a * 35468) >> 16
}

/// Adds a block's inverse DCT to the 4x4 pixels at `o` in `dst`, rows `stride` apart.
pub(super) fn add(input: &[i16], dst: &mut [u8], o: usize, stride: usize) {
    let mut tmp = [0i32; 16];
    for i in 0..4 {
        let x = |k: usize| i32::from(input[k + i]);
        let a = x(0) + x(8);
        let b = x(0) - x(8);
        let c = mul2(x(4)) - mul1(x(12));
        let d = mul1(x(4)) + mul2(x(12));
        tmp[i * 4] = a + d;
        tmp[i * 4 + 1] = b + c;
        tmp[i * 4 + 2] = b - c;
        tmp[i * 4 + 3] = a - d;
    }
    for i in 0..4 {
        let dc = tmp[i] + 4;
        let a = dc + tmp[8 + i];
        let b = dc - tmp[8 + i];
        let c = mul2(tmp[4 + i]) - mul1(tmp[12 + i]);
        let d = mul1(tmp[4 + i]) + mul2(tmp[12 + i]);
        let row = o + i * stride;
        for (k, v) in [a + d, b + c, b - c, a - d].into_iter().enumerate() {
            let p = &mut dst[row + k];
            *p = (i32::from(*p) + (v >> 3)).clamp(0, 255) as u8;
        }
    }
}
