//! Decoded images: the pixels of a page's loaded images by element ([`PageImages`]), which the display list
//! refers to through its image table, and drawing one into whole device pixels (`scale`), shared by both
//! rasters so that they give the same image pixels.

mod scale;

use std::collections::HashMap;
use std::sync::Arc;

use madcawl_dom::NodeId;
pub use madcawl_image::Image;

pub(crate) use scale::Pictures;

/// The decoded pixels of a page's `img` elements whose images loaded; an element absent here is drawn as
/// an image that did not load.
#[derive(Clone, Debug, Default)]
pub struct PageImages {
    by_node: HashMap<NodeId, Arc<Image>>,
}

impl PageImages {
    /// Gives element `n` the pixels `img`; elements of one source share them.
    pub fn insert(&mut self, n: NodeId, img: Arc<Image>) {
        debug_assert!(
            img.data.len() == img.width as usize * img.height as usize * 4
                && img
                    .data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| p[..3].iter().all(|&c| c <= p[3])),
            "premultiplied BGRA of the image's size"
        );
        self.by_node.insert(n, img);
    }

    pub fn get(&self, n: NodeId) -> Option<&Arc<Image>> {
        self.by_node.get(&n)
    }

    pub fn is_empty(&self) -> bool {
        self.by_node.is_empty()
    }

    /// Each element's natural size in pixels, as layout takes it.
    pub fn sizes(&self) -> HashMap<NodeId, (u32, u32)> {
        self.by_node
            .iter()
            .map(|(&n, i)| (n, (i.width, i.height)))
            .collect()
    }
}
