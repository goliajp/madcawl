//! Cross-implementation checks: the same page laid out and painted with madcawl's own faces and raster and
//! with CoreText and CoreGraphics, the two outputs compared.
//!
//! The two implementations are chosen when madcawl-text and madcawl-paint are built, so each side is a
//! build of this crate of its own (with and without the `own` feature) that [`dump`]s pages on request;
//! [`judge`] compares two dumps of a page in three layers, box geometry (A), the pixels of everything but
//! glyphs (B) and the text coverage (C), and [`stats`] adds the verdicts up.

pub mod digest;
pub mod dump;
pub mod judge;
pub mod model;
mod page;
pub mod stats;
pub mod wire;
