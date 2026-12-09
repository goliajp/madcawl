//! JPEG: baseline, extended (8-bit huffman) and progressive, with one (gray), three (YCbCr or RGB) or four
//! (Adobe CMYK or YCCK) components, any sampling factors from 1 to 4, and restart intervals. Arithmetic
//! coding, lossless, hierarchical and 12-bit images are refused as unsupported.
//!
//! The pixels match libjpeg-turbo's defaults (the islow integer IDCT, fancy upsampling, its fixed-point
//! color conversion), which is what browsers show. An EXIF orientation is not applied: the pixels come out
//! in stored order. A file cut short or corrupt inside its scans gives the image with the missing
//! coefficients left zero, as browsers show partial images; one that ends before its first scan begins is
//! `Truncated`.

mod entropy;
mod huffman;
mod idct;
mod markers;
mod output;
mod scan;

#[cfg(test)]
mod tests;

use crate::{Error, Image, Limits, check};
use markers::Frame;
use output::Color;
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
    /// block visits left for scans; see `decode`
    budget: usize,
    scans: usize,
}

pub(crate) fn decode(bytes: &[u8], limits: Limits) -> Result<Image, Error> {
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
                let mut f = markers::frame(data, m == 0xc2)?;
                check(f.width as u32, f.height as u32, limits)?;
                markers::allocate(&mut f);
                // a scan visits each block once, so this allows dozens of full passes over the image: far
                // more than any encoder writes, while a file of many empty scans cannot loop without end
                let blocks: usize = f.comps.iter().map(|c| c.bw * c.bh).sum();
                d.budget = 32 * blocks + 8 * bytes.len();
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
            0xe0 if data.starts_with(b"JFIF\0") => d.jfif = true,
            0xee => d.adobe = markers::adobe_transform(data).or(d.adobe),
            0xda => {
                let f = d.frame.as_mut().ok_or(Error::Malformed)?;
                let s = markers::sos(data, f)?;
                scan::prepare(f, &s, &d.tables)?;
                let cost = scan::cost(f, &s);
                if cost > d.budget {
                    break;
                }
                d.budget -= cost;
                d.scans += 1;
                pos = scan::decode(f, &s, &d.tables, bytes, next)?;
            }
            m if markers::is_sof(m) || m == 0xcc => return Err(Error::Unsupported),
            _ => {}
        }
    }
    if d.scans == 0 {
        return Err(if eoi { Error::Malformed } else { Error::Truncated });
    }
    let color = color(&d)?;
    let f = d.frame.as_mut().ok_or(Error::Malformed)?;
    Ok(output::render(f, color))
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
