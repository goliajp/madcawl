//! per-block huffman decoding, sequential and progressive, following libjpeg's jdhuff and jdphuff;
//! each returns false on a code its table does not have

use super::huffman::{Bits, Huffman};
use super::markers::NATURAL;

/// A whole block of a sequential scan.
pub(super) fn sequential(b: &mut Bits, dc: &Huffman, ac: &Huffman, pred: &mut i32, blk: &mut [i16; 64]) -> bool {
    *blk = [0; 64];
    let Some(s) = b.decode(dc) else { return false };
    *pred = pred.wrapping_add(b.receive_extend(u32::from(s)));
    blk[0] = *pred as i16;
    let mut k = 1;
    while k < 64 {
        let Some(rs) = b.decode(ac) else { return false };
        let (r, s) = (usize::from(rs >> 4), u32::from(rs & 15));
        if s != 0 {
            k += r;
            blk[NATURAL[k]] = b.receive_extend(s) as i16;
        } else if r == 15 {
            k += 15;
        } else {
            break;
        }
        k += 1;
    }
    true
}

/// The first scan of a block's DC coefficient.
pub(super) fn dc_first(b: &mut Bits, dc: &Huffman, pred: &mut i32, al: u8, blk: &mut [i16; 64]) -> bool {
    let Some(s) = b.decode(dc) else { return false };
    *pred = pred.wrapping_add(b.receive_extend(u32::from(s)));
    blk[0] = pred.wrapping_shl(u32::from(al)) as i16;
    true
}

/// A refinement scan of a block's DC coefficient: one more bit.
pub(super) fn dc_refine(b: &mut Bits, al: u8, blk: &mut [i16; 64]) {
    if b.bit() {
        blk[0] |= 1i16.wrapping_shl(u32::from(al));
    }
}

pub(super) struct Band {
    pub ss: usize,
    pub se: usize,
    pub al: u8,
}

/// The first scan of a band of AC coefficients; `eobrun` counts blocks still to skip.
pub(super) fn ac_first(b: &mut Bits, ac: &Huffman, band: &Band, eobrun: &mut u32, blk: &mut [i16; 64]) -> bool {
    if *eobrun > 0 {
        *eobrun -= 1;
        return true;
    }
    let mut k = band.ss;
    while k <= band.se {
        let Some(rs) = b.decode(ac) else { return false };
        let (r, s) = (u32::from(rs >> 4), u32::from(rs & 15));
        if s != 0 {
            k += r as usize;
            let v = b.receive_extend(s);
            blk[NATURAL[k]] = v.wrapping_shl(u32::from(band.al)) as i16;
        } else if r == 15 {
            k += 15;
        } else {
            *eobrun = (1 << r) + b.get(r) - 1;
            break;
        }
        k += 1;
    }
    true
}

/// One correction bit for a coefficient already nonzero.
fn correct(b: &mut Bits, c: &mut i16, p1: i16) {
    if b.bit() && *c & p1 == 0 {
        *c = if *c >= 0 { c.wrapping_add(p1) } else { c.wrapping_sub(p1) };
    }
}

/// A refinement scan of a band of AC coefficients.
pub(super) fn ac_refine(b: &mut Bits, ac: &Huffman, band: &Band, eobrun: &mut u32, blk: &mut [i16; 64]) -> bool {
    let p1 = 1i16.wrapping_shl(u32::from(band.al));
    let mut k = band.ss;
    if *eobrun == 0 {
        while k <= band.se {
            let Some(rs) = b.decode(ac) else { return false };
            let mut r = i32::from(rs >> 4);
            let mut s = 0i16;
            if rs & 15 != 0 {
                s = if b.bit() { p1 } else { p1.wrapping_neg() };
            } else if r != 15 {
                *eobrun = (1u32 << r) + b.get(r as u32);
                break;
            }
            // pass over r zero coefficients, correcting the nonzero ones on the way, to the new one
            while k <= band.se {
                let c = &mut blk[NATURAL[k]];
                if *c != 0 {
                    correct(b, c, p1);
                } else {
                    r -= 1;
                    if r < 0 {
                        break;
                    }
                }
                k += 1;
            }
            if s != 0 {
                blk[NATURAL[k]] = s;
            }
            k += 1;
        }
    }
    if *eobrun > 0 {
        while k <= band.se {
            let c = &mut blk[NATURAL[k]];
            if *c != 0 {
                correct(b, c, p1);
            }
            k += 1;
        }
        *eobrun -= 1;
    }
    true
}
