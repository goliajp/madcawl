//! Pair kerning from `GPOS` (pair adjustment, lookup type 2, formats 1 and 2, directly or through an
//! extension).

use super::{Gdef, Lookup, Slot, Work, class, coverage, next_unskipped};
use crate::own::sfnt::Bytes;

const PAIR: u16 = 2;
const EXTENSION: u16 = 9;

/// The parts of a value record read here, in font units.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Value {
    x_placement: i16,
    y_placement: i16,
    x_advance: i16,
}

// the value record of `format` at `at`
fn value(b: Bytes, at: usize, format: u16) -> Option<Value> {
    let mut v = Value::default();
    let mut p = at;
    let mut field = |bit: u16| -> Option<i16> {
        if format & bit == 0 {
            return Some(0);
        }
        p += 2;
        b.i16(p - 2)
    };
    v.x_placement = field(1)?;
    v.y_placement = field(2)?;
    v.x_advance = field(4)?;
    Some(v)
}

fn size(format: u16) -> usize {
    2 * (format & 0xFF).count_ones() as usize
}

fn apply(s: &mut Slot, v: Value) {
    s.dx += v.x_placement as i32;
    s.dy += v.y_placement as i32;
    s.advance += v.x_advance as i32;
}

/// Applies the pair adjustment lookups `lookups` of `gpos` to `buf`, in order, until `work` runs out.
pub(crate) fn pairs(gpos: Bytes, gdef: Gdef, lookups: &[u16], buf: &mut [Slot], work: &mut Work) {
    for &index in lookups {
        let Some(lookup) = Lookup::get(gpos, index, EXTENSION) else {
            continue;
        };
        if lookup.kind != PAIR {
            continue;
        }
        work.lookup(&lookup);
        let mut i = 0;
        while i < buf.len() {
            if gdef.skips(lookup.flag, buf[i].glyph) {
                i += 1;
                continue;
            }
            let Some(j) = next_unskipped(buf, gdef, lookup.flag, i) else {
                break;
            };
            let (a, b) = (buf[i].glyph, buf[j].glyph);
            let mut hit = None;
            for sub in lookup.subtables() {
                if !work.take() {
                    return;
                }
                hit = sub.and_then(|sub| pair(sub, a, b));
                if hit.is_some() {
                    break;
                }
            }
            match hit {
                Some((v1, v2, second)) => {
                    apply(&mut buf[i], v1);
                    apply(&mut buf[j], v2);
                    // a pair that adjusts its second glyph also consumes it
                    i = if second { j + 1 } else { j };
                }
                None => i = j,
            }
        }
    }
}

// the adjustments of the pair (a, b) in one subtable, and whether its second value format is not empty
fn pair(sub: Bytes, a: u16, b: u16) -> Option<(Value, Value, bool)> {
    let k = coverage(sub.from(sub.u16(2)? as usize)?, a)?;
    let (f1, f2) = (sub.u16(4)?, sub.u16(6)?);
    let (s1, s2) = (size(f1), size(f2));
    let at = match sub.u16(0)? {
        1 => {
            if k >= sub.u16(8)? {
                return None;
            }
            let set = sub.from(sub.u16(10 + 2 * k as usize)? as usize)?;
            let rec = 2 + s1 + s2;
            let (mut lo, mut hi) = (0, set.u16(0)? as usize);
            let found = loop {
                if lo >= hi {
                    return None;
                }
                let mid = (lo + hi) / 2;
                let g = set.u16(2 + rec * mid)?;
                match g.cmp(&b) {
                    std::cmp::Ordering::Less => lo = mid + 1,
                    std::cmp::Ordering::Greater => hi = mid,
                    std::cmp::Ordering::Equal => break mid,
                }
            };
            return Some((
                value(set, 2 + rec * found + 2, f1)?,
                value(set, 2 + rec * found + 2 + s1, f2)?,
                f2 != 0,
            ));
        }
        2 => {
            let c1 = class(sub.from(sub.u16(8)? as usize)?, a);
            let c2 = class(sub.from(sub.u16(10)? as usize)?, b);
            let (n1, n2) = (sub.u16(12)?, sub.u16(14)?);
            if c1 >= n1 || c2 >= n2 {
                return None;
            }
            16 + (c1 as usize * n2 as usize + c2 as usize) * (s1 + s2)
        }
        _ => return None,
    };
    Some((value(sub, at, f1)?, value(sub, at + s1, f2)?, f2 != 0))
}
