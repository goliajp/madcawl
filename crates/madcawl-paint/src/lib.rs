//! Painting: the fragment tree to a display list in CSS paint order (`build`), and an offscreen raster of a
//! display list into a BGRA sRGB bitmap written as PNG (`raster`). The display list (`list`) is the boundary
//! between the two: it refers to faces and glyph ids, never to the DOM, the styles or the fragment tree.
//!
//! `image` holds a page's decoded images, which the display list refers to by index, and scales one to
//! device pixels for both rasters alike.
//!
//! `trim` cuts a bitmap down to what differs from its background, and `webp` writes one as a lossless WebP;
//! both read only the bitmap's bytes.
//!
//! `encode` writes a display list in the wire form a compositor draws on the GPU, its glyphs drawn into a
//! pane's atlas first (through CoreGraphics, so only over CoreText faces).
//!
//! The raster draws on the CPU, through CoreGraphics and CoreText by default on macOS (`cg`), or by itself
//! (`own`, with the `own` feature, and the only one elsewhere); it pairs with the faces madcawl-text is
//! built with, `ct` or `own`, and the two are never mixed. It reads nothing but the display list and the
//! faces its glyph runs name, so a compositor drawing the same list on the GPU can take its place.

mod build;
pub mod image;
#[cfg(all(target_os = "macos", not(feature = "own")))]
pub mod encode;
pub mod list;
pub mod raster;
pub mod trim;
pub mod webp;

pub use build::{paint, paint_with_images};
pub use image::PageImages;
pub use list::{DisplayList, Entry, GlyphPos, Item, Line, RectF, Rgba};
pub use raster::{Bitmap, Canvas, Mark, Raster};
pub use webp::encode_webp;

// ImageIO writes PNG for the CoreGraphics raster
#[cfg(all(target_os = "macos", not(feature = "own")))]
use torajs_flate as _;
#[cfg(all(target_os = "macos", not(feature = "own")))]
const _: () = assert!(
    madcawl_text::CORE_TEXT,
    "madcawl-text is built with its own faces, which the CoreGraphics raster cannot draw: \
     build madcawl-paint with its `own` feature too"
);
// the wire form needs glyphs drawn into the atlas, which only CoreGraphics does so far
#[cfg(any(not(target_os = "macos"), feature = "own"))]
use madcawl_wire as _;
#[cfg(any(not(target_os = "macos"), feature = "own"))]
const _: () = assert!(
    !madcawl_text::CORE_TEXT,
    "the own raster draws only madcawl-text's own faces"
);
