//! Quadratic outlines from `glyf` and `loca`, simple and composite glyphs, in font units with y up; and what
//! receives an outline, of this table or of `CFF`.

use super::Bytes;

/// What receives a glyph outline, in font units with y up. Every contour starts with `move_to` and ends with
/// `close`, which returns to the contour's start.
pub trait OutlineSink {
    fn move_to(&mut self, x: f32, y: f32);
    fn line_to(&mut self, x: f32, y: f32);
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32);
    fn cubic_to(&mut self, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32);
    fn close(&mut self);
}

/// The glyph data of one font.
#[derive(Clone, Copy)]
pub(crate) struct Glyf<'a> {
    pub glyf: Bytes<'a>,
    pub loca: Bytes<'a>,
    pub long_loca: bool,
    pub num_glyphs: u16,
}

// x' = a x + c y + e, y' = b x + d y + f
#[derive(Clone, Copy)]
struct Xf {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
}

const IDENTITY: Xf = Xf {
    a: 1.0,
    b: 0.0,
    c: 0.0,
    d: 1.0,
    e: 0.0,
    f: 0.0,
};

impl Xf {
    fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    // this transform after `inner`
    fn after(&self, inner: &Xf) -> Xf {
        let (e, f) = self.apply(inner.e, inner.f);
        Xf {
            a: self.a * inner.a + self.c * inner.b,
            b: self.b * inner.a + self.d * inner.b,
            c: self.a * inner.c + self.c * inner.d,
            d: self.b * inner.c + self.d * inner.d,
            e,
            f,
        }
    }
}

#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
    on: bool,
}

// composite nesting, components visited and points drawn for one outline: a malformed font cannot recurse
// without end, nor draw one small glyph of zero-delta repeated points a thousand times over
const MAX_DEPTH: u8 = 8;
const MAX_COMPONENTS: u32 = 1024;
// as many as one simple glyph can have
const MAX_POINTS: u32 = 65536;

// what is left of one outline's limits, shared by the whole composite tree
struct Budget {
    components: u32,
    points: u32,
}
const ON_CURVE: u8 = 1;
const X_SHORT: u8 = 2;
const Y_SHORT: u8 = 4;
const REPEAT: u8 = 8;
const X_SAME_OR_POSITIVE: u8 = 16;
const Y_SAME_OR_POSITIVE: u8 = 32;

impl<'a> Glyf<'a> {
    /// The data of glyph `gid`: empty for a glyph with no outline, `None` when `loca` is malformed.
    fn data(&self, gid: u16) -> Option<Bytes<'a>> {
        if gid >= self.num_glyphs {
            return None;
        }
        let k = gid as usize;
        let (a, b) = if self.long_loca {
            (
                self.loca.u32(4 * k)? as usize,
                self.loca.u32(4 * k + 4)? as usize,
            )
        } else {
            (
                2 * self.loca.u16(2 * k)? as usize,
                2 * self.loca.u16(2 * k + 2)? as usize,
            )
        };
        if b < a {
            return None;
        }
        self.glyf.slice(a, b - a)
    }

    /// The bounding box the glyph's header records, `[x_min, y_min, x_max, y_max]`; `None` for a glyph without
    /// an outline.
    pub fn bbox(&self, gid: u16) -> Option<[i16; 4]> {
        let d = self.data(gid)?;
        Some([d.i16(2)?, d.i16(4)?, d.i16(6)?, d.i16(8)?])
    }

    /// Sends the outline of glyph `gid` to `sink`; false when the glyph data is malformed or the outline, its
    /// components together, has more than 65536 points (the contours sent before the fault stay sent).
    pub fn outline(&self, gid: u16, sink: &mut dyn OutlineSink) -> bool {
        let mut budget = Budget {
            components: MAX_COMPONENTS,
            points: MAX_POINTS,
        };
        let mut points = Vec::new();
        self.glyph(gid, &IDENTITY, 0, &mut budget, &mut points, sink)
            .is_some()
    }

    fn glyph(
        &self,
        gid: u16,
        xf: &Xf,
        depth: u8,
        budget: &mut Budget,
        points: &mut Vec<Point>,
        sink: &mut dyn OutlineSink,
    ) -> Option<()> {
        let d = self.data(gid)?;
        if d.len() == 0 {
            return Some(());
        }
        let contours = d.i16(0)?;
        if contours >= 0 {
            simple(d, contours as usize, xf, budget, points, sink)
        } else {
            if depth >= MAX_DEPTH {
                return None;
            }
            self.composite(d, xf, depth, budget, points, sink)
        }
    }

    fn composite(
        &self,
        d: Bytes,
        xf: &Xf,
        depth: u8,
        budget: &mut Budget,
        points: &mut Vec<Point>,
        sink: &mut dyn OutlineSink,
    ) -> Option<()> {
        const WORDS: u16 = 1;
        const XY_VALUES: u16 = 2;
        const SCALE: u16 = 8;
        const MORE: u16 = 0x20;
        const XY_SCALE: u16 = 0x40;
        const TWO_BY_TWO: u16 = 0x80;
        const SCALED_OFFSET: u16 = 0x800;
        let f2 = |v: i16| v as f32 / 16384.0;
        let mut at = 10;
        loop {
            budget.components = budget.components.checked_sub(1)?;
            let (flags, gid) = (d.u16(at)?, d.u16(at + 2)?);
            at += 4;
            let (dx, dy) = if flags & WORDS != 0 {
                at += 4;
                (d.i16(at - 4)? as f32, d.i16(at - 2)? as f32)
            } else {
                at += 2;
                (d.u8(at - 2)? as i8 as f32, d.u8(at - 1)? as i8 as f32)
            };
            // point-matched placement is not read: the component is placed at the origin
            let (dx, dy) = if flags & XY_VALUES != 0 {
                (dx, dy)
            } else {
                (0.0, 0.0)
            };
            let mut m = Xf {
                e: 0.0,
                f: 0.0,
                ..IDENTITY
            };
            if flags & SCALE != 0 {
                m.a = f2(d.i16(at)?);
                m.d = m.a;
                at += 2;
            } else if flags & XY_SCALE != 0 {
                (m.a, m.d) = (f2(d.i16(at)?), f2(d.i16(at + 2)?));
                at += 4;
            } else if flags & TWO_BY_TWO != 0 {
                m.a = f2(d.i16(at)?);
                m.b = f2(d.i16(at + 2)?);
                m.c = f2(d.i16(at + 4)?);
                m.d = f2(d.i16(at + 6)?);
                at += 8;
            }
            (m.e, m.f) = if flags & SCALED_OFFSET != 0 {
                (m.a * dx + m.c * dy, m.b * dx + m.d * dy)
            } else {
                (dx, dy)
            };
            self.glyph(gid, &xf.after(&m), depth + 1, budget, points, sink)?;
            if flags & MORE == 0 {
                return Some(());
            }
        }
    }
}

