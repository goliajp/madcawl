//! Faces and shaping from font files read here, without CoreText: the only implementation off macOS.
//!
//! Fonts come only from files and directories the caller adds ([`Fonts::add_dir`] and the like), with a
//! caller-given mapping for generic families and a caller-given fallback order; nothing is read from the
//! system's font configuration ([`system`] adds the files and families CoreText has on macOS). Shaping is
//! simple: the character map, `hmtx` advances, standard ligatures and pair kerning. Glyphs are drawn here
//! too, as coverage masks from their outlines. Arithmetic here is IEEE 754 addition, subtraction,
//! multiplication, division and square root only, so that results are the same on every machine.

mod coverage;
pub(crate) mod face;
mod fonts;
mod otl;
mod select;
pub(crate) mod sfnt;
mod shape;
pub mod system;

pub use coverage::{Coverage, MAX_MASK_SIDE, fill_lines};
pub use fonts::Fonts;
pub use sfnt::glyf::OutlineSink;
pub(crate) use shape::{Scratch, shape};

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod tests_files;
#[cfg(test)]
mod tests_limits;
