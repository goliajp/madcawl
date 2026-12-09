//! The Type 2 charstring interpreter: path operators, hints (skipped, but counted so that `hintmask` reads the
//! right number of bytes), subroutine calls, the arithmetic operators, and `CFF2`'s `blend` and `vsindex`.

use super::{Cff, Index};
use crate::own::sfnt::Bytes;
use crate::own::sfnt::glyf::OutlineSink;

// subroutine nesting the format allows, operators run and segments drawn for one glyph: a malformed font
// cannot recurse without end, nor have a few subroutines call each other a billion times over
const MAX_DEPTH: u8 = 10;
const MAX_OPS: u32 = 1 << 16;
const MAX_SEGMENTS: u32 = 1 << 16;
// operand stack sizes the formats allow
const STACK_CFF: usize = 48;
const STACK_CFF2: usize = 513;
const TRANSIENT: usize = 32;

struct Run<'a, 's> {
    cff: &'a Cff,
    b: Bytes<'a>,
    local: Option<Index>,
    sink: &'s mut dyn OutlineSink,
    stack: [f32; STACK_CFF2],
    n: usize,
    limit: usize,
    transient: [f32; TRANSIENT],
    x: f32,
    y: f32,
    start: (f32, f32),
    open: bool,
    stems: u32,
    // whether the first stack-clearing operator, which may carry the advance width first, has passed
    cleared: bool,
    vsindex: u16,
    ops: u32,
    segments: u32,
    ended: bool,
}

pub(super) fn outline(cff: &Cff, b: Bytes, gid: u32, sink: &mut dyn OutlineSink) -> Option<()> {
    let cs = cff.charstrings.get(b, gid)?;
    let fd = cff.fd(b, gid)?;
    let mut r = Run {
        cff,
        b,
        local: fd.subrs,
        sink,
        stack: [0.0; STACK_CFF2],
        n: 0,
        limit: if cff.cff2 { STACK_CFF2 } else { STACK_CFF },
        transient: [0.0; TRANSIENT],
        x: 0.0,
        y: 0.0,
        start: (0.0, 0.0),
        open: false,
        stems: 0,
        cleared: cff.cff2,
        vsindex: fd.vsindex,
        ops: MAX_OPS,
        segments: MAX_SEGMENTS,
        ended: false,
    };
    r.exec(cs, 0)?;
    // a CFF2 charstring has no endchar; a CFF one without it is read up to its end as well
    r.close();
    Some(())
}

impl Run<'_, '_> {
    fn push(&mut self, v: f32) -> Option<()> {
        if self.n >= self.limit {
            return None;
        }
        self.stack[self.n] = v;
        self.n += 1;
        Some(())
    }

    fn pop(&mut self) -> Option<f32> {
        self.n = self.n.checked_sub(1)?;
        Some(self.stack[self.n])
    }

    // drops the advance width that the first stack-clearing operator of a CFF charstring may carry before its
    // own operands: there when `odd`, the operator having one operand more than its own
    fn width(&mut self, odd: bool) {
        if !self.cleared {
            self.cleared = true;
            if odd && self.n > 0 {
                self.stack.copy_within(1..self.n, 0);
                self.n -= 1;
            }
        }
    }

    fn segment(&mut self) -> Option<()> {
        self.segments = self.segments.checked_sub(1)?;
        Some(())
    }

    fn close(&mut self) {
        if self.open {
            if (self.x, self.y) != self.start {
                self.sink.line_to(self.start.0, self.start.1);
            }
            self.sink.close();
            self.open = false;
        }
    }

    fn move_by(&mut self, dx: f32, dy: f32) -> Option<()> {
        self.segment()?;
        self.close();
        self.x += dx;
        self.y += dy;
        self.start = (self.x, self.y);
        self.sink.move_to(self.x, self.y);
        self.open = true;
        Some(())
    }

    fn line_by(&mut self, dx: f32, dy: f32) -> Option<()> {
        if !self.open {
            return None;
        }
        self.segment()?;
        self.x += dx;
        self.y += dy;
        self.sink.line_to(self.x, self.y);
        Some(())
    }

    fn curve_by(&mut self, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32) -> Option<()> {
        if !self.open {
            return None;
        }
        self.segment()?;
        let (x1, y1) = (self.x + a, self.y + b);
        let (x2, y2) = (x1 + c, y1 + d);
        (self.x, self.y) = (x2 + e, y2 + f);
        self.sink.cubic_to(x1, y1, x2, y2, self.x, self.y);
        Some(())
    }

    fn call(&mut self, global: bool, depth: u8) -> Option<()> {
        if depth >= MAX_DEPTH {
            return None;
        }
        let subrs = if global { self.cff.gsubrs } else { self.local? };
        let k = (self.pop()? as i32).checked_add(subrs.bias())?;
        let body = subrs.get(self.b, u32::try_from(k).ok()?)?;
        self.exec(body, depth + 1)
    }

