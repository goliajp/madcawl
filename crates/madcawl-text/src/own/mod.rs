//! Faces and shaping from font files read here, without CoreText: the only implementation off macOS.
//!
//! Fonts come only from files and directories the caller adds ([`Fonts::add_dir`] and the like), with a
//! caller-given mapping for generic families and a caller-given fallback order; nothing is read from the
//! system's font configuration. Arithmetic here is IEEE 754 addition, subtraction, multiplication, division
//! and square root only, so that results are the same on every machine.
//!
//! Shaping is not written yet: it gives no glyphs and no advance, so layout runs and draws no text.

pub(crate) mod face;
mod fonts;
mod select;
pub(crate) mod sfnt;

pub use fonts::Fonts;
pub use sfnt::glyf::OutlineSink;

use crate::shape::{Glyph, RunSpec};

#[derive(Default)]
pub(crate) struct Scratch {
    _private: (),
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

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod tests_files;
