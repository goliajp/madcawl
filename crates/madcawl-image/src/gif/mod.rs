//! GIF87a and GIF89a: the first image frame, composited onto a transparent canvas the size of the logical
//! screen. Pixels the frame does not cover, and those its Graphic Control Extension marks transparent, are
//! transparent.

mod lzw;
#[cfg(test)]
mod tests;

use crate::{Error, Image, Limits, check, premultiply};
use lzw::Lzw;

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let s = self.bytes.get(self.pos..).and_then(|r| r.get(..n)).ok_or(Error::Truncated)?;
        self.pos += n;
        Ok(s)
    }

    fn byte(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, Error> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    /// The next data sub-block, `None` at the terminator.
    fn sub_block(&mut self) -> Result<Option<&'a [u8]>, Error> {
        match self.byte()? {
            0 => Ok(None),
            n => self.take(usize::from(n)).map(Some),
        }
    }

    // a color table of 2^(n+1) entries if the flag is set
    fn table(&mut self, packed: u8) -> Result<Option<&'a [u8]>, Error> {
        if packed & 0x80 == 0 {
            return Ok(None);
        }
        self.take(3 << ((packed & 7) + 1)).map(Some)
    }
}

/// The first frame's descriptor, with what applies to it.
struct Frame<'a> {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
    interlaced: bool,
    colors: Option<&'a [u8]>,
    transparent: Option<u8>,
}

/// The logical screen size, the global color table and the reader at the block after it.
type Screen<'a> = (u32, u32, Option<&'a [u8]>, Reader<'a>);

fn screen(bytes: &[u8]) -> Result<Screen<'_>, Error> {
    let mut r = Reader { bytes, pos: 0 };
    let sig = r.take(6)?;
    if sig != b"GIF87a" && sig != b"GIF89a" {
        return Err(Error::Unsupported);
    }
    let (w, h) = (r.u16()?, r.u16()?);
    let packed = r.byte()?;
    r.take(2)?;
    let global = r.table(packed)?;
    Ok((u32::from(w), u32::from(h), global, r))
}

/// Walks extensions up to the first image descriptor, leaving `r` at its LZW data.
fn first_frame<'a>(r: &mut Reader<'a>, global: Option<&'a [u8]>) -> Result<Frame<'a>, Error> {
    let mut transparent = None;
    loop {
        match r.byte()? {
            0x21 => {
                let label = r.byte()?;
                let mut first = true;
                while let Some(d) = r.sub_block()? {
                    if label == 0xf9 && first && d.len() >= 4 {
                        transparent = (d[0] & 1 == 1).then_some(d[3]);
                    }
                    first = false;
                }
            }
            0x2c => {
                let (left, top, width, height) = (r.u16()?, r.u16()?, r.u16()?, r.u16()?);
                let packed = r.byte()?;
                let colors = r.table(packed)?.or(global);
                return Ok(Frame {
                    left: u32::from(left),
                    top: u32::from(top),
                    width: u32::from(width),
                    height: u32::from(height),
                    interlaced: packed & 0x40 != 0,
                    colors,
                    transparent,
                });
            }
            _ => return Err(Error::Malformed),
        }
    }
}

pub(crate) fn size(bytes: &[u8]) -> Result<(u32, u32), Error> {
    let (w, h, global, mut r) = screen(bytes)?;
    if w > 0 && h > 0 {
        return Ok((w, h));
    }
    let f = first_frame(&mut r, global)?;
    Ok((f.width, f.height))
}

pub(crate) fn decode(bytes: &[u8], limits: Limits) -> Result<Image, Error> {
    let (sw, sh, global, mut r) = screen(bytes)?;
    let mut f = first_frame(&mut r, global)?;
    let (cw, ch) = if sw > 0 && sh > 0 {
        (sw, sh)
    } else {
        // no logical screen: the canvas is the frame itself
        f.left = 0;
        f.top = 0;
        (f.width, f.height)
    };
    check(cw, ch, limits)?;
    let colors = f.colors.ok_or(Error::Malformed)?;
    // an index past the table reads as opaque black
    let mut table = [[0, 0, 0, 255]; 256];
    for (e, rgb) in table.iter_mut().zip(colors.as_chunks::<3>().0) {
        *e = premultiply(rgb[0], rgb[1], rgb[2], 255);
    }
    if let Some(t) = f.transparent {
        table[usize::from(t)] = [0; 4];
    }
    let min = r.byte()?;
    if !(1..=8).contains(&min) {
        return Err(Error::Malformed);
    }
    let mut out = vec![0u8; cw as usize * ch as usize * 4];
    let mut pos = Position { frame: &f, canvas: (cw, ch), x: 0, row: 0 };
    let mut emit = |i: u8| pos.put(&mut out, table[usize::from(i)]);
    let mut lzw = Lzw::new(min);
    while let Some(d) = r.sub_block()? {
        lzw.feed(d, &mut emit)?;
        if lzw.ended() {
            break;
        }
    }
    Ok(Image { width: cw, height: ch, data: out })
}

/// Where the next decoded index lands, in decoding order.
struct Position<'a> {
    frame: &'a Frame<'a>,
    canvas: (u32, u32),
    x: u32,
    row: u32,
}

impl Position<'_> {
    // false once the frame is complete; pixels past the canvas are dropped
    fn put(&mut self, out: &mut [u8], px: [u8; 4]) -> bool {
        let f = self.frame;
        if self.row >= f.height || f.width == 0 {
            return false;
        }
        let y = if f.interlaced { interlaced_row(self.row, f.height) } else { self.row };
        let (cx, cy) = (f.left + self.x, f.top + y);
        if cx < self.canvas.0 && cy < self.canvas.1 {
            let at = (cy as usize * self.canvas.0 as usize + cx as usize) * 4;
            out[at..at + 4].copy_from_slice(&px);
        }
        self.x += 1;
        if self.x == f.width {
            self.x = 0;
            self.row += 1;
        }
        // rows below the canvas are not decoded at all
        self.row < f.height && (f.interlaced || f.top + self.row < self.canvas.1)
    }
}

// the image row of the `n`th row decoded: every 8th from 0, every 8th from 4, every 4th from 2, every 2nd
// from 1
fn interlaced_row(n: u32, h: u32) -> u32 {
    let mut n = n;
    for (start, step) in [(0, 8), (4, 8), (2, 4), (1, 2)] {
        let count = if h > start { (h - start).div_ceil(step) } else { 0 };
        if n < count {
            return start + n * step;
        }
        n -= count;
    }
    h
}
