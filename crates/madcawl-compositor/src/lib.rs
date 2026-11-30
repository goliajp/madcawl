//! A display list to Metal: the compositor of a page that a content
//! process painted into shared memory. It knows nothing of the DOM,
//! styles, layout, fonts or images; it reads the list format of
//! `madcawl-wire`, checks a copy of every list once, when it is
//! committed, before using any entry of it (the content process is not
//! trusted), moves it by the view's scroll and draws it into a texture
//! its caller owns, every frame under caps that bound its CPU and GPU
//! time. Glyphs come from the pane's two atlases, pages of coverage the
//! content process filled. A pane has a compositor of its own.
//!
//! Metal is reached through the Objective-C runtime directly, with no
//! crate in between; a host passes its own `MTLDevice`, `MTLCommandQueue`
//! and target `MTLTexture` as raw pointers.
//!
//! - `instances`: a checked list to the shapes the GPU draws, plain Rust
//! - `gpu`: the pipeline, the atlas pages as textures, drawing a frame

mod border;
mod gpu;
pub mod instances;
mod objc;
mod shader;

pub use gpu::{Compositor, DrawError, Limits, Stats, read_back};
pub use objc::{Id, Owned};
pub use instances::{Batch, Builder, Built, Instance, MAX_COVER, MAX_DASHES, MAX_INSTANCES, View};
