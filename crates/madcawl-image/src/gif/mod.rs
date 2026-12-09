//! GIF87a and GIF89a: the first image frame, composited onto a transparent canvas the size of the logical
//! screen (or of the frame, see `canvas`). Pixels the frame does not cover, and those its Graphic Control
//! Extension marks transparent, are transparent.

#[cfg(test)]
mod edge_tests;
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

    /// The next data sub-block as far as the bytes go: the flag says whether it was cut short.
    fn cut_sub_block(&mut self) -> Result<Option<(&'a [u8], bool)>, Error> {
        let n = usize::from(self.byte()?);
        if n == 0 {
            return Ok(None);
        }
        let rest = self.bytes.get(self.pos..).unwrap_or(&[]);
        let d = rest.get(..n).unwrap_or(rest);
        self.pos += d.len();
        Ok(Some((d, d.len() < n)))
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

/// The logical screen size, whether the file is GIF87a, the global color table and the reader at the block
/// after it.
type Screen<'a> = (u32, u32, bool, Option<&'a [u8]>, Reader<'a>);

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
    Ok((u32::from(w), u32::from(h), sig == b"GIF87a", global, r))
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

/// The canvas size, the first frame placed on it, and the reader at the frame's LZW data.
type Canvas<'a> = (u32, u32, Frame<'a>, Reader<'a>);

/// As Firefox (nsGIFDecoder2) and Chromium's GIFImageReader do: a GIF87a, or a first frame wider or taller
/// than the logical screen, makes the canvas the frame's size with the frame at its origin; otherwise the
/// canvas is the logical screen. A frame therefore never outgrows its canvas.
fn canvas(bytes: &[u8]) -> Result<Canvas<'_>, Error> {
    let (sw, sh, gif87, global, mut r) = screen(bytes)?;
    let mut f = first_frame(&mut r, global)?;
    if gif87 || f.width > sw || f.height > sh {
        f.left = 0;
        f.top = 0;
        return Ok((f.width, f.height, f, r));
    }
    Ok((sw, sh, f, r))
}

pub(crate) fn size(bytes: &[u8]) -> Result<(u32, u32), Error> {
    let (w, h, _, _) = canvas(bytes)?;
    Ok((w, h))
}

pub(crate) fn decode(bytes: &[u8], limits: Limits) -> Result<Image, Error> {
    let (cw, ch, f, mut r) = canvas(bytes)?;
    check(cw, ch, limits)?;
    if u64::from(f.width) * u64::from(f.height) > limits.max_pixels {
        return Err(Error::TooLarge);
    }
    let colors = f.colors.ok_or(Error::Malformed)?;
    // an index past the table reads as opaque black
    let mut table = [[0, 0, 0, 255]; 256];
    for (e, rgb) in table.iter_mut().zip(colors.as_chunks::<3>().0) {
        *e = premultiply(rgb[0], rgb[1], rgb[2], 255);
    }
    if let Some(t) = f.transparent {
        table[usize::from(t)] = [0; 4];
    }
    // 2 to 8 by the specification; 1 as Firefox and Chromium also take it
    let min = r.byte()?;
    if !(1..=8).contains(&min) {
        return Err(Error::Malformed);
    }
    let mut out = vec![0u8; cw as usize * ch as usize * 4];
    let needed = rows_needed(&f, cw, ch);
    let mut pos = Position { frame: &f, canvas: (cw, ch), needed, x: 0, row: 0 };
    if needed > 0 {
        let mut lzw = Lzw::new(min);
        let res = pump(&mut r, &mut lzw, &mut |i| pos.put(&mut out, table[usize::from(i)]));
        match res {
            Ok(()) => {}
            // the data ends early: the rows decoded so far, the rest transparent, as browsers show it
            Err(Error::Truncated) if pos.row > 0 => {}
            Err(e) => return Err(e),
        }
    }
    Ok(Image { width: cw, height: ch, data: out })
}

// feeds the frame's sub-blocks to `lzw` until its end code, the terminator, or `emit` wanting no more
fn pump(r: &mut Reader<'_>, lzw: &mut Lzw, emit: &mut impl FnMut(u8) -> bool) -> Result<(), Error> {
    while let Some((d, cut)) = r.cut_sub_block()? {
        lzw.feed(d, emit)?;
        if lzw.ended() {
            return Ok(());
        }
        if cut {
            return Err(Error::Truncated);
        }
    }
    Ok(())
}

/// Where the next decoded index lands, in decoding order.
struct Position<'a> {
    frame: &'a Frame<'a>,
    canvas: (u32, u32),
    needed: u32,
    x: u32,
    row: u32,
}

impl Position<'_> {
    // false once no later row reaches the canvas; pixels past the canvas are dropped
    fn put(&mut self, out: &mut [u8], px: [u8; 4]) -> bool {
        let f = self.frame;
        if self.row >= self.needed {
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
        self.row < self.needed
    }
}

/// Interlace passes as (first row, step): every 8th from 0, every 8th from 4, every 4th from 2, every 2nd
/// from 1.
const PASSES: [(u32, u32); 4] = [(0, 8), (4, 8), (2, 4), (1, 2)];

// the rows of a pass among the first `h`
fn pass_rows(h: u32, start: u32, step: u32) -> u32 {
    if h > start { (h - start).div_ceil(step) } else { 0 }
}

// how many rows, in decoding order, to decode before every remaining one falls outside the canvas
fn rows_needed(f: &Frame<'_>, cw: u32, ch: u32) -> u32 {
    if f.width == 0 || f.left >= cw || f.top >= ch {
        return 0;
    }
    let shown = f.height.min(ch - f.top);
    if !f.interlaced {
        return shown;
    }
    // each pass runs top to bottom, so its rows on the canvas come first in it
    let (mut before, mut needed) = (0, 0);
    for (start, step) in PASSES {
        let n = pass_rows(shown, start, step);
        if n > 0 {
            needed = before + n;
        }
        before += pass_rows(f.height, start, step);
    }
    needed
}

// the image row of the `n`th row decoded
fn interlaced_row(n: u32, h: u32) -> u32 {
    let mut n = n;
    for (start, step) in PASSES {
        let count = pass_rows(h, start, step);
        if n < count {
            return start + n * step;
        }
        n -= count;
    }
    h
}
