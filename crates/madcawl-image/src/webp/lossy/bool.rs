//! The boolean entropy decoder (RFC 6386 section 7), stepped as libwebp steps it so that a stream that
//! runs out behaves the same: one zero byte is supplied past the end and the reader is marked at its end.

pub(super) struct BoolDecoder<'a> {
    data: &'a [u8],
    pos: usize,
    value: u64,
    /// Range minus one.
    range: u32,
    bits: i32,
    pub eof: bool,
}

impl<'a> BoolDecoder<'a> {
    pub(super) fn new(data: &'a [u8]) -> BoolDecoder<'a> {
        let mut br = BoolDecoder {
            data,
            pos: 0,
            value: 0,
            range: 255 - 1,
            bits: -8,
            eof: false,
        };
        br.load();
        br
    }

    fn load(&mut self) {
        if let Some(&b) = self.data.get(self.pos) {
            self.pos += 1;
            self.bits += 8;
            self.value = u64::from(b) | self.value << 8;
        } else if !self.eof {
            self.value <<= 8;
            self.bits += 8;
            self.eof = true;
        } else {
            self.bits = 0;
        }
    }

    pub(super) fn bit(&mut self, prob: u8) -> bool {
        if self.bits < 0 {
            self.load();
        }
        let pos = self.bits as u32;
        let mut range = self.range;
        let split = (range * u32::from(prob)) >> 8;
        let value = (self.value >> pos) as u32;
        let bit = value > split;
        if bit {
            range -= split;
            self.value -= u64::from(split + 1) << pos;
        } else {
            range = split + 1;
        }
        let shift = 7 ^ (31 - range.leading_zeros()) as i32;
        range <<= shift;
        self.bits -= shift;
        self.range = range - 1;
        bit
    }

    /// `v` with a sign read at even odds.
    pub(super) fn signed(&mut self, v: i32) -> i32 {
        if self.bits < 0 {
            self.load();
        }
        let pos = self.bits as u32;
        let split = self.range >> 1;
        let value = (self.value >> pos) as u32;
        let neg = value > split;
        self.bits -= 1;
        if neg {
            self.range -= 1;
            self.value -= u64::from(split + 1) << pos;
        }
        self.range |= 1;
        if neg { -v } else { v }
    }

    /// An unsigned `n`-bit literal, most significant bit first.
    pub(super) fn literal(&mut self, n: u32) -> u32 {
        (0..n).fold(0, |v, _| v << 1 | u32::from(self.bit(0x80)))
    }

    /// A magnitude of `n` bits, then its sign.
    pub(super) fn signed_literal(&mut self, n: u32) -> i32 {
        let v = self.literal(n) as i32;
        if self.bit(0x80) { -v } else { v }
    }

    pub(super) fn flag(&mut self) -> bool {
        self.bit(0x80)
    }
}
