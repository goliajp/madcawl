//! Faces and shaping through CoreText, the default on macOS.

mod ffi;
mod font;
mod select;
mod shape;

pub use font::Fonts;
pub(crate) use shape::{Scratch, shape};
