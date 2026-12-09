//! WebP: lossy (VP8), lossless (VP8L), alpha (ALPH), and the first frame of an animation.

mod alpha;
mod lossless;
mod lossy;
mod riff;

use crate::{Error, Image, Limits, premultiply};
use riff::Stream;

pub(crate) fn size(bytes: &[u8]) -> Result<(u32, u32), Error> {
    riff::size(bytes)
}

/// `decode` in the crate root has checked the canvas against the limits; a frame fits in its canvas.
///
/// The frame's pixels are premultiplied straight into the canvas. At the 64M-pixel limit the peak is
/// about 512 MiB for a lossless frame (its ARGB words and the canvas; the prefix-code tables, at most
/// 96 MiB, are gone by then) and about 416 MiB for a lossy one with alpha (the alpha plane, decoded
/// first, the YUV planes and the canvas).
pub(crate) fn decode(bytes: &[u8], _limits: Limits) -> Result<Image, Error> {
    let webp = riff::parse(bytes)?;
    let (cw, ch) = webp.canvas;
    let stride = cw as usize * 4;
    let at = webp.y as usize * stride + webp.x as usize * 4;
    // an animation's canvas starts transparent, so the first frame lands as it is, blended or not
    let canvas = || vec![0u8; stride * ch as usize];
    let data = match &webp.stream {
        Stream::Lossless(d) => {
            let (w, _, px) = lossless::decode(d)?;
            let mut data = canvas();
            for (y, src) in px.chunks_exact(w as usize).enumerate() {
                let row = &mut data[at + y * stride..][..src.len() * 4];
                for (d, &p) in row.as_chunks_mut::<4>().0.iter_mut().zip(src) {
                    *d = premultiply((p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8);
                }
            }
            data
        }
        Stream::Lossy { vp8, alpha: a } => {
            let (w, h) = lossy::size(vp8)?;
            let (w, h) = (w as usize, h as usize);
            let plane = a.map(|a| alpha::decode(a, w, h)).transpose()?;
            let frame = lossy::decode(vp8)?;
            let mut data = canvas();
            frame.write_rgba(&mut data[at..], stride);
            drop(frame);
            for y in 0..h {
                let row = &mut data[at + y * stride..][..w * 4];
                for (x, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let alpha = plane.as_ref().map_or(255, |a| a[y * w + x]);
                    *p = premultiply(p[0], p[1], p[2], alpha);
                }
            }
            data
        }
    };
    Ok(Image {
        width: cw,
        height: ch,
        data,
    })
}

#[cfg(test)]
mod tests;
