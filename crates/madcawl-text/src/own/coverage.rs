//! A glyph outline to an 8-bit coverage mask: the outline scaled to pixels, curves cut into lines, and each
//! pixel's covered area found exactly by accumulating the signed area every line adds to the pixels it
//! crosses (the method of font-rs and stb_truetype's second rasterizer). Winding is non-zero for outlines
//! whose overlapping contours turn the same way, which is how fonts draw them. No hinting.
//!
//! Only IEEE 754 addition, subtraction, multiplication, division and square root, with `floor`, `ceil`,
//! `abs`, `min` and `max`, which are exact, so a mask is the same to the bit on every machine.

use super::Fonts;
use super::sfnt::glyf::OutlineSink;
use crate::face::FaceId;

/// One glyph's coverage, 0 (none) to 255 (all), a byte a pixel, top row first. The mask's top left pixel
/// lies `left` pixels right of the pen and its top edge `top` pixels above the baseline.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Coverage {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// The largest mask side drawn, in pixels.
pub const MAX_MASK_SIDE: u32 = 2048;
// lines one glyph is cut into at most
const MAX_LINES: usize = 1 << 20;
// lines a curve is cut into at most
const MAX_PIECES: f32 = 256.0;
// how far, in pixels, the lines a curve is cut into stray from it at most
const TOLERANCE: f32 = 1.0 / 32.0;

// the outline in pixels, y down, cut into lines
struct Lines {
    scale: f32,
    offset: f32,
    lines: Vec<[f32; 4]>,
    at: (f32, f32),
    start: (f32, f32),
    full: bool,
}

impl Lines {
    fn px(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.scale + self.offset, -(y * self.scale))
    }

    fn to(&mut self, p: (f32, f32)) {
        if self.lines.len() >= MAX_LINES {
            self.full = true;
            return;
        }
        if p != self.at {
            self.lines.push([self.at.0, self.at.1, p.0, p.1]);
        }
        self.at = p;
    }
}

fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

fn pieces(deviation: f32) -> u32 {
    // NaN reads as one piece; the coordinates are checked for being finite before they are drawn
    (deviation.sqrt().ceil().min(MAX_PIECES) as u32).max(1)
}

impl OutlineSink for Lines {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.at = self.px(x, y);
        self.start = self.at;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.px(x, y);
        self.to(p);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (p0, p1, p2) = (self.at, self.px(cx, cy), self.px(x, y));
        // a quadratic strays from the chord of a piece 1/n of it long by |p0 - 2 p1 + p2| / (4 n^2) at most
        let dd = length(p0.0 - 2.0 * p1.0 + p2.0, p0.1 - 2.0 * p1.1 + p2.1);
        let n = pieces(dd / (4.0 * TOLERANCE));
        for i in 1..n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let (a, b, c) = (u * u, 2.0 * u * t, t * t);
            self.to((
                a * p0.0 + b * p1.0 + c * p2.0,
                a * p0.1 + b * p1.1 + c * p2.1,
            ));
        }
        self.to(p2);
    }

    fn cubic_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let (p0, p1, p2, p3) = (self.at, self.px(ax, ay), self.px(bx, by), self.px(x, y));
        // a cubic's second derivative is at most 6 times the larger second difference of its points
        let dd = length(p0.0 - 2.0 * p1.0 + p2.0, p0.1 - 2.0 * p1.1 + p2.1)
            .max(length(p1.0 - 2.0 * p2.0 + p3.0, p1.1 - 2.0 * p2.1 + p3.1));
        let n = pieces(0.75 * dd / TOLERANCE);
        for i in 1..n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.to((
                a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
                a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
            ));
        }
        self.to(p3);
    }

    fn close(&mut self) {
        let s = self.start;
        self.to(s);
    }
}

