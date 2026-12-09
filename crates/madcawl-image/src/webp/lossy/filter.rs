//! The loop filter (RFC 6386 section 15), applied to a whole frame macroblock by macroblock, in the
//! integer form libwebp uses.

use super::header::Strength;

fn sclip1(v: i32) -> i32 {
    v.clamp(-128, 127)
}

fn sclip2(v: i32) -> i32 {
    v.clamp(-16, 15)
}

fn clip1(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

// `i` is the first pixel past the edge (q0); `s` steps across it
fn px(d: &[u8], i: usize, s: usize, k: isize) -> i32 {
    i32::from(d[(i as isize + k * s as isize) as usize])
}

fn needs(d: &[u8], i: usize, s: usize, t: i32) -> bool {
    let (p1, p0, q0, q1) = (
        px(d, i, s, -2),
        px(d, i, s, -1),
        px(d, i, s, 0),
        px(d, i, s, 1),
    );
    4 * (p0 - q0).abs() + (p1 - q1).abs() <= t
}

fn needs2(d: &[u8], i: usize, s: usize, t: i32, it: i32) -> bool {
    let v: [i32; 8] = std::array::from_fn(|k| px(d, i, s, k as isize - 4));
    let [p3, p2, p1, p0, q0, q1, q2, q3] = v;
    if 4 * (p0 - q0).abs() + (p1 - q1).abs() > t {
        return false;
    }
    [(p3, p2), (p2, p1), (p1, p0), (q3, q2), (q2, q1), (q1, q0)]
        .iter()
        .all(|&(a, b)| (a - b).abs() <= it)
}

fn hev(d: &[u8], i: usize, s: usize, t: i32) -> bool {
    let (p1, p0, q0, q1) = (
        px(d, i, s, -2),
        px(d, i, s, -1),
        px(d, i, s, 0),
        px(d, i, s, 1),
    );
    (p1 - p0).abs() > t || (q1 - q0).abs() > t
}

fn filter2(d: &mut [u8], i: usize, s: usize) {
    let (p1, p0, q0, q1) = (
        px(d, i, s, -2),
        px(d, i, s, -1),
        px(d, i, s, 0),
        px(d, i, s, 1),
    );
    let a = 3 * (q0 - p0) + sclip1(p1 - q1);
    let a1 = sclip2((a + 4) >> 3);
    let a2 = sclip2((a + 3) >> 3);
    d[i - s] = clip1(p0 + a2);
    d[i] = clip1(q0 - a1);
}

fn filter4(d: &mut [u8], i: usize, s: usize) {
    let (p1, p0, q0, q1) = (
        px(d, i, s, -2),
        px(d, i, s, -1),
        px(d, i, s, 0),
        px(d, i, s, 1),
    );
    let a = 3 * (q0 - p0);
    let a1 = sclip2((a + 4) >> 3);
    let a2 = sclip2((a + 3) >> 3);
    let a3 = (a1 + 1) >> 1;
    d[i - 2 * s] = clip1(p1 + a3);
    d[i - s] = clip1(p0 + a2);
    d[i] = clip1(q0 - a1);
    d[i + s] = clip1(q1 - a3);
}

fn filter6(d: &mut [u8], i: usize, s: usize) {
    let v: [i32; 6] = std::array::from_fn(|k| px(d, i, s, k as isize - 3));
    let [p2, p1, p0, q0, q1, q2] = v;
    let a = sclip1(3 * (q0 - p0) + sclip1(p1 - q1));
    let a1 = (27 * a + 63) >> 7;
    let a2 = (18 * a + 63) >> 7;
    let a3 = (9 * a + 63) >> 7;
    d[i - 3 * s] = clip1(p2 + a3);
    d[i - 2 * s] = clip1(p1 + a2);
    d[i - s] = clip1(p0 + a1);
    d[i] = clip1(q0 - a1);
    d[i + s] = clip1(q1 - a2);
    d[i + 2 * s] = clip1(q2 - a3);
}

// `n` pixels along an edge: `s` steps across it, `along` steps along it
fn simple(d: &mut [u8], i: usize, s: usize, along: usize, thresh: i32) {
    let t = 2 * thresh + 1;
    for k in 0..16 {
        let at = i + k * along;
        if needs(d, at, s, t) {
            filter2(d, at, s);
        }
    }
}

#[derive(Clone, Copy)]
struct Edge {
    s: usize,
    along: usize,
    n: usize,
}

fn normal(d: &mut [u8], i: usize, e: Edge, st: &Strength, thresh: i32, outer: bool) {
    let t = 2 * thresh + 1;
    for k in 0..e.n {
        let at = i + k * e.along;
        if needs2(d, at, e.s, t, st.ilevel) {
            if hev(d, at, e.s, st.hev) {
                filter2(d, at, e.s);
            } else if outer {
                filter6(d, at, e.s);
            } else {
                filter4(d, at, e.s);
            }
        }
    }
}

pub(super) struct Planes<'a> {
    pub y: &'a mut [u8],
    pub u: &'a mut [u8],
    pub v: &'a mut [u8],
    pub ys: usize,
    pub uvs: usize,
}

/// Filters macroblock (`mx`, `my`): its left edge, inner vertical edges, top edge, inner horizontal
/// edges; `inner` when it is predicted in 4x4 blocks or has coefficients.
pub(super) fn macroblock(
    p: &mut Planes,
    mx: usize,
    my: usize,
    simple_filter: bool,
    st: &Strength,
    inner: bool,
) {
    let limit = st.limit;
    if limit == 0 {
        return;
    }
    let (ys, uvs) = (p.ys, p.uvs);
    let y0 = my * 16 * ys + mx * 16;
    if simple_filter {
        if mx > 0 {
            simple(p.y, y0, 1, ys, limit + 4);
        }
        if inner {
            for k in 1..4 {
                simple(p.y, y0 + 4 * k, 1, ys, limit);
            }
        }
        if my > 0 {
            simple(p.y, y0, ys, 1, limit + 4);
        }
        if inner {
            for k in 1..4 {
                simple(p.y, y0 + 4 * k * ys, ys, 1, limit);
            }
        }
        return;
    }
    let c0 = my * 8 * uvs + mx * 8;
    let yh = Edge {
        s: 1,
        along: ys,
        n: 16,
    };
    let yv = Edge {
        s: ys,
        along: 1,
        n: 16,
    };
    let ch = Edge {
        s: 1,
        along: uvs,
        n: 8,
    };
    let cv = Edge {
        s: uvs,
        along: 1,
        n: 8,
    };
    if mx > 0 {
        normal(p.y, y0, yh, st, limit + 4, true);
        normal(p.u, c0, ch, st, limit + 4, true);
        normal(p.v, c0, ch, st, limit + 4, true);
    }
    if inner {
        for k in 1..4 {
            normal(p.y, y0 + 4 * k, yh, st, limit, false);
        }
        normal(p.u, c0 + 4, ch, st, limit, false);
        normal(p.v, c0 + 4, ch, st, limit, false);
    }
    if my > 0 {
        normal(p.y, y0, yv, st, limit + 4, true);
        normal(p.u, c0, cv, st, limit + 4, true);
        normal(p.v, c0, cv, st, limit + 4, true);
    }
    if inner {
        for k in 1..4 {
            normal(p.y, y0 + 4 * k * ys, yv, st, limit, false);
        }
        normal(p.u, c0 + 4 * uvs, cv, st, limit, false);
        normal(p.v, c0 + 4 * uvs, cv, st, limit, false);
    }
}
