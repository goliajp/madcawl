//! The legacy `kern` table: horizontal pair kerning in format 0, in the Windows (version 0) and Apple
//! (version 1) headers.

use super::Slot;
use crate::own::sfnt::Bytes;

// subtables read from one table at most
const MAX_SUBTABLES: usize = 64;

/// Adds the kerning of each adjacent pair of `buf` to the advance of its first glyph.
pub(crate) fn pairs(kern: Bytes, buf: &mut [Slot]) {
    let Some(version) = kern.u16(0) else { return };
    // (offset of the first subtable, subtable count, whether the headers are Apple's)
    let (mut at, count, apple) = match version {
        0 => (4, kern.u16(2).unwrap_or(0) as usize, false),
        1 => (8, kern.u32(4).unwrap_or(0) as usize, true),
        _ => return,
    };
    for _ in 0..count.min(MAX_SUBTABLES) {
        let (len, format, usable, body) = if apple {
            let (Some(len), Some(cov)) = (kern.u32(at), kern.u16(at + 4)) else {
                return;
            };
            // vertical, cross-stream and variation subtables are not horizontal kerning
            (len as usize, cov & 0xFF, cov & 0xE000 == 0, at + 8)
        } else {
            let (Some(len), Some(cov)) = (kern.u16(at + 2), kern.u16(at + 4)) else {
                return;
            };
            // horizontal, not minimum values, not cross-stream
            (len as usize, cov >> 8, cov & 0x7 == 1, at + 6)
        };
        if format == 0
            && usable
            && let Some(sub) = kern.from(body)
        {
            format0(sub, buf);
        }
        if len == 0 {
            return;
        }
        at += len;
    }
}

fn format0(sub: Bytes, buf: &mut [Slot]) {
    let Some(n) = sub.u16(0) else { return };
    for i in 1..buf.len() {
        let key = (buf[i - 1].glyph as u32) << 16 | buf[i].glyph as u32;
        let (mut lo, mut hi) = (0, n as usize);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let Some(k) = sub.u32(8 + 6 * mid) else {
                return;
            };
            match k.cmp(&key) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => {
                    buf[i - 1].advance += sub.i16(8 + 6 * mid + 4).unwrap_or(0) as i32;
                    break;
                }
            }
        }
    }
}
