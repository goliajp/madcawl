//! A bitmap to PNG, written here: 8-bit RGB when every pixel is opaque, else RGBA with the alpha
//! undone; each row filtered by whichever of the five filters gives the smallest sum of absolute
//! values (the usual heuristic), compressed by torajs-flate at its default level. The same bitmap
//! gives the same bytes on every platform.

use std::io;
use std::path::Path;

use torajs_flate::cpu::CpuFeatures;
use torajs_flate::deflate::{Deflate, Level};
use torajs_flate::{Flush, Format, Status, crc32};

use crate::raster::Bitmap;

// the most bytes of compressed data in one IDAT chunk
const IDAT: usize = 1 << 20;

/// Writes `bm` to `path` as an sRGB PNG with alpha.
pub fn write_png(bm: &Bitmap, path: &Path) -> io::Result<()> {
    std::fs::write(path, encode_png(bm)?)
}

/// `bm` as the bytes of an sRGB PNG with alpha; an error for a bitmap with no pixels, which PNG cannot hold.
pub fn encode_png(bm: &Bitmap) -> io::Result<Vec<u8>> {
    if bm.width == 0 || bm.height == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a PNG has at least one pixel",
        ));
    }
    let opaque = bm.data.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let bpp = if opaque { 3 } else { 4 };
    let data = compress(bm, bpp)?;
    let mut out = Vec::with_capacity(data.len() + 128);
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = [0u8; 13];
    ihdr[..4].copy_from_slice(&(bm.width as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(bm.height as u32).to_be_bytes());
    // 8 bits a sample, truecolor with or without alpha; deflate, adaptive filtering, no interlace
    ihdr[8] = 8;
    ihdr[9] = if opaque { 2 } else { 6 };
    chunk(&mut out, b"IHDR", &ihdr);
    // perceptual rendering intent
    chunk(&mut out, b"sRGB", &[0]);
    for part in data.chunks(IDAT) {
        chunk(&mut out, b"IDAT", part);
    }
    chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let at = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32::crc32(CpuFeatures::compile_time(), &out[at..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

// row `y` of `bm` as straight RGB or RGBA samples
fn unpremultiply(bm: &Bitmap, y: usize, bpp: usize, row: &mut [u8]) {
    let src = &bm.data[y * bm.width * 4..(y + 1) * bm.width * 4];
    for (p, o) in src.as_chunks::<4>().0.iter().zip(row.chunks_exact_mut(bpp)) {
        let a = p[3] as u32;
        let un = |v: u8| match a {
            0 => 0,
            255 => v,
            _ => ((v as u32 * 255 + a / 2) / a).min(255) as u8,
        };
        o[0] = un(p[2]);
        o[1] = un(p[1]);
        o[2] = un(p[0]);
        if bpp == 4 {
            o[3] = p[3];
        }
    }
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i16 + b as i16 - c as i16;
    let (pa, pb, pc) = (
        (p - a as i16).abs(),
        (p - b as i16).abs(),
        (p - c as i16).abs(),
    );
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

// `row` filtered by filter `kind` against the row above, `prev`, into `out` (its first byte the kind)
fn filter(kind: u8, row: &[u8], prev: &[u8], bpp: usize, out: &mut [u8]) {
    out[0] = kind;
    for i in 0..row.len() {
        let a = if i >= bpp { row[i - bpp] } else { 0 };
        let c = if i >= bpp { prev[i - bpp] } else { 0 };
        let b = prev[i];
        let pred = match kind {
            0 => 0,
            1 => a,
            2 => b,
            3 => ((a as u16 + b as u16) / 2) as u8,
            _ => paeth(a, b, c),
        };
        out[i + 1] = row[i].wrapping_sub(pred);
    }
}

// how far a filtered row is from zero, its bytes taken as signed
fn cost(filtered: &[u8]) -> u64 {
    filtered[1..]
        .iter()
        .map(|&v| (v as i8).unsigned_abs() as u64)
        .sum()
}

// the filtered rows of `bm` compressed as one zlib stream
fn compress(bm: &Bitmap, bpp: usize) -> io::Result<Vec<u8>> {
    let mut mem = vec![0u64; Deflate::SIZE.div_ceil(8)];
    // SAFETY: a zeroed `u64` buffer viewed as bytes of the same length, so 8-byte aligned
    let bytes =
        unsafe { std::slice::from_raw_parts_mut(mem.as_mut_ptr().cast::<u8>(), mem.len() * 8) };
    // SAFETY: `bytes` is zeroed, 8-byte aligned and at least `SIZE` long
    let d = unsafe { Deflate::from_zeroed(bytes) };
    d.reset(Format::Zlib, Level::DEFAULT, CpuFeatures::compile_time());
    let n = bm.width * bpp;
    let (mut prev, mut row) = (vec![0u8; n], vec![0u8; n]);
    let (mut best, mut trial) = (vec![0u8; n + 1], vec![0u8; n + 1]);
    let mut buf = vec![0u8; 1 << 16];
    let mut out = Vec::new();
    for y in 0..bm.height {
        unpremultiply(bm, y, bpp, &mut row);
        filter(0, &row, &prev, bpp, &mut best);
        let mut least = cost(&best);
        for kind in 1..5 {
            filter(kind, &row, &prev, bpp, &mut trial);
            let c = cost(&trial);
            if c < least {
                least = c;
                std::mem::swap(&mut best, &mut trial);
            }
        }
        feed(d, &best, Flush::More, &mut buf, &mut out)?;
        std::mem::swap(&mut prev, &mut row);
    }
    feed(d, &[], Flush::Finish, &mut buf, &mut out)?;
    Ok(out)
}

fn feed(
    d: &mut Deflate,
    mut input: &[u8],
    flush: Flush,
    buf: &mut [u8],
    out: &mut Vec<u8>,
) -> io::Result<()> {
    loop {
        let p = d
            .deflate(input, buf, flush)
            .map_err(|e| io::Error::other(format!("deflate: {e}")))?;
        out.extend_from_slice(&buf[..p.produced]);
        input = &input[p.consumed..];
        match p.status {
            Status::Done => return Ok(()),
            Status::NeedInput if flush == Flush::More => return Ok(()),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fnv(bytes: &[u8]) -> u64 {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
            (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
        })
    }

    #[test]
    fn chunks_are_framed_and_the_bytes_are_fixed() {
        let (w, h) = (37, 11);
        let data = (0..w * h)
            .flat_map(|i| {
                let v = (i * 29 % 251) as u8;
                [v, v / 2, 255 - v, if i % 7 == 0 { v / 2 + 1 } else { 255 }]
            })
            .collect::<Vec<u8>>();
        // premultiplied: no channel above alpha
        let data = data
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0].min(p[3]), p[1].min(p[3]), p[2].min(p[3]), p[3]])
            .collect();
        let bm = Bitmap {
            width: w,
            height: h,
            data,
        };
        let png = encode_png(&bm).unwrap();
        let mut at = 8;
        let mut kinds = Vec::new();
        while at < png.len() {
            let n = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
            let body = &png[at + 4..at + 8 + n];
            let crc = u32::from_be_bytes(png[at + 8 + n..at + 12 + n].try_into().unwrap());
            assert_eq!(crc, crc32::crc32(CpuFeatures::portable(), body));
            kinds.push(String::from_utf8_lossy(&body[..4]).into_owned());
            at += 12 + n;
        }
        assert_eq!(kinds, ["IHDR", "sRGB", "IDAT", "IEND"]);
        // the same on every platform: a change here changes every picture written
        assert_eq!(fnv(&png), 0xd9c9_3900_7201_878f);
        let empty = Bitmap {
            width: 0,
            height: 3,
            data: Vec::new(),
        };
        assert_eq!(
            encode_png(&empty).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
