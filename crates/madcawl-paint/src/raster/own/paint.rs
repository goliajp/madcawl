//! Drawing a display list into a canvas: the canvas color, then each entry under its clip.

use std::collections::HashMap;

use madcawl_text::{Coverage, FaceId, Fonts, fill_lines};

use super::border;
use crate::list::{DisplayList, Item, RectF, Rgba};
use crate::raster::{Canvas, Raster};

// glyph masks kept for one draw, by face, glyph, size and quarter-pixel pen offset; emptied when full
const MASKS: usize = 4096;
// the placeholder outline of an image, as the CoreGraphics raster strokes it (gray 0.78)
const PLACEHOLDER: Rgba = Rgba([199, 199, 199, 255]);

/// Device pixels a rectangle may cover: the canvas, or less under a clip.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bounds {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

/// What the items of one draw are drawn with: the canvas, the view's transform and the clip in force.
pub(super) struct Painter<'a, 'c> {
    pub canvas: &'a mut Canvas<'c>,
    view: RectF,
    scale: f32,
    pub clip: Bounds,
}

/// `c` blended over the premultiplied pixel `px` at coverage `cov`, rounded as CoreGraphics rounds.
pub(super) fn blend(px: &mut [u8], c: Rgba, cov: u8) {
    let (a, cov) = (c.0[3] as u32, cov as u32);
    let alpha = (a * cov + 127) / 255;
    if alpha == 0 {
        return;
    }
    let keep = 255 - alpha;
    let [r, g, b, _] = c.0;
    if a == 255 {
        // the source and what it leaves of the pixel added before one division, the sum truncated
        for (i, v) in [b, g, r, 255].into_iter().enumerate() {
            px[i] = ((v as u32 * alpha + px[i] as u32 * keep) / 255) as u8;
        }
        return;
    }
    // a translucent color premultiplied first, then the source at the coverage and what it leaves of the
    // pixel each rounded
    for (i, v) in [b, g, r, 255].into_iter().enumerate() {
        let src = (v as u32 * a + 127) / 255;
        px[i] = ((src * cov + 127) / 255 + (px[i] as u32 * keep + 127) / 255) as u8;
    }
}

// how much of the pixel span [k, k + 1] lies in [a, b]
fn overlap(k: usize, a: f32, b: f32) -> f32 {
    let k = k as f32;
    ((k + 1.0).min(b) - k.max(a)).max(0.0)
}

impl Painter<'_, '_> {
    /// `(x, y)` in CSS px on the page as device pixels on the canvas.
    pub fn device(&self, x: f32, y: f32) -> (f32, f32) {
        (
            (x - self.view.x) * self.scale,
            (y - self.view.y) * self.scale,
        )
    }

    pub fn px(&self, v: f32) -> f32 {
        v * self.scale
    }

    /// Fills `r` (CSS px) with `c`, its edges covering the pixels they cross by the area they cover.
    pub fn rect(&mut self, r: RectF, c: Rgba) {
        let (x0, y0) = self.device(r.x, r.y);
        let (x1, y1) = self.device(r.right(), r.bottom());
        let b = self.clip;
        let (x0, y0, x1, y1) = (x0.max(b.x0), y0.max(b.y0), x1.min(b.x1), y1.min(b.y1));
        if !(x0 < x1 && y0 < y1) {
            return;
        }
        let (cols, rows) = (
            x0.floor() as usize..(x1.ceil() as usize).min(self.canvas.width),
            y0.floor() as usize..(y1.ceil() as usize).min(self.canvas.height),
        );
        for y in rows {
            let cy = overlap(y, y0, y1);
            let row = y * self.canvas.stride;
            for x in cols.clone() {
                // truncated, as CoreGraphics takes a partly covered pixel's coverage
                let cov = (cy * overlap(x, x0, x1) * 255.0) as u8;
                blend(&mut self.canvas.data[row + 4 * x..row + 4 * x + 4], c, cov);
            }
        }
    }

