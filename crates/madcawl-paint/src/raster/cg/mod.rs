//! The raster through CoreGraphics: fills and strokes, CoreText draws glyph runs, into a premultiplied BGRA
//! bitmap tagged sRGB; ImageIO writes it as PNG.

mod border;
pub(crate) mod ffi;
mod marks;
mod png;

use madcawl_text::Fonts;

use super::{Canvas, Raster};
use crate::list::{DisplayList, Item, RectF, Rgba};
use ffi::Ref;

pub use png::{encode_png, write_png};

pub(crate) fn rgb(c: Rgba) -> (f64, f64, f64, f64) {
    let [r, g, b, a] = c.0;
    let f = |v: u8| v as f64 / 255.0;
    (f(r), f(g), f(b), f(a))
}

pub(crate) fn fill(ctx: Ref, c: Rgba) {
    let (r, g, b, a) = rgb(c);
    // SAFETY: `ctx` is a live bitmap context
    unsafe { ffi::CGContextSetRGBFillColor(ctx, r, g, b, a) }
}

// buffers glyph runs are handed to CoreText in, reused across runs
#[derive(Default)]
struct Scratch {
    ids: Vec<u16>,
    points: Vec<ffi::CGPoint>,
}

impl Raster {
    /// Draws `list` into `canvas`, over what it holds, as [`Raster::draw`] does into a bitmap of its own;
    /// the view is drawn from the canvas's top left at `scale`, as far as the canvas reaches.
    pub fn draw_into(&self, list: &DisplayList, fonts: &mut Fonts, canvas: &mut Canvas) {
        // SAFETY: the context draws into `canvas`, which outlives it; it is released below
        unsafe {
            let (width, height, stride) = (canvas.width, canvas.height, canvas.stride);
            let len = canvas.data.len();
            let base = canvas.data.as_mut_ptr();
            let ctx = context_at(base, (width, height, stride, len), self.scale, self.view);
            fill(ctx, list.canvas);
            ffi::CGContextFillRect(
                ctx,
                ffi::rect(self.view.x, self.view.y, self.view.w, self.view.h),
            );
            let mut scratch = Scratch::default();
            let mut clip = 0u32;
            let mut pictures = crate::image::Pictures::new(self.view, self.scale);
            for e in &list.entries {
                if !e.bounds.intersects(&self.view) {
                    continue;
                }
                if e.clip != clip {
                    if clip != 0 {
                        ffi::CGContextRestoreGState(ctx);
                    }
                    clip = e.clip;
                    if clip != 0 {
                        let r = list.clips[clip as usize].rect;
                        ffi::CGContextSaveGState(ctx);
                        ffi::CGContextClipToRect(ctx, ffi::rect(r.x, r.y, r.w, r.h));
                    }
                }
                if let Item::Picture { rect, image, alpha } = &e.item {
                    // drawn into the bitmap the context draws into, through the same pointer, once
                    // the context has finished what it was given before
                    ffi::CGContextFlush(ctx);
                    let mut c = Canvas {
                        data: std::slice::from_raw_parts_mut(base, len),
                        width,
                        height,
                        stride,
                    };
                    let clip = (e.clip != 0).then(|| list.clips[e.clip as usize].rect);
                    pictures.draw(&mut c, *rect, clip, &list.images[*image as usize], *alpha);
                    continue;
                }
                item(ctx, list, &e.item, fonts, &mut scratch);
            }
            if clip != 0 {
                ffi::CGContextRestoreGState(ctx);
            }
            ffi::CGContextRelease(ctx);
        }
    }
}

/// A bitmap context drawing into `bm` in CSS px of `view` at `scale` device pixels each; the caller
/// releases it.
// SAFETY: `bm` must outlive the context
pub(crate) unsafe fn context(bm: &mut Canvas, scale: f32, view: RectF) -> Ref {
    let dims = (bm.width, bm.height, bm.stride, bm.data.len());
    // SAFETY: as the caller promises
    unsafe { context_at(bm.data.as_mut_ptr(), dims, scale, view) }
}

