//! The key frame's first partition header: segments, loop filter, token partitions, quantizers and
//! coefficient probabilities (RFC 6386 sections 9.2 to 9.11).

use super::bool::BoolDecoder;
use super::tables::{AC_Q, COEFF_PROBS, COEFF_UPDATE_PROBS, DC_Q};
use crate::Error;

/// Dequantization steps of one segment: `[dc, ac]` for luma, the second-order luma block, and chroma.
#[derive(Clone, Copy, Default)]
pub(super) struct Quant {
    pub y1: [i32; 2],
    pub y2: [i32; 2],
    pub uv: [i32; 2],
}

/// The loop filter of one segment and block kind; `limit` 0 filters nothing.
#[derive(Clone, Copy, Default)]
pub(super) struct Strength {
    pub limit: i32,
    pub ilevel: i32,
    pub hev: i32,
}

pub(super) struct Header<'a> {
    pub width: usize,
    pub height: usize,
    /// The segment tree probabilities, when each macroblock names its segment.
    pub segment_probs: Option<[u8; 3]>,
    pub quant: [Quant; 4],
    /// `None` when the frame is not filtered; else simple or normal, and strengths by segment and by
    /// whether the macroblock is predicted in 4x4 blocks.
    pub filter: Option<(bool, [[Strength; 2]; 4])>,
    pub coeff_probs: [[[[u8; 11]; 3]; 8]; 4],
    pub skip_prob: Option<u8>,
    pub modes: BoolDecoder<'a>,
    pub parts: Vec<BoolDecoder<'a>>,
}

struct Segments {
    enabled: bool,
    absolute: bool,
    quant: [i32; 4],
    filter: [i32; 4],
}

pub(super) fn parse(data: &[u8]) -> Result<Header<'_>, Error> {
    let (width, height) = super::size(data)?;
    let tag = u32::from(data[0]) | u32::from(data[1]) << 8 | u32::from(data[2]) << 16;
    let first_len = (tag >> 5) as usize;
    let rest = &data[10..];
    let first = rest.get(..first_len).ok_or(Error::Truncated)?;
    let mut br = BoolDecoder::new(first);
    br.flag(); // colour space, only one is defined
    br.flag(); // clamping is always done
    let mut seg = Segments {
        enabled: br.flag(),
        absolute: true,
        quant: [0; 4],
        filter: [0; 4],
    };
    let mut segment_probs = None;
    if seg.enabled {
        let update_map = br.flag();
        if br.flag() {
            seg.absolute = br.flag();
            for q in &mut seg.quant {
                *q = if br.flag() { br.signed_literal(7) } else { 0 };
            }
            for f in &mut seg.filter {
                *f = if br.flag() { br.signed_literal(6) } else { 0 };
            }
        }
        if update_map {
            segment_probs = Some([0; 3].map(|_| if br.flag() { br.literal(8) as u8 } else { 255 }));
        }
    }
    let filter = filter_header(&mut br, &seg);
    let parts = partitions(&mut br, &rest[first_len..])?;
    let quant = quant_header(&mut br, &seg);
    br.flag(); // refresh entropy probabilities: there is no later frame
    let mut coeff_probs = COEFF_PROBS;
    for (t, ut) in coeff_probs.iter_mut().zip(&COEFF_UPDATE_PROBS) {
        for (b, ub) in t.iter_mut().zip(ut) {
            for (c, uc) in b.iter_mut().zip(ub) {
                for (p, &u) in c.iter_mut().zip(uc) {
                    if br.bit(u) {
                        *p = br.literal(8) as u8;
                    }
                }
            }
        }
    }
    let skip_prob = if br.flag() {
        Some(br.literal(8) as u8)
    } else {
        None
    };
    if br.eof {
        return Err(Error::Malformed);
    }
    Ok(Header {
        width: width as usize,
        height: height as usize,
        segment_probs,
        quant,
        filter,
        coeff_probs,
        skip_prob,
        modes: br,
        parts,
    })
}

