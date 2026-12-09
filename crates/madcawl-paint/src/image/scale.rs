//! An image drawn into a rectangle of whole device pixels: each device pixel takes the average of the image
//! pixels under it weighted by the area each covers, exactly, in integer arithmetic, then is blended over
//! the canvas. Nothing is allocated, and the work is the device pixels drawn plus the image pixels under
//! them, so a large rectangle reaching far outside the canvas costs only what shows; what one draw spends
//! averaging is capped ([`MAX_AVERAGED`]).

use madcawl_image::Image;

use crate::list::RectF;
use crate::raster::Canvas;

// device coordinates are kept within this, so products of them and an image side stay far inside i64
const FAR: i64 = 1 << 31;

// a device coordinate to the pixel edge nearest it
fn snap(v: f32) -> i64 {
    ((v + 0.5).floor() as i64).clamp(-FAR, FAR)
}

/// Where an image is drawn on the canvas and how much of it shows, in device pixels: the whole rectangle
/// `[x0, x1) x [y0, y1)`, and the part of it inside the canvas and the clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Placed {
    pub whole: [i64; 4],
    pub shown: [i64; 4],
}

/// `rect` and `clip` (CSS px on the page) in the device pixels of a view at `view`, `scale` device pixels
/// per CSS px, on a canvas `size` pixels large; a pixel is inside the clip when its center is.
pub(crate) fn place(
    view: RectF,
    scale: f32,
    rect: RectF,
    clip: Option<RectF>,
    size: (usize, usize),
) -> Option<Placed> {
    let edges = |r: RectF| {
        [
            snap((r.x - view.x) * scale),
            snap((r.y - view.y) * scale),
            snap((r.right() - view.x) * scale),
            snap((r.bottom() - view.y) * scale),
        ]
    };
    let whole = edges(rect);
    let mut shown = [
        whole[0].max(0),
        whole[1].max(0),
        whole[2].min(size.0 as i64),
        whole[3].min(size.1 as i64),
    ];
    if let Some(c) = clip {
        let c = edges(c);
        shown = [
            shown[0].max(c[0]),
            shown[1].max(c[1]),
            shown[2].min(c[2]),
            shown[3].min(c[3]),
        ];
    }
    (whole[0] < whole[2] && whole[1] < whole[3] && shown[0] < shown[2] && shown[1] < shown[3])
        .then_some(Placed { whole, shown })
}

// the image pixels under device pixel `i` of `d` across `s` image pixels, as a range, and the weight of
// image pixel `j` in it: the length of their overlap in units of 1/d image pixel, which sum to `s`
fn span(i: i64, s: i64, d: i64) -> (i64, i64) {
    let lo = i * s / d;
    let hi = ((i + 1) * s + d - 1) / d;
    (lo, hi.min(s))
}

fn weight(i: i64, j: i64, s: i64, d: i64) -> u64 {
    (((i + 1) * s).min((j + 1) * d) - (i * s).max(j * d)) as u64
}

/// The most image pixels one raster draw averages: past this, a picture is drawn by taking the image pixel
/// under each device pixel's center, which costs what a filled rectangle of its size does. A page can list
/// one large image many times at many sizes, and averaging each costs the image pixels under it, so without
/// this its drawing time would grow with the image's size times the number of times it is listed.
pub(crate) const MAX_AVERAGED: u64 = 1 << 27;

/// The images of one raster draw, for a view at `view` drawn at `scale` device pixels per CSS px, and the
/// image pixels left to average.
pub(crate) struct Pictures {
    view: RectF,
    scale: f32,
    left: u64,
}

impl Pictures {
    pub(crate) fn new(view: RectF, scale: f32) -> Pictures {
        Pictures {
            view,
            scale: scale.max(0.01),
            left: MAX_AVERAGED,
        }
    }

