//! huffman tables: the counts and symbols a DHT segment defines, and the lookup built from them when a
//! scan uses the table, as libjpeg builds its derived tables at the start of each scan

use crate::Error;

pub(super) const FAST_BITS: u32 = 9;

/// A table as DHT defines it; checked only when a scan uses it.
#[derive(Clone)]
pub(super) struct Spec {
    pub counts: [u8; 16],
    pub values: Vec<u8>,
}

pub(super) struct Huffman {
    /// indexed by the next 9 bits: `(length << 8) | symbol`, or 0 when the code is longer
    pub fast: [u16; 1 << FAST_BITS],
    /// the largest code of each length, -1 when there is none
    pub maxcode: [i32; 17],
    /// index of a length's first symbol minus its first code
    pub valoff: [i32; 17],
    /// padded with zeros, as libjpeg's table is, so any index masked to 8 bits is in range
    pub values: [u8; 256],
}

impl Huffman {
    /// Builds the canonical code, refusing a table whose codes overflow their length or that uses the
    /// all-ones code (as libjpeg's jpeg_make_d_derived_tbl does), and for a DC table a symbol above 15,
    /// the largest magnitude category.
    pub fn new(spec: &Spec, dc: bool) -> Result<Huffman, Error> {
        if dc && spec.values.iter().any(|&v| v > 15) {
            return Err(Error::Malformed);
        }
        let mut t = Huffman {
            fast: [0; 1 << FAST_BITS],
            maxcode: [-1; 17],
            valoff: [0; 17],
            values: [0; 256],
        };
        t.values[..spec.values.len()].copy_from_slice(&spec.values);
        let (mut code, mut k) = (0u32, 0usize);
        for len in 1..=16u32 {
            let n = u32::from(spec.counts[len as usize - 1]);
            if n > 0 && code + n >= 1 << len {
                return Err(Error::Malformed);
            }
            t.valoff[len as usize] = k as i32 - code as i32;
            for _ in 0..n {
                if len <= FAST_BITS {
                    let shift = FAST_BITS - len;
                    let first = (code << shift) as usize;
                    let entry = ((len as u16) << 8) | u16::from(t.values[k & 0xff]);
                    t.fast[first..first + (1 << shift)].fill(entry);
                }
                code += 1;
                k += 1;
            }
            if n > 0 {
                t.maxcode[len as usize] = code as i32 - 1;
            }
            code <<= 1;
        }
        Ok(t)
    }
}
