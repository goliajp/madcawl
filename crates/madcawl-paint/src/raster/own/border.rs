//! Borders: each side a trapezoid from the border box edge to the padding box edge, mitred at the corners,
//! drawn as bands across its width for the line styles made of several, as the CoreGraphics raster draws
//! them; dashes as butt-ended pieces along the side's middle, dots as round ones.

use std::f32::consts::FRAC_1_SQRT_2;

use madcawl_text::Coverage;

use super::paint::Painter;
use crate::list::{Line, RectF, Rgba};

type P = (f32, f32);

fn lerp(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

// the outer and inner corners at the start and end of side `k` (top, right, bottom, left, clockwise)
fn side(r: RectF, w: [f32; 4], k: usize) -> [P; 4] {
    let (x, y, rt, b) = (r.x, r.y, r.right(), r.bottom());
    let (ix, iy, irt, ib) = (x + w[3], y + w[0], rt - w[1], b - w[2]);
    match k {
        0 => [(x, y), (rt, y), (irt, iy), (ix, iy)],
        1 => [(rt, y), (rt, b), (irt, ib), (irt, iy)],
        2 => [(rt, b), (x, b), (ix, ib), (irt, ib)],
        _ => [(x, b), (x, y), (ix, iy), (ix, ib)],
    }
}

fn shade(c: Rgba, k: f32) -> Rgba {
    let [r, g, b, a] = c.0;
    let f = |v: u8| (v as f32 * k + 0.5).floor().clamp(0.0, 255.0) as u8;
    Rgba([f(r), f(g), f(b), a])
}

fn band(p: &mut Painter, q: [P; 4], t0: f32, t1: f32, c: Rgba, sc: &mut Coverage) {
    let [o1, o2, i2, i1] = q;
    let pts = [
        lerp(o1, i1, t0),
        lerp(o2, i2, t0),
        lerp(o2, i2, t1),
        lerp(o1, i1, t1),
    ];
    p.polygon(&pts, c, sc);
}

// a circle of radius 1 as a 32-sided polygon: cos and sin of k * 2π / 32, written out so that no math
// library is called
const CIRCLE: [P; 8] = [
    (1.0, 0.0),
    (0.980_785_3, 0.195_090_32),
    (0.923_879_5, 0.382_683_43),
    (0.831_469_6, 0.555_570_24),
    (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
    (0.555_570_24, 0.831_469_6),
    (0.382_683_43, 0.923_879_5),
    (0.195_090_32, 0.980_785_3),
];

fn dot(p: &mut Painter, c: P, r: f32, color: Rgba, sc: &mut Coverage) {
    let mut pts = [(0.0, 0.0); 32];
    for (k, &(x, y)) in CIRCLE.iter().enumerate() {
        pts[k] = (c.0 + r * x, c.1 + r * y);
        pts[k + 8] = (c.0 - r * y, c.1 + r * x);
        pts[k + 16] = (c.0 - r * x, c.1 - r * y);
        pts[k + 24] = (c.0 + r * y, c.1 - r * x);
    }
    p.polygon(&pts, color, sc);
}

// dashes 3 widths long with gaps as long, or dots a width across every 2 widths, along the side's middle
fn dashes(p: &mut Painter, q: [P; 4], w: f32, c: Rgba, dotted: bool, sc: &mut Coverage) {
    let [o1, o2, i2, i1] = q;
    let (a, b) = (lerp(o1, i1, 0.5), lerp(o2, i2, 0.5));
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    if !(len > 0.0 && w > 0.0) {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let (nx, ny) = (-uy * w * 0.5, ux * w * 0.5);
    let step = if dotted { 2.0 * w } else { 6.0 * w };
    // only the pieces whose span along the side can reach the clip, at most MAX_PIECES of them
    let (s_lo, s_hi) = visible_span(p, a, (ux, uy), len, w);
    let first = ((s_lo - 3.0 * w) / step).floor().max(0.0);
    let last = (s_hi / step).ceil().min((len / step).ceil());
    if first >= last {
        return;
    }
    let (first, last) = (first as usize, last as usize);
    for k in first..last.min(first + MAX_PIECES) {
        let s = k as f32 * step;
        if dotted {
            dot(p, (a.0 + ux * s, a.1 + uy * s), w * 0.5, c, sc);
        } else {
            let e = (s + 3.0 * w).min(len);
            let (s0, s1) = ((a.0 + ux * s, a.1 + uy * s), (a.0 + ux * e, a.1 + uy * e));
            let quad = [
                (s0.0 + nx, s0.1 + ny),
                (s1.0 + nx, s1.1 + ny),
                (s1.0 - nx, s1.1 - ny),
                (s0.0 - nx, s0.1 - ny),
            ];
            p.polygon(&quad, c, sc);
        }
    }
}

// most dashes or dots drawn on one side
const MAX_PIECES: usize = 1 << 16;

// the stretch [lo, hi] of distances along the side from `a` in direction `u` whose pieces (half-width
// `w`) may touch the clip, by the slab method on the clip widened by the width
fn visible_span(p: &Painter, a: P, u: P, len: f32, w: f32) -> (f32, f32) {
    let c = p.clip;
    let pad = 2.0 * w;
    let (ax, ay) = p.device(a.0, a.1);
    let (ux, uy) = (p.px(u.0), p.px(u.1));
    let (mut lo, mut hi) = (0.0f32, len);
    for (o, d, min, max) in [(ax, ux, c.x0, c.x1), (ay, uy, c.y0, c.y1)] {
        let (min, max) = (min - p.px(pad), max + p.px(pad));
        if d == 0.0 {
            if o < min || o > max {
                return (0.0, 0.0);
            }
            continue;
        }
        let (t0, t1) = ((min - o) / d, (max - o) / d);
        lo = lo.max(t0.min(t1));
        hi = hi.min(t0.max(t1));
    }
    (lo, hi)
}

/// Draws the border of box `r`.
pub(super) fn draw(
    p: &mut Painter,
    r: RectF,
    w: [f32; 4],
    c: [Rgba; 4],
    lines: [Line; 4],
    sc: &mut Coverage,
) {
    for k in 0..4 {
        if w[k] <= 0.0 {
            continue;
        }
        let q = side(r, w, k);
        // the top and left sides are the ones in shadow for `inset` and `groove`
        let lit = k == 1 || k == 2;
        let (dark, light) = (shade(c[k], 0.6), c[k]);
        match lines[k] {
            Line::Solid => band(p, q, 0.0, 1.0, c[k], sc),
            Line::Double if w[k] >= 3.0 => {
                band(p, q, 0.0, 1.0 / 3.0, c[k], sc);
                band(p, q, 2.0 / 3.0, 1.0, c[k], sc);
            }
            Line::Double => band(p, q, 0.0, 1.0, c[k], sc),
            Line::Dashed => dashes(p, q, w[k], c[k], false, sc),
            Line::Dotted => dashes(p, q, w[k], c[k], true, sc),
            Line::Inset => band(p, q, 0.0, 1.0, if lit { light } else { dark }, sc),
            Line::Outset => band(p, q, 0.0, 1.0, if lit { dark } else { light }, sc),
            Line::Groove | Line::Ridge => {
                let outer_dark = (lines[k] == Line::Groove) != lit;
                let (a, b) = if outer_dark {
                    (dark, light)
                } else {
                    (light, dark)
                };
                band(p, q, 0.0, 0.5, a, sc);
                band(p, q, 0.5, 1.0, b, sc);
            }
        }
    }
}
