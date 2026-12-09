//! The OpenType layout tables, as far as simple shaping reads them: the script, feature and lookup lists
//! common to `GSUB` and `GPOS`, coverage and class tables, `GDEF` glyph classes, the standard ligatures of
//! `GSUB`, the pair kerning of `GPOS`, and the legacy `kern` table.

pub(crate) mod gpos;
pub(crate) mod gsub;
pub(crate) mod kern;

use super::sfnt::Bytes;

/// Lookups of one table at most that one feature applies: more is a malformed font.
const MAX_LOOKUPS: usize = 256;

/// The indices of the lookups that `feature` applies under `script` (falling back to `DFLT`, then `latn`),
/// in the default language system, sorted and without repeats, into `out`.
pub(crate) fn feature_lookups(table: Bytes, script: [u8; 4], feature: [u8; 4], out: &mut Vec<u16>) {
    out.clear();
    let (Some(scripts), Some(features)) = (offset16(table, 4), offset16(table, 6)) else {
        return;
    };
    let Some(sys) = [script, *b"DFLT", *b"latn"]
        .iter()
        .find_map(|&tag| default_lang_sys(scripts, tag))
    else {
        return;
    };
    let count = sys.u16(4).unwrap_or(0) as usize;
    for k in 0..count {
        let Some(fi) = sys.u16(6 + 2 * k) else { break };
        let rec = 2 + 6 * fi as usize;
        if features.u32(rec).map(u32::to_be_bytes) != Some(feature) {
            continue;
        }
        let Some(f) = features
            .u16(rec + 4)
            .and_then(|o| features.from(o as usize))
        else {
            continue;
        };
        let n = f.u16(2).unwrap_or(0) as usize;
        for j in 0..n {
            match f.u16(4 + 2 * j) {
                Some(l) if out.len() < MAX_LOOKUPS => out.push(l),
                _ => break,
            }
        }
    }
    out.sort_unstable();
    out.dedup();
}

fn default_lang_sys(scripts: Bytes, tag: [u8; 4]) -> Option<Bytes> {
    let n = scripts.u16(0)? as usize;
    let rec = (0..n).find(|&k| scripts.u32(2 + 6 * k).map(u32::to_be_bytes) == Some(tag))?;
    let script = scripts.from(scripts.u16(2 + 6 * rec + 4)? as usize)?;
    let off = script.u16(0)?;
    if off == 0 {
        return None;
    }
    script.from(off as usize)
}

fn offset16(b: Bytes, at: usize) -> Option<Bytes> {
    let off = b.u16(at)?;
    if off == 0 {
        return None;
    }
    b.from(off as usize)
}

/// A lookup: its type and flag, and its subtables, with extension subtables (`GSUB` 7, `GPOS` 9) resolved.
pub(crate) struct Lookup<'a> {
    pub kind: u16,
    pub flag: u16,
    table: Bytes<'a>,
    count: u16,
    extension: u16,
}

impl<'a> Lookup<'a> {
    /// Lookup `index` of the table's lookup list; `extension` is the table's extension lookup type.
    pub fn get(table: Bytes<'a>, index: u16, extension: u16) -> Option<Lookup<'a>> {
        let list = offset16(table, 8)?;
        if index >= list.u16(0)? {
            return None;
        }
        let l = list.from(list.u16(2 + 2 * index as usize)? as usize)?;
        let mut lookup = Lookup {
            kind: l.u16(0)?,
            flag: l.u16(2)?,
            count: l.u16(4)?,
            table: l,
            extension,
        };
        if lookup.kind == extension {
            // every subtable of an extension lookup names the same real type
            lookup.kind = lookup.raw(0).and_then(|s| s.u16(2)).unwrap_or(0);
        }
        Some(lookup)
    }

    fn raw(&self, k: u16) -> Option<Bytes<'a>> {
        self.table
            .from(self.table.u16(6 + 2 * k as usize)? as usize)
    }

    /// Every subtable slot the lookup lists, `None` for one that does not resolve: each costs the caller a
    /// unit of [`Work`] whether it resolves or not.
    pub fn subtables(&self) -> impl Iterator<Item = Option<Bytes<'a>>> + '_ {
        (0..self.count).map(move |k| {
            let s = self.raw(k)?;
            if s.u16(0)? == 1 && self.table.u16(0)? == self.extension {
                return s.from(s.u32(4)? as usize);
            }
            Some(s)
        })
    }

    /// Whether the flag asks for mark attachment classes or a mark filtering set, which are not read here: such
    /// a lookup passes over no marks it would not pass over without them.
    pub fn marks_unread(&self) -> bool {
        self.flag & (MARK_ATTACHMENT_TYPE | USE_MARK_FILTERING_SET) != 0
    }
}

