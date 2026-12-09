//! Prediction plus residual into the frame's planes, before the loop filter. Each macroblock is built
//! in a small work buffer whose border holds its neighbours, or libwebp's stand-ins at the frame's
//! edges: 127 above the first row, 129 left of the first column.

use super::idct;
use super::predict::{self, BPS};
use super::residual::Mb;

/// The origin of the 16x16 (or 8x8) block in a work buffer: one row down, eight columns in.
const O: usize = BPS + 8;

pub(super) struct Frame {
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
    pub ys: usize,
    pub uvs: usize,
    mbw: usize,
    yb: [u8; BPS * 17],
    ub: [u8; BPS * 9],
    vb: [u8; BPS * 9],
}

impl Frame {
    pub(super) fn new(mbw: usize, mbh: usize) -> Frame {
        Frame {
            y: vec![0; mbw * 16 * mbh * 16],
            u: vec![0; mbw * 8 * mbh * 8],
            v: vec![0; mbw * 8 * mbh * 8],
            ys: mbw * 16,
            uvs: mbw * 8,
            mbw,
            yb: [0; BPS * 17],
            ub: [0; BPS * 9],
            vb: [0; BPS * 9],
        }
    }

    pub(super) fn macroblock(&mut self, mx: usize, my: usize, mb: &Mb) {
        self.borders(mx, my);
        let (top, left) = (my > 0, mx > 0);
        if let Some(modes) = mb.i4 {
            for (n, &m) in modes.iter().enumerate() {
                let o = O + (n / 4) * 4 * BPS + (n % 4) * 4;
                predict::sub(&mut self.yb, o, m);
                residual(&mb.coeffs[n * 16..][..16], &mut self.yb, o);
            }
        } else {
            predict::block(&mut self.yb, O, 16, mb.ymode, top, left);
            for n in 0..16 {
                let o = O + (n / 4) * 4 * BPS + (n % 4) * 4;
                residual(&mb.coeffs[n * 16..][..16], &mut self.yb, o);
            }
        }
        for (k, b) in [&mut self.ub, &mut self.vb].into_iter().enumerate() {
            predict::block(b, O, 8, mb.uvmode, top, left);
            for n in 0..4 {
                let o = O + (n / 2) * 4 * BPS + (n % 2) * 4;
                residual(&mb.coeffs[256 + k * 64 + n * 16..][..16], b, o);
            }
        }
        let (ys, uvs) = (self.ys, self.uvs);
        for r in 0..16 {
            let at = (my * 16 + r) * ys + mx * 16;
            self.y[at..at + 16].copy_from_slice(&self.yb[O + r * BPS..][..16]);
        }
        for r in 0..8 {
            let at = (my * 8 + r) * uvs + mx * 8;
            self.u[at..at + 8].copy_from_slice(&self.ub[O + r * BPS..][..8]);
            self.v[at..at + 8].copy_from_slice(&self.vb[O + r * BPS..][..8]);
        }
    }

    fn borders(&mut self, mx: usize, my: usize) {
        let (ys, uvs) = (self.ys, self.uvs);
        let last = mx + 1 == self.mbw;
        border(&mut self.yb, &self.y, ys, 16, mx, my);
        border(&mut self.ub, &self.u, uvs, 8, mx, my);
        border(&mut self.vb, &self.v, uvs, 8, mx, my);
        // above-right of the 4x4 blocks: the next macroblock's bottom row, or this one's last pixel
        // repeated at the right edge; blocks lower down reuse the same four pixels
        let tr: [u8; 4] = if my == 0 {
            [127; 4]
        } else {
            let at = (my * 16 - 1) * ys + mx * 16;
            if last {
                [self.y[at + 15]; 4]
            } else {
                std::array::from_fn(|i| self.y[at + 16 + i])
            }
        };
        for r in [-1isize, 3, 7, 11] {
            let at = (O as isize + r * BPS as isize) as usize + 16;
            self.yb[at..at + 4].copy_from_slice(&tr);
        }
    }
}

// the row above (with the corner) and the column to the left of a `size` block
fn border(b: &mut [u8], plane: &[u8], stride: usize, size: usize, mx: usize, my: usize) {
    let (x0, y0) = (mx * size, my * size);
    if my == 0 {
        b[O - BPS - 1..O - BPS + size].fill(127);
    } else {
        let at = (y0 - 1) * stride + x0;
        b[O - BPS..O - BPS + size].copy_from_slice(&plane[at..at + size]);
        b[O - BPS - 1] = if mx == 0 { 129 } else { plane[at - 1] };
    }
    for r in 0..size {
        b[O + r * BPS - 1] = if mx == 0 {
            129
        } else {
            plane[(y0 + r) * stride + x0 - 1]
        };
    }
}

fn residual(c: &[i16], b: &mut [u8], o: usize) {
    if c.iter().any(|&v| v != 0) {
        idct::add(c, b, o, BPS);
    }
}