    /// Blends `c` through the mask `m`, its top left pixel at device `(x, y)`, inside the clip.
    pub fn mask(&mut self, m: &Coverage, x: i64, y: i64, c: Rgba) {
        let b = self.clip;
        // the clip to whole pixels: a pixel is drawn when its center is inside
        let (cx0, cy0) = ((b.x0 + 0.5).floor() as i64, (b.y0 + 0.5).floor() as i64);
        let (cx1, cy1) = ((b.x1 + 0.5).floor() as i64, (b.y1 + 0.5).floor() as i64);
        let (w, h) = (m.width as i64, m.height as i64);
        let rows = y.max(cy0).max(0)..(y + h).min(cy1).min(self.canvas.height as i64);
        let cols = x.max(cx0).max(0)..(x + w).min(cx1).min(self.canvas.width as i64);
        for py in rows {
            let src = ((py - y) * w) as usize;
            let row = py as usize * self.canvas.stride;
            for px in cols.clone() {
                let cov = m.data[src + (px - x) as usize];
                if cov != 0 {
                    let at = row + 4 * px as usize;
                    blend(&mut self.canvas.data[at..at + 4], c, cov);
                }
            }
        }
    }

    /// Fills the polygon of `pts` (CSS px) with `c`, by non-zero winding.  It is cut to the clip and
    /// then into tiles on whole pixel lines, so a shape larger than one coverage mask is drawn too; no
    /// pixel straddles a cut, so each gets its coverage from one tile.
    pub fn polygon(&mut self, pts: &[(f32, f32)], c: Rgba, scratch: &mut Coverage) {
        let dev: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| self.device(x, y)).collect();
        let b = self.clip;
        let (x0, y0) = (b.x0.floor().max(0.0), b.y0.floor().max(0.0));
        let (x1, y1) = (
            b.x1.ceil().min(self.canvas.width as f32),
            b.y1.ceil().min(self.canvas.height as f32),
        );
        let mut tx = x0;
        while tx < x1 {
            let tx1 = (tx + TILE).min(x1);
            let col = cut(&cut(&dev, 0, tx, true), 0, tx1, false);
            let mut ty = y0;
            while !col.is_empty() && ty < y1 {
                let ty1 = (ty + TILE).min(y1);
                let tile = cut(&cut(&col, 1, ty, true), 1, ty1, false);
                if tile.len() >= 3 {
                    let n = tile.len();
                    let lines: Vec<[f32; 4]> = (0..n)
                        .map(|k| {
                            let (a, b) = (tile[k], tile[(k + 1) % n]);
                            [a.0, a.1, b.0, b.1]
                        })
                        .collect();
                    if fill_lines(&lines, scratch) {
                        self.mask(scratch, scratch.left as i64, -(scratch.top as i64), c);
                    }
                }
                ty = ty1;
            }
            tx = tx1;
        }
    }
}

// side of a polygon tile, in device pixels; under the coverage mask's largest side
const TILE: f32 = 1024.0;

// the part of polygon `pts` on one side of the line `axis == at`: `keep_above` keeps coordinates >= at
fn cut(pts: &[(f32, f32)], axis: usize, at: f32, keep_above: bool) -> Vec<(f32, f32)> {
    let v = |p: (f32, f32)| if axis == 0 { p.0 } else { p.1 };
    let inside = |p: (f32, f32)| if keep_above { v(p) >= at } else { v(p) <= at };
    let mut out = Vec::with_capacity(pts.len() + 4);
    for k in 0..pts.len() {
        let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
        if inside(a) {
            out.push(a);
        }
        if inside(a) != inside(b) {
            let t = (at - v(a)) / (v(b) - v(a));
            let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            out.push(if axis == 0 { (at, p.1) } else { (p.0, at) });
        }
    }
    out
}

impl<'a, 'c> Painter<'a, 'c> {
    /// A painter of `r`'s view into `canvas`, clipped to the canvas.
    pub fn new(r: &Raster, canvas: &'a mut Canvas<'c>) -> Self {
        assert!(
            canvas.stride >= canvas.width * 4 && canvas.data.len() >= canvas.stride * canvas.height
        );
        let clip = Bounds {
            x0: 0.0,
            y0: 0.0,
            x1: canvas.width as f32,
            y1: canvas.height as f32,
        };
        Painter {
            canvas,
            view: r.view,
            scale: r.scale.max(0.01),
            clip,
        }
    }
}

