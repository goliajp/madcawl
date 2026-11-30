//! Borders as the CPU raster draws them: each side a trapezoid from the
//! border box edge to the padding box edge, mitred at the corners, in
//! bands across its width for the styles made of several; dashes of
//! three widths with gaps as long, and dots a width across two widths
//! apart, along the middle of the side. A border or side wholly outside
//! the view and its clip makes nothing, and of a dashed or dotted side
//! only the segments that reach into them are made, so the work is the
//! segments seen, under the frame's cap, not the side's length.

use madcawl_wire::dlist::{Border, line};

use crate::instances::{Builder, Instance, meet, premul, shape};

type P = (f32, f32);

fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// The part `[s0, s1]` of the segment from `a` along unit `d`, `len`
/// long, that lies in `bx` (Liang-Barsky), or `None`.
fn inside(a: P, d: P, len: f32, bx: [f32; 4]) -> Option<(f32, f32)> {
    let (mut s0, mut s1) = (0.0f32, len);
    for (p, q) in [(-d.0, a.0 - bx[0]), (d.0, bx[2] - a.0), (-d.1, a.1 - bx[1]), (d.1, bx[3] - a.1)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            s0 = s0.max(r);
        } else {
            s1 = s1.min(r);
        }
    }
    // written so that a NaN gives nothing
    if s0 <= s1 { Some((s0, s1)) } else { None }
}

fn lerp(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

// the outer and inner corners at the start and end of side `k` (top, right, bottom, left, clockwise)
fn side(r: [f32; 4], w: [f32; 4], k: usize) -> [P; 4] {
    let [x, y, rt, b] = r;
    let (ix, iy, irt, ib) = (x + w[3], y + w[0], rt - w[1], b - w[2]);
    match k {
        0 => [(x, y), (rt, y), (irt, iy), (ix, iy)],
        1 => [(rt, y), (rt, b), (irt, ib), (irt, iy)],
        2 => [(rt, b), (x, b), (ix, ib), (irt, ib)],
        _ => [(x, b), (x, y), (ix, iy), (ix, ib)],
    }
}

fn shade(c: [u8; 4], k: f32) -> [u8; 4] {
    let f = |v: u8| (v as f32 * k).round().clamp(0.0, 255.0) as u8;
    [f(c[0]), f(c[1]), f(c[2]), c[3]]
}

fn bounds(p: &[P; 4]) -> [f32; 4] {
    let xs = p.map(|q| q.0);
    let ys = p.map(|q| q.1);
    let min = |v: [f32; 4]| v.into_iter().fold(f32::INFINITY, f32::min);
    let max = |v: [f32; 4]| v.into_iter().fold(f32::NEG_INFINITY, f32::max);
    [min(xs), min(ys), max(xs), max(ys)]
}

/// A convex quad, its points turned clockwise (y down) when they come
/// the other way.
fn quad(out: &mut Builder, mut p: [P; 4], color: [u8; 4], clip: [f32; 4]) {
    let area: f32 = (0..4).map(|i| p[i].0 * p[(i + 1) % 4].1 - p[(i + 1) % 4].0 * p[i].1).sum();
    if area < 0.0 {
        p.reverse();
    }
    let a = [p[0].0, p[0].1, p[1].0, p[1].1];
    let b = [p[2].0, p[2].1, p[3].0, p[3].1];
    let inst = Instance { a, b, color: premul(color), clip, kind: [shape::QUAD, 0, 0, 0], ..Default::default() };
    out.push(inst, bounds(&p), None);
}

fn band(out: &mut Builder, q: [P; 4], t0: f32, t1: f32, c: [u8; 4], clip: [f32; 4]) {
    let [o1, o2, i2, i1] = q;
    quad(out, [lerp(o1, i1, t0), lerp(o2, i2, t0), lerp(o2, i2, t1), lerp(o1, i1, t1)], c, clip);
}

fn dashes(out: &mut Builder, q: [P; 4], w: f32, c: [u8; 4], dotted: bool, clip: [f32; 4]) {
    let [o1, o2, i2, i1] = q;
    let (a, b) = (lerp(o1, i1, 0.5), lerp(o2, i2, 0.5));
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    if !(len > 0.0 && w > 0.0) {
        return;
    }
    let (dx, dy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
    let (nx, ny) = (-dy * w / 2.0, dx * w / 2.0);
    let at = |s: f32| (a.0 + dx * s, a.1 + dy * s);
    let step = if dotted { 2.0 * w } else { 6.0 * w };
    // a segment reaches at most 3w along the side and w/2 across it from where it starts
    let seen = meet(clip, out.view);
    let reach = [seen[0] - w, seen[1] - w, seen[2] + w, seen[3] + w];
    let Some((s0, s1)) = inside(a, (dx, dy), len, reach) else { return };
    let last = ((len / step).floor() as u64).min((s1 / step).floor() as u64);
    let first = ((s0 - 3.0 * w) / step).floor().max(0.0) as u64;
    for i in first..=last {
        if out.cut {
            return;
        }
        if out.dashes_left == 0 {
            out.cut = true;
            return;
        }
        out.dashes_left -= 1;
        out.steps += 1;
        let s = i as f32 * step;
        if dotted {
            let p = at(s);
            let r = w / 2.0;
            let inst = Instance { a: [p.0, p.1, r, 0.0], color: premul(c), clip, kind: [shape::DOT, 0, 0, 0], ..Default::default() };
            out.push(inst, [p.0 - r, p.1 - r, p.0 + r, p.1 + r], None);
        } else {
            let (p, e) = (at(s), at((s + 3.0 * w).min(len)));
            quad(out, [(p.0 + nx, p.1 + ny), (e.0 + nx, e.1 + ny), (e.0 - nx, e.1 - ny), (p.0 - nx, p.1 - ny)], c, clip);
        }
    }
}

/// The instances of border `b`, moved by `(ox, oy)`.
pub(crate) fn push(out: &mut Builder, b: &Border, (ox, oy): (f32, f32), clip: [f32; 4]) {
    let r = [b.rect.x - ox, b.rect.y - oy, b.rect.right() - ox, b.rect.bottom() - oy];
    let seen = meet(clip, out.view);
    if !overlaps(r, seen) {
        return;
    }
    let (w, c) = (b.widths, b.colors);
    for k in 0..4 {
        if w[k] <= 0.0 || out.cut {
            continue;
        }
        let q = side(r, w, k);
        if !overlaps(bounds(&q), seen) {
            continue;
        }
        // the top and left sides are the ones in shadow for `inset` and `groove`
        let lit = k == 1 || k == 2;
        let (dark, light) = (shade(c[k], 0.6), c[k]);
        match b.lines[k] {
            line::DOUBLE if w[k] >= 3.0 => {
                band(out, q, 0.0, 1.0 / 3.0, c[k], clip);
                band(out, q, 2.0 / 3.0, 1.0, c[k], clip);
            }
            line::DASHED => dashes(out, q, w[k], c[k], false, clip),
            line::DOTTED => dashes(out, q, w[k], c[k], true, clip),
            line::INSET => band(out, q, 0.0, 1.0, if lit { light } else { dark }, clip),
            line::OUTSET => band(out, q, 0.0, 1.0, if lit { dark } else { light }, clip),
            line::GROOVE | line::RIDGE => {
                let outer_dark = (b.lines[k] == line::GROOVE) != lit;
                let (x, y) = if outer_dark { (dark, light) } else { (light, dark) };
                band(out, q, 0.0, 0.5, x, clip);
                band(out, q, 0.5, 1.0, y, clip);
            }
            _ => band(out, q, 0.0, 1.0, c[k], clip),
        }
    }
}
