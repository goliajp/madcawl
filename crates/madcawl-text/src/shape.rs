//! What shaping gives and takes, the same for both implementations.

use crate::face::FaceId;

/// A positioned glyph. Glyphs of a shaped word are in visual order, left to right.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Glyph {
    pub id: u16,
    pub face: FaceId,
    pub advance: f32,
    // offset from the pen position
    pub dx: f32,
    pub dy: f32,
    /// The code unit offset, within the shaped text, of the first character of the glyph's cluster.
    pub cluster: u32,
}

/// The ligature feature off (`font-variant-ligatures: none`).
pub const NO_LIGATURES: u32 = 1;

/// One run to shape: a face at a size in pixels, the direction, the feature bits, and the offset of the text
/// within the word, added to every cluster.
#[cfg_attr(
    any(not(target_os = "macos"), feature = "own"),
    expect(dead_code, reason = "the own shaper is not written yet")
)]
pub(crate) struct RunSpec {
    pub face: FaceId,
    pub size: f32,
    pub rtl: bool,
    pub features: u32,
    pub base: u32,
}