// adds the signed area line `l` (pixels, inside the mask) covers to each pixel it crosses, and its height
// to the pixel after, so that a running sum along a row gives each pixel's coverage
fn accumulate(acc: &mut [f32], stride: usize, height: usize, width: f32, l: [f32; 4]) {
    let [x0, y0, x1, y1] = l;
    if y0 == y1 {
        return;
    }
    let (dir, x0, y0, x1, y1) = if y0 < y1 {
        (1.0, x0, y0, x1, y1)
    } else {
        (-1.0, x1, y1, x0, y0)
    };
    let dxdy = (x1 - x0) / (y1 - y0);
    let mut x = x0;
    let end = (y1.ceil() as usize).min(height);
    for y in (y0.floor() as usize)..end {
        let row = y * stride;
        let yf = y as f32;
        let dy = (yf + 1.0).min(y1) - yf.max(y0);
        let next = (x + dxdy * dy).clamp(0.0, width);
        let d = dy * dir;
        let (a, b) = if x < next { (x, next) } else { (next, x) };
        let (af, bc) = (a.floor(), b.ceil());
        let (ai, bi) = (af as usize, bc as usize);
        if bi <= ai + 1 {
            let mid = 0.5 * (x + next) - af;
            acc[row + ai] += d - d * mid;
            acc[row + ai + 1] += d * mid;
        } else {
            let s = 1.0 / (b - a);
            let f0 = a - af;
            let a0 = 0.5 * s * (1.0 - f0) * (1.0 - f0);
            let f1 = b - bc + 1.0;
            let am = 0.5 * s * f1 * f1;
            acc[row + ai] += d * a0;
            if bi == ai + 2 {
                acc[row + ai + 1] += d * (1.0 - a0 - am);
            } else {
                let a1 = s * (1.5 - f0);
                acc[row + ai + 1] += d * (a1 - a0);
                for v in &mut acc[row + ai + 2..row + bi - 1] {
                    *v += d * s;
                }
                let a2 = a1 + (bi - ai - 3) as f32 * s;
                acc[row + bi - 1] += d * (1.0 - a2 - am);
            }
            acc[row + bi] += d * am;
        }
        x = next;
    }
}

impl Fonts {
    /// The coverage of glyph `glyph` of `face` at `size` pixels to the em, its pen `offset` of a pixel
    /// right of a whole pixel, into `out`; false when the face has no such glyph, its data is malformed, or
    /// the mask would be wider or taller than [`MAX_MASK_SIDE`]. A glyph without an outline gives an empty
    /// mask.
    pub fn coverage(
        &self,
        face: FaceId,
        glyph: u16,
        size: f32,
        offset: f32,
        out: &mut Coverage,
    ) -> bool {
        *out = Coverage::default();
        let Some(f) = self.face(face) else {
            return false;
        };
        if !(size > 0.0 && size.is_finite() && offset.is_finite()) {
            return false;
        }
        let mut lines = Lines {
            scale: size / f.info.units_per_em as f32,
            offset,
            lines: Vec::new(),
            at: (0.0, 0.0),
            start: (0.0, 0.0),
            full: false,
        };
        if !f.outline(glyph, &mut lines) {
            return false;
        }
        lines.close();
        if lines.full {
            return false;
        }
        fill_lines(&lines.lines, out)
    }
}

/// The coverage of the shape closed `lines` (`[x0, y0, x1, y1]` in pixels, y down) bound, by non-zero winding
/// as [`Fonts::coverage`] draws glyphs, into `out`, placed as a glyph's mask is with the pen at the origin;
/// false when a point is not finite or the mask would be wider or taller than [`MAX_MASK_SIDE`].
pub fn fill_lines(lines: &[[f32; 4]], out: &mut Coverage) -> bool {
    *out = Coverage::default();
    if lines.is_empty() {
        return true;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for l in lines {
        if !l.iter().all(|v| v.is_finite()) {
            return false;
        }
        x0 = x0.min(l[0]).min(l[2]);
        x1 = x1.max(l[0]).max(l[2]);
        y0 = y0.min(l[1]).min(l[3]);
        y1 = y1.max(l[1]).max(l[3]);
    }
    let (left, top) = (x0.floor(), y0.floor());
    let (w, h) = (x1.ceil() - left, y1.ceil() - top);
    if w > MAX_MASK_SIDE as f32 || h > MAX_MASK_SIDE as f32 {
        return false;
    }
    let (width, height) = (w as usize, h as usize);
    if width == 0 || height == 0 {
        return true;
    }
    // two columns more than the mask: a line on its right edge adds to the pixel after it
    let stride = width + 2;
    let mut acc = vec![0.0f32; stride * height];
    for l in lines {
        let l = [l[0] - left, l[1] - top, l[2] - left, l[3] - top];
        accumulate(&mut acc, stride, height, w, l);
    }
    let mut data = Vec::with_capacity(width * height);
    for row in acc.chunks_exact(stride) {
        let mut sum = 0.0f32;
        for &a in &row[..width] {
            sum += a;
            data.push((sum.abs().min(1.0) * 255.0 + 0.5) as u8);
        }
    }
    *out = Coverage {
        left: left as i32,
        top: -top as i32,
        width: width as u32,
        height: height as u32,
        data,
    };
    true
}

#[cfg(test)]
mod tests;