    // runs one charstring or subroutine; returns at `return`, its end, or `endchar` (which ends the glyph)
    fn exec(&mut self, cs: Bytes, depth: u8) -> Option<()> {
        let mut at = 0;
        while at < cs.len() && !self.ended {
            let b0 = cs.u8(at)?;
            at += 1;
            match b0 {
                32..=246 => self.push(b0 as f32 - 139.0)?,
                247..=250 => {
                    at += 1;
                    self.push(((b0 as i32 - 247) * 256 + cs.u8(at - 1)? as i32 + 108) as f32)?;
                }
                251..=254 => {
                    at += 1;
                    self.push((-(b0 as i32 - 251) * 256 - cs.u8(at - 1)? as i32 - 108) as f32)?;
                }
                28 => {
                    at += 2;
                    self.push(cs.i16(at - 2)? as f32)?;
                }
                // 16.16 fixed
                255 => {
                    at += 4;
                    self.push(cs.u32(at - 4)? as i32 as f32 / 65536.0)?;
                }
                _ => {
                    self.ops = self.ops.checked_sub(1)?;
                    let op = if b0 == 12 {
                        at += 1;
                        1200 + cs.u8(at - 1)? as u16
                    } else {
                        b0 as u16
                    };
                    match op {
                        11 if !self.cff.cff2 => return Some(()),
                        19 | 20 => {
                            self.hints();
                            at += (self.stems as usize).div_ceil(8);
                        }
                        10 => self.call(false, depth)?,
                        29 => self.call(true, depth)?,
                        _ => self.operator(op)?,
                    }
                }
            }
        }
        Some(())
    }

    fn hints(&mut self) {
        self.width(self.n % 2 == 1);
        self.stems += (self.n / 2) as u32;
        self.n = 0;
    }

    fn operator(&mut self, op: u16) -> Option<()> {
        let n = self.n;
        let s = self.stack;
        match op {
            1 | 3 | 18 | 23 => self.hints(),
            21 => {
                self.width(n > 2);
                let k = self.n;
                self.move_by(self.stack[k.checked_sub(2)?], self.stack[k - 1])?;
            }
            22 | 4 => {
                self.width(n > 1);
                let v = self.stack[self.n.checked_sub(1)?];
                if op == 22 {
                    self.move_by(v, 0.0)?;
                } else {
                    self.move_by(0.0, v)?;
                }
            }
            5 => {
                for &[dx, dy] in s[..n].as_chunks::<2>().0 {
                    self.line_by(dx, dy)?;
                }
            }
            6 | 7 => {
                let mut horizontal = op == 6;
                for &v in &s[..n] {
                    if horizontal {
                        self.line_by(v, 0.0)?;
                    } else {
                        self.line_by(0.0, v)?;
                    }
                    horizontal = !horizontal;
                }
            }
            8 => {
                for &[a, b, c, d, e, f] in s[..n].as_chunks::<6>().0 {
                    self.curve_by(a, b, c, d, e, f)?;
                }
            }
            24 => {
                let lines = n.checked_sub(2)?;
                for &[a, b, c, d, e, f] in s[..lines].as_chunks::<6>().0 {
                    self.curve_by(a, b, c, d, e, f)?;
                }
                self.line_by(s[lines], s[lines + 1])?;
            }
            25 => {
                let curves = n.checked_sub(6)?;
                for &[dx, dy] in s[..curves].as_chunks::<2>().0 {
                    self.line_by(dx, dy)?;
                }
                let c = &s[curves..n];
                self.curve_by(c[0], c[1], c[2], c[3], c[4], c[5])?;
            }
            26 | 27 => {
                let first = if n % 2 == 1 { s[0] } else { 0.0 };
                for (k, c) in s[n % 2..n].as_chunks::<4>().0.iter().enumerate() {
                    let f = if k == 0 { first } else { 0.0 };
                    if op == 26 {
                        self.curve_by(f, c[0], c[1], c[2], 0.0, c[3])?;
                    } else {
                        self.curve_by(c[0], f, c[1], c[2], c[3], 0.0)?;
                    }
                }
            }
            30 | 31 => {
                let (mut i, mut horizontal) = (0, op == 31);
                while i + 4 <= n {
                    let last = n - i == 5;
                    let e = if last { s[i + 4] } else { 0.0 };
                    let c = &s[i..i + 4];
                    if horizontal {
                        self.curve_by(c[0], 0.0, c[1], c[2], e, c[3])?;
                    } else {
                        self.curve_by(0.0, c[0], c[1], c[2], c[3], e)?;
                    }
                    i += 4 + usize::from(last);
                    horizontal = !horizontal;
                }
            }
            14 if !self.cff.cff2 => {
                self.width(n == 1 || n == 5);
                // four more operands make an accent of two standard-encoded glyphs, not read here
                if self.n >= 4 {
                    return None;
                }
                self.close();
                self.ended = true;
            }
            15 if self.cff.cff2 => {
                self.vsindex = self.pop()? as u16;
            }
            // the blended values stay on the stack for the operator that follows
            16 if self.cff.cff2 => return self.blend(),
            1200..=1299 => return self.escape(op - 1200),
            _ => return None,
        }
        self.n = 0;
        Some(())
    }

