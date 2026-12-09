//! Intra predictors (RFC 6386 section 12) over a work buffer whose row above and column to the left
//! of the block hold its neighbours; written as libwebp writes them.

/// Row stride of the work buffers.
pub(super) const BPS: usize = 32;

fn avg3(a: u8, b: u8, c: u8) -> u8 {
    ((u16::from(a) + 2 * u16::from(b) + u16::from(c) + 2) >> 2) as u8
}

fn avg2(a: u8, b: u8) -> u8 {
    ((u16::from(a) + u16::from(b) + 1) >> 1) as u8
}

fn fill(d: &mut [u8], o: usize, size: usize, v: u8) {
    for y in 0..size {
        d[o + y * BPS..][..size].fill(v);
    }
}

/// The whole-block modes: DC (with the edges that exist), TrueMotion, vertical, horizontal; for the
/// 16x16 luma block and the 8x8 chroma blocks.
pub(super) fn block(d: &mut [u8], o: usize, size: usize, mode: u8, has_top: bool, has_left: bool) {
    let shift = size.trailing_zeros();
    match mode {
        super::residual::TM => true_motion(d, o, size),
        super::residual::VE => {
            for y in 0..size {
                d.copy_within(o - BPS..o - BPS + size, o + y * BPS);
            }
        }
        super::residual::HE => {
            for y in 0..size {
                let v = d[o + y * BPS - 1];
                d[o + y * BPS..][..size].fill(v);
            }
        }
        _ => {
            let top: u32 = (0..size).map(|i| u32::from(d[o - BPS + i])).sum();
            let left: u32 = (0..size).map(|i| u32::from(d[o + i * BPS - 1])).sum();
            let v = match (has_top, has_left) {
                (true, true) => (top + left + size as u32) >> (shift + 1),
                (true, false) => (top + (size as u32 >> 1)) >> shift,
                (false, true) => (left + (size as u32 >> 1)) >> shift,
                (false, false) => 0x80,
            };
            fill(d, o, size, v as u8);
        }
    }
}

fn true_motion(d: &mut [u8], o: usize, size: usize) {
    let tl = i32::from(d[o - BPS - 1]);
    for y in 0..size {
        let l = i32::from(d[o + y * BPS - 1]);
        for x in 0..size {
            let t = i32::from(d[o - BPS + x]);
            d[o + y * BPS + x] = (l + t - tl).clamp(0, 255) as u8;
        }
    }
}

/// One of the ten 4x4 luma modes.
pub(super) fn sub(d: &mut [u8], o: usize, mode: u8) {
    let at = |d: &[u8], x: isize, y: isize| d[(o as isize + x + y * BPS as isize) as usize];
    let top: [u8; 8] = std::array::from_fn(|i| at(d, i as isize, -1));
    let [a, b, c, dd, e, f, g, h] = top;
    let x = at(d, -1, -1);
    let [i, j, k, l] = [0, 1, 2, 3].map(|r| at(d, -1, r));
    let mut put = |px: usize, py: usize, v: u8| d[o + px + py * BPS] = v;
    match mode {
        0 => {
            let s: u32 = top[..4]
                .iter()
                .chain(&[i, j, k, l])
                .map(|&v| u32::from(v))
                .sum();
            fill(d, o, 4, ((s + 4) >> 3) as u8);
        }
        1 => true_motion(d, o, 4),
        2 => {
            let v = [avg3(x, a, b), avg3(a, b, c), avg3(b, c, dd), avg3(c, dd, e)];
            for r in 0..4 {
                d[o + r * BPS..][..4].copy_from_slice(&v);
            }
        }
        3 => {
            let v = [avg3(x, i, j), avg3(i, j, k), avg3(j, k, l), avg3(k, l, l)];
            for (r, &v) in v.iter().enumerate() {
                d[o + r * BPS..][..4].fill(v);
            }
        }
        4 => diagonal(&mut put, [l, k, j, i, x, a, b, c, dd], false),
        5 => {
            put(0, 0, avg2(x, a));
            put(1, 2, avg2(x, a));
            put(1, 0, avg2(a, b));
            put(2, 2, avg2(a, b));
            put(2, 0, avg2(b, c));
            put(3, 2, avg2(b, c));
            put(3, 0, avg2(c, dd));
            put(0, 3, avg3(k, j, i));
            put(0, 2, avg3(j, i, x));
            put(0, 1, avg3(i, x, a));
            put(1, 3, avg3(i, x, a));
            put(1, 1, avg3(x, a, b));
            put(2, 3, avg3(x, a, b));
            put(2, 1, avg3(a, b, c));
            put(3, 3, avg3(a, b, c));
            put(3, 1, avg3(b, c, dd));
        }
        6 => diagonal(&mut put, [a, b, c, dd, e, f, g, h, h], true),
        7 => {
            put(0, 0, avg2(a, b));
            put(1, 0, avg2(b, c));
            put(0, 2, avg2(b, c));
            put(2, 0, avg2(c, dd));
            put(1, 2, avg2(c, dd));
            put(3, 0, avg2(dd, e));
            put(2, 2, avg2(dd, e));
            put(0, 1, avg3(a, b, c));
            put(1, 1, avg3(b, c, dd));
            put(0, 3, avg3(b, c, dd));
            put(2, 1, avg3(c, dd, e));
            put(1, 3, avg3(c, dd, e));
            put(3, 1, avg3(dd, e, f));
            put(2, 3, avg3(dd, e, f));
            put(3, 2, avg3(e, f, g));
            put(3, 3, avg3(f, g, h));
        }
        8 => {
            put(0, 0, avg2(i, x));
            put(2, 1, avg2(i, x));
            put(0, 1, avg2(j, i));
            put(2, 2, avg2(j, i));
            put(0, 2, avg2(k, j));
            put(2, 3, avg2(k, j));
            put(0, 3, avg2(l, k));
            put(3, 0, avg3(a, b, c));
            put(2, 0, avg3(x, a, b));
            put(1, 0, avg3(i, x, a));
            put(3, 1, avg3(i, x, a));
            put(1, 1, avg3(j, i, x));
            put(3, 2, avg3(j, i, x));
            put(1, 2, avg3(k, j, i));
            put(3, 3, avg3(k, j, i));
            put(1, 3, avg3(l, k, j));
        }
        _ => {
            put(0, 0, avg2(i, j));
            put(2, 0, avg2(j, k));
            put(0, 1, avg2(j, k));
            put(2, 1, avg2(k, l));
            put(0, 2, avg2(k, l));
            put(1, 0, avg3(i, j, k));
            put(3, 0, avg3(j, k, l));
            put(1, 1, avg3(j, k, l));
            put(3, 1, avg3(k, l, l));
            put(1, 2, avg3(k, l, l));
            for (px, py) in [(3, 2), (2, 2), (0, 3), (1, 3), (2, 3), (3, 3)] {
                put(px, py, l);
            }
        }
    }
}

// down-right (anti-diagonals filled from the left column up through the top row) and down-left
// (from the top row); `e` is the edge in order, each output the average of three neighbours on it
fn diagonal(put: &mut impl FnMut(usize, usize, u8), e: [u8; 9], down_left: bool) {
    for py in 0..4 {
        for px in 0..4 {
            let v = if down_left {
                let s = px + py;
                avg3(e[s], e[s + 1], e[s + 2])
            } else {
                let s = 4 + px - py;
                avg3(e[s - 1], e[s], e[s + 1])
            };
            put(px, py, v);
        }
    }
}
