//! Reference marks drawn on the CPU, their labels in a face of the fonts the page was drawn with.

use madcawl_text::{FaceId, Fonts};

use super::paint::{Masks, Painter};
use crate::list::{RectF, Rgba};
use crate::raster::marks::{COLORS, LABEL_PX, MAX_MARKS, Mark, PAD_PX, STROKE_PX, device, place};
use crate::raster::{Bitmap, Raster};

// the face labels are drawn in when the fonts have it, as the CoreGraphics raster draws them
const LABEL_FACE: &str = "Menlo-Bold";

// the face labels are drawn in: the label face, else the bold monospace the fonts map; none without faces
fn label_face(fonts: &mut Fonts) -> Option<FaceId> {
    if fonts.face_count() == 0 {
        return None;
    }
    Some(
        fonts
            .named(LABEL_FACE)
            .unwrap_or_else(|| fonts.select(&["monospace"], 700.0, false)),
    )
}

impl Raster {
    /// Draws `marks` over `bm`, which this raster drew, their labels in a face of `fonts`; marks past
    /// [`MAX_MARKS`] are left out. Without faces each mark is drawn with an empty label. The count drawn.
    pub fn draw_marks(&self, bm: &mut Bitmap, marks: &[Mark], fonts: &mut Fonts) -> usize {
        let marks = &marks[..marks.len().min(MAX_MARKS)];
        let face = label_face(fonts);
        let mut canvas = bm.canvas();
        let mut p = Painter::new(self, &mut canvas);
        let mut masks = Masks::default();
        let (size, pad) = (device(LABEL_PX, self.scale), device(PAD_PX, self.scale));
        let stroke = device(STROKE_PX, self.scale);
        let (ascent, descent) = face.map_or((0.0, 0.0), |f| fonts.sized_extent(f, size));
        let ascent = ascent as f32;
        let h = ascent + descent as f32 + 2.0 * pad;
        let (mut glyphs, mut advances) = (Vec::new(), Vec::new());
        let mut taken: Vec<RectF> = Vec::with_capacity(marks.len());
        for (i, m) in marks.iter().enumerate() {
            let color = COLORS[i % COLORS.len()];
            outline(&mut p, m.rect, color, stroke);
            let units: Vec<u16> = m.label.encode_utf16().collect();
            let width = match face {
                Some(f) => fonts.nominal_glyphs(f, size, &units, &mut glyphs, &mut advances) as f32,
                None => 0.0,
            };
            let at = place(m.rect, width + 2.0 * pad, h, self.view, &taken);
            taken.push(at);
            p.rect(at, color);
            let Some(f) = face else { continue };
            let (mut pen, baseline) = (at.x + pad, at.y + pad + ascent);
            let device_size = p.px(size);
            for (&g, &a) in glyphs.iter().zip(&advances) {
                masks.glyph(
                    &mut p,
                    fonts,
                    f,
                    device_size,
                    g,
                    (pen, baseline),
                    Rgba::WHITE,
                );
                pen += a as f32;
            }
        }
        marks.len()
    }
}

// the rectangle's outline `width` wide, inside its edges, as CoreGraphics strokes the rectangle inset by
// half the width; the sides do not overlap
fn outline(p: &mut Painter, r: RectF, c: Rgba, width: f32) {
    let (w, h) = (
        (r.w - width).max(0.0) + width,
        (r.h - width).max(0.0) + width,
    );
    let side = |x, y, w, h| RectF { x, y, w, h };
    p.rect(side(r.x, r.y, w, width), c);
    p.rect(
        side(r.x, r.y + width.max(h - width), w, (h - width).min(width)),
        c,
    );
    p.rect(side(r.x, r.y + width, width, h - 2.0 * width), c);
    p.rect(
        side(r.x + w - width, r.y + width, width, h - 2.0 * width),
        c,
    );
}
