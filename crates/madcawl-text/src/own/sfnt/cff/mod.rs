//! Cubic outlines from the `CFF ` and `CFF2` tables: the INDEXes, the Top and Private DICTs, the CharStrings
//! (Type 2), the local and global subroutines, and for CID-keyed and `CFF2` fonts the font DICTs and the
//! FDSelect that picks one per glyph. Located once when a face is added; outlines are read on request.
//!
//! `CFF2` outlines are those of the default instance: `blend` keeps its default values and drops the deltas.
//! The Top DICT's `FontMatrix` is not read: outlines are taken to be in the units `head` gives.

mod charstring;
#[cfg(test)]
pub(crate) mod tests;

use super::Bytes;
use super::glyf::OutlineSink;

/// Where an INDEX lies in the table: `count` objects, their offsets `off_size` bytes each from `offsets`, the
/// data of an object at offset `o` (1-based) from `data + o`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Index {
    pub count: u32,
    off_size: u8,
    offsets: usize,
    data: usize,
    /// The first byte after the INDEX.
    pub end: usize,
}

impl Index {
    fn offset(&self, b: Bytes, k: u32) -> Option<usize> {
        let at = self
            .offsets
            .checked_add(k as usize * self.off_size as usize)?;
        let mut v = 0usize;
        for i in 0..self.off_size as usize {
            v = (v << 8) | b.u8(at + i)? as usize;
        }
        Some(v)
    }

    /// The bytes of object `k`.
    pub fn get<'a>(&self, b: Bytes<'a>, k: u32) -> Option<Bytes<'a>> {
        if k >= self.count {
            return None;
        }
        let (a, z) = (self.offset(b, k)?, self.offset(b, k + 1)?);
        if a == 0 || z < a {
            return None;
        }
        b.slice(self.data.checked_add(a)?, z - a)
    }

    /// The number a subroutine call adds to its operand for this INDEX of subroutines.
    pub fn bias(&self) -> i32 {
        match self.count {
            0..1240 => 107,
            1240..33900 => 1131,
            _ => 32768,
        }
    }
}

/// The INDEX at `at`; `CFF2` counts are 32 bits.
pub(crate) fn index(b: Bytes, at: usize, cff2: bool) -> Option<Index> {
    let (count, head) = if cff2 {
        (b.u32(at)?, 4)
    } else {
        (b.u16(at)? as u32, 2)
    };
    let offsets = at.checked_add(head + 1)?;
    if count == 0 {
        return Some(Index {
            end: at + head,
            ..Index::default()
        });
    }
    let off_size = b.u8(at + head)?;
    if !(1..=4).contains(&off_size) {
        return None;
    }
    let table = (count as usize + 1).checked_mul(off_size as usize)?;
    let mut ix = Index {
        count,
        off_size,
        offsets,
        data: (offsets + table).checked_sub(1)?,
        end: 0,
    };
    ix.end = ix.data.checked_add(ix.offset(b, count)?)?;
    if ix.end > b.len() {
        return None;
    }
    Some(ix)
}

// the operands a DICT operator takes at most: CFF2's stack limit
const MAX_DICT_OPERANDS: usize = 513;

/// Calls `f` with each operator of the DICT `d` (an escaped one as 1200 + its second byte) and its integer
/// operands; a real operand reads as 0, as none of those read here is real.
fn dict(d: Bytes, mut f: impl FnMut(u16, &[i32])) -> Option<()> {
    let mut ops = Vec::new();
    let mut at = 0;
    while at < d.len() {
        let b0 = d.u8(at)?;
        at += 1;
        let v = match b0 {
            0..=27 => {
                let op = if b0 == 12 {
                    at += 1;
                    1200 + d.u8(at - 1)? as u16
                } else {
                    b0 as u16
                };
                f(op, &ops);
                ops.clear();
                continue;
            }
            28 => {
                at += 2;
                d.i16(at - 2)? as i32
            }
            29 => {
                at += 4;
                d.u32(at - 4)? as i32
            }
            30 => {
                // nibbles up to and including the one that is 0xf
                loop {
                    let n = d.u8(at)?;
                    at += 1;
                    if n & 0xF == 0xF || n >> 4 == 0xF {
                        break;
                    }
                }
                0
            }
            32..=246 => b0 as i32 - 139,
            247..=250 => {
                at += 1;
                (b0 as i32 - 247) * 256 + d.u8(at - 1)? as i32 + 108
            }
            251..=254 => {
                at += 1;
                -(b0 as i32 - 251) * 256 - d.u8(at - 1)? as i32 - 108
            }
            // reserved
            _ => return None,
        };
        if ops.len() >= MAX_DICT_OPERANDS {
            return None;
        }
        ops.push(v);
    }
    Some(())
}

