//! The windowless host's library: loading a local page, styling it, and
//! reading it back as a line-oriented structure an agent can read and
//! later act on by reference (`read`), with the checks that what the
//! cascade hides stays out of it (`audit`); and painting it offscreen
//! to a PNG (`shot`); and serving windowless pages to agents over a
//! Unix socket (`serve`); and fetching a page over the network
//! (`fetch`); and comparing reference test pages painted offscreen
//! (`reftest`); and rendering a page whole to PNG, WebP and the boxes of
//! its links and images, under limits a subprocess sets itself (`render`).
//! The images of a page are loaded without the network (`images`).
//!
//! Serving, fetching and the reference tests use the system's frameworks
//! (the network stack, JavaScriptCore, CoreText's font registration) and
//! are built only over CoreText and CoreGraphics on macOS; over the own
//! faces and raster (the `own` feature, and always elsewhere) the host
//! reads and draws, with the faces of the font files it is given
//! (`faces`).

pub mod audit;
pub mod faces;
#[cfg(all(target_os = "macos", not(feature = "own")))]
pub mod fetch;
pub mod images;
pub mod limits;
pub mod load;
pub mod read;
#[cfg(all(target_os = "macos", not(feature = "own")))]
pub mod reftest;
pub mod render;
pub mod rusage;
#[cfg(all(target_os = "macos", not(feature = "own")))]
pub mod serve;
pub mod sheet_files;
pub mod shot;
pub mod shown;

pub use read::{Item, Kind, Read, read};
pub use shown::Shown;