    // keeps the default value of each of `n` blended values, dropping the deltas of each region
    fn blend(&mut self) -> Option<()> {
        let values = self.pop()? as usize;
        let regions = *self.cff.regions.get(self.vsindex as usize)? as usize;
        let base = self.n.checked_sub(values.checked_mul(regions + 1)?)?;
        self.n = base + values;
        Some(())
    }

    fn escape(&mut self, op: u16) -> Option<()> {
        let n = self.n;
        let s = self.stack;
        let flex = |r: &mut Self, c: [f32; 12]| -> Option<()> {
            r.curve_by(c[0], c[1], c[2], c[3], c[4], c[5])?;
            r.curve_by(c[6], c[7], c[8], c[9], c[10], c[11])
        };
        match op {
            // dotsection: a hint from type 1, ignored
            0 => {}
            35 if n >= 12 => flex(self, s[..12].try_into().ok()?)?,
            34 if n >= 7 => flex(
                self,
                [
                    s[0], 0.0, s[1], s[2], s[3], 0.0, s[4], 0.0, s[5], -s[2], s[6], 0.0,
                ],
            )?,
            36 if n >= 9 => flex(
                self,
                [
                    s[0],
                    s[1],
                    s[2],
                    s[3],
                    s[4],
                    0.0,
                    s[5],
                    0.0,
                    s[6],
                    s[7],
                    s[8],
                    -(s[1] + s[3] + s[7]),
                ],
            )?,
            37 if n >= 11 => {
                let dx = s[0] + s[2] + s[4] + s[6] + s[8];
                let dy = s[1] + s[3] + s[5] + s[7] + s[9];
                let (ex, ey) = if dx.abs() > dy.abs() {
                    (s[10], -dy)
                } else {
                    (-dx, s[10])
                };
                flex(
                    self,
                    [
                        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8], s[9], ex, ey,
                    ],
                )?;
            }
            _ => return self.arithmetic(op),
        }
        self.n = 0;
        Some(())
    }

    // the arithmetic and storage operators, which leave their result on the stack
    fn arithmetic(&mut self, op: u16) -> Option<()> {
        let truth = |b: bool| if b { 1.0 } else { 0.0 };
        match op {
            9 => {
                let a = self.pop()?;
                self.push(a.abs())
            }
            14 => {
                let a = self.pop()?;
                self.push(-a)
            }
            26 => {
                let a = self.pop()?;
                self.push(if a > 0.0 { a.sqrt() } else { 0.0 })
            }
            5 => {
                let a = self.pop()?;
                self.push(truth(a == 0.0))
            }
            18 => self.pop().map(|_| ()),
            27 => {
                let a = self.pop()?;
                self.push(a)?;
                self.push(a)
            }
            3 | 4 | 10 | 11 | 12 | 15 | 24 | 28 => {
                let b = self.pop()?;
                let a = self.pop()?;
                match op {
                    3 => self.push(truth(a != 0.0 && b != 0.0)),
                    4 => self.push(truth(a != 0.0 || b != 0.0)),
                    10 => self.push(a + b),
                    11 => self.push(a - b),
                    12 if b != 0.0 => self.push(a / b),
                    15 => self.push(truth(a == b)),
                    24 => self.push(a * b),
                    28 => {
                        self.push(b)?;
                        self.push(a)
                    }
                    _ => None,
                }
            }
            20 => {
                let i = self.pop()? as usize;
                let v = self.pop()?;
                *self.transient.get_mut(i)? = v;
                Some(())
            }
            21 => {
                let i = self.pop()? as usize;
                let v = *self.transient.get(i)?;
                self.push(v)
            }
            22 => {
                let (v2, v1) = (self.pop()?, self.pop()?);
                let (s2, s1) = (self.pop()?, self.pop()?);
                self.push(if v1 <= v2 { s1 } else { s2 })
            }
            29 => {
                let i = self.pop()?;
                let i = if i < 0.0 { 0 } else { i as usize };
                let v = self.stack[self.n.checked_sub(i)?.checked_sub(1)?];
                self.push(v)
            }
            30 => {
                let j = self.pop()? as i32;
                let count = self.pop()? as usize;
                let from = self.n.checked_sub(count)?;
                if count > 0 {
                    let k = j.rem_euclid(count as i32) as usize;
                    self.stack[from..self.n].rotate_right(k);
                }
                Some(())
            }
            // random is not deterministic, and reserved operators mean nothing
            _ => None,
        }
    }
}
