//! GIF's variable-width LZW: codes of 3 to 12 bits, least significant bit first, with clear and end codes.

use crate::Error;

const MAX: usize = 4096;

pub(super) struct Lzw {
    min: u8,
    size: u8,
    // the bits a code is read with; differs from `size` only for a minimum code size of 1, see `add`
    mask: u16,
    next: u16,
    prev: Option<u16>,
    prefix: [u16; MAX],
    suffix: [u8; MAX],
    first: [u8; MAX],
    stack: [u8; MAX],
    acc: u32,
    bits: u8,
    ended: bool,
}

impl Lzw {
    /// `min` is the image's minimum code size, 1 to 8.
    pub(super) fn new(min: u8) -> Box<Lzw> {
        let mut z = Box::new(Lzw {
            min,
            size: 0,
            mask: 0,
            next: 0,
            prev: None,
            prefix: [0; MAX],
            suffix: [0; MAX],
            first: [0; MAX],
            stack: [0; MAX],
            acc: 0,
            bits: 0,
            ended: false,
        });
        for i in 0..1usize << min {
            z.suffix[i] = i as u8;
            z.first[i] = i as u8;
        }
        z.clear();
        z
    }

    fn clear(&mut self) {
        self.size = self.min + 1;
        self.mask = (1 << self.size) - 1;
        self.next = (1 << self.min) + 2;
        self.prev = None;
    }

    /// Whether the end code has been read.
    pub(super) fn ended(&self) -> bool {
        self.ended
    }

    /// Decodes the codes completed by `data`, handing each index to `emit`; `emit` returns false once it
    /// wants no more.
    pub(super) fn feed(&mut self, data: &[u8], emit: &mut impl FnMut(u8) -> bool) -> Result<(), Error> {
        for &byte in data {
            self.acc |= u32::from(byte) << self.bits;
            self.bits += 8;
            while self.bits >= self.size {
                let code = (self.acc & u32::from(self.mask)) as u16;
                self.acc >>= self.size;
                self.bits -= self.size;
                if !self.code(code, emit)? {
                    self.ended = true;
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    // one code; false at the end code or once `emit` is satisfied
    fn code(&mut self, code: u16, emit: &mut impl FnMut(u8) -> bool) -> Result<bool, Error> {
        let clear = 1u16 << self.min;
        if code == clear {
            self.clear();
            return Ok(true);
        }
        if code == clear + 1 {
            return Ok(false);
        }
        let more = match self.prev {
            None if code < clear => {
                self.prev = Some(code);
                return Ok(emit(code as u8));
            }
            None => return Err(Error::Malformed),
            Some(p) if code < self.next => {
                self.add(p, self.first[usize::from(code)]);
                self.write(code, emit)
            }
            // the code being defined: the previous string and its own first byte
            Some(p) if code == self.next && usize::from(code) < MAX => {
                self.add(p, self.first[usize::from(p)]);
                self.write(code, emit)
            }
            Some(_) => return Err(Error::Malformed),
        };
        self.prev = Some(code);
        Ok(more)
    }

    fn add(&mut self, prefix: u16, byte: u8) {
        let n = usize::from(self.next);
        if n >= MAX {
            return;
        }
        self.prefix[n] = prefix;
        self.suffix[n] = byte;
        self.first[n] = self.first[usize::from(prefix)];
        self.next += 1;
        // Firefox's and Chromium's rule: the same as growing when `next` reaches 2^size for a minimum code
        // size of 2 to 8, and what those browsers read for a minimum code size of 1
        if self.next & self.mask == 0 && usize::from(self.next) < MAX {
            self.size += 1;
            self.mask += self.next;
        }
    }

    fn write(&mut self, code: u16, emit: &mut impl FnMut(u8) -> bool) -> bool {
        let clear = 1u16 << self.min;
        let (mut c, mut n) = (code, 0);
        while c >= clear && n < MAX - 1 {
            self.stack[n] = self.suffix[usize::from(c)];
            c = self.prefix[usize::from(c)];
            n += 1;
        }
        self.stack[n] = c as u8;
        self.stack[..=n].iter().rev().all(|&b| emit(b))
    }
}
