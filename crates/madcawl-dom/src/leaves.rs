//! Nodes whose leaving the document is counted, for bindings whose
//! objects end when their node leaves it (a `<style>`'s style sheet):
//! once asked about, a node is watched until it is freed, and each
//! removal that takes it out of the document counts once, a move as
//! well. A watched node and its ancestors carry `WATCHED_BELOW`, set
//! again on the new ancestors when a marked subtree is inserted, so a
//! removal of an unmarked subtree, the most of them, costs one test; a
//! marked one is checked against each watched node. A mark left on a
//! former ancestor costs that check once: a removal that finds no
//! watched node below takes the marks off that subtree.

use std::collections::HashMap;

use crate::dom::{Dom, NodeId};
use crate::node::{IN_DOCUMENT, WATCHED_BELOW};

#[derive(Default)]
pub(crate) struct Leaves {
    /// Node index to the times it left
    left: HashMap<u32, u32>,
}

impl Dom {
    /// How often `n` left the document since it was first asked about,
    /// watched from now on.
    pub fn times_left(&mut self, n: NodeId) -> u32 {
        let i = n.index();
        if let Some(&left) = self.leaves.left.get(&i) {
            return left;
        }
        self.leaves.left.insert(i, 0);
        self.mark_watched(i);
        0
    }

    /// Marks `i` and its ancestors up to the first already marked.
    fn mark_watched(&mut self, mut i: u32) {
        while i != 0 && self.n(i).flags & WATCHED_BELOW == 0 {
            self.m(i).flags |= WATCHED_BELOW;
            i = self.n(i).parent;
        }
    }

    pub(crate) fn note_inserted(&mut self, c: u32) {
        if self.n(c).flags & WATCHED_BELOW != 0 {
            let p = self.n(c).parent;
            self.mark_watched(p);
        }
    }

    /// `child`, just taken out of `parent`, took the watched nodes below
    /// it out of the document when `parent` was in it.
    pub(crate) fn note_removed(&mut self, parent: u32, child: u32) {
        if self.n(child).flags & WATCHED_BELOW == 0 || self.n(parent).flags & IN_DOCUMENT == 0 {
            return;
        }
        let mut left = std::mem::take(&mut self.leaves.left);
        let mut found = false;
        for (&n, count) in &mut left {
            if self.is_inclusive_ancestor(child, n) {
                *count += 1;
                found = true;
            }
        }
        self.leaves.left = left;
        if !found {
            self.unmark(child);
        }
    }

    /// Takes the marks off `root`'s subtree, which holds no watched
    /// node: going only into marked children, so every marked node's
    /// ancestors stay marked.
    fn unmark(&mut self, root: u32) {
        let mut stack = vec![root];
        while let Some(x) = stack.pop() {
            if self.n(x).flags & WATCHED_BELOW == 0 {
                continue;
            }
            self.m(x).flags &= !WATCHED_BELOW;
            let mut c = self.n(x).first();
            while c != 0 {
                stack.push(c);
                c = self.n(c).next;
            }
        }
    }

    pub(crate) fn note_freed(&mut self, i: u32) {
        if !self.leaves.left.is_empty() {
            self.leaves.left.remove(&i);
        }
    }
}
