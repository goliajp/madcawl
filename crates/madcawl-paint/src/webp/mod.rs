//! A bitmap to a lossless WebP (VP8L), written here rather than through a platform encoder, so the same
//! bytes come out on every platform.
//!
//! What it uses of the format: the subtract-green transform; no colour cache; one group of prefix codes
//! for the whole image; backward references only to the pixel before and the pixel above, which is what
//! a page has most of (runs of one colour, rows repeated). The codes are canonical Huffman codes limited to
//! 15 bits, their lengths coded with a code limited to 7.

mod bits;
mod huffman;
#[cfg(test)]
mod tests;

use crate::raster::{Bitmap, MAX_SIDE};
use bits::Bits;

/// The longest backward reference VP8L has.
const MAX_COPY: usize = 4096;
/// The shortest run worth a backward reference over literals.
const MIN_COPY: usize = 3;
/// Green, the 24 length prefixes after it; there is no colour cache.
const GREEN: usize = 256 + 24;
const DIST: usize = 40;
/// The distance codes of the pixel above and the pixel before, from VP8L's table of nearby pixels.
const ABOVE: u32 = 1;
const BEFORE: u32 = 2;

enum Token {
    Pixel(u32),
    Copy { len: u32, dist: u32 },
}

/// `bm` as the bytes of a lossless WebP file; premultiplied pixels are written unpremultiplied, as WebP
/// stores them.
pub fn encode_webp(bm: &Bitmap) -> Vec<u8> {
    assert!(
        (1..=MAX_SIDE).contains(&bm.width) && (1..=MAX_SIDE).contains(&bm.height),
        "VP8L holds 1 to 16384 pixels a side"
    );
    let mut px = argb(bm);
    let alpha = px.iter().any(|p| p >> 24 != 0xff);
    for p in &mut px {
        *p = subtract_green(*p);
    }
    let tokens = backward_refs(&px, bm.width);
    let data = stream(&tokens, bm.width, bm.height, alpha);
    riff(&data)
}

// premultiplied BGRA to unpremultiplied ARGB words
fn argb(bm: &Bitmap) -> Vec<u32> {
    let un = |c: u8, a: u8| match a {
        0 => 0,
        255 => c as u32,
        _ => ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255),
    };
    bm.data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[b, g, r, a]| (a as u32) << 24 | un(r, a) << 16 | un(g, a) << 8 | un(b, a))
        .collect()
}

fn subtract_green(p: u32) -> u32 {
    let g = (p >> 8) & 0xff;
    let r = ((p >> 16).wrapping_sub(g)) & 0xff;
    let b = p.wrapping_sub(g) & 0xff;
    (p & 0xff00_ff00) | r << 16 | b
}

// how many pixels from `i` on repeat the ones `d` before them
fn run(px: &[u32], i: usize, d: usize) -> usize {
    let max = (px.len() - i).min(MAX_COPY);
    (0..max).take_while(|&k| px[i + k] == px[i + k - d]).count()
}

// literals, and a copy of the pixel before or above wherever the longer of the two is long enough
fn backward_refs(px: &[u32], width: usize) -> Vec<Token> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < px.len() {
        let before = if i >= 1 { run(px, i, 1) } else { 0 };
        let above = if i >= width { run(px, i, width) } else { 0 };
        let (len, dist) = if above > before {
            (above, ABOVE)
        } else {
            (before, BEFORE)
        };
        if len >= MIN_COPY {
            out.push(Token::Copy {
                len: len as u32,
                dist,
            });
            i += len;
        } else {
            out.push(Token::Pixel(px[i]));
            i += 1;
        }
    }
    out
}

/// A length or distance as VP8L codes it: its prefix symbol, and how many extra bits hold what value.
fn prefix(v: u32) -> (usize, u32, u32) {
    let n = v - 1;
    if n < 2 {
        return (n as usize, 0, 0);
    }
    let high = 31 - n.leading_zeros();
    let second = (n >> (high - 1)) & 1;
    let extra = high - 1;
    ((2 * high + second) as usize, extra, n & ((1 << extra) - 1))
}

// the five histograms: green and length prefixes, red, blue, alpha, distance prefixes
fn histograms(tokens: &[Token]) -> [Vec<u32>; 5] {
    let mut h = [GREEN, 256, 256, 256, DIST].map(|n| vec![0u32; n]);
    for t in tokens {
        match *t {
            Token::Pixel(p) => {
                h[0][(p >> 8 & 0xff) as usize] += 1;
                h[1][(p >> 16 & 0xff) as usize] += 1;
                h[2][(p & 0xff) as usize] += 1;
                h[3][(p >> 24) as usize] += 1;
            }
            Token::Copy { len, dist } => {
                h[0][256 + prefix(len).0] += 1;
                h[4][prefix(dist).0] += 1;
            }
        }
    }
    h
}

// the VP8L bitstream: header, transforms, codes, then the image
fn stream(tokens: &[Token], width: usize, height: usize, alpha: bool) -> Vec<u8> {
    let mut b = Bits::new();
    b.put(0x2f, 8);
    b.put(width as u32 - 1, 14);
    b.put(height as u32 - 1, 14);
    b.put(alpha as u32, 1);
    b.put(0, 3);
    // one transform, subtract green, then no more
    b.put(1, 1);
    b.put(2, 2);
    b.put(0, 1);
    // no colour cache, no meta prefix codes
    b.put(0, 1);
    b.put(0, 1);
    let h = histograms(tokens);
    let codes = h.map(|c| huffman::write(&mut b, &c));
    let [green, red, blue, alpha, dist] = &codes;
    for t in tokens {
        match *t {
            Token::Pixel(p) => {
                green.put(&mut b, (p >> 8 & 0xff) as usize);
                red.put(&mut b, (p >> 16 & 0xff) as usize);
                blue.put(&mut b, (p & 0xff) as usize);
                alpha.put(&mut b, (p >> 24) as usize);
            }
            Token::Copy { len, dist: d } => {
                let (s, n, v) = prefix(len);
                green.put(&mut b, 256 + s);
                b.put(v, n);
                let (s, n, v) = prefix(d);
                dist.put(&mut b, s);
                b.put(v, n);
            }
        }
    }
    b.finish()
}

fn riff(data: &[u8]) -> Vec<u8> {
    let pad = data.len() & 1;
    let mut out = Vec::with_capacity(20 + data.len() + pad);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((12 + data.len() + pad) as u32).to_le_bytes());
    out.extend_from_slice(b"WEBPVP8L");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    out.resize(out.len() + pad, 0);
    out
}
