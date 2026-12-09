//! The raster drawn here on the CPU, without CoreGraphics: the only implementation off macOS.
//!
//! Every item is turned into 8-bit coverage, exact for rectangles and by the same exact-area rasterizer
//! madcawl-text draws glyphs with for borders and dots, then blended over the canvas in premultiplied BGRA on
//! sRGB values, in integer arithmetic. Glyphs are placed as the CoreGraphics raster places them: the pen's x
//! at a quarter of a device pixel, its baseline on a whole one.
//!
//! Not written yet: marks (none are drawn) and PNG (an error).

mod border;
mod paint;

use std::io;
use std::path::Path;

use madcawl_text::Fonts;

use super::marks::Mark;
use super::{Bitmap, Canvas, Raster};
use crate::list::DisplayList;

impl Raster {
    /// Draws `list` into `canvas`, over what it holds, as [`Raster::draw`] does into a bitmap of its own;
    /// the view is drawn from the canvas's top left at `scale`, as far as the canvas reaches.
    pub fn draw_into(&self, list: &DisplayList, fonts: &mut Fonts, canvas: &mut Canvas) {
        paint::draw(self, list, fonts, canvas);
    }

    /// Draws `marks` over `bm`, which this raster drew. The count drawn: none yet.
    pub fn draw_marks(&self, _bm: &mut Bitmap, _marks: &[Mark]) -> usize {
        0
    }
}

fn unsupported() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "PNG is not written by the own raster yet",
    )
}

/// Writes `bm` to `path` as an sRGB PNG with alpha.
pub fn write_png(_bm: &Bitmap, _path: &Path) -> io::Result<()> {
    Err(unsupported())
}

/// `bm` as the bytes of an sRGB PNG with alpha.
pub fn encode_png(_bm: &Bitmap) -> io::Result<Vec<u8>> {
    Err(unsupported())
}

#[cfg(test)]
mod tests;