fn simple(
    d: Bytes,
    contours: usize,
    xf: &Xf,
    budget: &mut Budget,
    points: &mut Vec<Point>,
    sink: &mut dyn OutlineSink,
) -> Option<()> {
    if contours == 0 {
        return Some(());
    }
    let ends = d.slice(10, 2 * contours)?;
    let n = ends.u16(2 * (contours - 1))? as usize + 1;
    budget.points = budget.points.checked_sub(n as u32)?;
    let instructions = d.u16(10 + 2 * contours)? as usize;
    let flags_at = 12 + 2 * contours + instructions;
    points.clear();
    read_points(d, flags_at, n, xf, points)?;
    let mut start = 0;
    for k in 0..contours {
        let end = ends.u16(2 * k)? as usize + 1;
        if end <= start || end > n {
            return None;
        }
        contour(&points[start..end], sink);
        start = end;
    }
    Some(())
}

// the flags, then the x deltas, then the y deltas, of `n` points
fn read_points(d: Bytes, flags_at: usize, n: usize, xf: &Xf, out: &mut Vec<Point>) -> Option<()> {
    let mut flags = Vec::with_capacity(n);
    let mut at = flags_at;
    while flags.len() < n {
        let f = d.u8(at)?;
        at += 1;
        let repeat = if f & REPEAT != 0 {
            at += 1;
            d.u8(at - 1)? as usize
        } else {
            0
        };
        for _ in 0..=repeat.min(n - flags.len() - 1) {
            flags.push(f);
        }
    }
    let mut xs = at;
    let mut x = 0i32;
    for &f in &flags {
        x += delta(d, &mut xs, f, X_SHORT, X_SAME_OR_POSITIVE)?;
        out.push(Point {
            x: x as f32,
            y: 0.0,
            on: f & ON_CURVE != 0,
        });
    }
    let mut ys = xs;
    let mut y = 0i32;
    for (p, &f) in out.iter_mut().zip(&flags) {
        y += delta(d, &mut ys, f, Y_SHORT, Y_SAME_OR_POSITIVE)?;
        (p.x, p.y) = xf.apply(p.x, y as f32);
    }
    Some(())
}

fn delta(d: Bytes, at: &mut usize, f: u8, short: u8, same: u8) -> Option<i32> {
    Some(if f & short != 0 {
        *at += 1;
        let v = d.u8(*at - 1)? as i32;
        if f & same != 0 { v } else { -v }
    } else if f & same != 0 {
        0
    } else {
        *at += 2;
        d.i16(*at - 2)? as i32
    })
}

// one closed contour, with the on-curve points TrueType leaves implied between two off-curve ones
fn contour(pts: &[Point], sink: &mut dyn OutlineSink) {
    let n = pts.len();
    let mid = |p: &Point, q: &Point| ((p.x + q.x) * 0.5, (p.y + q.y) * 0.5);
    let (start, first) = match pts.iter().position(|p| p.on) {
        Some(k) => ((pts[k].x, pts[k].y), k + 1),
        None => (mid(&pts[n - 1], &pts[0]), 0),
    };
    sink.move_to(start.0, start.1);
    let mut pending: Option<Point> = None;
    for k in first..first + n - usize::from(first > 0) {
        let q = pts[k % n];
        match (pending, q.on) {
            (Some(c), true) => {
                sink.quad_to(c.x, c.y, q.x, q.y);
                pending = None;
            }
            (None, true) => sink.line_to(q.x, q.y),
            (Some(c), false) => {
                let m = mid(&c, &q);
                sink.quad_to(c.x, c.y, m.0, m.1);
                pending = Some(q);
            }
            (None, false) => pending = Some(q),
        }
    }
    match pending {
        Some(c) => sink.quad_to(c.x, c.y, start.0, start.1),
        None => sink.line_to(start.0, start.1),
    }
    sink.close();
}
