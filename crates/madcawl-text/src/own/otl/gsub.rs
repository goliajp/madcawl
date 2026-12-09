//! Standard ligatures from `GSUB` (ligature substitution, lookup type 4, directly or through an extension).

use super::{Gdef, Lookup, Slot, coverage, next_unskipped};
use crate::own::sfnt::Bytes;

const LIGATURE: u16 = 4;
const EXTENSION: u16 = 7;
// components of one ligature at most
const MAX_COMPONENTS: usize = 16;

/// Applies the ligature lookups `lookups` of `gsub` to `buf`, in order. A ligature takes the cluster of its
/// first component; glyphs the lookup passes over between components stay where they are.
pub(crate) fn ligatures(gsub: Bytes, gdef: Gdef, lookups: &[u16], buf: &mut Vec<Slot>) {
    for &index in lookups {
        let Some(lookup) = Lookup::get(gsub, index, EXTENSION) else {
            continue;
        };
        if lookup.kind != LIGATURE {
            continue;
        }
        let mut removed = false;
        let mut i = 0;
        while i < buf.len() {
            if !buf[i].removed && !gdef.skips(lookup.flag, buf[i].glyph) {
                for sub in lookup.subtables() {
                    if ligate(sub, gdef, lookup.flag, buf, i).is_some() {
                        removed = true;
                        break;
                    }
                }
            }
            i += 1;
        }
        // components leave the buffer once per lookup: removing each one as it is taken would move the rest
        // of the run every time
        if removed {
            buf.retain(|s| !s.removed);
        }
    }
}

// replaces the glyph at `i` by the first ligature of `sub` that the glyphs from `i` spell, marking the other
// components removed; `None` when none does
fn ligate(sub: Bytes, gdef: Gdef, flag: u16, buf: &mut [Slot], i: usize) -> Option<()> {
    if sub.u16(0)? != 1 {
        return None;
    }
    let cov = sub.from(sub.u16(2)? as usize)?;
    let k = coverage(cov, buf[i].glyph)?;
    if k >= sub.u16(4)? {
        return None;
    }
    let set = sub.from(sub.u16(6 + 2 * k as usize)? as usize)?;
    let mut at = [0usize; MAX_COMPONENTS];
    for l in 0..set.u16(0)? as usize {
        let Some(lig) = set.u16(2 + 2 * l).and_then(|o| set.from(o as usize)) else {
            continue;
        };
        let (Some(glyph), Some(count)) = (lig.u16(0), lig.u16(2)) else {
            continue;
        };
        let count = count as usize;
        if count == 0 || count > MAX_COMPONENTS {
            continue;
        }
        if spells(lig, gdef, flag, buf, i, &mut at[..count]) {
            buf[i].glyph = glyph;
            for &j in &at[1..count] {
                buf[j].removed = true;
            }
            return Some(());
        }
    }
    None
}

// whether the glyphs after `i` match the ligature's components; their indices go to `at[1..]`
fn spells(lig: Bytes, gdef: Gdef, flag: u16, buf: &[Slot], i: usize, at: &mut [usize]) -> bool {
    at[0] = i;
    for c in 1..at.len() {
        let Some(j) = next_unskipped(buf, gdef, flag, at[c - 1]) else {
            return false;
        };
        if lig.u16(4 + 2 * (c - 1)) != Some(buf[j].glyph) {
            return false;
        }
        at[c] = j;
    }
    true
}