    /// Draws `img` into `rect` (CSS px) on `canvas` under `clip`, its alpha scaled by `alpha`, over what
    /// is there.
    pub(crate) fn draw(
        &mut self,
        canvas: &mut Canvas,
        rect: RectF,
        clip: Option<RectF>,
        img: &Image,
        alpha: u8,
    ) {
        let size = (canvas.width, canvas.height);
        let Some(p) = place(self.view, self.scale, rect, clip, size) else {
            return;
        };
        if alpha == 0 || img.width == 0 || img.height == 0 {
            return;
        }
        let (sx, sy) = (i64::from(img.width), i64::from(img.height));
        let (dx, dy) = (p.whole[2] - p.whole[0], p.whole[3] - p.whole[1]);
        let under = |lo: i64, hi: i64, s: i64, d: i64| -> u64 {
            (lo..hi)
                .map(|i| {
                    let (a, b) = span(i, s, d);
                    (b - a) as u64
                })
                .sum()
        };
        let cost = under(p.shown[0] - p.whole[0], p.shown[2] - p.whole[0], sx, dx).saturating_mul(
            under(p.shown[1] - p.whole[1], p.shown[3] - p.whole[1], sy, dy),
        );
        if cost <= self.left {
            self.left -= cost;
            average(canvas, &p, img, alpha);
        } else {
            self.left = 0;
            nearest(canvas, &p, img, alpha);
        }
    }
}

// `src`, a premultiplied BGRA pixel, its alpha scaled by `alpha`, over the canvas pixel `d`
fn over(d: &mut [u8], src: [u64; 4], alpha: u8) {
    let src = src.map(|v| ((v * u64::from(alpha) + 127) / 255) as u32);
    if src[3] == 0 {
        return;
    }
    let keep = 255 - src[3].min(255);
    for (d, s) in d.iter_mut().zip(src) {
        // premultiplied input keeps this within 255; the min holds the line for input that is not
        *d = (s + (u32::from(*d) * keep + 127) / 255).min(255) as u8;
    }
}

// each shown device pixel the area-weighted average of the image pixels under it
fn average(canvas: &mut Canvas, p: &Placed, img: &Image, alpha: u8) {
    let (sx, sy) = (i64::from(img.width), i64::from(img.height));
    let (dx, dy) = (p.whole[2] - p.whole[0], p.whole[3] - p.whole[1]);
    let total = (sx * sy) as u64;
    let row_len = img.width as usize * 4;
    for py in p.shown[1]..p.shown[3] {
        let iy = py - p.whole[1];
        let (k0, k1) = span(iy, sy, dy);
        let out = py as usize * canvas.stride;
        for px in p.shown[0]..p.shown[2] {
            let ix = px - p.whole[0];
            let (j0, j1) = span(ix, sx, dx);
            let mut acc = [0u64; 4];
            for k in k0..k1 {
                let wy = weight(iy, k, sy, dy);
                let row = &img.data[k as usize * row_len..][..row_len];
                for j in j0..j1 {
                    let w = wy * weight(ix, j, sx, dx);
                    for (a, &v) in acc.iter_mut().zip(&row[j as usize * 4..j as usize * 4 + 4]) {
                        *a += w * u64::from(v);
                    }
                }
            }
            let at = out + px as usize * 4;
            over(
                &mut canvas.data[at..at + 4],
                acc.map(|v| (v + total / 2) / total),
                alpha,
            );
        }
    }
}

// each shown device pixel the image pixel under its center
fn nearest(canvas: &mut Canvas, p: &Placed, img: &Image, alpha: u8) {
    let (sx, sy) = (i64::from(img.width), i64::from(img.height));
    let (dx, dy) = (p.whole[2] - p.whole[0], p.whole[3] - p.whole[1]);
    let row_len = img.width as usize * 4;
    for py in p.shown[1]..p.shown[3] {
        let k = ((2 * (py - p.whole[1]) + 1) * sy / (2 * dy)) as usize;
        let row = &img.data[k * row_len..][..row_len];
        let out = py as usize * canvas.stride;
        for px in p.shown[0]..p.shown[2] {
            let j = ((2 * (px - p.whole[0]) + 1) * sx / (2 * dx)) as usize;
            let src = [0, 1, 2, 3].map(|c| u64::from(row[j * 4 + c]));
            let at = out + px as usize * 4;
            over(&mut canvas.data[at..at + 4], src, alpha);
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
