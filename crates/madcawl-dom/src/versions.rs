//! The numbers that tell what kind of change the tree had since a
//! number was read.

use crate::dom::Dom;

/// The numbers live collections compare before they trust what they found.
#[derive(Default)]
pub(crate) struct Versions {
    /// Counts insertions and removals.
    pub tree: u64,
    /// Counts the changes to `class` attributes.
    pub class: u64,
    /// Counts the changes to character data.
    pub text: u64,
    /// Counts the changes to attributes.
    pub attributes: u64,
}

impl Dom {
    /// A number that changes whenever a node is inserted or removed:
    /// what a live collection checks before it trusts the nodes it found
    /// last. Attribute and text changes, and nodes freed, leave it.
    pub fn tree_version(&self) -> u64 {
        self.versions.tree
    }

    /// A number that changes whenever a `class` attribute is set, added
    /// or removed: what a collection by class checks besides
    /// `tree_version`.
    pub fn class_version(&self) -> u64 {
        self.versions.class
    }

    /// A number that changes whenever a text, comment or processing
    /// instruction node's data changes.
    pub fn text_version(&self) -> u64 {
        self.versions.text
    }

    /// A number that changes whenever an attribute is set, added or
    /// removed.
    pub fn attribute_version(&self) -> u64 {
        self.versions.attributes
    }
}
