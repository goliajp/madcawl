//! The raster drawn here on the CPU, without CoreGraphics: the only implementation off macOS.
//!
//! Not written yet: it draws nothing, leaving the canvas as it was, draws no marks, and writes no PNG.

use std::io;
use std::path::Path;

use madcawl_text::Fonts;

use super::marks::Mark;
use super::{Bitmap, Canvas, Raster};
use crate::list::DisplayList;

impl Raster {
    /// Draws `list` into `canvas`, over what it holds, as [`Raster::draw`] does into a bitmap of its own;
    /// the view is drawn from the canvas's top left at `scale`, as far as the canvas reaches.
    pub fn draw_into(&self, _list: &DisplayList, _fonts: &mut Fonts, _canvas: &mut Canvas) {}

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