fn filter_header(br: &mut BoolDecoder, seg: &Segments) -> Option<(bool, [[Strength; 2]; 4])> {
    let simple = br.flag();
    let level = br.literal(6) as i32;
    let sharpness = br.literal(3) as i32;
    let (mut ref_delta, mut mode_delta) = (0, 0);
    let use_deltas = br.flag();
    if use_deltas && br.flag() {
        // intra frames use only the first reference delta and the first mode delta (4x4 prediction)
        for i in 0..8 {
            if br.flag() {
                let d = br.signed_literal(6);
                match i {
                    0 => ref_delta = d,
                    4 => mode_delta = d,
                    _ => {}
                }
            }
        }
    }
    if level == 0 {
        return None;
    }
    let mut s = [[Strength::default(); 2]; 4];
    for (i, seg_s) in s.iter_mut().enumerate() {
        let mut base = level;
        if seg.enabled {
            base = seg.filter[i] + if seg.absolute { 0 } else { level };
        }
        for (i4, st) in seg_s.iter_mut().enumerate() {
            let mut l = base;
            if use_deltas {
                l += ref_delta + if i4 == 1 { mode_delta } else { 0 };
            }
            let l = l.clamp(0, 63);
            if l == 0 {
                continue;
            }
            let mut il = l;
            if sharpness > 0 {
                il >>= if sharpness > 4 { 2 } else { 1 };
                il = il.min(9 - sharpness);
            }
            let il = il.max(1);
            *st = Strength {
                limit: 2 * l + il,
                ilevel: il,
                hev: if l >= 40 {
                    2
                } else if l >= 15 {
                    1
                } else {
                    0
                },
            };
        }
    }
    Some((simple, s))
}

// the token partitions after the first: all but the last are sized by three-byte lengths up front,
// the last takes what remains; a stated size past the end is cut to it, as libwebp does
fn partitions<'a>(br: &mut BoolDecoder, data: &'a [u8]) -> Result<Vec<BoolDecoder<'a>>, Error> {
    let n = 1usize << br.literal(2);
    let sizes = data.get(..3 * (n - 1)).ok_or(Error::Truncated)?;
    let mut rest = &data[3 * (n - 1)..];
    let mut parts = Vec::with_capacity(n);
    for s in sizes.as_chunks::<3>().0 {
        let len =
            (usize::from(s[0]) | usize::from(s[1]) << 8 | usize::from(s[2]) << 16).min(rest.len());
        let (p, r) = rest.split_at(len);
        parts.push(BoolDecoder::new(p));
        rest = r;
    }
    if rest.is_empty() {
        return Err(Error::Truncated);
    }
    parts.push(BoolDecoder::new(rest));
    Ok(parts)
}

fn quant_header(br: &mut BoolDecoder, seg: &Segments) -> [Quant; 4] {
    let base = br.literal(7) as i32;
    let mut d = [0i32; 5];
    for v in &mut d {
        *v = if br.flag() { br.signed_literal(4) } else { 0 };
    }
    let [y1_dc, y2_dc, y2_ac, uv_dc, uv_ac] = d;
    let dc = |q: i32| i32::from(DC_Q[q.clamp(0, 127) as usize]);
    let ac = |q: i32| i32::from(AC_Q[q.clamp(0, 127) as usize]);
    let mut out = [Quant::default(); 4];
    for (i, m) in out.iter_mut().enumerate() {
        let q = if seg.enabled {
            seg.quant[i] + if seg.absolute { 0 } else { base }
        } else {
            base
        };
        *m = Quant {
            y1: [dc(q + y1_dc), ac(q)],
            y2: [dc(q + y2_dc) * 2, ((ac(q + y2_ac) * 101581) >> 16).max(8)],
            uv: [
                i32::from(DC_Q[(q + uv_dc).clamp(0, 117) as usize]),
                ac(q + uv_ac),
            ],
        };
    }
    out
}
