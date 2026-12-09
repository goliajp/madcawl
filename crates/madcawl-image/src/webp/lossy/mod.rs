//! VP8, the lossy bitstream (RFC 6386), key frames only.

use crate::Error;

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

/// Width, height and straight RGBA pixels, alpha opaque.
pub(crate) fn decode(_data: &[u8]) -> Result<(u32, u32, Vec<u8>), Error> {
    Err(Error::Unsupported)
}
