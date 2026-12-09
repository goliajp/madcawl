//! The character map: choosing a Unicode subtable and mapping code points to glyphs (formats 0, 4, 6, 12, 13).

use super::Bytes;

/// The chosen subtable of a `cmap`: its offset within the table, and whether it is a symbol map.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Subtable {
    pub off: u32,
    pub symbol: bool,
    /// A Macintosh Roman map, indexed by Mac Roman bytes: only its ASCII half are Unicode code points.
    pub mac_roman: bool,
}

/// The best subtable for Unicode text: a full-repertoire map first, then a BMP map, then a symbol map, then a
/// Macintosh Roman one, then a many-to-one map (format 13, which last-resort fonts have); `None` when the table has none of a format read here.
pub(crate) fn choose(cmap: Bytes) -> Option<Subtable> {
    let count = cmap.u16(2)? as usize;
    let mut best: Option<(u8, Subtable)> = None;
    for k in 0..count.min(256) {
        let rec = 4 + 8 * k;
        let (Some(platform), Some(encoding), Some(off)) =
            (cmap.u16(rec), cmap.u16(rec + 2), cmap.u32(rec + 4))
        else {
            break;
        };
        let Some(format) = cmap.u16(off as usize) else {
            continue;
        };
        let rank = match (platform, encoding, format) {
            (3, 10, 12) | (0, 4 | 6, 12) => 6,
            (0, _, 12) => 5,
            (3, 1, 4) => 4,
            (0, _, 4 | 6) => 3,
            (3, 0, 4) => 2,
            (1, 0, 0 | 6) => 1,
            (0 | 3, _, 13) => 0,
            _ => continue,
        };
        if best.is_none_or(|(r, _)| rank > r) {
            let symbol = platform == 3 && encoding == 0;
            let mac_roman = platform == 1;
            best = Some((
                rank,
                Subtable {
                    off,
                    symbol,
                    mac_roman,
                },
            ));
        }
    }
    best.map(|(_, s)| s)
}

/// The glyph for code point `cp`, 0 when the map lacks it.
pub(crate) fn glyph(cmap: Bytes, sub: Subtable, cp: u32) -> u16 {
    if sub.mac_roman && cp >= 0x80 {
        return 0;
    }
    let Some(t) = cmap.from(sub.off as usize) else {
        return 0;
    };
    let g = lookup(t, cp);
    // symbol fonts map their characters at U+F000 up; text gives them at their Latin-1 code points
    if g == 0 && sub.symbol && cp <= 0xFF {
        return lookup(t, 0xF000 + cp);
    }
    g
}

fn lookup(t: Bytes, cp: u32) -> u16 {
    let g = match t.u16(0) {
        Some(0) => (cp < 256)
            .then(|| t.u8(6 + cp as usize).map(u16::from))
            .flatten(),
        Some(4) => format4(t, cp),
        Some(6) => format6(t, cp),
        Some(12) => format12(t, cp, true),
        Some(13) => format12(t, cp, false),
        _ => None,
    };
    g.unwrap_or(0)
}

fn format4(t: Bytes, cp: u32) -> Option<u16> {
    let c = u16::try_from(cp).ok()?;
    let seg2 = t.u16(6)? as usize;
    let (ends, starts) = (14, 16 + seg2);
    let (deltas, ranges) = (starts + seg2, starts + 2 * seg2);
    // the first segment whose end is at or past c
    let (mut lo, mut hi) = (0, seg2 / 2);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if t.u16(ends + 2 * mid)? < c {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    let s = lo;
    if s >= seg2 / 2 {
        return None;
    }
    let start = t.u16(starts + 2 * s)?;
    if c < start {
        return None;
    }
    let delta = t.u16(deltas + 2 * s)?;
    let at = ranges + 2 * s;
    let range = t.u16(at)? as usize;
    if range == 0 {
        return Some(c.wrapping_add(delta));
    }
    // idRangeOffset counts from its own position into the glyph array that follows
    let g = t.u16(at + range + 2 * (c - start) as usize)?;
    Some(if g == 0 { 0 } else { g.wrapping_add(delta) })
}

fn format6(t: Bytes, cp: u32) -> Option<u16> {
    let first = t.u16(6)? as u32;
    let count = t.u16(8)? as u32;
    let k = cp.checked_sub(first).filter(|&k| k < count)?;
    t.u16(10 + 2 * k as usize)
}

// format 13 has the same groups, mapping every character of a group to its one glyph
fn format12(t: Bytes, cp: u32, sequential: bool) -> Option<u16> {
    let n = t.u32(12)? as usize;
    // no more groups than the subtable holds
    let n = n.min(t.len().saturating_sub(16) / 12);
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let mid = (lo + hi) / 2;
        let g = 16 + 12 * mid;
        let (start, end) = (t.u32(g)?, t.u32(g + 4)?);
        if cp < start {
            hi = mid;
        } else if cp > end {
            lo = mid + 1;
        } else {
            let step = if sequential { cp - start } else { 0 };
            let id = t.u32(g + 8)?.checked_add(step)?;
            return u16::try_from(id).ok();
        }
    }
    None
}
