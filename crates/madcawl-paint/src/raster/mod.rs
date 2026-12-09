//! An offscreen raster of a display list into a premultiplied BGRA bitmap tagged sRGB, and PNG of it.
//!
//! Two implementations draw, chosen when the crate is built and paired with madcawl-text's: `cg` through
//! CoreGraphics and CoreText (ImageIO writes PNG), the default on macOS, over `ct` faces; and `own`, drawn
//! here on the CPU, the only one elsewhere and chosen on macOS with the `own` feature, over `own` faces.
//! Both read the same display list.

#[cfg(all(target_os = "macos", not(feature = "own")))]
pub(crate) mod cg;
#[cfg(all(target_os = "macos", not(feature = "own")))]
use cg as imp;
#[cfg(any(not(target_os = "macos"), feature = "own"))]
mod own;
#[cfg(any(not(target_os = "macos"), feature = "own"))]
use own as imp;
mod marks;

use madcawl_text::Fonts;

use crate::list::{DisplayList, RectF};

pub use imp::{encode_png, write_png};
pub use marks::{MAX_MARKS, Mark};

/// The largest bitmap side drawn, in device pixels; a taller area is cut there.
pub const MAX_SIDE: usize = 16384;
/// The most device pixels a bitmap holds (256 MiB of BGRA); a taller area is cut where it reaches them.
pub const MAX_PIXELS: usize = 64 << 20;

/// Pixels, premultiplied BGRA, top row first.
pub struct Bitmap {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

/// Pixels to draw into that someone else holds, such as shared memory:
/// premultiplied BGRA, top row first, rows `stride` bytes apart.
pub struct Canvas<'a> {
    pub data: &'a mut [u8],
    pub width: usize,
    pub height: usize,
    pub stride: usize,
}

impl Bitmap {
    pub fn canvas(&mut self) -> Canvas<'_> {
        Canvas {
            width: self.width,
            height: self.height,
            stride: self.width * 4,
            data: &mut self.data,
        }
    }

    /// The pixel at device `(x, y)` as (b, g, r, a).
    pub fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.width + x) * 4;
        [
            self.data[i],
            self.data[i + 1],
            self.data[i + 2],
            self.data[i + 3],
        ]
    }
}

/// What part of the page a raster draws, and at how many device pixels per CSS px.
#[derive(Clone, Copy, Debug)]
pub struct Raster {
    pub view: RectF,
    pub scale: f32,
}

impl Raster {
    /// The bitmap's width and height in device pixels, under [`MAX_SIDE`] and [`MAX_PIXELS`].
    pub fn device_size(&self) -> (usize, usize) {
        let s = self.scale.max(0.01);
        let width = ((self.view.w * s).round() as usize).clamp(1, MAX_SIDE);
        let height =
            ((self.view.h * s).round() as usize).clamp(1, MAX_SIDE.min(MAX_PIXELS / width));
        (width, height)
    }

    /// Draws `list` with the faces of `fonts`, the ones its glyph runs were shaped with.
    pub fn draw(&self, list: &DisplayList, fonts: &mut Fonts) -> Bitmap {
        let (width, height) = self.device_size();
        let mut bm = Bitmap {
            width,
            height,
            data: vec![0u8; width * height * 4],
        };
        self.draw_into(list, fonts, &mut bm.canvas());
        bm
    }
}
