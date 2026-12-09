//! PNG: every color type and bit depth, the five filters, Adam7 and tRNS. Gamma and color profile chunks
//! are ignored (pixels as stored); of an APNG only the default image (IDAT) is decoded.

#[cfg(test)]
mod edge_tests;
mod rows;
#[cfg(test)]
pub(crate) mod tests;

use torajs_flate::cpu::CpuFeatures;
use torajs_flate::crc32::Crc32;
use torajs_flate::inflate::Inflate;
use torajs_flate::{Flush, Format, Status};

use crate::{Error, Image, Limits, check};
use rows::{Palette, Rows};

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The fields of IHDR the decoder uses.
#[derive(Clone, Copy, Debug)]
struct Header {
    width: u32,
    height: u32,
    depth: u8,
    color: u8,
    interlaced: bool,
}

impl Header {
    fn channels(&self) -> usize {
        match self.color {
            2 => 3,
            4 => 2,
            6 => 4,
            _ => 1,
        }
    }
}

/// The chunks after the signature, each checked against its CRC: a critical chunk that fails it is fatal, an
/// ancillary one is skipped, as libpng does by default.
struct Chunks<'a> {
    rest: &'a [u8],
    cpu: CpuFeatures,
}

impl<'a> Chunks<'a> {
    fn new(bytes: &'a [u8]) -> Result<Chunks<'a>, Error> {
        match bytes.strip_prefix(SIGNATURE) {
            Some(rest) => Ok(Chunks { rest, cpu: CpuFeatures::compile_time() }),
            None if SIGNATURE.starts_with(bytes) => Err(Error::Truncated),
            None => Err(Error::Unsupported),
        }
    }

    fn next(&mut self) -> Result<([u8; 4], &'a [u8]), Error> {
        loop {
            let (head, rest) = self.rest.split_at_checked(8).ok_or(Error::Truncated)?;
            let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]);
            if len > 0x7fff_ffff {
                return Err(Error::Malformed);
            }
            let kind = [head[4], head[5], head[6], head[7]];
            let (data, rest) = rest.split_at_checked(len as usize).ok_or(Error::Truncated)?;
            let (crc, rest) = rest.split_at_checked(4).ok_or(Error::Truncated)?;
            let mut sum = Crc32::new(self.cpu);
            sum.update(&kind);
            sum.update(data);
            let good = sum.finish().to_be_bytes() == crc;
            if !good && kind[0] & 0x20 == 0 {
                return Err(Error::Malformed);
            }
            self.rest = rest;
            if good {
                return Ok((kind, data));
            }
        }
    }

    /// The data so far of an IDAT the bytes end inside, as a streaming reader would already have had it.
    fn cut_idat(&self) -> Option<&'a [u8]> {
        let (head, data) = self.rest.split_at_checked(8)?;
        if &head[4..] != b"IDAT" {
            return None;
        }
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        Some(data.get(..len).unwrap_or(data))
    }
}

fn header(chunks: &mut Chunks<'_>) -> Result<Header, Error> {
    let (kind, d) = chunks.next()?;
    if &kind != b"IHDR" || d.len() != 13 {
        return Err(Error::Malformed);
    }
    let width = u32::from_be_bytes([d[0], d[1], d[2], d[3]]);
    let height = u32::from_be_bytes([d[4], d[5], d[6], d[7]]);
    let (depth, color) = (d[8], d[9]);
    let valid = match color {
        0 => matches!(depth, 1 | 2 | 4 | 8 | 16),
        3 => matches!(depth, 1 | 2 | 4 | 8),
        2 | 4 | 6 => matches!(depth, 8 | 16),
        _ => false,
    };
    if !valid || width > 0x7fff_ffff || height > 0x7fff_ffff || d[10] != 0 || d[11] != 0 || d[12] > 1 {
        return Err(Error::Malformed);
    }
    Ok(Header { width, height, depth, color, interlaced: d[12] == 1 })
}

