//! Inflated rows to pixels: one row at a time is unfiltered against the row above it in the same pass,
//! then converted and placed, so memory beyond the output is two rows.

use super::Header;
use crate::{Error, premultiply};

/// Pass origin and step (x0, y0, dx, dy): one pass for a plain image, seven for Adam7.
const PLAIN: [(u32, u32, u32, u32); 1] = [(0, 0, 1, 1)];
const ADAM7: [(u32, u32, u32, u32); 7] = [
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
];

/// Straight RGBA for each palette index, and the tRNS key of a gray or truecolor image.
pub(super) struct Palette {
    table: [[u8; 4]; 256],
    key: Option<[u16; 3]>,
}

impl Palette {
    pub(super) fn new(hdr: &Header, plte: Option<&[u8]>, trns: Option<&[u8]>) -> Result<Palette, Error> {
        // an index past the palette reads as opaque black, as libpng pads it
        let mut p = Palette { table: [[0, 0, 0, 255]; 256], key: None };
        let trns = trns.unwrap_or(&[]);
        let mask = if hdr.depth == 16 { 0xffff } else { (1u16 << hdr.depth) - 1 };
        match hdr.color {
            3 => {
                let plte = plte.ok_or(Error::Malformed)?;
                if plte.is_empty() || plte.len() % 3 != 0 || plte.len() > 768 {
                    return Err(Error::Malformed);
                }
                for (e, rgb) in p.table.iter_mut().zip(plte.as_chunks::<3>().0) {
                    *e = [rgb[0], rgb[1], rgb[2], 255];
                }
                // alpha past the palette's length is dropped: those indices stay opaque black
                for (e, &a) in p.table.iter_mut().zip(trns).take(plte.len() / 3) {
                    e[3] = a;
                }
            }
            // the key is masked to the bit depth, as libpng compares it
            0 if trns.len() == 2 => {
                let v = u16::from_be_bytes([trns[0], trns[1]]) & mask;
                p.key = Some([v, v, v]);
            }
            2 if trns.len() == 6 => {
                let v = |i: usize| u16::from_be_bytes([trns[i], trns[i + 1]]) & mask;
                p.key = Some([v(0), v(2), v(4)]);
            }
            _ => {}
        }
        Ok(p)
    }
}

pub(super) struct Rows {
    hdr: Header,
    palette: Palette,
    passes: &'static [(u32, u32, u32, u32)],
    pass: usize,
    row: u32,
    pw: u32,
    ph: u32,
    bpp: usize,
    // the current row with its filter byte, and the unfiltered row above it
    cur: Vec<u8>,
    prev: Vec<u8>,
    fill: usize,
    out: Vec<u8>,
    // rows unfiltered and placed, over all passes
    finished: u32,
    done: bool,
}

impl Rows {
    pub(super) fn new(hdr: Header, palette: Palette) -> Rows {
        let n = hdr.width as usize * hdr.height as usize * 4;
        let bits = usize::from(hdr.depth) * hdr.channels();
        let mut r = Rows {
            hdr,
            palette,
            passes: if hdr.interlaced { &ADAM7 } else { &PLAIN },
            pass: 0,
            row: 0,
            pw: 0,
            ph: 0,
            bpp: (bits / 8).max(1),
            cur: Vec::new(),
            prev: Vec::new(),
            fill: 0,
            out: vec![0; n],
            finished: 0,
            done: false,
        };
        r.start_pass();
        r
    }

    pub(super) fn done(&self) -> bool {
        self.done
    }

    pub(super) fn finished(&self) -> u32 {
        self.finished
    }

    /// Where the next inflated bytes go: never empty while rows remain.
    pub(super) fn room(&mut self) -> &mut [u8] {
        self.cur.get_mut(self.fill..).unwrap_or(&mut [])
    }

    pub(super) fn filled(&mut self, n: usize) -> Result<(), Error> {
        self.fill += n;
        if self.fill == self.cur.len() {
            self.finish_row()?;
        }
        Ok(())
    }

    pub(super) fn into_pixels(self) -> Vec<u8> {
        self.out
    }

