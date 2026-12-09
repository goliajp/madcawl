//! the entropy-coded bit reader, following libjpeg's jdhuff bit buffer and its restart handling

use super::huffman::{FAST_BITS, Huffman};
use super::markers;

/// Reads the entropy-coded data of one scan. At a marker or the end of the input it supplies zero bits, as
/// libjpeg does, and records when a decode used any of them (libjpeg's `insufficient_data`).
pub(super) struct Bits<'a> {
    data: &'a [u8],
    /// the next byte to read; while `marker` is set, the first 0xff of that marker
    pos: usize,
    /// left-aligned
    buf: u64,
    n: u32,
    /// zero bits at the end of `buf` that are not in the input
    fake: u32,
    /// a marker (or the end of the input) has been reached and not yet consumed: libjpeg's unread_marker
    marker: bool,
    overrun: bool,
}

/// The marker code at `pos`; the end of the input reads as EOI, as libjpeg's source inserts one there.
fn code_at(data: &[u8], pos: usize) -> (u8, usize) {
    match markers::find(data, pos) {
        Some((m, _, after)) => (m, after),
        None => (0xd9, data.len()),
    }
}

impl<'a> Bits<'a> {
    pub fn new(data: &'a [u8], pos: usize) -> Bits<'a> {
        Bits {
            data,
            pos,
            buf: 0,
            n: 0,
            fake: 0,
            marker: false,
            overrun: false,
        }
    }

    fn fill(&mut self) {
        while self.n <= 56 {
            let mut byte = 0;
            if self.marker {
                self.fake += 8;
            } else if self.pos >= self.data.len() {
                self.marker = true;
                self.fake += 8;
            } else if self.data[self.pos] != 0xff {
                byte = self.data[self.pos];
                self.pos += 1;
            } else {
                // fill bytes before a marker are skipped, and any run of 0xff ending in 0 is one data 0xff
                let mut q = self.pos + 1;
                while self.data.get(q) == Some(&0xff) {
                    q += 1;
                }
                if self.data.get(q) == Some(&0) {
                    byte = 0xff;
                    self.pos = q + 1;
                } else {
                    self.marker = true;
                    self.fake += 8;
                }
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

    /// Whether a decode has read past the data of the current restart interval.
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

    /// The next symbol. A code the table does not have takes 17 bits and reads as symbol 0, as libjpeg
    /// fakes a zero after its "bad Huffman code" warning.
    pub fn decode(&mut self, t: &Huffman) -> u8 {
        if self.n < 17 {
            self.fill();
        }
        let peek = (self.buf >> 48) as u32;
        let e = t.fast[(peek >> (16 - FAST_BITS)) as usize];
        if e != 0 {
            self.consume(u32::from(e >> 8));
            return e as u8;
        }
        for len in FAST_BITS + 1..=16 {
            let c = (peek >> (16 - len)) as i32;
            if c <= t.maxcode[len as usize] {
                self.consume(len);
                return t.values[((c + t.valoff[len as usize]) & 0xff) as usize];
            }
        }
        self.consume(17);
        0
    }

    /// `s` bits read as a signed magnitude of category `s`.
    pub fn receive_extend(&mut self, s: u32) -> i32 {
        if s == 0 {
            return 0;
        }
        let v = self.get(s) as i32;
        if v < 1 << (s - 1) { v - (1 << s) + 1 } else { v }
    }

    /// At a restart boundary: drops the padding bits and reads the RSTn marker numbered `expected`, or, when
    /// another marker comes, resynchronizes as libjpeg's jpeg_resync_to_restart does. The out-of-data flag
    /// clears unless the reader is left in front of a marker, in which case the next interval reads empty.
    pub fn restart(&mut self, expected: u8) {
        self.buf = 0;
        self.n = 0;
        self.fake = 0;
        if !self.marker {
            self.pos = markers::find(self.data, self.pos).map_or(self.data.len(), |(_, start, _)| start);
            self.marker = true;
        }
        loop {
            let (m, after) = code_at(self.data, self.pos);
            let rst = |d: u8| 0xd0 + (d & 7);
            let later = m == rst(expected.wrapping_add(1)) || m == rst(expected.wrapping_add(2));
            let action = if m < 0xc0 {
                2
            } else if !(0xd0..=0xd7).contains(&m) || later {
                3
            } else if m == rst(expected.wrapping_sub(1)) || m == rst(expected.wrapping_sub(2)) {
                2
            } else {
                1
            };
            match action {
                // the expected marker, or one too far off to judge: consume it and decode on
                1 => {
                    self.pos = after;
                    self.marker = false;
                    break;
                }
                // an invalid marker or an earlier restart: skip to the next marker and decide again
                2 => {
                    self.pos = markers::find(self.data, after).map_or(self.data.len(), |(_, start, _)| start)
                }
                // a later restart or another marker: stay in front of it
                _ => break,
            }
        }
        if !self.marker {
            self.overrun = false;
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
