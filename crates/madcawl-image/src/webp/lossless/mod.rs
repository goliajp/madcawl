//! VP8L, the lossless bitstream (RFC 9649): transforms, colour cache, groups of prefix codes chosen by
//! an entropy image, and backward references.

mod bits;
mod huffman;
mod transform;

use crate::Error;
use bits::Bits;
use huffman::Code;
use transform::Transform;

const SIGNATURE: u8 = 0x2f;
const LITERALS: usize = 256;
const LENGTH_CODES: usize = 24;
const DIST_CODES: usize = 40;
const MAX_CACHE_BITS: u32 = 11;
/// The bytes the prefix-code tables of one image may take: a floor that every encoder's output fits
/// in (a group's tables are at most about 12 KB, and cwebp makes at most 2600 groups), plus some per
/// pixel, so a crafted file cannot claim gigabytes of tables for a small image.
const TABLE_FLOOR: usize = 32 << 20;
const TABLE_PER_PIXEL: usize = 1;

/// Distance codes 1 to 120 name nearby pixels: `dy << 4 | (8 - dx)`.
const CODE_TO_PLANE: [u8; 120] = [
    0x18, 0x07, 0x17, 0x19, 0x28, 0x06, 0x27, 0x29, 0x16, 0x1a, 0x26, 0x2a, 0x38, 0x05, 0x37, 0x39,
    0x15, 0x1b, 0x36, 0x3a, 0x25, 0x2b, 0x48, 0x04, 0x47, 0x49, 0x14, 0x1c, 0x35, 0x3b, 0x46, 0x4a,
    0x24, 0x2c, 0x58, 0x45, 0x4b, 0x34, 0x3c, 0x03, 0x57, 0x59, 0x13, 0x1d, 0x56, 0x5a, 0x23, 0x2d,
    0x44, 0x4c, 0x55, 0x5b, 0x33, 0x3d, 0x68, 0x02, 0x67, 0x69, 0x12, 0x1e, 0x66, 0x6a, 0x22, 0x2e,
    0x54, 0x5c, 0x43, 0x4d, 0x65, 0x6b, 0x32, 0x3e, 0x78, 0x01, 0x77, 0x79, 0x53, 0x5d, 0x11, 0x1f,
    0x64, 0x6c, 0x42, 0x4e, 0x76, 0x7a, 0x21, 0x2f, 0x75, 0x7b, 0x31, 0x3f, 0x63, 0x6d, 0x52, 0x5e,
    0x00, 0x74, 0x7c, 0x41, 0x4f, 0x10, 0x20, 0x62, 0x6e, 0x30, 0x73, 0x7d, 0x51, 0x5f, 0x40, 0x72,
    0x7e, 0x61, 0x6f, 0x50, 0x71, 0x7f, 0x60, 0x70,
];

/// Width and height from the five header bytes.
pub(super) fn size(data: &[u8]) -> Result<(u32, u32), Error> {
    let h = data.get(..5).ok_or(Error::Truncated)?;
    if h[0] != SIGNATURE || h[4] >> 5 != 0 {
        return Err(Error::Malformed);
    }
    let v = u32::from_le_bytes([h[1], h[2], h[3], h[4]]);
    Ok(((v & 0x3fff) + 1, ((v >> 14) & 0x3fff) + 1))
}

/// The pixels of a VP8L bitstream, ARGB words, row by row.
pub(super) fn decode(data: &[u8]) -> Result<(u32, u32, Vec<u32>), Error> {
    let (w, h) = size(data)?;
    let mut br = Bits::new(data);
    br.read(32)?;
    br.read(8)?;
    let px = image(&mut br, w as usize, h as usize)?;
    Ok((w, h, px))
}

/// An image stream without the header, as an ALPH chunk holds it: `w * h` ARGB words.
pub(super) fn decode_headless(data: &[u8], w: usize, h: usize) -> Result<Vec<u32>, Error> {
    image(&mut Bits::new(data), w, h)
}

// the main image: transforms, then the coded pixels, then the transforms undone in reverse order
fn image(br: &mut Bits, w: usize, h: usize) -> Result<Vec<u32>, Error> {
    let mut transforms: Vec<Transform> = Vec::new();
    let mut xsize = w;
    let mut seen = 0u32;
    while br.bit()? {
        let kind = br.read(2)?;
        if seen & (1 << kind) != 0 {
            return Err(Error::Malformed);
        }
        seen |= 1 << kind;
        let t = Transform::read(br, kind, xsize, h)?;
        xsize = t.coded_width(xsize);
        transforms.push(t);
    }
    let mut px = coded(br, xsize, h, true)?;
    for t in transforms.iter().rev() {
        px = t.undo(px, h);
    }
    Ok(px)
}

