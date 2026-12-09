//! The raster drawn here on the CPU, without CoreGraphics: the only implementation off macOS.
//!
//! Every item is turned into 8-bit coverage, exact for rectangles and by the same exact-area rasterizer
//! madcawl-text draws glyphs with for borders and dots, then blended over the canvas in premultiplied BGRA on
//! sRGB values, in integer arithmetic. Glyphs are placed as the CoreGraphics raster places them: the pen's x
//! at a quarter of a device pixel, its baseline on a whole one.

mod border;
mod marks;
mod paint;
mod png;

use madcawl_text::Fonts;

use super::{Canvas, Raster};
use crate::list::DisplayList;

pub use png::{encode_png, write_png};

impl Raster {
    /// Draws `list` into `canvas`, over what it holds, as [`Raster::draw`] does into a bitmap of its own;
    /// the view is drawn from the canvas's top left at `scale`, as far as the canvas reaches.
    pub fn draw_into(&self, list: &DisplayList, fonts: &mut Fonts, canvas: &mut Canvas) {
        paint::draw(self, list, fonts, canvas);
    }
}

#[cfg(test)]
mod tests;
