//! Reference marks drawn over a bitmap the raster already drew: an outline around each element and a label
//! with its reference. They are drawn from the list of marks the caller gives, after the page, so page
//! content can neither draw nor hide one. Where the marks and their labels go is decided here; each
//! implementation draws them.

#![cfg_attr(
    any(not(target_os = "macos"), feature = "own"),
    expect(dead_code, reason = "the own raster does not draw marks yet")
)]

use crate::list::{RectF, Rgba};

/// An element to mark: its rectangle in CSS px on the page and the label to draw on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub rect: RectF,
    pub label: String,
}

/// The most marks drawn on one bitmap; the rest are left out.
pub const MAX_MARKS: usize = 2048;

// label text size, label padding and outline width, in device px at scale 1
pub(super) const LABEL_PX: f32 = 11.0;
pub(super) const PAD_PX: f32 = 2.0;
pub(super) const STROKE_PX: f32 = 2.0;
// strong colors that white text reads on, taken in turn
pub(super) const COLORS: [Rgba; 6] = [
    Rgba([214, 39, 40, 255]),
    Rgba([31, 119, 180, 255]),
    Rgba([44, 140, 44, 255]),
    Rgba([148, 73, 189, 255]),
    Rgba([200, 100, 0, 255]),
    Rgba([0, 128, 128, 255]),
];

/// Where a label of `w` by `h` goes for `r`: above its top left corner, inside it, or below it, whichever
/// first stays in `view` and clear of the labels already placed; else above.
pub(super) fn place(r: RectF, w: f32, h: f32, view: RectF, taken: &[RectF]) -> RectF {
    let x = r.x.clamp(view.x, (view.right() - w).max(view.x));
    let spots = [r.y - h, r.y, r.bottom()];
    let inside = |c: &RectF| c.y >= view.y && c.bottom() <= view.bottom();
    let at = |y: f32| RectF { x, y, w, h };
    spots
        .iter()
        .map(|&y| at(y))
        .find(|c| inside(c) && !taken.iter().any(|t| t.intersects(c)))
        .unwrap_or_else(|| at(spots[0].clamp(view.y, (view.bottom() - h).max(view.y))))
}

/// `px` device pixels in CSS px at `scale`: the same on every bitmap below scale 1, growing with the scale
/// to half again above it, so a mark stays readable on a shrunken picture.
pub(super) fn device(px: f32, scale: f32) -> f32 {
    let s = scale.max(0.01);
    (px * s).clamp(px, px * 1.5) / s
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: RectF = RectF {
        x: 0.0,
        y: 100.0,
        w: 200.0,
        h: 100.0,
    };

    #[test]
    fn labels_go_above_then_inside_then_below_and_stay_in_view() {
        let r = RectF {
            x: 10.0,
            y: 150.0,
            w: 50.0,
            h: 20.0,
        };
        let a = place(r, 20.0, 15.0, VIEW, &[]);
        assert_eq!((a.x, a.y), (10.0, 135.0));
        let b = place(r, 20.0, 15.0, VIEW, &[a]);
        assert_eq!(b.y, 150.0);
        let c = place(r, 20.0, 15.0, VIEW, &[a, b]);
        assert_eq!(c.y, 170.0);
        // at the top of the view there is no room above
        let top = RectF { y: 100.0, ..r };
        assert_eq!(place(top, 20.0, 15.0, VIEW, &[]).y, 100.0);
        // at the right edge the label moves left to stay in
        let right = RectF { x: 195.0, ..r };
        assert_eq!(place(right, 20.0, 15.0, VIEW, &[]).x, 180.0);
    }
}