/// One of the sub-images (transform data, entropy image, palette), or the main image's coded pixels.
pub(crate) fn coded(br: &mut Bits, w: usize, h: usize, top: bool) -> Result<Vec<u32>, Error> {
    let cache_bits = if br.bit()? {
        let b = br.read(4)?;
        if !(1..=MAX_CACHE_BITS).contains(&b) {
            return Err(Error::Malformed);
        }
        b
    } else {
        0
    };
    let mut meta = Meta {
        bits: 0,
        xs: 1,
        image: Vec::new(),
    };
    let mut groups_max = 1usize;
    if top && br.bit()? {
        meta.bits = br.read(3)? + 2;
        meta.xs = sub_size(w, meta.bits);
        let ys = sub_size(h, meta.bits);
        meta.image = coded(br, meta.xs, ys, false)?;
        for p in &mut meta.image {
            *p = (*p >> 8) & 0xffff;
            groups_max = groups_max.max(*p as usize + 1);
        }
    }
    // only the groups the entropy image uses are kept, renumbered densely in their order
    let mut map = vec![u32::MAX; groups_max];
    if meta.image.is_empty() {
        map[0] = 0;
    }
    for &p in &meta.image {
        map[p as usize] = 0;
    }
    let mut used = 0u32;
    for m in map.iter_mut().filter(|m| **m == 0) {
        *m = used;
        used += 1;
    }
    for p in &mut meta.image {
        *p = map[*p as usize];
    }
    let cache_size = if cache_bits > 0 {
        1usize << cache_bits
    } else {
        0
    };
    let budget = TABLE_FLOOR + TABLE_PER_PIXEL * w * h;
    let groups = read_groups(br, &map, used as usize, cache_size, budget)?;
    pixels(br, w, h, &groups, &meta, cache_bits)
}

// every group is read, but only the used ones are kept, and their tables must fit in `budget` bytes
fn read_groups(
    br: &mut Bits,
    map: &[u32],
    used: usize,
    cache_size: usize,
    budget: usize,
) -> Result<Vec<Group>, Error> {
    let mut groups = Vec::with_capacity(used);
    let mut lens = Vec::new();
    let mut spent = 0usize;
    for &m in map {
        let g = Group::read(br, cache_size, &mut lens)?;
        if m != u32::MAX {
            spent += g.bytes();
            if spent > budget {
                return Err(Error::TooLarge);
            }
            groups.push(g);
        }
    }
    Ok(groups)
}

struct Meta {
    bits: u32,
    xs: usize,
    image: Vec<u32>,
}

struct Group {
    green: Code,
    red: Code,
    blue: Code,
    alpha: Code,
    dist: Code,
}

impl Group {
    fn bytes(&self) -> usize {
        [&self.green, &self.red, &self.blue, &self.alpha, &self.dist]
            .iter()
            .map(|c| c.bytes())
            .sum()
    }

    fn read(br: &mut Bits, cache_size: usize, lens: &mut Vec<u8>) -> Result<Group, Error> {
        Ok(Group {
            green: Code::read(br, LITERALS + LENGTH_CODES + cache_size, lens)?,
            red: Code::read(br, LITERALS, lens)?,
            blue: Code::read(br, LITERALS, lens)?,
            alpha: Code::read(br, LITERALS, lens)?,
            dist: Code::read(br, DIST_CODES, lens)?,
        })
    }
}

pub(crate) fn sub_size(n: usize, bits: u32) -> usize {
    (n + (1 << bits) - 1) >> bits
}

// the prefix-coded pixels, backward references and colour cache hits
fn pixels(
    br: &mut Bits,
    w: usize,
    h: usize,
    groups: &[Group],
    meta: &Meta,
    cache_bits: u32,
) -> Result<Vec<u32>, Error> {
    let total = w * h;
    let mut px = vec![0u32; total];
    let mut cache = vec![0u32; if cache_bits > 0 { 1 << cache_bits } else { 0 }];
    let shift = 32 - cache_bits;
    let mut cached = 0usize;
    let (mut x, mut y, mut pos) = (0usize, 0usize, 0usize);
    let group_at = |x: usize, y: usize| -> &Group {
        if meta.image.is_empty() {
            &groups[0]
        } else {
            &groups[meta.image[(y >> meta.bits) * meta.xs + (x >> meta.bits)] as usize]
        }
    };
    while pos < total {
        let g = group_at(x, y);
        let code = g.green.decode(br)? as usize;
        let n = if code < LITERALS {
            let r = u32::from(g.red.decode(br)?);
            let b = u32::from(g.blue.decode(br)?);
            let a = u32::from(g.alpha.decode(br)?);
            px[pos] = a << 24 | r << 16 | (code as u32) << 8 | b;
            1
        } else if code < LITERALS + LENGTH_CODES {
            let len = prefix_value((code - LITERALS) as u32, br)? as usize;
            let dcode = prefix_value(u32::from(g.dist.decode(br)?), br)?;
            let dist = plane_distance(w, dcode);
            if dist > pos || len > total - pos {
                return Err(Error::Malformed);
            }
            for i in pos..pos + len {
                px[i] = px[i - dist];
            }
            len
        } else {
            // every earlier pixel is in the cache already
            let key = code - LITERALS - LENGTH_CODES;
            px[pos] = *cache.get(key).ok_or(Error::Malformed)?;
            1
        };
        pos += n;
        x += n;
        while x >= w {
            x -= w;
            y += 1;
        }
        if cache_bits > 0 {
            while cached < pos {
                cache[(px[cached].wrapping_mul(0x1e35a7bd) >> shift) as usize] = px[cached];
                cached += 1;
            }
        }
    }
    Ok(px)
}

// lengths and distances share one prefix scheme: small values direct, larger ones a prefix and extra bits
fn prefix_value(sym: u32, br: &mut Bits) -> Result<u32, Error> {
    if sym < 4 {
        return Ok(sym + 1);
    }
    let extra = (sym - 2) >> 1;
    let offset = (2 + (sym & 1)) << extra;
    Ok(offset + br.read(extra)? + 1)
}

fn plane_distance(w: usize, code: u32) -> usize {
    if code > 120 {
        return (code - 120) as usize;
    }
    let c = CODE_TO_PLANE[code as usize - 1];
    let d = (c >> 4) as i64 * w as i64 + 8 - (c & 15) as i64;
    d.max(1) as usize
}

#[cfg(test)]
mod tests;
