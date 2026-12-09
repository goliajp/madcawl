//! Reference marks drawn through CoreGraphics, their labels in a face madcawl-text gives.

use madcawl_text::{FaceId, Fonts};

use super::ffi::{self, Ref};
use super::{context, fill};
use crate::list::{RectF, Rgba};
use crate::raster::marks::{COLORS, LABEL_PX, MAX_MARKS, Mark, PAD_PX, STROKE_PX, device, place};
use crate::raster::{Bitmap, Raster};

// the face labels are drawn in
const LABEL_FACE: &str = "Menlo-Bold";

/// A label's text as glyphs of the label face, with their advances.
struct Label {
    glyphs: Vec<u16>,
    advances: Vec<f64>,
    width: f32,
}

fn shape(fonts: &mut Fonts, face: FaceId, size: f32, text: &str) -> Label {
    let units: Vec<u16> = text.encode_utf16().collect();
    let (mut glyphs, mut advances) = (Vec::new(), Vec::new());
    let width = fonts.nominal_glyphs(face, size, &units, &mut glyphs, &mut advances);
    Label {
        glyphs,
        advances,
        width: width as f32,
    }
}

impl Raster {
    /// Draws `marks` over `bm`, which this raster drew; marks past [`MAX_MARKS`] are left out. The count drawn.
    pub fn draw_marks(&self, bm: &mut Bitmap, marks: &[Mark]) -> usize {
        let marks = &marks[..marks.len().min(MAX_MARKS)];
        let mut fonts = Fonts::new();
        let Some(face) = fonts.named(LABEL_FACE) else {
            return 0;
        };
        let mut taken: Vec<RectF> = Vec::with_capacity(marks.len());
        // SAFETY: the context draws into `bm`, which outlives it, and is released here
        unsafe {
            let ctx = context(&mut bm.canvas(), self.scale, self.view);
            let (size, pad) = (device(LABEL_PX, self.scale), device(PAD_PX, self.scale));
            let stroke = device(STROKE_PX, self.scale);
            let (ascent, descent) = fonts.sized_extent(face, size);
            let ascent = ascent as f32;
            let h = ascent + descent as f32 + 2.0 * pad;
            for (i, m) in marks.iter().enumerate() {
                let color = COLORS[i % COLORS.len()];
                outline(ctx, m.rect, color, stroke);
                let label = shape(&mut fonts, face, size, &m.label);
                let at = place(m.rect, label.width + 2.0 * pad, h, self.view, &taken);
                taken.push(at);
                fill(ctx, color);
                ffi::CGContextFillRect(ctx, ffi::rect(at.x, at.y, at.w, at.h));
                fonts.with_ct_font(face, size, |font| {
                    text(ctx, font, &label, at.x + pad, at.y + pad + ascent)
                });
            }
            ffi::CGContextRelease(ctx);
        }
        marks.len()
    }
}

// SAFETY: `ctx` must be a live bitmap context
unsafe fn outline(ctx: Ref, r: RectF, c: Rgba, width: f32) {
    // SAFETY: as the caller promises
    unsafe {
        let (red, g, b, _) = super::rgb(c);
        ffi::CGContextSetRGBStrokeColor(ctx, red, g, b, 1.0);
        // inset by half the width, so the stroke lies inside the element's box
        let r = ffi::rect(
            r.x + width / 2.0,
            r.y + width / 2.0,
            (r.w - width).max(0.0),
            (r.h - width).max(0.0),
        );
        ffi::CGContextStrokeRectWithWidth(ctx, r, width as f64);
    }
}

// SAFETY: `ctx` must be a live bitmap context and `font` a live CTFont
unsafe fn text(ctx: Ref, font: Ref, l: &Label, x: f32, baseline: f32) {
    let mut pen = x as f64;
    let points: Vec<ffi::CGPoint> = l
        .advances
        .iter()
        .map(|a| {
            let p = ffi::CGPoint {
                x: pen,
                y: -baseline as f64,
            };
            pen += a;
            p
        })
        .collect();
    // SAFETY: as the caller promises; `points` holds one entry per glyph
    unsafe {
        fill(ctx, Rgba::WHITE);
        ffi::CGContextSaveGState(ctx);
        // glyphs are drawn with y up, so they stand upright
        ffi::CGContextScaleCTM(ctx, 1.0, -1.0);
        ffi::CTFontDrawGlyphs(
            font,
            l.glyphs.as_ptr(),
            points.as_ptr(),
            l.glyphs.len(),
            ctx,
        );
        ffi::CGContextRestoreGState(ctx);
    }
}
