//! VP8, the lossy bitstream (RFC 6386), key frames only, decoded to the pixels libwebp gives.

mod bmode;
mod bool;
mod filter;
mod header;
mod idct;
mod predict;
mod recon;
mod residual;
mod tables;
mod yuv;

use crate::Error;
use filter::Planes;
use recon::Frame;
use residual::Edge;

/// Width and height from the ten-byte key-frame header.
pub(crate) fn size(data: &[u8]) -> Result<(u32, u32), Error> {
    let h = data.get(..10).ok_or(Error::Truncated)?;
    let tag = u32::from(h[0]) | u32::from(h[1]) << 8 | u32::from(h[2]) << 16;
    // a key frame, a known profile, shown
    if tag & 1 != 0 || (tag >> 1) & 7 > 3 || (tag >> 4) & 1 == 0 || h[3..6] != [0x9d, 0x01, 0x2a] {
        return Err(Error::Malformed);
    }
    let w = u32::from(u16::from_le_bytes([h[6], h[7]]) & 0x3fff);
    let ht = u32::from(u16::from_le_bytes([h[8], h[9]]) & 0x3fff);
    if w == 0 || ht == 0 {
        return Err(Error::Malformed);
    }
    Ok((w, ht))
}

/// A decoded frame's YUV planes, to be written out as RGBA.
pub(crate) struct Decoded {
    frame: Frame,
    w: usize,
    h: usize,
}

impl Decoded {
    /// Straight RGBA, alpha opaque, into rows of `out` that start `stride` bytes apart.
    pub(crate) fn write_rgba(&self, out: &mut [u8], stride: usize) {
        let rows = yuv::Rows {
            y: &self.frame.y,
            u: &self.frame.u,
            v: &self.frame.v,
        };
        yuv::to_rgba(
            &rows,
            self.frame.ys,
            self.frame.uvs,
            (self.w, self.h),
            out,
            stride,
        );
    }
}

pub(crate) fn decode(data: &[u8]) -> Result<Decoded, Error> {
    let mut hdr = header::parse(data)?;
    let (w, h) = (hdr.width, hdr.height);
    let (mbw, mbh) = (w.div_ceil(16), h.div_ceil(16));
    let mut frame = Frame::new(mbw, mbh);
    let mut tops = vec![Edge::default(); mbw];
    // per macroblock: segment, predicted in 4x4 blocks, inner edges filtered
    let mut info = Vec::with_capacity(mbw * mbh);
    let nparts = hdr.parts.len();
    for my in 0..mbh {
        let mut left = Edge::default();
        for (mx, top) in tops.iter_mut().enumerate() {
            let mut mb = residual::modes(&mut hdr, top, &mut left);
            let part = &mut hdr.parts[my & (nparts - 1)];
            let q = &hdr.quant[mb.segment];
            residual::coeffs(part, &hdr.coeff_probs, q, &mut mb, top, &mut left);
            if part.eof {
                return Err(Error::Truncated);
            }
            let i4 = mb.i4.is_some();
            info.push((mb.segment, i4, i4 || (!mb.skip && mb.any_coeffs)));
            frame.macroblock(mx, my, &mb);
        }
        if hdr.modes.eof {
            return Err(Error::Truncated);
        }
    }
    if let Some((simple, strengths)) = &hdr.filter {
        let mut p = Planes {
            y: &mut frame.y,
            u: &mut frame.u,
            v: &mut frame.v,
            ys: frame.ys,
            uvs: frame.uvs,
        };
        for (i, &(seg, i4, inner)) in info.iter().enumerate() {
            filter::macroblock(
                &mut p,
                i % mbw,
                i / mbw,
                *simple,
                &strengths[seg][usize::from(i4)],
                inner,
            );
        }
    }
    Ok(Decoded { frame, w, h })
}

#[cfg(test)]
mod tests;
