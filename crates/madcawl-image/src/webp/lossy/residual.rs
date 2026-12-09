//! Per-macroblock modes from the first partition and coefficient tokens from a token partition
//! (RFC 6386 sections 11 and 13).

use super::bmode::BMODE_PROBS;
use super::bool::BoolDecoder;
use super::header::{Header, Quant};

/// Intra modes, numbered as the mode probability tables index them.
pub(super) const DC: u8 = 0;
pub(super) const TM: u8 = 1;
pub(super) const VE: u8 = 2;
pub(super) const HE: u8 = 3;

const ZIGZAG: [usize; 16] = [0, 1, 4, 8, 5, 2, 3, 6, 9, 12, 13, 10, 7, 11, 14, 15];
pub(super) const BANDS: [usize; 17] = [0, 1, 2, 3, 6, 4, 5, 6, 6, 6, 6, 6, 6, 6, 6, 7, 0];
pub(super) const CAT_PROBS: [&[u8]; 4] = [
    &[173, 148, 140],
    &[176, 155, 140, 135],
    &[180, 157, 141, 134, 130],
    &[254, 254, 243, 230, 196, 177, 153, 140, 133, 130, 129],
];

pub(super) struct Mb {
    pub segment: usize,
    pub skip: bool,
    /// `Some` with the sixteen 4x4 modes in raster order, or `None` for one 16x16 mode.
    pub i4: Option<[u8; 16]>,
    pub ymode: u8,
    pub uvmode: u8,
    /// Dequantized coefficients: sixteen luma blocks, then four U, then four V, 16 each.
    pub coeffs: [i16; 384],
    pub any_coeffs: bool,
}

/// What the macroblocks above and to the left leave for the next: their bottom row or right column
/// of 4x4 modes, and which of their edge blocks had coefficients.
#[derive(Clone, Copy, Default)]
pub(super) struct Edge {
    pub modes: [u8; 4],
    pub y: [bool; 4],
    pub u: [bool; 2],
    pub v: [bool; 2],
    pub dc: bool,
}

pub(super) fn modes(hdr: &mut Header, top: &mut Edge, left: &mut Edge) -> Mb {
    let br = &mut hdr.modes;
    let segment = match hdr.segment_probs {
        Some(p) if !br.bit(p[0]) => usize::from(br.bit(p[1])),
        Some(p) => 2 + usize::from(br.bit(p[2])),
        None => 0,
    };
    let skip = hdr.skip_prob.is_some_and(|p| br.bit(p));
    let mut mb = Mb {
        segment,
        skip,
        i4: None,
        ymode: DC,
        uvmode: DC,
        coeffs: [0; 384],
        any_coeffs: false,
    };
    if br.bit(145) {
        mb.ymode = if br.bit(156) {
            if br.bit(128) { TM } else { HE }
        } else if br.bit(163) {
            VE
        } else {
            DC
        };
        top.modes = [mb.ymode; 4];
        left.modes = [mb.ymode; 4];
    } else {
        let mut m = [0u8; 16];
        for y in 0..4 {
            let mut l = left.modes[y];
            for x in 0..4 {
                l = bmode(br, &BMODE_PROBS[top.modes[x] as usize][l as usize]);
                top.modes[x] = l;
                m[y * 4 + x] = l;
            }
            left.modes[y] = l;
        }
        mb.i4 = Some(m);
    }
    mb.uvmode = if !br.bit(142) {
        DC
    } else if !br.bit(114) {
        VE
    } else if br.bit(183) {
        TM
    } else {
        HE
    };
    mb
}

fn bmode(br: &mut BoolDecoder, p: &[u8; 9]) -> u8 {
    if !br.bit(p[0]) {
        return 0;
    }
    if !br.bit(p[1]) {
        return 1;
    }
    if !br.bit(p[2]) {
        return 2;
    }
    if !br.bit(p[3]) {
        if !br.bit(p[4]) {
            3
        } else if !br.bit(p[5]) {
            4
        } else {
            5
        }
    } else if !br.bit(p[6]) {
        6
    } else if !br.bit(p[7]) {
        7
    } else if !br.bit(p[8]) {
        8
    } else {
        9
    }
}