/// What one font DICT (or the single Private DICT of a font that has no FDArray) gives its glyphs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct FontDict {
    pub subrs: Option<Index>,
    /// The `CFF2` variation data the glyphs' `blend` operators refer to unless they say otherwise.
    pub vsindex: u16,
}

// font DICTs read at most, and CFF2 item variation data
const MAX_FDS: u32 = 4096;
const MAX_VAR_DATA: u16 = 1024;

/// A located `CFF ` or `CFF2` table.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Cff {
    pub cff2: bool,
    pub charstrings: Index,
    pub gsubrs: Index,
    pub fds: Vec<FontDict>,
    /// Where FDSelect lies; without one every glyph has font DICT 0.
    fd_select: Option<usize>,
    /// For `CFF2`, how many regions each item variation data has: the deltas `blend` takes per value.
    pub regions: Vec<u16>,
}

// what the Top DICT says
#[derive(Default)]
struct Top {
    charstrings: Option<usize>,
    private: Option<(usize, usize)>,
    fd_array: Option<usize>,
    fd_select: Option<usize>,
    vstore: Option<usize>,
    type2: bool,
}

fn read_top(d: Bytes) -> Option<Top> {
    let mut t = Top {
        type2: true,
        ..Top::default()
    };
    let at = |v: &[i32], k: usize| v.get(k).and_then(|&x| usize::try_from(x).ok());
    dict(d, |op, v| match op {
        17 => t.charstrings = at(v, 0),
        18 => t.private = at(v, 0).zip(at(v, 1)),
        24 => t.vstore = at(v, 0),
        1206 => t.type2 = v.first() == Some(&2),
        1236 => t.fd_array = at(v, 0),
        1237 => t.fd_select = at(v, 0),
        _ => {}
    })?;
    Some(t)
}

// the Private DICT of `size` bytes at `off`, and the local subroutines it points to
fn private(b: Bytes, (size, off): (usize, usize), cff2: bool) -> Option<FontDict> {
    let d = b.slice(off, size)?;
    let mut subrs = None;
    let mut vsindex = 0;
    dict(d, |op, v| match op {
        19 => subrs = v.first().and_then(|&x| usize::try_from(x).ok()),
        22 => vsindex = v.first().map_or(0, |&x| x.clamp(0, u16::MAX as i32) as u16),
        _ => {}
    })?;
    let subrs = match subrs {
        Some(s) => Some(index(b, off.checked_add(s)?, cff2)?),
        None => None,
    };
    Some(FontDict { subrs, vsindex })
}

