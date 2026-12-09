//! Canonical prefix codes as VP8L stores them: a lookup table for codes up to eight bits, and the
//! canonical walk for the rare longer ones.

use super::bits::Bits;
use crate::Error;

const MAX_LEN: usize = 15;
const ROOT_BITS: u32 = 8;
/// The order the code-length code's own lengths are stored in.
const LEN_CODE_ORDER: [usize; 19] = [
    17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
];

pub(crate) struct Code {
    /// Indexed by the next `root_bits` bits: `symbol << 4 | length`, length 0 when the code is longer.
    root: Vec<u32>,
    counts: [u16; MAX_LEN + 1],
    /// Symbols sorted by length, then by value.
    sorted: Vec<u16>,
    /// The code has one symbol, read with no bits.
    single: Option<u16>,
}

impl Code {
    /// The code `lens` describes; it must be complete, or have exactly one symbol.
    pub(crate) fn new(lens: &[u8]) -> Result<Code, Error> {
        let mut counts = [0u16; MAX_LEN + 1];
        let mut used = 0usize;
        let mut last = 0usize;
        for (s, &l) in lens.iter().enumerate() {
            if l as usize > MAX_LEN {
                return Err(Error::Malformed);
            }
            if l > 0 {
                counts[l as usize] += 1;
                used += 1;
                last = s;
            }
        }
        match used {
            0 => return Err(Error::Malformed),
            1 => {
                return Ok(Code {
                    root: Vec::new(),
                    counts,
                    sorted: Vec::new(),
                    single: Some(last as u16),
                });
            }
            _ => {}
        }
        let mut left = 1i32;
        for &c in &counts[1..] {
            left = (left << 1) - i32::from(c);
            if left < 0 {
                return Err(Error::Malformed);
            }
        }
        if left != 0 {
            return Err(Error::Malformed);
        }
        let max_len = (1..=MAX_LEN).rev().find(|&l| counts[l] > 0).unwrap_or(1) as u32;
        let root_bits = max_len.min(ROOT_BITS);
        let mut root = vec![0u32; 1 << root_bits];
        let mut offs = [0usize; MAX_LEN + 2];
        let mut next = [0u32; MAX_LEN + 2];
        for l in 1..=MAX_LEN {
            offs[l + 1] = offs[l] + counts[l] as usize;
            next[l + 1] = (next[l] + u32::from(counts[l])) << 1;
        }
        let mut sorted = vec![0u16; used];
        for (s, &l) in lens.iter().enumerate() {
            let l = l as usize;
            if l == 0 {
                continue;
            }
            sorted[offs[l]] = s as u16;
            offs[l] += 1;
            let code = next[l];
            next[l] += 1;
            if l as u32 <= root_bits {
                let rev = code.reverse_bits() >> (32 - l);
                let entry = (s as u32) << 4 | l as u32;
                for i in (rev as usize..root.len()).step_by(1 << l) {
                    root[i] = entry;
                }
            }
        }
        Ok(Code {
            root,
            counts,
            sorted,
            single: None,
        })
    }

    /// Reads the lengths of a code over `alphabet` symbols, simple or normal, and builds it.
    pub(crate) fn read(br: &mut Bits, alphabet: usize, lens: &mut Vec<u8>) -> Result<Code, Error> {
        lens.clear();
        lens.resize(alphabet, 0);
        if br.bit()? {
            let two = br.bit()?;
            let first_bits = if br.bit()? { 8 } else { 1 };
            // a symbol past the alphabet is dropped, as libwebp does; `new` refuses a code left empty
            let mut put = |s: u32| {
                if let Some(l) = lens.get_mut(s as usize) {
                    *l = 1;
                }
            };
            put(br.read(first_bits)?);
            if two {
                put(br.read(8)?);
            }
        } else {
            let n = br.read(4)? as usize + 4;
            let mut len_lens = [0u8; 19];
            for &i in &LEN_CODE_ORDER[..n] {
                len_lens[i] = br.read(3)? as u8;
            }
            let len_code = Code::new(&len_lens)?;
            read_lengths(br, &len_code, lens)?;
        }
        Code::new(lens)
    }

    /// The bytes the code holds, its tables included.
    pub(crate) fn bytes(&self) -> usize {
        size_of::<Code>()
            + self.root.len() * size_of::<u32>()
            + self.sorted.len() * size_of::<u16>()
    }

    pub(crate) fn decode(&self, br: &mut Bits) -> Result<u16, Error> {
        if let Some(s) = self.single {
            return Ok(s);
        }
        let bits = br.peek();
        let e = self.root[bits as usize & (self.root.len() - 1)];
        if e & 15 != 0 {
            br.skip(e & 15)?;
            return Ok((e >> 4) as u16);
        }
        let (s, l) = self.slow(bits)?;
        br.skip(l)?;
        Ok(s)
    }

    // the canonical walk, one bit at a time
    fn slow(&self, bits: u64) -> Result<(u16, u32), Error> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for l in 1..=MAX_LEN {
            code |= ((bits >> (l - 1)) & 1) as i32;
            let count = i32::from(self.counts[l]);
            if code - count < first {
                let s = self.sorted[(index + code - first) as usize];
                return Ok((s, l as u32));
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(Error::Malformed)
    }
}

// the code lengths of an alphabet, coded with the code-length code: 0..=15 literal, 16 repeats the last
// non-zero length, 17 and 18 runs of zeros
fn read_lengths(br: &mut Bits, len_code: &Code, lens: &mut [u8]) -> Result<(), Error> {
    let mut max_symbol = lens.len();
    if br.bit()? {
        let nbits = 2 + 2 * br.read(3)?;
        max_symbol = 2 + br.read(nbits)? as usize;
        if max_symbol > lens.len() {
            return Err(Error::Malformed);
        }
    }
    let mut prev = 8u8;
    let mut s = 0;
    while s < lens.len() && max_symbol > 0 {
        max_symbol -= 1;
        let c = len_code.decode(br)?;
        if c < 16 {
            lens[s] = c as u8;
            s += 1;
            if c != 0 {
                prev = c as u8;
            }
            continue;
        }
        let (extra, base, v) = match c {
            16 => (2, 3, prev),
            17 => (3, 3, 0),
            _ => (7, 11, 0),
        };
        let n = br.read(extra)? as usize + base;
        let run = lens.get_mut(s..s + n).ok_or(Error::Malformed)?;
        run.fill(v);
        s += n;
    }
    Ok(())
}