/// Glyph coverage masks kept for one draw, by face, glyph, device size and quarter-pixel pen offset.
#[derive(Default)]
pub(super) struct Masks(HashMap<(FaceId, u16, u32, u8), Coverage>);

impl Masks {
    /// Draws glyph `id` of `face` at `size` device px in `c`, its pen at `(x, y)` in CSS px on the page.
    #[allow(clippy::too_many_arguments)]
    pub fn glyph(
        &mut self,
        p: &mut Painter,
        fonts: &mut Fonts,
        face: FaceId,
        size: f32,
        id: u16,
        (x, y): (f32, f32),
        c: Rgba,
    ) {
        let (x, y) = p.device(x, y);
        // the pen at a quarter pixel across, its baseline on a whole pixel
        let quarters = (x * 4.0 + 0.5).floor();
        let whole_x = (quarters / 4.0).floor();
        let q = (quarters - whole_x * 4.0) as u8;
        let base = (y + 0.5).floor() as i64;
        if self.0.len() >= MASKS {
            self.0.clear();
        }
        let m = self
            .0
            .entry((face, id, size.to_bits(), q))
            .or_insert_with(|| {
                let mut m = Coverage::default();
                // a glyph that cannot be drawn draws nothing, as with CoreText
                fonts.coverage(face, id, size, q as f32 / 4.0, &mut m);
                m
            });
        p.mask(m, whole_x as i64 + m.left as i64, base - m.top as i64, c);
    }
}

// an image's placeholder: a 1px frame inside `r`, filled as one shape (the outline and, wound the other
// way, the hole, joined by a cut whose two edges cancel), so a pixel where two sides meet gets the
// coverage of the area it has, as a stroked rectangle; a box 2px or less across is all frame
fn frame(p: &mut Painter, r: RectF, scratch: &mut Coverage) {
    if r.w <= 2.0 || r.h <= 2.0 {
        p.rect(r, PLACEHOLDER);
        return;
    }
    let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
    let (i0, j0, i1, j1) = (x0 + 1.0, y0 + 1.0, x1 - 1.0, y1 - 1.0);
    let pts = [
        (x0, y0),
        (x1, y0),
        (x1, y1),
        (x0, y1),
        (x0, y0),
        (i0, j0),
        (i0, j1),
        (i1, j1),
        (i1, j0),
        (i0, j0),
    ];
    p.polygon(&pts, PLACEHOLDER, scratch);
}

pub(super) fn draw(r: &Raster, list: &DisplayList, fonts: &mut Fonts, canvas: &mut Canvas) {
    let mut p = Painter::new(r, canvas);
    let whole = p.clip;
    p.rect(r.view, list.canvas);
    let mut masks = Masks::default();
    let mut scratch = Coverage::default();
    let mut pictures = crate::image::Pictures::new(r.view, r.scale);
    for e in &list.entries {
        if !e.bounds.intersects(&r.view) {
            continue;
        }
        p.clip = whole;
        if e.clip != 0 {
            let c = list.clips[e.clip as usize].rect;
            let (x0, y0) = p.device(c.x, c.y);
            let (x1, y1) = p.device(c.right(), c.bottom());
            p.clip = Bounds {
                x0: x0.max(0.0),
                y0: y0.max(0.0),
                x1: x1.min(whole.x1),
                y1: y1.min(whole.y1),
            };
        }
        match &e.item {
            Item::Rect { rect, color } | Item::Decoration { rect, color } => p.rect(*rect, *color),
            Item::Border {
                rect,
                widths,
                colors,
                lines,
            } => border::draw(&mut p, *rect, *widths, *colors, *lines, &mut scratch),
            Item::Image { rect } => frame(&mut p, *rect, &mut scratch),
            Item::Picture { rect, image, alpha } => {
                let clip = (e.clip != 0).then(|| list.clips[e.clip as usize].rect);
                pictures.draw(p.canvas, *rect, clip, &list.images[*image as usize], *alpha);
            }
            Item::Glyphs {
                face,
                size,
                color,
                glyphs,
            } => {
                let size = p.px(*size);
                for g in &list.glyphs[glyphs.start as usize..glyphs.end as usize] {
                    masks.glyph(&mut p, fonts, *face, size, g.id, (g.x, g.y), *color);
                }
            }
        }
    }
}
