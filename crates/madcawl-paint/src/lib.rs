//! Painting: the fragment tree to a display list in CSS paint order (`build`), and an offscreen raster of a
//! display list into a BGRA sRGB bitmap written as PNG (`raster`). The display list (`list`) is the boundary
//! between the two: it refers to faces and glyph ids, never to the DOM, the styles or the fragment tree.
//!
//! `trim` cuts a bitmap down to what differs from its background, and `webp` writes one as a lossless WebP;
//! both read only the bitmap's bytes.
//!
//! `encode` writes a display list in the wire form a compositor draws on the GPU, its glyphs drawn into a
//! pane's atlas first.
//!
//! The raster here draws on the CPU through CoreGraphics and CoreText. It reads nothing but the display list
//! and the faces its glyph runs name, so a compositor drawing the same list on the GPU can take its place.

mod build;
pub mod encode;
pub mod list;
pub mod raster;
pub mod trim;
pub mod webp;

pub use build::paint;
pub use list::{DisplayList, Entry, GlyphPos, Item, Line, RectF, Rgba};
pub use raster::{Bitmap, Canvas, Mark, Raster};
pub use webp::encode_webp;
