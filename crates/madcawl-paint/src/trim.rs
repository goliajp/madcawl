//! Cutting a bitmap down to what differs from its background, with a fixed margin of background kept
//! around it.

use crate::raster::{Bitmap, MAX_SIDE};

/// A bitmap cut out of another, and where its top left corner was in that one, in device pixels; it can
/// be left of or above the other's corner when the margin reaches past its edge.
pub struct Trimmed {
    pub bitmap: Bitmap,
    pub x: isize,
    pub y: isize,
}

// the first and one past the last column of `row` unlike `bg`
fn ink(row: &[u8], bg: [u8; 4]) -> Option<(usize, usize)> {
    let px = row.as_chunks::<4>().0;
    let first = px.iter().position(|p| *p != bg)?;
    let last = px.iter().rposition(|p| *p != bg)?;
    Some((first, last + 1))
}

// where a side of the cut starts and how long it is: the ink from `lo` to `hi` with `margin` each side, as
// far as the largest bitmap allows
fn span(lo: usize, hi: usize, margin: usize) -> (isize, usize) {
    let ink = hi.max(lo) - lo;
    let len = (ink + 2 * margin).clamp(1, MAX_SIDE);
    let lead = margin.min(len.saturating_sub(ink) / 2);
    (lo as isize - lead as isize, len)
}

/// The smallest part of `bm` that holds every pixel unlike `bg` (premultiplied BGRA), grown by `margin`
/// device pixels on each side; what the margin reaches past `bm` is filled with `bg`. With nothing unlike
/// `bg`, a square of twice the margin. No side is longer than [`MAX_SIDE`]: a margin that would make it
/// longer is shared out between both ends of that side.
pub fn trim(bm: &Bitmap, bg: [u8; 4], margin: usize) -> Trimmed {
    let stride = bm.width * 4;
    let (mut x0, mut x1, mut y0, mut y1) = (usize::MAX, 0, usize::MAX, 0);
    for (y, row) in bm.data.chunks_exact(stride).enumerate() {
        if let Some((a, b)) = ink(row, bg) {
            x0 = x0.min(a);
            x1 = x1.max(b);
            y0 = y0.min(y);
            y1 = y + 1;
        }
    }
    if y0 == usize::MAX {
        (x0, y0) = (0, 0);
    }
    let (x, width) = span(x0, x1, margin);
    let (y, height) = span(y0, y1, margin);
    let mut data = Vec::with_capacity(width * height * 4);
    for _ in 0..width * height {
        data.extend_from_slice(&bg);
    }
    // the part of `bm` inside the cut, copied row by row
    let left = x.max(0) as usize;
    let right = ((x + width as isize) as usize).min(bm.width);
    if left < right {
        let top = y.max(0) as usize;
        let bottom = ((y + height as isize) as usize).min(bm.height);
        for sy in top..bottom {
            let dy = (sy as isize - y) as usize;
            let dx = (left as isize - x) as usize;
            let src = &bm.data[sy * stride + left * 4..sy * stride + right * 4];
            let at = (dy * width + dx) * 4;
            data[at..at + src.len()].copy_from_slice(src);
        }
    }
    Trimmed {
        bitmap: Bitmap {
            width,
            height,
            data,
        },
        x,
        y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BG: [u8; 4] = [255, 255, 255, 255];
    const INK: [u8; 4] = [0, 0, 255, 255];

    fn page(w: usize, h: usize, inked: &[(usize, usize)]) -> Bitmap {
        let mut data: Vec<u8> = (0..w * h).flat_map(|_| BG).collect();
        for &(x, y) in inked {
            data[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&INK);
        }
        Bitmap {
            width: w,
            height: h,
            data,
        }
    }

    #[test]
    fn keeps_the_margin_around_the_ink() {
        let t = trim(&page(100, 80, &[(30, 20), (60, 50)]), BG, 4);
        assert_eq!((t.x, t.y), (26, 16));
        assert_eq!((t.bitmap.width, t.bitmap.height), (39, 39));
        assert_eq!(t.bitmap.pixel(4, 4), INK);
        assert_eq!(t.bitmap.pixel(34, 34), INK);
        assert_eq!(t.bitmap.pixel(3, 4), BG);
        assert_eq!(t.bitmap.pixel(35, 34), BG);
    }

    #[test]
    fn the_margin_past_the_edge_is_background() {
        let t = trim(&page(10, 10, &[(0, 0), (9, 1)]), BG, 3);
        assert_eq!((t.x, t.y), (-3, -3));
        assert_eq!((t.bitmap.width, t.bitmap.height), (16, 8));
        assert_eq!(t.bitmap.pixel(3, 3), INK);
        assert_eq!(t.bitmap.pixel(12, 4), INK);
        assert_eq!(t.bitmap.pixel(0, 0), BG);
        assert_eq!(t.bitmap.pixel(15, 7), BG);
    }

    #[test]
    fn no_side_grows_past_the_largest_bitmap() {
        let t = trim(&page(MAX_SIDE, 1, &[(0, 0), (MAX_SIDE - 1, 0)]), BG, 4);
        assert_eq!((t.x, t.bitmap.width, t.bitmap.height), (0, MAX_SIDE, 9));
        assert_eq!(t.bitmap.pixel(0, 4), INK);
        assert_eq!(t.bitmap.pixel(MAX_SIDE - 1, 4), INK);
    }

    #[test]
    fn a_blank_page_is_the_margin_alone() {
        let t = trim(&page(50, 50, &[]), BG, 8);
        assert_eq!((t.x, t.y), (-8, -8));
        assert_eq!((t.bitmap.width, t.bitmap.height), (16, 16));
        assert!(t.bitmap.data.as_chunks::<4>().0.iter().all(|p| *p == BG));
    }
}
