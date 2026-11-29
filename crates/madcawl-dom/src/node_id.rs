//! The id of a node of a `Dom`.

use std::num::NonZeroU32;

/// A node of one `Dom`: its slot index, never 0.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct NodeId(NonZeroU32);

impl NodeId {
    pub(crate) fn of(i: u32) -> Option<NodeId> {
        NonZeroU32::new(i).map(NodeId)
    }

    pub(crate) fn at(i: u32) -> NodeId {
        NodeId(NonZeroU32::new(i).expect("a node index is never 0"))
    }

    /// The node of slot `i`, 0 being none; whether the slot holds a live
    /// node is for `Dom::node_at` to say.
    pub fn from_index(i: u32) -> Option<NodeId> {
        NodeId::of(i)
    }

    /// The slot index, dense from 1: what side tables are indexed by.
    pub fn index(self) -> u32 {
        self.0.get()
    }
}
