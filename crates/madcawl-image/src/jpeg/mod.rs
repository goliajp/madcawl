//! JPEG: baseline, extended (8-bit huffman) and progressive, with one (gray), three (YCbCr or RGB) or four
//! (Adobe CMYK or YCCK) components, any sampling factors from 1 to 4, and restart intervals. Arithmetic
//! coding, lossless, hierarchical and 12-bit images are refused as unsupported.
//!
//! The pixels match libjpeg-turbo's defaults (the islow integer IDCT, fancy upsampling, its fixed-point
//! color conversion), which is what browsers show. An EXIF orientation is not applied: the pixels come out
//! in stored order.
//!
//! Damaged data is handled as libjpeg handles it, since browsers show what it gives: a code a huffman
//! table does not have reads as symbol 0, data that ends inside a restart interval leaves the rest of that
//! interval's coefficients as they were (zero, gray, unless an earlier scan set them) and decoding resumes
//! at the next RSTn marker, and a file cut short inside its scans gives the image decoded so far. A file
//! that ends before its first scan begins is `Truncated`.
//!
//! Memory: a sequential image decoded in one scan, the common case, becomes pixels one MCU row at a time,
//! so beyond the 4 bytes per pixel of the result it holds two MCU rows of samples. A progressive image
//! (or one whose components come in separate scans) keeps 128 bytes of coefficients per 8x8 block of each
//! component until its last scan, then turns them into samples a component at a time: the peak is the
//! larger of all coefficients plus the first component's samples, and all samples plus the result. For an
//! 8192x8192 4:2:0 image that is about 257 MiB sequential and 352 MiB progressive (coefficients 192 MiB,
//! samples 96 MiB, result 256 MiB); 4:4:4 progressive peaks at 7 bytes per pixel, 4:4:4:4 CMYK at 9.

mod bits;
mod entropy;
mod huffman;
mod idct;
mod markers;
mod output;
mod scan;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_robust;

use crate::{Error, Image, Limits, check};
use markers::Frame;
use output::{Color, Render};
use scan::Tables;

/// The size from the first frame header.
pub(crate) fn size(bytes: &[u8]) -> Result<(u32, u32), Error> {
    let mut pos = 2;
    loop {
        let (m, _, at) = markers::find(bytes, pos).ok_or(Error::Truncated)?;
        if markers::is_sof(m) {
            let (data, _) = markers::segment(bytes, at)?;
            if data.len() < 5 {
                return Err(Error::Malformed);
            }
            let h = u16::from_be_bytes([data[1], data[2]]);
            let w = u16::from_be_bytes([data[3], data[4]]);
            return Ok((u32::from(w), u32::from(h)));
        }
        pos = match m {
            0xd9 | 0xda => return Err(Error::Malformed),
            0x01 | 0xd0..=0xd8 => at,
            _ => markers::segment(bytes, at)?.1,
        };
    }
}

struct Decoder {
    tables: Tables,
    frame: Option<Frame>,
    jfif: bool,
    adobe: Option<u8>,
    /// decided at the first scan, as libjpeg reads the color space when it reaches it
    color: Option<Color>,
    /// coefficient visits left for scans; see `decode`
    budget: usize,
    scans: usize,
}

pub(crate) fn decode(bytes: &[u8], limits: Limits) -> Result<Image, Error> {
    decode_counting(bytes, limits).map(|(img, _)| img)
}