/// The same over the `len` bytes at `base`, `width` by `height` pixels with rows `stride` bytes apart.
// SAFETY: the bytes must stay valid and unaliased while the context lives
unsafe fn context_at(
    base: *mut u8,
    (width, height, stride, len): (usize, usize, usize, usize),
    scale: f32,
    view: RectF,
) -> Ref {
    assert!(stride >= width * 4 && len >= stride * height);
    // SAFETY: as the caller promises, over rows the canvas holds; the color space is released once
    // the context holds it
    unsafe {
        let cs = ffi::CGColorSpaceCreateWithName(ffi::kCGColorSpaceSRGB);
        let ctx = ffi::CGBitmapContextCreate(
            base.cast(),
            width,
            height,
            8,
            stride,
            cs,
            ffi::kCGImageAlphaPremultipliedFirst | ffi::kCGBitmapByteOrder32Little,
        );
        ffi::CGColorSpaceRelease(cs);
        assert!(!ctx.is_null(), "a bitmap context of {width}x{height}");
        setup(ctx, height, scale.max(0.01), view);
        ctx
    }
}

// SAFETY: `ctx` must be a live bitmap context `height` device pixels tall
unsafe fn setup(ctx: Ref, height: usize, s: f32, view: RectF) {
    // SAFETY: as the caller promises
    unsafe {
        // CSS px with y down: CoreGraphics' origin is the bottom left
        ffi::CGContextTranslateCTM(ctx, 0.0, height as f64);
        ffi::CGContextScaleCTM(ctx, s as f64, -s as f64);
        ffi::CGContextTranslateCTM(ctx, -view.x as f64, -view.y as f64);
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
    }
}

// SAFETY: `ctx` must be a live bitmap context
unsafe fn item(ctx: Ref, list: &DisplayList, it: &Item, fonts: &mut Fonts, sc: &mut Scratch) {
    // SAFETY: as the caller promises; the glyph buffers hold `n` entries each
    unsafe {
        match it {
            Item::Rect { rect, color } | Item::Decoration { rect, color } => {
                fill(ctx, *color);
                ffi::CGContextFillRect(ctx, ffi::rect(rect.x, rect.y, rect.w, rect.h));
            }
            Item::Border {
                rect,
                widths,
                colors,
                lines,
            } => border::draw(ctx, *rect, *widths, *colors, *lines),
            // drawn by the caller, into the bitmap itself
            Item::Picture { .. } => {}
            // a 1px frame inside the box, filled as the outline and, wound the other way, the hole: a
            // stroked rectangle leaves its corners short of their area and a box 1px across empty at
            // both ends; a box 2px or less across is all frame
            Item::Image { rect } => {
                ffi::CGContextSetRGBFillColor(ctx, 0.78, 0.78, 0.78, 1.0);
                let (x0, y0, x1, y1) = (
                    rect.x as f64,
                    rect.y as f64,
                    (rect.x + rect.w) as f64,
                    (rect.y + rect.h) as f64,
                );
                ffi::CGContextBeginPath(ctx);
                let ring = |pts: [(f64, f64); 4]| {
                    ffi::CGContextMoveToPoint(ctx, pts[0].0, pts[0].1);
                    for &(x, y) in &pts[1..] {
                        ffi::CGContextAddLineToPoint(ctx, x, y);
                    }
                    ffi::CGContextClosePath(ctx);
                };
                ring([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
                if rect.w > 2.0 && rect.h > 2.0 {
                    let (i0, j0, i1, j1) = (x0 + 1.0, y0 + 1.0, x1 - 1.0, y1 - 1.0);
                    ring([(i0, j0), (i0, j1), (i1, j1), (i1, j0)]);
                }
                ffi::CGContextFillPath(ctx);
            }
            Item::Glyphs {
                face,
                size,
                color,
                glyphs,
            } => {
                let g = &list.glyphs[glyphs.start as usize..glyphs.end as usize];
                sc.ids.clear();
                sc.points.clear();
                sc.ids.extend(g.iter().map(|g| g.id));
                // glyphs are drawn with y up, so they stand upright
                sc.points.extend(g.iter().map(|g| ffi::CGPoint {
                    x: g.x as f64,
                    y: -g.y as f64,
                }));
                fill(ctx, *color);
                let n = g.len();
                ffi::CGContextSaveGState(ctx);
                ffi::CGContextScaleCTM(ctx, 1.0, -1.0);
                fonts.with_ct_font(*face, *size, |f| {
                    ffi::CTFontDrawGlyphs(f, sc.ids.as_ptr(), sc.points.as_ptr(), n, ctx)
                });
                ffi::CGContextRestoreGState(ctx);
            }
        }
    }
}
