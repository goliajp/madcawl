//! Text for layout: font faces, metrics and fallback, a bounded shaping cache, and inline text itemized by bidi
//! level, script and style, shaped by word and broken into lines.
//!
//! Faces and shaping have two implementations behind the same interface, chosen when the crate is built:
//! `ct` goes through CoreText (shaping only through its public `CTLine` / `CTRun` interface) and is the default
//! on macOS; `own` reads font files itself, is the only one elsewhere, and is chosen on macOS with the `own`
//! feature. A [`FaceId`] names a CoreText font under `ct` and a font file under `own`, so whatever draws the
//! glyphs a shaped word holds must be built over the same implementation ([`CORE_TEXT`] says which).
//! Under `own` glyphs are rasterized here as well, to coverage masks ([`Fonts::coverage`]); under `ct` the
//! raster draws them through CoreText.

mod cache;
mod face;
mod lru;
mod para;
mod shape;
mod shaper;

#[cfg(all(target_os = "macos", not(feature = "own")))]
mod ct;
#[cfg(all(target_os = "macos", not(feature = "own")))]
use ct as imp;
// built in tests on macOS as well, to compare its faces with CoreText's
#[cfg(any(not(target_os = "macos"), feature = "own", test))]
#[cfg_attr(
    all(test, target_os = "macos", not(feature = "own")),
    allow(dead_code, unused_imports)
)]
mod own;
#[cfg(any(not(target_os = "macos"), feature = "own"))]
use own as imp;

pub use cache::{CacheStats, ShapeCache, Shaped};
pub use face::{FaceId, Metrics};
pub use imp::Fonts;
pub use madcawl_unicode::Direction;
#[cfg(any(not(target_os = "macos"), feature = "own"))]
pub use own::{Coverage, MAX_MASK_SIDE, OutlineSink, fill_lines, system};
pub use para::{After, Kind, Line, Paragraph, Segment, Span};
pub use shape::{Glyph, NO_LIGATURES};
pub use shaper::{CACHE_ENTRIES, CACHE_WEIGHT, Shaper, Style};

/// Whether faces are CoreText fonts (the `ct` implementation), which only a CoreGraphics raster draws.
pub const CORE_TEXT: bool = cfg!(all(target_os = "macos", not(feature = "own")));

#[cfg(all(test, target_os = "macos", not(feature = "own")))]
mod tests;
#[cfg(all(test, target_os = "macos", not(feature = "own")))]
mod vs_ct;
#[cfg(all(test, target_os = "macos", not(feature = "own")))]
mod vs_ct_coverage;