/// Reads the macroblock's coefficients, updating the non-zero context of its neighbours.
pub(super) fn coeffs(
    br: &mut BoolDecoder,
    probs: &[[[[u8; 11]; 3]; 8]; 4],
    q: &Quant,
    mb: &mut Mb,
    top: &mut Edge,
    left: &mut Edge,
) {
    if mb.skip {
        top.y = [false; 4];
        left.y = [false; 4];
        top.u = [false; 2];
        left.u = [false; 2];
        top.v = [false; 2];
        left.v = [false; 2];
        if mb.i4.is_none() {
            top.dc = false;
            left.dc = false;
        }
        return;
    }
    let mut any = false;
    let (first, ytype) = if mb.i4.is_none() {
        let mut dc = [0i16; 16];
        let ctx = usize::from(top.dc) + usize::from(left.dc);
        let nz = tokens(br, &probs[1], ctx, q.y2, 0, &mut dc);
        top.dc = nz > 0;
        left.dc = nz > 0;
        super::idct::wht(&dc, &mut mb.coeffs);
        (1, 0)
    } else {
        (0, 3)
    };
    for y in 0..4 {
        for x in 0..4 {
            let ctx = usize::from(top.y[x]) + usize::from(left.y[y]);
            let b = &mut mb.coeffs[(y * 4 + x) * 16..][..16];
            let nz = tokens(br, &probs[ytype], ctx, q.y1, first, b);
            top.y[x] = nz > first;
            left.y[y] = nz > first;
            // as libwebp counts it, which decides whether inner edges are filtered
            any |= nz > 1 || b[0] != 0;
        }
    }
    for (plane, (t, l)) in [(&mut top.u, &mut left.u), (&mut top.v, &mut left.v)]
        .into_iter()
        .enumerate()
    {
        for y in 0..2 {
            for x in 0..2 {
                let ctx = usize::from(t[x]) + usize::from(l[y]);
                let b = &mut mb.coeffs[256 + plane * 64 + (y * 2 + x) * 16..][..16];
                let nz = tokens(br, &probs[2], ctx, q.uv, 0, b);
                t[x] = nz > 0;
                l[y] = nz > 0;
                any |= nz > 1 || b[0] != 0;
            }
        }
    }
    mb.any_coeffs = any;
}

// one block's tokens from position `n`; returns one past the last coefficient read, 0 if none
fn tokens(
    br: &mut BoolDecoder,
    probs: &[[[u8; 11]; 3]; 8],
    ctx: usize,
    dq: [i32; 2],
    mut n: usize,
    out: &mut [i16],
) -> usize {
    let mut p = &probs[BANDS[n]][ctx];
    while n < 16 {
        if !br.bit(p[0]) {
            return n;
        }
        while !br.bit(p[1]) {
            n += 1;
            if n == 16 {
                return 16;
            }
            p = &probs[BANDS[n]][0];
        }
        let v = if !br.bit(p[2]) {
            p = &probs[BANDS[n + 1]][1];
            1
        } else {
            let v = large(br, p);
            p = &probs[BANDS[n + 1]][2];
            v
        };
        let q = dq[usize::from(n > 0)];
        out[ZIGZAG[n]] = br.signed(v).wrapping_mul(q) as i16;
        n += 1;
    }
    16
}

fn large(br: &mut BoolDecoder, p: &[u8; 11]) -> i32 {
    if !br.bit(p[3]) {
        if !br.bit(p[4]) {
            2
        } else {
            3 + i32::from(br.bit(p[5]))
        }
    } else if !br.bit(p[6]) {
        if !br.bit(p[7]) {
            5 + i32::from(br.bit(159))
        } else {
            7 + 2 * i32::from(br.bit(165)) + i32::from(br.bit(145))
        }
    } else {
        let b1 = usize::from(br.bit(p[8]));
        let b0 = usize::from(br.bit(p[9 + b1]));
        let cat = 2 * b1 + b0;
        let v = CAT_PROBS[cat]
            .iter()
            .fold(0, |v, &pr| v + v + i32::from(br.bit(pr)));
        v + 3 + (8 << cat)
    }
}
