//! Where entries go: device pixels on the page at the list's scale.

use madcawl_wire::dlist::{self, Rect, SLACK};

use crate::list::{Line, RectF};

pub(super) fn line(l: Line) -> u8 {
    match l {
        Line::Solid => dlist::line::SOLID,
        Line::Dashed => dlist::line::DASHED,
        Line::Dotted => dlist::line::DOTTED,
        Line::Double => dlist::line::DOUBLE,
        Line::Groove => dlist::line::GROOVE,
        Line::Ridge => dlist::line::RIDGE,
        Line::Inset => dlist::line::INSET,
        Line::Outset => dlist::line::OUTSET,
    }
}

/// The page's extent and scale, for placing entries.
pub(super) struct Extent {
    pub s: f32,
    pub w: f32,
    pub h: f32,
}

impl Extent {
    pub(super) fn rect(&self, r: &RectF) -> Rect {
        Rect {
            x: r.x * self.s,
            y: r.y * self.s,
            w: r.w * self.s,
            h: r.h * self.s,
        }
    }

    pub(super) fn inside(&self, r: &Rect) -> bool {
        r.x >= -SLACK
            && r.y >= -SLACK
            && r.right() <= self.w + SLACK
            && r.bottom() <= self.h + SLACK
            && r.w >= 0.0
            && r.h >= 0.0
    }

    /// `r` cut to the page and its slack; `None` when nothing is left.
    pub(super) fn cut(&self, r: &Rect) -> Option<Rect> {
        let (x, y) = (r.x.max(-SLACK), r.y.max(-SLACK));
        let (w, h) = (
            r.right().min(self.w + SLACK) - x,
            r.bottom().min(self.h + SLACK) - y,
        );
        (w.is_finite() && h.is_finite() && w >= 0.0 && h >= 0.0).then_some(Rect { x, y, w, h })
    }
}

/// The four sides, top, bottom, left and right, of a frame `t` thick
/// just inside `r`, meeting without overlapping.
pub(super) fn frame(r: Rect, t: f32) -> [Rect; 4] {
    let (t, inner) = (t.min(r.h / 2.0).min(r.w / 2.0), (r.h - 2.0 * t).max(0.0));
    [
        Rect { h: t, ..r },
        Rect {
            y: r.bottom() - t,
            h: t,
            ..r
        },
        Rect {
            y: r.y + t,
            w: t,
            h: inner,
            ..r
        },
        Rect {
            x: r.right() - t,
            y: r.y + t,
            w: t,
            h: inner,
        },
    ]
}

/// How many positions across a pixel CoreGraphics places a glyph of
/// `size` device pixels at, with subpixel positions quantized: five for
/// the smallest, one from 33.5 px on (measured; the same for every face).
pub(super) fn phases(size: f32) -> u8 {
    (33.4 / size.max(1.0)).ceil().clamp(1.0, 5.0) as u8
}

/// A pen's whole device pixel and which of `n` positions across it the
/// glyph takes, rounded down as CoreGraphics places it.
pub(super) fn pen(x: f32, n: u8) -> (i32, u8) {
    let n = i32::from(n);
    let q = (x * n as f32).floor() as i32;
    (q.div_euclid(n), q.rem_euclid(n) as u8)
}

/// A baseline's device row: CoreGraphics rounds a glyph's position down
/// in its own y-up space, which is up in y-down rows.
pub(super) fn baseline(y: f32) -> i32 {
    y.ceil() as i32
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pen_takes_the_positions_coregraphics_takes() {
        assert_eq!(super::pen(10.0, 4), (10, 0));
        assert_eq!(super::pen(10.3, 4), (10, 1));
        assert_eq!(super::pen(10.9, 4), (10, 3));
        assert_eq!(super::pen(10.34, 3), (10, 1));
        assert_eq!(super::pen(-0.6, 2), (-1, 0));
        assert_eq!(super::pen(7.99, 1), (7, 0));
        let n: Vec<u8> = [4.0, 8.0, 8.5, 11.0, 11.5, 16.5, 17.0, 33.0, 33.5, 90.0]
            .map(super::phases)
            .to_vec();
        assert_eq!(n, [5, 5, 4, 4, 3, 3, 2, 2, 1, 1]);
        assert_eq!(super::baseline(13.37), 14);
        assert_eq!(super::baseline(13.0), 13);
    }
}
