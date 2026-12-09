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

/// One component's samples after the inverse DCT, at its own (downsampled) size: all of its rows, or a
/// ring of the last two MCU rows while a sequential scan is rendered as it is decoded.
struct Plane {
    data: Vec<u8>,
    stride: usize,
    /// rows held; row `r` is at `r % cap`
    cap: usize,
    /// rows decoded so far
    avail: usize,
    w: usize,
    rows: usize,
    /// the frame's maximum sampling factors over the component's
    hmax: usize,
    vmax: usize,
    h: usize,
    v: usize,
}

impl Plane {
    fn new(c: &Component, hmax: usize, vmax: usize, cap: usize) -> Plane {
        let stride = c.used_blocks().0 * 8;
        Plane {
            data: vec![0u8; stride * cap],
            stride,
            cap,
            avail: 0,
            w: c.w,
            rows: c.rows,
            hmax,
            vmax,
            h: c.h,
            v: c.v,
        }
    }

    /// Transforms the component's blocks held in `coefs` into rows.
    fn store(&mut self, c: &Component) {
        let (bw, bh) = c.used_blocks();
        let quant = c.quant.unwrap_or([0; 64]);
        for (i, line) in c.coefs.chunks_exact(c.bw).enumerate() {
            let by = c.row0 + i;
            if by >= bh {
                break;
            }
            let top = (by * 8) % self.cap;
            for (bx, blk) in line[..bw].iter().enumerate() {
                idct(blk, &quant, &mut self.data[top * self.stride + bx * 8..], self.stride);
            }
            self.avail = self.rows.min(by * 8 + 8);
        }
    }

    fn row(&self, r: usize) -> &[u8] {
        let at = (r % self.cap) * self.stride;
        &self.data[at..at + self.w]
    }

    /// Whether output row `y` can be made from the rows decoded so far.
    fn ready(&self, y: usize) -> bool {
        let last = if self.vmax == 2 * self.v { y / 2 + 1 } else { y * self.v / self.vmax };
        self.avail >= self.rows || last < self.avail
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

/// Component planes to pixels, row by row as the planes fill.
pub(super) struct Render {
    planes: Vec<Plane>,
    /// one upsampled row per component
    rows: Vec<Vec<u8>>,
    color: Color,
    width: usize,
    height: usize,
    /// the next output row
    y: usize,
    data: Vec<u8>,
}

impl Render {
    fn with(f: &Frame, color: Color, planes: Vec<Plane>) -> Render {
        Render {
            rows: planes.iter().map(|p| vec![0u8; f.width.max(2 * p.w)]).collect(),
            planes,
            color,
            width: f.width,
            height: f.height,
            y: 0,
            data: vec![0u8; f.width * f.height * 4],
        }
    }

    /// For a frame decoded in one sequential scan: planes hold two MCU rows, filled by `store`.
    pub fn streaming(f: &Frame, color: Color) -> Render {
        let single = f.comps.len() == 1;
        let planes = f.comps.iter().map(|c| Plane::new(c, f.hmax, f.vmax, 16 * if single { 1 } else { c.v }));
        Render::with(f, color, planes.collect())
    }

    /// For a frame whose coefficients are all decoded: transforms them, freeing each component's blocks
    /// before the next plane and the pixels are allocated.
    pub fn whole(f: &mut Frame, color: Color) -> Image {
        let (hmax, vmax) = (f.hmax, f.vmax);
        let mut planes = Vec::with_capacity(f.comps.len());
        for c in &mut f.comps {
            let mut p = Plane::new(c, hmax, vmax, c.used_blocks().1 * 8);
            c.row0 = 0;
            p.store(c);
            c.coefs = Vec::new();
            planes.push(p);
        }
        Render::with(f, color, planes).finish()
    }

    /// Transforms the MCU row of coefficients the frame holds.
    pub fn store(&mut self, f: &Frame) {
        for (p, c) in self.planes.iter_mut().zip(&f.comps) {
            p.store(c);
        }
    }

    /// Converts every output row the planes can give so far.
    pub fn emit(&mut self) {
        while self.y < self.height && self.planes.iter().all(|p| p.ready(self.y)) {
            for (p, row) in self.planes.iter().zip(&mut self.rows) {
                p.upsample(self.y, row);
            }
            let line = &mut self.data[self.y * self.width * 4..(self.y + 1) * self.width * 4];
            for (x, px) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let mut s = [0u8; 4];
                for (c, row) in self.rows.iter().enumerate() {
                    s[c] = row[x];
                }
                px.copy_from_slice(&pixel(self.color, &s));
            }
            self.y += 1;
        }
    }

    /// The image, rows no scan reached taken as decoded (zero coefficients, gray).
    pub fn finish(mut self) -> Image {
        for p in &mut self.planes {
            p.avail = p.rows;
        }
        self.emit();
        Image {
            width: self.width as u32,
            height: self.height as u32,
            data: self.data,
        }
    }
}