pub(crate) fn size(bytes: &[u8]) -> Result<(u32, u32), Error> {
    let h = header(&mut Chunks::new(bytes)?)?;
    Ok((h.width, h.height))
}

pub(crate) fn decode(bytes: &[u8], limits: Limits) -> Result<Image, Error> {
    let mut chunks = Chunks::new(bytes)?;
    let hdr = header(&mut chunks)?;
    check(hdr.width, hdr.height, limits)?;
    let mut mem = vec![0u64; Inflate::SIZE.div_ceil(8)];
    // SAFETY: a zeroed `u64` buffer viewed as bytes of the same length, so 8-byte aligned
    let raw = unsafe { std::slice::from_raw_parts_mut(mem.as_mut_ptr().cast::<u8>(), mem.len() * 8) };
    // SAFETY: `raw` is zeroed, 8-byte aligned and at least `SIZE` long
    let inf = unsafe { Inflate::from_zeroed(raw) };
    inf.reset(Format::Zlib, CpuFeatures::compile_time());
    let mut d = Decoder { hdr, plte: None, trns: None, rows: None, inf };
    loop {
        let (kind, data) = match chunks.next() {
            Ok(c) => c,
            Err(Error::Truncated) => {
                if let Some(data) = chunks.cut_idat() {
                    d.idat(data)?;
                }
                return d.image(Error::Truncated);
            }
            Err(e) => return Err(e),
        };
        // the image data is one run of IDAT chunks: anything else after the first ends it, as libpng
        // reports "not enough image data"
        if d.rows.is_some() && &kind != b"IDAT" {
            return d.image(Error::Malformed);
        }
        match &kind {
            b"IDAT" => {
                if d.idat(data)? {
                    return d.image(Error::Malformed);
                }
            }
            b"IEND" | b"IHDR" => return Err(Error::Malformed),
            b"PLTE" => d.plte = Some(data),
            b"tRNS" => d.trns = Some(data),
            // an unknown critical chunk changes how the image is read
            _ if kind[0] & 0x20 == 0 => return Err(Error::Unsupported),
            // gAMA, cHRM, sRGB and iCCP are ignored on purpose: pixels as stored
            _ => {}
        }
        if d.rows.as_ref().is_some_and(Rows::done) {
            return d.image(Error::Malformed);
        }
    }
}

struct Decoder<'a> {
    hdr: Header,
    plte: Option<&'a [u8]>,
    trns: Option<&'a [u8]>,
    rows: Option<Rows>,
    inf: &'a mut Inflate,
}

impl Decoder<'_> {
    /// Inflates one IDAT's bytes into rows; true when the zlib stream ended before the image did.
    fn idat(&mut self, mut input: &[u8]) -> Result<bool, Error> {
        let rows = match self.rows.take() {
            Some(r) => r,
            None => Rows::new(self.hdr, Palette::new(&self.hdr, self.plte, self.trns)?),
        };
        let rows = self.rows.insert(rows);
        // stops reading once every row is in, so no stream inflates past the size the header implies
        while !input.is_empty() && !rows.done() {
            let p = self.inf.inflate(input, rows.room(), Flush::More).map_err(|_| Error::Malformed)?;
            if p.consumed == 0 && p.produced == 0 {
                return Err(Error::Malformed);
            }
            input = input.get(p.consumed..).ok_or(Error::Malformed)?;
            rows.filled(p.produced)?;
            if p.status == Status::Done && !rows.done() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The image once complete; one whose data ended early is given with the rows decoded so far and the
    /// rest transparent, as browsers show it, unless not one row was decoded, which is `early`.
    fn image(self, early: Error) -> Result<Image, Error> {
        match self.rows {
            Some(r) if r.done() || r.finished() > 0 => {
                Ok(Image { width: self.hdr.width, height: self.hdr.height, data: r.into_pixels() })
            }
            _ => Err(early),
        }
    }
}