/// The image and how many scans were decoded.
fn decode_counting(bytes: &[u8], limits: Limits) -> Result<(Image, usize), Error> {
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return Err(Error::Malformed);
    }
    let mut d = Decoder {
        tables: Tables {
            quant: [None; 4],
            dc: [None, None, None, None],
            ac: [None, None, None, None],
            restart: 0,
        },
        frame: None,
        jfif: false,
        adobe: None,
        color: None,
        budget: 0,
        scans: 0,
    };
    let mut pos = 2;
    let mut eoi = false;
    while let Some((m, _, at)) = markers::find(bytes, pos) {
        if m == 0xd9 {
            eoi = true;
            break;
        }
        if matches!(m, 0x01 | 0xd0..=0xd8) {
            pos = at;
            continue;
        }
        let (data, next) = match markers::segment(bytes, at) {
            Ok(s) => s,
            Err(Error::Truncated) if d.scans > 0 => break,
            Err(e) => return Err(e),
        };
        pos = next;
        match m {
            0xc0..=0xc2 => {
                if d.frame.is_some() {
                    return Err(Error::Malformed);
                }
                let f = markers::frame(data, m == 0xc2)?;
                check(f.width as u32, f.height as u32, limits)?;
                // a sequential scan visits each of a block's 64 coefficients once and libjpeg's default
                // progressive script about three times that; this allows ten times, and a file of many
                // empty scans or long EOB runs still ends after work in proportion to the image
                let blocks: usize = f.comps.iter().map(|c| c.bw.saturating_mul(c.bh)).sum();
                d.budget = blocks.saturating_mul(640).saturating_add(bytes.len().saturating_mul(64));
                d.frame = Some(f);
            }
            0xc4 => markers::dht(data, &mut d.tables.dc, &mut d.tables.ac)?,
            0xdb => markers::dqt(data, &mut d.tables.quant)?,
            0xdd => {
                if data.len() < 2 {
                    return Err(Error::Malformed);
                }
                d.tables.restart = usize::from(u16::from_be_bytes([data[0], data[1]]));
            }
            0xe0 if markers::is_jfif(data) => d.jfif = true,
            0xee => d.adobe = markers::adobe_transform(data).or(d.adobe),
            0xda => {
                let color = match d.color {
                    Some(c) => c,
                    None => color(&d)?,
                };
                d.color = Some(color);
                let f = d.frame.as_mut().ok_or(Error::Malformed)?;
                let s = markers::sos(data, f)?;
                let coders = scan::prepare(f, &s, &d.tables)?;
                let cost = scan::cost(f, &s);
                if cost > d.budget {
                    break;
                }
                d.budget -= cost;
                d.scans += 1;
                let ri = d.tables.restart;
                if d.scans == 1 && !f.progressive && s.comps.len() == f.comps.len() {
                    // libjpeg's single-pass case: the image is complete after this scan, so each MCU row
                    // becomes pixels as soon as it is decoded and no further scan is read
                    markers::allocate(f, true);
                    let mut r = Render::streaming(f, color);
                    scan::decode(f, &s, &coders, ri, bytes, next, Some(&mut r));
                    return Ok((r.finish(), 1));
                }
                if d.scans == 1 {
                    markers::allocate(f, false);
                }
                pos = scan::decode(f, &s, &coders, ri, bytes, next, None);
            }
            m if markers::is_sof(m) || m == 0xcc => return Err(Error::Unsupported),
            _ => {}
        }
    }
    if d.scans == 0 {
        return Err(if eoi { Error::Malformed } else { Error::Truncated });
    }
    let color = d.color.ok_or(Error::Malformed)?;
    let f = d.frame.as_mut().ok_or(Error::Malformed)?;
    Ok((Render::whole(f, color), d.scans))
}

/// The color space, decided as libjpeg's default_decompress_parms does.
fn color(d: &Decoder) -> Result<Color, Error> {
    let f = d.frame.as_ref().ok_or(Error::Malformed)?;
    Ok(match f.comps.len() {
        1 => Color::Gray,
        3 if d.jfif => Color::YCbCr,
        3 => match d.adobe {
            Some(0) => Color::Rgb,
            Some(_) => Color::YCbCr,
            None if f.comps.iter().map(|c| c.id).eq(*b"RGB") => Color::Rgb,
            None => Color::YCbCr,
        },
        4 => match d.adobe {
            Some(0) | None => Color::Cmyk,
            Some(_) => Color::Ycck,
        },
        _ => return Err(Error::Unsupported),
    })
}
