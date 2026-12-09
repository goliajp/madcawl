//! component planes to pixels: inverse DCT, upsampling and color conversion
//!
//! Upsampling follows libjpeg-turbo with `do_fancy_upsampling` on, its default and what browsers show:
//! the triangular "fancy" filters for 2:1 horizontal (h2v1), 2:1 both ways (h2v2) and 2:1 vertical
//! (h1v2), each in libjpeg's integer arithmetic; every other ratio replicates the nearest sample (libjpeg's
//! int_upsample for whole ratios; libjpeg refuses fractional ones, which are replicated here the same way).

use super::idct::idct;
use super::markers::{Component, Frame};
use crate::Image;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Color {
    Gray,
    YCbCr,
    Rgb,
    /// Adobe CMYK, stored inverted
    Cmyk,
    Ycck,
}

/// One component's samples after the inverse DCT, at its own (downsampled) size.
struct Plane {
    data: Vec<u8>,
    stride: usize,
    w: usize,
    rows: usize,
    /// the frame's maximum sampling factors over the component's
    hmax: usize,
    vmax: usize,
    h: usize,
    v: usize,
}

fn plane(c: &mut Component, hmax: usize, vmax: usize) -> Plane {
    let (bw, bh) = c.used_blocks();
    let stride = bw * 8;
    let mut data = vec![0u8; stride * bh * 8];
    let quant = c.quant.unwrap_or([0; 64]);
    for by in 0..bh {
        for bx in 0..bw {
            let at = by * 8 * stride + bx * 8;
            idct(&c.coefs[by * c.bw + bx], &quant, &mut data[at..], stride);
        }
    }
    c.coefs = Vec::new();
    Plane {
        data,
        stride,
        w: c.w,
        rows: c.rows,
        hmax,
        vmax,
        h: c.h,
        v: c.v,
    }
}

impl Plane {
    fn row(&self, r: usize) -> &[u8] {
        &self.data[r * self.stride..r * self.stride + self.w]
    }

    /// Output row `y`, upsampled into `out` (at least the image width long).
    fn upsample(&self, y: usize, out: &mut [u8]) {
        let fancy = (self.hmax == 2 * self.h, self.vmax == 2 * self.v);
        let (hfull, vfull) = (self.hmax == self.h, self.vmax == self.v);
        if fancy.0 && vfull && self.w > 2 {
            h2v1(self.row(y), out);
        } else if fancy.0 && fancy.1 && self.w > 2 {
            let (r, near) = self.pair(y);
            h2v2(self.row(r), self.row(near), out);
        } else if hfull && fancy.1 {
            let (r, near) = self.pair(y);
            let (a, b, bias) = (self.row(r), self.row(near), if y.is_multiple_of(2) { 1 } else { 2 });
            for (o, (&x, &n)) in out.iter_mut().zip(a.iter().zip(b)) {
                *o = ((u16::from(x) * 3 + u16::from(n) + bias) >> 2) as u8;
            }
        } else {
            let src = self.row((y * self.v / self.vmax).min(self.rows - 1));
            for (x, o) in out.iter_mut().enumerate() {
                *o = src[(x * self.h / self.hmax).min(self.w - 1)];
            }
        }
    }

    /// For 2:1 vertical: the input row of output row `y` and its neighbour above (even `y`) or below (odd),
    /// the edge rows repeating themselves as libjpeg's context rows do.
    fn pair(&self, y: usize) -> (usize, usize) {
        let r = (y / 2).min(self.rows - 1);
        let near = if y.is_multiple_of(2) { r.saturating_sub(1) } else { (r + 1).min(self.rows - 1) };
        (r, near)
    }
}