    // the first pass from `self.pass` on with pixels in it
    fn start_pass(&mut self) {
        let (w, h) = (self.hdr.width, self.hdr.height);
        while let Some(&(x0, y0, dx, dy)) = self.passes.get(self.pass) {
            self.pw = if w > x0 { (w - x0).div_ceil(dx) } else { 0 };
            self.ph = if h > y0 { (h - y0).div_ceil(dy) } else { 0 };
            if self.pw > 0 && self.ph > 0 {
                let bits = self.pw as usize * usize::from(self.hdr.depth) * self.hdr.channels();
                let len = bits.div_ceil(8);
                self.prev.clear();
                self.prev.resize(len, 0);
                self.cur.resize(len + 1, 0);
                self.row = 0;
                self.fill = 0;
                return;
            }
            self.pass += 1;
        }
        self.done = true;
    }

    fn finish_row(&mut self) -> Result<(), Error> {
        let mut cur = std::mem::take(&mut self.cur);
        let Some((&mut kind, line)) = cur.split_first_mut() else {
            return Err(Error::Malformed);
        };
        unfilter(kind, line, &self.prev, self.bpp)?;
        let (x0, y0, dx, dy) = self.passes[self.pass];
        let w = self.hdr.width as usize;
        let y = (y0 + self.row * dy) as usize;
        for x in 0..self.pw as usize {
            let at = (y * w + x0 as usize + x * dx as usize) * 4;
            let [r, g, b, a] = self.pixel(line, x);
            self.out[at..at + 4].copy_from_slice(&premultiply(r, g, b, a));
        }
        self.prev.copy_from_slice(line);
        self.cur = cur;
        self.fill = 0;
        self.row += 1;
        self.finished += 1;
        if self.row == self.ph {
            self.pass += 1;
            self.start_pass();
        }
        Ok(())
    }

    // straight RGBA of pixel `x` of an unfiltered row
    fn pixel(&self, line: &[u8], x: usize) -> [u8; 4] {
        let d = self.hdr.depth;
        let c = self.hdr.channels();
        let s = |k: usize| sample(line, x * c + k, d);
        let opaque = |v: [u16; 3]| if self.palette.key == Some(v) { 0 } else { 255 };
        match self.hdr.color {
            0 => {
                let v = s(0);
                let g = to8(v, d);
                [g, g, g, opaque([v, v, v])]
            }
            2 => {
                let v = [s(0), s(1), s(2)];
                [to8(v[0], d), to8(v[1], d), to8(v[2], d), opaque(v)]
            }
            3 => self.palette.table[usize::from(s(0) as u8)],
            4 => {
                let g = to8(s(0), d);
                [g, g, g, to8(s(1), d)]
            }
            _ => [to8(s(0), d), to8(s(1), d), to8(s(2), d), to8(s(3), d)],
        }
    }
}

// sample `i` of a row packed at `depth` bits a sample, the leftmost in the high bits
fn sample(line: &[u8], i: usize, depth: u8) -> u16 {
    match depth {
        16 => u16::from_be_bytes([line[2 * i], line[2 * i + 1]]),
        8 => u16::from(line[i]),
        d => {
            let bit = i * usize::from(d);
            let shift = 8 - usize::from(d) - bit % 8;
            u16::from((line[bit / 8] >> shift) & ((1u8 << d) - 1))
        }
    }
}

// a sample scaled to 8 bits: 16-bit keeps the high byte, low depths spread over 0..=255
fn to8(v: u16, depth: u8) -> u8 {
    match depth {
        16 => (v >> 8) as u8,
        8 => v as u8,
        d => (v * 255 / ((1 << d) - 1)) as u8,
    }
}

fn unfilter(kind: u8, line: &mut [u8], prev: &[u8], bpp: usize) -> Result<(), Error> {
    match kind {
        0 => {}
        1 => {
            for i in bpp..line.len() {
                line[i] = line[i].wrapping_add(line[i - bpp]);
            }
        }
        2 => {
            for (v, &up) in line.iter_mut().zip(prev) {
                *v = v.wrapping_add(up);
            }
        }
        3 => {
            for i in 0..line.len() {
                let left = if i >= bpp { u16::from(line[i - bpp]) } else { 0 };
                line[i] = line[i].wrapping_add(((left + u16::from(prev[i])) / 2) as u8);
            }
        }
        4 => {
            for i in 0..line.len() {
                let (a, c) = if i >= bpp { (line[i - bpp], prev[i - bpp]) } else { (0, 0) };
                line[i] = line[i].wrapping_add(paeth(a, prev[i], c));
            }
        }
        _ => return Err(Error::Malformed),
    }
    Ok(())
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i16::from(a) + i16::from(b) - i16::from(c);
    let (pa, pb, pc) = ((p - i16::from(a)).abs(), (p - i16::from(b)).abs(), (p - i16::from(c)).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}
