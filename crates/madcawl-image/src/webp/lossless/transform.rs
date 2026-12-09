//! The four VP8L transforms and their inverses.

use super::bits::Bits;
use super::{coded, sub_size};
use crate::Error;

pub(super) enum Transform {
    Predictor {
        bits: u32,
        modes: Vec<u32>,
    },
    Color {
        bits: u32,
        codes: Vec<u32>,
    },
    SubtractGreen,
    /// `width` is the image's before the pixels were bundled.
    Index {
        bits: u32,
        palette: Vec<u32>,
        width: usize,
    },
}

impl Transform {
    pub(super) fn read(br: &mut Bits, kind: u32, w: usize, h: usize) -> Result<Transform, Error> {
        Ok(match kind {
            0 | 1 => {
                let bits = br.read(3)? + 2;
                let data = coded(br, sub_size(w, bits), sub_size(h, bits), false)?;
                if kind == 0 {
                    Transform::Predictor { bits, modes: data }
                } else {
                    Transform::Color { bits, codes: data }
                }
            }
            2 => Transform::SubtractGreen,
            _ => {
                let n = br.read(8)? as usize + 1;
                let bits = match n {
                    0..=2 => 3,
                    3..=4 => 2,
                    5..=16 => 1,
                    _ => 0,
                };
                let deltas = coded(br, n, 1, false)?;
                // indices past the palette read transparent black
                let mut palette = vec![0u32; 256];
                let mut prev = 0;
                for (p, &d) in palette.iter_mut().zip(&deltas) {
                    prev = add(prev, d);
                    *p = prev;
                }
                Transform::Index {
                    bits,
                    palette,
                    width: w,
                }
            }
        })
    }

    /// The width of the image this transform's output is coded as.
    pub(super) fn coded_width(&self, w: usize) -> usize {
        match self {
            Transform::Index { bits, .. } => sub_size(w, *bits),
            _ => w,
        }
    }

    pub(super) fn undo(&self, mut px: Vec<u32>, h: usize) -> Vec<u32> {
        match self {
            Transform::Predictor { bits, modes } => {
                let w = px.len() / h;
                predict(&mut px, w, *bits, modes);
                px
            }
            Transform::Color { bits, codes } => {
                let w = px.len() / h;
                cross_color(&mut px, w, *bits, codes);
                px
            }
            Transform::SubtractGreen => {
                for p in &mut px {
                    let g = (*p >> 8) & 0xff;
                    let rb = ((*p & 0x00ff00ff) + (g << 16 | g)) & 0x00ff00ff;
                    *p = (*p & 0xff00ff00) | rb;
                }
                px
            }
            Transform::Index {
                bits,
                palette,
                width,
            } => unbundle(&px, h, *width, *bits, palette),
        }
    }
}

fn add(a: u32, b: u32) -> u32 {
    let ag = (a & 0xff00ff00).wrapping_add(b & 0xff00ff00) & 0xff00ff00;
    let rb = (a & 0x00ff00ff).wrapping_add(b & 0x00ff00ff) & 0x00ff00ff;
    ag | rb
}

fn avg2(a: u32, b: u32) -> u32 {
    (((a ^ b) & 0xfefefefe) >> 1) + (a & b)
}

fn channels(p: u32) -> [i32; 4] {
    [24, 16, 8, 0].map(|s| ((p >> s) & 0xff) as i32)
}

fn pack(c: [i32; 4]) -> u32 {
    c.iter()
        .fold(0, |acc, &v| acc << 8 | v.clamp(0, 255) as u32)
}

fn select(t: u32, l: u32, tl: u32) -> u32 {
    let (a, b, c) = (channels(t), channels(l), channels(tl));
    let d: i32 = (0..4)
        .map(|i| (b[i] - c[i]).abs() - (a[i] - c[i]).abs())
        .sum();
    if d <= 0 { t } else { l }
}

fn clamp_add_sub_full(a: u32, b: u32, c: u32) -> u32 {
    let (a, b, c) = (channels(a), channels(b), channels(c));
    pack([0, 1, 2, 3].map(|i| a[i] + b[i] - c[i]))
}

fn clamp_add_sub_half(a: u32, b: u32, c: u32) -> u32 {
    let (m, c) = (channels(avg2(a, b)), channels(c));
    pack([0, 1, 2, 3].map(|i| m[i] + (m[i] - c[i]) / 2))
}

fn predictor(mode: u32, l: u32, t: u32, tl: u32, tr: u32) -> u32 {
    match mode {
        1 => l,
        2 => t,
        3 => tr,
        4 => tl,
        5 => avg2(avg2(l, tr), t),
        6 => avg2(l, tl),
        7 => avg2(l, t),
        8 => avg2(tl, t),
        9 => avg2(t, tr),
        10 => avg2(avg2(l, tl), avg2(t, tr)),
        11 => select(t, l, tl),
        12 => clamp_add_sub_full(l, t, tl),
        13 => clamp_add_sub_half(l, t, tl),
        // 0, and 14 and 15 which the format leaves unused
        _ => 0xff000000,
    }
}

// in place: every neighbour a prediction reads is already restored, and the pixel above-right of a row's
// last pixel is the first pixel of its own row, as the format defines
fn predict(px: &mut [u32], w: usize, bits: u32, modes: &[u32]) {
    let tiles = sub_size(w, bits);
    for y in 0..px.len() / w {
        for x in 0..w {
            let i = y * w + x;
            let pred = if y == 0 {
                if x == 0 { 0xff000000 } else { px[i - 1] }
            } else if x == 0 {
                px[i - w]
            } else {
                let mode = (modes[(y >> bits) * tiles + (x >> bits)] >> 8) & 0xf;
                predictor(mode, px[i - 1], px[i - w], px[i - w - 1], px[i - w + 1])
            };
            px[i] = add(px[i], pred);
        }
    }
}

fn delta(pred: u32, c: u32) -> i32 {
    (i32::from(pred as u8 as i8) * i32::from(c as u8 as i8)) >> 5
}

fn cross_color(px: &mut [u32], w: usize, bits: u32, codes: &[u32]) {
    let tiles = sub_size(w, bits);
    for (i, p) in px.iter_mut().enumerate() {
        let (x, y) = (i % w, i / w);
        let m = codes[(y >> bits) * tiles + (x >> bits)];
        let (g2r, g2b, r2b) = (m, m >> 8, m >> 16);
        let g = *p >> 8;
        let r = (((*p >> 16) & 0xff) as i32 + delta(g2r, g)) & 0xff;
        let b = ((*p & 0xff) as i32 + delta(g2b, g) + delta(r2b, r as u32)) & 0xff;
        *p = (*p & 0xff00ff00) | (r as u32) << 16 | b as u32;
    }
}

// palette lookup; with bundling, each coded pixel's green holds 2, 4 or 8 indices, lowest bits first
fn unbundle(px: &[u32], h: usize, w: usize, bits: u32, palette: &[u32]) -> Vec<u32> {
    let coded_w = sub_size(w, bits);
    let per = 1usize << bits;
    let ibits = 8 >> bits;
    let mask = (1u32 << ibits) - 1;
    let mut out = Vec::with_capacity(w * h);
    for row in px.chunks_exact(coded_w).take(h) {
        for x in 0..w {
            let packed = (row[x >> bits] >> 8) & 0xff;
            let idx = (packed >> ((x & (per - 1)) as u32 * ibits)) & mask;
            out.push(palette[idx as usize]);
        }
    }
    out
}
