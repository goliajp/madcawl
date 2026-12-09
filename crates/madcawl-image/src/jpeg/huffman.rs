//! huffman tables and the entropy-coded bit reader

use super::markers;
use crate::Error;

const FAST_BITS: u32 = 9;

pub(super) struct Huffman {
    /// indexed by the next 9 bits: `(length << 8) | symbol`, or 0 when the code is longer
    fast: [u16; 1 << FAST_BITS],
    /// the largest code of each length, -1 when there is none
    maxcode: [i32; 17],
    /// index of a length's first symbol minus its first code
    valoff: [i32; 17],
    values: Vec<u8>,
    /// every symbol is at most 15, the largest DC magnitude category libjpeg accepts
    pub dc_ok: bool,
}

impl Huffman {
    /// Builds the canonical code from the counts per length, refusing a table whose codes overflow their
    /// length (libjpeg also refuses an all-ones code).
    pub fn new(counts: &[u8; 16], values: &[u8]) -> Result<Huffman, Error> {
        let mut t = Huffman {
            fast: [0; 1 << FAST_BITS],
            maxcode: [-1; 17],
            valoff: [0; 17],
            values: values.to_vec(),
            dc_ok: values.iter().all(|&v| v <= 15),
        };
        let (mut code, mut k) = (0u32, 0usize);
        for len in 1..=16u32 {
            let n = usize::from(counts[len as usize - 1]);
            t.valoff[len as usize] = k as i32 - code as i32;
            for _ in 0..n {
                if len <= FAST_BITS {
                    let shift = FAST_BITS - len;
                    let first = (code << shift) as usize;
                    let entry = ((len as u16) << 8) | u16::from(values[k]);
                    t.fast[first..first + (1 << shift)].fill(entry);
                }
                code += 1;
                k += 1;
            }
            if n > 0 {
                if code >= 1 << len {
                    return Err(Error::Malformed);
                }
                t.maxcode[len as usize] = code as i32 - 1;
            }
            code <<= 1;
        }
        Ok(t)
    }
}

/// Reads the entropy-coded data of one scan. At a marker or the end of the input it supplies zero bits, as
/// libjpeg does, and records when a decode used any of them.
pub(super) struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    /// left-aligned
    buf: u64,
    n: u32,
    /// zero bits at the end of `buf` that are not in the input
    fake: u32,
    at_marker: bool,
    overrun: bool,
}

impl<'a> Bits<'a> {
    pub fn new(data: &'a [u8], pos: usize) -> Bits<'a> {
        Bits {
            data,
            pos,
            buf: 0,
            n: 0,
            fake: 0,
            at_marker: false,
            overrun: false,
        }
    }

    fn fill(&mut self) {
        while self.n <= 56 {
            let mut byte = 0;
            if self.at_marker || self.pos >= self.data.len() {
                self.fake += 8;
            } else if self.data[self.pos] != 0xff {
                byte = self.data[self.pos];
                self.pos += 1;
            } else if self.data.get(self.pos + 1) == Some(&0) {
                byte = 0xff;
                self.pos += 2;
            } else {
                self.at_marker = true;
                self.fake += 8;
            }
            self.buf |= u64::from(byte) << (56 - self.n);
            self.n += 8;
        }
    }

    fn consume(&mut self, k: u32) {
        self.buf <<= k;
        self.n -= k;
        if self.n < self.fake {
            self.overrun = true;
            self.fake = self.n;
        }
    }

    /// Whether a decode has read past the scan's data.
    pub fn overrun(&self) -> bool {
        self.overrun
    }

    /// `k` bits, `k` at most 16.
    pub fn get(&mut self, k: u32) -> u32 {
        if k == 0 {
            return 0;
        }
        if self.n < k {
            self.fill();
        }
        let v = (self.buf >> (64 - k)) as u32;
        self.consume(k);
        v
    }

    pub fn bit(&mut self) -> bool {
        self.get(1) != 0
    }

    /// The next symbol, or None for a code the table does not have.
    pub fn decode(&mut self, t: &Huffman) -> Option<u8> {
        if self.n < 16 {
            self.fill();
        }
        let peek = (self.buf >> 48) as u32;
        let e = t.fast[(peek >> (16 - FAST_BITS)) as usize];
        if e != 0 {
            self.consume(u32::from(e >> 8));
            return Some(e as u8);
        }
        for len in FAST_BITS + 1..=16 {
            let c = (peek >> (16 - len)) as i32;
            if c <= t.maxcode[len as usize] {
                self.consume(len);
                return t.values.get((c + t.valoff[len as usize]) as usize).copied();
            }
        }
        None
    }

    /// `s` bits read as a signed magnitude of category `s`.
    pub fn receive_extend(&mut self, s: u32) -> i32 {
        if s == 0 {
            return 0;
        }
        let v = self.get(s) as i32;
        if v < 1 << (s - 1) { v - (1 << s) + 1 } else { v }
    }

    fn drop_buffer(&mut self) {
        self.buf = 0;
        self.n = 0;
        self.fake = 0;
        self.at_marker = false;
    }

    /// At a restart boundary: drops the padding bits and consumes the RSTn marker. False when the next
    /// marker is not a restart marker, which ends the scan.
    pub fn restart(&mut self) -> bool {
        self.drop_buffer();
        match markers::find(self.data, self.pos) {
            Some((0xd0..=0xd7, _, after)) => {
                self.pos = after;
                true
            }
            Some((_, start, _)) => {
                self.pos = start;
                false
            }
            None => {
                self.pos = self.data.len();
                false
            }
        }
    }

    /// After corrupt data: moves to the next RSTn marker so decoding resumes at the next interval. False
    /// when another marker or the end comes first.
    pub fn seek_restart(&mut self) -> bool {
        self.drop_buffer();
        match markers::find(self.data, self.pos) {
            Some((m, start, _)) => {
                self.pos = start;
                (0xd0..=0xd7).contains(&m)
            }
            None => {
                self.pos = self.data.len();
                false
            }
        }
    }

    /// Where marker parsing resumes after the scan: the first marker that is not RSTn.
    pub fn resume(&self) -> usize {
        let mut pos = self.pos;
        while let Some((m, start, after)) = markers::find(self.data, pos) {
            if !(0xd0..=0xd7).contains(&m) {
                return start;
            }
            pos = after;
        }
        self.data.len()
    }
}