/// The index of `glyph` in a coverage table, `None` when not covered.
pub(crate) fn coverage(c: Bytes, glyph: u16) -> Option<u16> {
    let n = c.u16(2)? as usize;
    match c.u16(0)? {
        1 => {
            let (mut lo, mut hi) = (0, n);
            while lo < hi {
                let mid = (lo + hi) / 2;
                let g = c.u16(4 + 2 * mid)?;
                match g.cmp(&glyph) {
                    std::cmp::Ordering::Less => lo = mid + 1,
                    std::cmp::Ordering::Greater => hi = mid,
                    std::cmp::Ordering::Equal => return u16::try_from(mid).ok(),
                }
            }
            None
        }
        2 => {
            let k = range_record(c, n, glyph)?;
            let (start, index) = (c.u16(4 + 6 * k)?, c.u16(4 + 6 * k + 4)?);
            index.checked_add(glyph - start)
        }
        _ => None,
    }
}

/// The class of `glyph` in a class definition table, 0 when not listed.
pub(crate) fn class(c: Bytes, glyph: u16) -> u16 {
    let r = match c.u16(0) {
        Some(1) => (|| {
            let (start, n) = (c.u16(2)?, c.u16(4)?);
            let k = glyph.checked_sub(start).filter(|&k| k < n)?;
            c.u16(6 + 2 * k as usize)
        })(),
        Some(2) => (|| {
            let n = c.u16(2)? as usize;
            let k = range_record(c, n, glyph)?;
            c.u16(4 + 6 * k + 4)
        })(),
        _ => None,
    };
    r.unwrap_or(0)
}

// the record of `n` (start, end, value) ranges from offset 4 that holds `glyph`
fn range_record(c: Bytes, n: usize, glyph: u16) -> Option<usize> {
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let mid = (lo + hi) / 2;
        let (start, end) = (c.u16(4 + 6 * mid)?, c.u16(4 + 6 * mid + 2)?);
        if glyph < start {
            hi = mid;
        } else if glyph > end {
            lo = mid + 1;
        } else {
            return Some(mid);
        }
    }
    None
}

/// The `GDEF` glyph classes, and which glyphs a lookup flag skips.
#[derive(Clone, Copy)]
pub(crate) struct Gdef<'a>(pub Bytes<'a>);

const IGNORE_BASE: u16 = 2;
const IGNORE_LIGATURES: u16 = 4;
const IGNORE_MARKS: u16 = 8;
const USE_MARK_FILTERING_SET: u16 = 0x10;
const MARK_ATTACHMENT_TYPE: u16 = 0xFF00;

impl Gdef<'_> {
    /// Whether a lookup with `flag` passes over `glyph`.
    pub fn skips(&self, flag: u16, glyph: u16) -> bool {
        if flag & (IGNORE_BASE | IGNORE_LIGATURES | IGNORE_MARKS) == 0 {
            return false;
        }
        let Some(classes) = offset16(self.0, 4) else {
            return false;
        };
        match class(classes, glyph) {
            1 => flag & IGNORE_BASE != 0,
            2 => flag & IGNORE_LIGATURES != 0,
            3 => flag & IGNORE_MARKS != 0,
            _ => false,
        }
    }
}

/// One glyph of a run being shaped, with its position adjustments in font units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Slot {
    pub glyph: u16,
    /// The code unit offset of the first character of the glyph's cluster.
    pub cluster: u32,
    pub advance: i32,
    pub dx: i32,
    pub dy: i32,
    /// Taken into a ligature, and dropped once the lookup is done.
    pub removed: bool,
}

/// The index of the next glyph after `i` that a lookup with `flag` does not pass over; glyphs a ligature
/// has taken in are passed over too.
pub(crate) fn next_unskipped(buf: &[Slot], gdef: Gdef, flag: u16, i: usize) -> Option<usize> {
    (i + 1..buf.len()).find(|&j| !buf[j].removed && !gdef.skips(flag, buf[j].glyph))
}

// units of work one run may spend in GSUB and GPOS together, per glyph and at least; the factor and floor of
// HarfBuzz's max_ops
const WORK_PER_GLYPH: u32 = 64;
const MIN_WORK: u32 = 16384;

/// The work left for laying out one run: a unit per subtable tried at a position and per ligature tried in a
/// set. A font whose counts and shared offsets would make each glyph cost billions of steps runs out, and the
/// lookups left are not applied.
pub(crate) struct Work {
    left: u32,
    /// Whether the run ran out.
    pub exhausted: bool,
    /// Lookups applied whose flag asks for mark attachment classes or a mark filtering set.
    pub marks_unread: u32,
}

impl Work {
    pub fn new(glyphs: usize) -> Work {
        let n = u32::try_from(glyphs).unwrap_or(u32::MAX);
        Work {
            left: n.saturating_mul(WORK_PER_GLYPH).max(MIN_WORK),
            exhausted: false,
            marks_unread: 0,
        }
    }

    /// Takes one unit; false once none is left.
    pub fn take(&mut self) -> bool {
        if self.left == 0 {
            self.exhausted = true;
            return false;
        }
        self.left -= 1;
        true
    }

    /// A lookup about to be applied.
    pub fn lookup(&mut self, lookup: &Lookup) {
        self.marks_unread += u32::from(lookup.marks_unread());
    }
}
