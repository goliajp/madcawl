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
pub(crate) fn decode(bytes: &[u8], _limits: Limits) -> Result<Image, Error> {
    let webp = riff::parse(bytes)?;
    let (cw, ch) = webp.canvas;
    let (w, rgba) = straight(&webp.stream)?;
    // an animation's canvas starts transparent, so the first frame lands as it is, blended or not
    let mut data = vec![0u8; cw as usize * ch as usize * 4];
    let row = w as usize * 4;
    for (y, src) in rgba.chunks_exact(row).enumerate() {
        let at = ((webp.y as usize + y) * cw as usize + webp.x as usize) * 4;
        for (d, s) in data[at..at + row]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(src.as_chunks::<4>().0)
        {
            *d = premultiply(s[0], s[1], s[2], s[3]);
        }
    }
    Ok(Image {
        width: cw,
        height: ch,
        data,
    })
}

// the stream's width and pixels as straight RGBA
fn straight(s: &Stream) -> Result<(u32, Vec<u8>), Error> {
    match s {
        Stream::Lossless(d) => {
            let (w, _, px) = lossless::decode(d)?;
            let rgba = px
                .iter()
                .flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8])
                .collect();
            Ok((w, rgba))
        }
        Stream::Lossy { vp8, alpha: a } => {
            let (w, h, mut rgba) = lossy::decode(vp8)?;
            if let Some(a) = a {
                let plane = alpha::decode(a, w as usize, h as usize)?;
                for (p, &v) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(&plane) {
                    p[3] = v;
                }
            }
            Ok((w, rgba))
        }
    }
}

#[cfg(test)]
mod tests;
