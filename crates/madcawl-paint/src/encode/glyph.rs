//! One glyph to an 8-bit coverage bitmap through CoreText, drawn the way
//! the raster draws text (antialiased, no font smoothing, subpixel
//! positions quantized), with its pen a fraction of a pixel across.

use crate::raster::cg::ffi::{self, Ref};

/// Where a glyph's bitmap lies around its pen position, device pixels:
/// its left edge from the pen, its top edge above the baseline, its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ink {
    pub left: i32,
    pub top: i32,
    pub w: u32,
    pub h: u32,
}

/// The ink of `glyph` of `font` (sized in CSS px) at `scale` with the
/// pen `offset` of a pixel right of a whole pixel; `None` for a
/// glyph that draws nothing or is larger than `max` on a side.
pub(crate) fn ink(font: Ref, glyph: u16, scale: f32, offset: f64, max: u32) -> Option<Ink> {
    let mut r = ffi::CGRect::default();
    // SAFETY: `font` is a live CTFont; one glyph, one rectangle
    unsafe { ffi::CTFontGetBoundingRectsForGlyphs(font, 0, &glyph, &mut r, 1) };
    if r.size.width <= 0.0 || r.size.height <= 0.0 {
        return None;
    }
    let (s, p) = (scale as f64, offset);
    // a pixel of room each side for the antialiased edge
    let left = (r.origin.x * s + p).floor() as i64 - 1;
    let right = ((r.origin.x + r.size.width) * s + p).ceil() as i64 + 1;
    let bottom = (r.origin.y * s).floor() as i64 - 1;
    let top = ((r.origin.y + r.size.height) * s).ceil() as i64 + 1;
    let (w, h) = (right - left, top - bottom);
    if w > i64::from(max) || h > i64::from(max) {
        return None;
    }
    Some(Ink {
        left: left as i32,
        top: top as i32,
        w: w as u32,
        h: h as u32,
    })
}

/// Draws `glyph` into `dst`, the top left of its bitmap, rows `stride`
/// bytes apart, over zeros it writes first.
///
/// # Safety
/// `font` is a live CTFont; `dst` is writable for `ink.h` rows of
/// `ink.w` bytes, `stride` apart.
pub(crate) unsafe fn draw(
    font: Ref,
    glyph: u16,
    scale: f32,
    offset: f64,
    ink: &Ink,
    dst: *mut u8,
    stride: usize,
) {
    let (w, h) = (ink.w as usize, ink.h as usize);
    // SAFETY: as the caller promises; the context draws into those rows only and is released here
    unsafe {
        for row in 0..h {
            std::ptr::write_bytes(dst.add(row * stride), 0, w);
        }
        let ctx = ffi::CGBitmapContextCreate(
            dst.cast(),
            w,
            h,
            8,
            stride,
            std::ptr::null(),
            ffi::kCGImageAlphaOnly,
        );
        assert!(!ctx.is_null(), "a coverage context of {w}x{h}");
        let s = scale as f64;
        ffi::CGContextScaleCTM(ctx, s, s);
        let identity = ffi::CGAffineTransform {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: 0.0,
            ty: 0.0,
        };
        ffi::CGContextSetTextMatrix(ctx, identity);
        ffi::CGContextSetShouldAntialias(ctx, true);
        ffi::CGContextSetAllowsFontSmoothing(ctx, false);
        ffi::CGContextSetShouldSmoothFonts(ctx, false);
        ffi::CGContextSetAllowsFontSubpixelPositioning(ctx, true);
        ffi::CGContextSetShouldSubpixelPositionFonts(ctx, true);
        ffi::CGContextSetShouldSubpixelQuantizeFonts(ctx, true);
        ffi::CGContextSetGrayFillColor(ctx, 1.0, 1.0);
        // the bitmap's bottom is y 0, y up: the baseline is `top` below its top edge
        let pen = ffi::CGPoint {
            x: (-ink.left as f64 + offset) / s,
            y: (h as f64 - ink.top as f64) / s,
        };
        ffi::CTFontDrawGlyphs(font, &glyph, &pen, 1, ctx);
        ffi::CGContextRelease(ctx);
    }
}