impl Cff {
    /// The table `b` located; `None` when it is malformed, or its charstrings are not Type 2.
    pub fn read(b: Bytes, cff2: bool) -> Option<Cff> {
        let major = b.u8(0)?;
        let hdr = b.u8(2)? as usize;
        let (top, gsubrs) = if cff2 {
            if major != 2 {
                return None;
            }
            let top = b.slice(hdr, b.u16(3)? as usize)?;
            (top, index(b, hdr + top.len(), true)?)
        } else {
            if major != 1 {
                return None;
            }
            let names = index(b, hdr, false)?;
            let tops = index(b, names.end, false)?;
            let strings = index(b, tops.end, false)?;
            (tops.get(b, 0)?, index(b, strings.end, false)?)
        };
        let t = read_top(top)?;
        if !t.type2 {
            return None;
        }
        let charstrings = index(b, t.charstrings?, cff2)?;
        let mut fds = Vec::new();
        if let Some(at) = t.fd_array {
            let array = index(b, at, cff2)?;
            for k in 0..array.count.min(MAX_FDS) {
                let mut p = None;
                dict(array.get(b, k)?, |op, v| {
                    if op == 18 {
                        p = v.first().zip(v.get(1)).and_then(|(&s, &o)| {
                            Some((usize::try_from(s).ok()?, usize::try_from(o).ok()?))
                        });
                    }
                })?;
                fds.push(match p {
                    Some(p) => private(b, p, cff2)?,
                    None => FontDict::default(),
                });
            }
        } else if cff2 {
            return None;
        } else {
            fds.push(match t.private {
                Some(p) => private(b, p, false)?,
                None => FontDict::default(),
            });
        }
        let regions = match t.vstore {
            Some(at) if cff2 => regions(b, at)?,
            _ => Vec::new(),
        };
        Some(Cff {
            cff2,
            charstrings,
            gsubrs,
            fds,
            fd_select: t.fd_select.filter(|_| t.fd_array.is_some()),
            regions,
        })
    }

    #[cfg(test)]
    pub fn num_glyphs(&self) -> u32 {
        self.charstrings.count
    }

    /// The font DICT of glyph `gid`.
    pub fn fd(&self, b: Bytes, gid: u32) -> Option<&FontDict> {
        let Some(at) = self.fd_select else {
            return self.fds.first();
        };
        let fd = match b.u8(at)? {
            0 => b.u8(at.checked_add(1 + gid as usize)?)? as usize,
            3 => ranges(b, at + 1, gid, false)?,
            4 if self.cff2 => ranges(b, at + 1, gid, true)?,
            _ => return None,
        };
        self.fds.get(fd)
    }

    /// Sends the outline of glyph `gid` (y up, font units) to `sink`; false when the charstring is malformed,
    /// asks for more than its limits allow, or uses a `seac` accent or the `random` operator, which are not
    /// read here (the contours sent before the fault stay sent).
    pub fn outline(&self, b: Bytes, gid: u32, sink: &mut dyn OutlineSink) -> bool {
        charstring::outline(self, b, gid, sink).is_some()
    }
}

// FDSelect format 3 (16-bit glyph ids, 8-bit font DICTs) or 4 (32-bit and 16-bit): the font DICT of the
// range holding `gid`, found by bisection
fn ranges(b: Bytes, at: usize, gid: u32, wide: bool) -> Option<usize> {
    let (n, first, size) = if wide {
        (b.u32(at)? as usize, at + 4, 6)
    } else {
        (b.u16(at)? as usize, at + 2, 3)
    };
    let start = |k: usize| -> Option<u32> {
        let p = first.checked_add(k.checked_mul(size)?)?;
        if wide {
            b.u32(p)
        } else {
            b.u16(p).map(u32::from)
        }
    };
    // the sentinel follows the last range
    if n == 0 || start(0)? > gid || gid >= start(n)? {
        return None;
    }
    let (mut lo, mut hi) = (0, n);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if start(mid)? <= gid {
            lo = mid
        } else {
            hi = mid
        }
    }
    let p = first + lo * size + if wide { 4 } else { 2 };
    if wide {
        b.u16(p).map(usize::from)
    } else {
        b.u8(p).map(usize::from)
    }
}

// the region count of each item variation data of the CFF2 variation store at `at`
fn regions(b: Bytes, at: usize) -> Option<Vec<u16>> {
    // the store follows its 16-bit length
    let store = at.checked_add(2)?;
    let count = b.u16(store + 6)?.min(MAX_VAR_DATA);
    let mut out = Vec::with_capacity(count as usize);
    for k in 0..count as usize {
        let data = store.checked_add(b.u32(store + 8 + 4 * k)? as usize)?;
        out.push(b.u16(data + 4)?);
    }
    Some(out)
}
