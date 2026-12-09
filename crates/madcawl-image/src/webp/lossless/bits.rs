//! Bits read least significant first, as VP8L packs them.

use crate::Error;

pub(crate) struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    acc: u64,
    n: u32,
}

impl<'a> Bits<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Bits<'a> {
        Bits {
            data,
            pos: 0,
            acc: 0,
            n: 0,
        }
    }

    fn fill(&mut self) {
        while self.n <= 56 {
            let Some(&b) = self.data.get(self.pos) else {
                return;
            };
            self.acc |= u64::from(b) << self.n;
            self.pos += 1;
            self.n += 8;
        }
    }

    /// The next bits without taking them; past the end they read as zero.
    pub(crate) fn peek(&mut self) -> u64 {
        if self.n < 32 {
            self.fill();
        }
        self.acc
    }

    pub(crate) fn skip(&mut self, k: u32) -> Result<(), Error> {
        if k > self.n {
            return Err(Error::Truncated);
        }
        self.acc >>= k;
        self.n -= k;
        Ok(())
    }

    /// The next `k` bits, `k` at most 32.
    pub(crate) fn read(&mut self, k: u32) -> Result<u32, Error> {
        let v = (self.peek() & ((1u64 << k) - 1)) as u32;
        self.skip(k)?;
        Ok(v)
    }

    pub(crate) fn bit(&mut self) -> Result<bool, Error> {
        Ok(self.read(1)? == 1)
    }
}
