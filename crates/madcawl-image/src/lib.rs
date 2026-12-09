//! Image bytes to pixels, decoded here rather than through a platform decoder, so the same pixels come out
//! on every platform: PNG, JPEG (baseline and progressive), GIF (the first frame) and WebP (lossy, lossless,
//! with alpha). Integer arithmetic only where a result could differ between machines.
//!
//! `size` reads an image's natural size from its header without decoding it; `decode` gives its pixels,
//! premultiplied BGRA, top row first, the layout `madcawl-paint` draws. Both refuse an image larger than
//! `Limits` allows before allocating for it, and every decoder bounds its work by the input's length.

mod gif;
mod jpeg;
mod png;
mod webp;

/// The formats recognised by their first bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    Gif,
    Webp,
}

/// Decoded pixels: premultiplied BGRA, top row first, rows `width * 4` bytes long.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// What a decode may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The longest side.
    pub max_side: u32,
    /// The most pixels (width times height).
    pub max_pixels: u64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            max_side: 16384,
            max_pixels: 64 << 20,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Not one of the formats, or a feature of one that is not decoded here.
    Unsupported,
    /// The bytes break the format.
    Malformed,
    /// The bytes end before the image does.
    Truncated,
    /// Larger than `Limits` allows.
    TooLarge,
}

/// The format the first bytes name.
pub fn sniff(bytes: &[u8]) -> Option<Format> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(Format::Png)
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some(Format::Jpeg)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(Format::Gif)
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(Format::Webp)
    } else {
        None
    }
}

/// An image's natural size, width and height in pixels, from its header.
pub fn size(bytes: &[u8]) -> Result<(u32, u32), Error> {
    match sniff(bytes).ok_or(Error::Unsupported)? {
        Format::Png => png::size(bytes),
        Format::Jpeg => jpeg::size(bytes),
        Format::Gif => gif::size(bytes),
        Format::Webp => webp::size(bytes),
    }
}

/// An image's pixels.
pub fn decode(bytes: &[u8], limits: Limits) -> Result<Image, Error> {
    let (w, h) = size(bytes)?;
    check(w, h, limits)?;
    let img = match sniff(bytes).ok_or(Error::Unsupported)? {
        Format::Png => png::decode(bytes, limits)?,
        Format::Jpeg => jpeg::decode(bytes, limits)?,
        Format::Gif => gif::decode(bytes, limits)?,
        Format::Webp => webp::decode(bytes, limits)?,
    };
    debug_assert_eq!(img.data.len(), img.width as usize * img.height as usize * 4);
    Ok(img)
}

/// A size `limits` allows, and not empty.
pub(crate) fn check(w: u32, h: u32, limits: Limits) -> Result<(), Error> {
    if w == 0 || h == 0 {
        return Err(Error::Malformed);
    }
    let pixels = u64::from(w) * u64::from(h);
    if w > limits.max_side || h > limits.max_side || pixels > limits.max_pixels {
        return Err(Error::TooLarge);
    }
    // the BGRA buffer must be addressable: no allocation may exceed isize::MAX bytes
    match pixels.checked_mul(4).map(isize::try_from) {
        Some(Ok(_)) => Ok(()),
        _ => Err(Error::TooLarge),
    }
}

/// Straight RGBA to premultiplied BGRA, rounding as `(c * a + 127) / 255`.
pub(crate) fn premultiply(r: u8, g: u8, b: u8, a: u8) -> [u8; 4] {
    let m = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
    [m(b), m(g), m(r), a]
}

#[cfg(test)]
mod tests;
