//! Faces and shaping from font files read here, without CoreText: the only implementation off macOS.
//!
//! Not written yet: there are no faces. Every request gets [`FaceId`] 0 with zero metrics, every face covers
//! every character, and shaping gives no glyphs and no advance, so layout runs and draws no text.

use crate::face::{FaceId, Metrics};
use crate::shape::{Glyph, RunSpec};
use madcawl_unicode::Script;

/// The faces met so far: none yet.
#[derive(Default)]
pub struct Fonts {
    _private: (),
}

#[derive(Default)]
pub(crate) struct Scratch {
    _private: (),
}

impl Fonts {
    pub fn new() -> Self {
        Fonts::default()
    }

    /// The system UI font.
    pub fn system(&mut self) -> FaceId {
        FaceId(0)
    }

    /// The first family of `families` that is available, at the closest weight and style.
    pub fn select(&mut self, _families: &[&str], _weight: f32, _italic: bool) -> FaceId {
        FaceId(0)
    }

    /// The face with PostScript name `name`.
    pub fn named(&mut self, _name: &str) -> Option<FaceId> {
        None
    }

    pub fn metrics(&self, _face: FaceId) -> Metrics {
        Metrics::default()
    }

    pub fn postscript_name(&self, _face: FaceId) -> &str {
        ""
    }

    pub fn family_name(&self, _face: FaceId) -> &str {
        ""
    }

    /// The glyphs of `text` from `face`'s character map alone, one per UTF-16 code unit, and their advances at
    /// `size` pixels; the total advance.
    pub fn nominal_glyphs(
        &mut self,
        _face: FaceId,
        _size: f32,
        text: &[u16],
        glyphs: &mut Vec<u16>,
        advances: &mut Vec<f64>,
    ) -> f64 {
        glyphs.clear();
        glyphs.resize(text.len(), 0);
        advances.clear();
        advances.resize(text.len(), 0.0);
        0.0
    }

    /// The ascent and descent of `face` at `size` pixels.
    pub fn sized_extent(&mut self, _face: FaceId, _size: f32) -> (f64, f64) {
        (0.0, 0.0)
    }

    /// Entries in the fallback cache, and how many it has evicted.
    pub fn fallback_stats(&self) -> (usize, u64) {
        (0, 0)
    }

    /// Whether `face` has a glyph for every character of `text`.
    pub(crate) fn covers(&self, _face: FaceId, _text: &[u16], _glyphs: &mut Vec<u16>) -> bool {
        true
    }

    /// A face for `text` (one grapheme cluster) when `base` lacks it.
    pub(crate) fn fallback(
        &mut self,
        base: FaceId,
        _script: Script,
        _text: &[u16],
        _glyphs: &mut Vec<u16>,
    ) -> FaceId {
        base
    }
}

/// Appends the glyphs of `text` shaped as `spec` says to `out` and returns their total advance.
pub(crate) fn shape(
    _fonts: &mut Fonts,
    _spec: &RunSpec,
    _text: &[u16],
    _scratch: &mut Scratch,
    _out: &mut Vec<Glyph>,
) -> f32 {
    0.0
}