fn h2v1(inp: &[u8], out: &mut [u8]) {
    let w = inp.len();
    let s = |i: usize| u16::from(inp[i]);
    out[0] = inp[0];
    out[1] = ((s(0) * 3 + s(1) + 2) >> 2) as u8;
    for c in 1..w - 1 {
        let v = s(c) * 3;
        out[2 * c] = ((v + s(c - 1) + 1) >> 2) as u8;
        out[2 * c + 1] = ((v + s(c + 1) + 2) >> 2) as u8;
    }
    out[2 * w - 2] = ((s(w - 1) * 3 + s(w - 2) + 1) >> 2) as u8;
    out[2 * w - 1] = inp[w - 1];
}

fn h2v2(inp: &[u8], near: &[u8], out: &mut [u8]) {
    let w = inp.len();
    let sum = |i: usize| u16::from(inp[i]) * 3 + u16::from(near[i]);
    let mut this = sum(0);
    let next = sum(1);
    out[0] = ((this * 4 + 8) >> 4) as u8;
    out[1] = ((this * 3 + next + 7) >> 4) as u8;
    let mut last = this;
    this = next;
    for c in 1..w - 1 {
        let next = sum(c + 1);
        out[2 * c] = ((this * 3 + last + 8) >> 4) as u8;
        out[2 * c + 1] = ((this * 3 + next + 7) >> 4) as u8;
        last = this;
        this = next;
    }
    out[2 * w - 2] = ((this * 3 + last + 8) >> 4) as u8;
    out[2 * w - 1] = ((this * 4 + 7) >> 4) as u8;
}

/// libjpeg's jdcolor.c YCbCr to RGB, 16-bit fixed point.
fn ycc(y: u8, cb: u8, cr: u8) -> [u8; 3] {
    let (y, cb, cr) = (i32::from(y), i32::from(cb) - 128, i32::from(cr) - 128);
    let half = 1 << 15;
    let r = y + ((91881 * cr + half) >> 16);
    let g = y + ((-22554 * cb + half - 46802 * cr) >> 16);
    let b = y + ((116130 * cb + half) >> 16);
    [r, g, b].map(|v| v.clamp(0, 255) as u8)
}

/// Inverted CMYK to RGB as Chromium's JPEG decoder does it: each channel times K over 255.
fn cmyk(c: u8, m: u8, y: u8, k: u8) -> [u8; 3] {
    let k = u32::from(k);
    [c, m, y].map(|v| (u32::from(v) * k / 255) as u8)
}

/// Premultiplied BGRA for one pixel from its component samples.
pub(super) fn pixel(color: Color, s: &[u8; 4]) -> [u8; 4] {
    let [r, g, b] = match color {
        Color::Gray => [s[0]; 3],
        Color::YCbCr => ycc(s[0], s[1], s[2]),
        Color::Rgb => [s[0], s[1], s[2]],
        Color::Cmyk => cmyk(s[0], s[1], s[2], s[3]),
        Color::Ycck => {
            let [r, g, b] = ycc(s[0], s[1], s[2]);
            cmyk(255 - r, 255 - g, 255 - b, s[3])
        }
    };
    [b, g, r, 255]
}

pub(super) fn render(f: &mut Frame, color: Color) -> Image {
    let (hmax, vmax, width, height) = (f.hmax, f.vmax, f.width, f.height);
    let planes: Vec<Plane> = f.comps.iter_mut().map(|c| plane(c, hmax, vmax)).collect();
    let mut rows: Vec<Vec<u8>> = planes.iter().map(|p| vec![0u8; width.max(2 * p.w)]).collect();
    let mut data = vec![0u8; width * height * 4];
    for (y, line) in data.chunks_exact_mut(width * 4).enumerate() {
        for (p, row) in planes.iter().zip(&mut rows) {
            p.upsample(y, row);
        }
        for (x, px) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let mut s = [0u8; 4];
            for (c, row) in rows.iter().enumerate() {
                s[c] = row[x];
            }
            px.copy_from_slice(&pixel(color, &s));
        }
    }
    Image {
        width: width as u32,
        height: height as u32,
        data,
    }
}
