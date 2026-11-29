//! The changes script's mutation observers are told of. The bindings
//! mark the nodes observers are registered on (`set_script_observed`);
//! while any is marked (`log_for_script`), each change whose target or
//! an ancestor of it is marked is recorded with what it replaced and
//! those marked nodes, nearest first, as they were when it happened.
//! A node taken out of a marked node's subtree is marked too, for the
//! observers that watch that subtree for a while after (the DOM
//! Standard's transient registered observers); the bindings clear the
//! mark again. Nothing is recorded, and no ancestor is looked at, while
//! nothing is marked. At most `MAX_LOGGED` changes wait between two
//! takes; later ones are counted and dropped. The changes made between
//! `begin_script_op` and `end_script_op` are of one operation of the
//! standard (innerHTML, a fragment's insertion) and carry its number, so
//! that the bindings make one record of those at one parent.

use std::ops::Range;

use madcawl_html::AttrNamespace;
use madcawl_str::{Atom, DomString};

use crate::dom::{Dom, NodeId};
use crate::node::OBSERVED;

/// The most changes recorded between two takes.
pub const MAX_LOGGED: usize = 1 << 16;

/// What changed at a target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptChange {
    /// `node` was put into the target between `prev` and `next`
    Added { node: NodeId, prev: Option<NodeId>, next: Option<NodeId> },
    /// `node` was taken out of the target from between `prev` and `next`
    Removed { node: NodeId, prev: Option<NodeId>, next: Option<NodeId> },
    /// An attribute was set, added or removed; `old` is its value before
    Attribute { ns: AttrNamespace, local: Atom, old: Option<DomString> },
    /// The data of a text, comment or processing instruction node
    Text { old: DomString },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptMutation {
    pub target: NodeId,
    pub change: ScriptChange,
    /// The marked inclusive ancestors of the target, nearest first, in
    /// the list `take_script_mutations` filled.
    pub hits: Range<usize>,
    /// The operation it is a change of, or 0 for one of its own.
    pub op: u32,
}

#[derive(Default)]
pub(crate) struct ScriptLog {
    entries: Vec<ScriptMutation>,
    hits: Vec<NodeId>,
    dropped: u64,
    /// The operation being made, or 0.
    op: u32,
    /// The last operation's number.
    ops: u32,
}

/// A change being made whose record is started: where its hits begin.
pub(crate) struct Watch(usize);

impl Dom {
    /// Record changes for script from now on (`true`), or stop and drop
    /// what is recorded.
    pub fn log_for_script(&mut self, on: bool) {
        match on {
            true if self.script_log.is_none() => self.script_log = Some(Box::default()),
            true => {}
            false => self.script_log = None,
        }
    }

    pub fn is_logged_for_script(&self) -> bool {
        self.script_log.is_some()
    }

    /// The changes until `end_script_op` are of one operation.
    pub fn begin_script_op(&mut self) {
        if let Some(l) = self.script_log.as_mut() {
            l.ops = l.ops.checked_add(1).unwrap_or(1);
            l.op = l.ops;
        }
    }

    pub fn end_script_op(&mut self) {
        if let Some(l) = self.script_log.as_mut() {
            l.op = 0;
        }
    }

    /// Mark `n` as observed by script, or clear the mark.
    pub fn set_script_observed(&mut self, n: NodeId, on: bool) {
        let f = &mut self.m(n.index()).flags;
        *f = if on { *f | OBSERVED } else { *f & !OBSERVED };
    }

    /// Whether changes wait to be taken.
    #[inline]
    pub fn has_script_mutations(&self) -> bool {
        self.script_log.as_ref().is_some_and(|l| !l.entries.is_empty() || l.dropped != 0)
    }

    /// The changes since the last call into `out`, their hits into
    /// `hits` (both emptied first), in order; how many were dropped.
    pub fn take_script_mutations(&mut self, out: &mut Vec<ScriptMutation>, hits: &mut Vec<NodeId>) -> u64 {
        out.clear();
        hits.clear();
        let Some(l) = self.script_log.as_mut() else { return 0 };
        std::mem::swap(out, &mut l.entries);
        std::mem::swap(hits, &mut l.hits);
        std::mem::take(&mut l.dropped)
    }

    /// Start the record of a change at `target`, when script observes it
    /// or an ancestor.
    #[inline]
    pub(crate) fn script_watch(&mut self, target: u32) -> Option<Watch> {
        if self.script_log.is_none() { None } else { self.watch_slow(target) }
    }

    #[cold]
    #[inline(never)]
    fn watch_slow(&mut self, target: u32) -> Option<Watch> {
        let l = self.script_log.as_mut().expect("logging");
        let mut hits = std::mem::take(&mut l.hits);
        let full = l.entries.len() == MAX_LOGGED;
        let start = hits.len();
        let mut x = target;
        while x != 0 {
            let n = self.n(x);
            if n.flags & OBSERVED != 0 {
                hits.push(NodeId::at(x));
            }
            x = n.parent;
        }
        let found = hits.len() > start;
        let l = self.script_log.as_mut().expect("logging");
        if full && found {
            hits.truncate(start);
            l.dropped += 1;
        }
        l.hits = hits;
        (found && !full).then_some(Watch(start))
    }

    /// Finish the record `w` started.
    #[cold]
    pub(crate) fn script_logged(&mut self, target: u32, w: Watch, change: ScriptChange) {
        let l = self.script_log.as_mut().expect("logging");
        l.entries.push(ScriptMutation { target: NodeId::at(target), change, hits: w.0..l.hits.len(), op: l.op });
    }

    /// `c` was taken out of `parent` from between `prev` and `next`.
    pub(crate) fn log_removed(&mut self, parent: u32, c: u32, prev: u32, next: u32) {
        if let Some(w) = self.script_watch(parent) {
            self.m(c).flags |= OBSERVED;
            let change = ScriptChange::Removed { node: NodeId::at(c), prev: NodeId::of(prev), next: NodeId::of(next) };
            self.script_logged(parent, w, change);
        }
    }

    /// `c` was put into `parent` between `prev` and `next`.
    pub(crate) fn log_added(&mut self, parent: u32, c: u32, prev: u32, next: u32) {
        if let Some(w) = self.script_watch(parent) {
            let change = ScriptChange::Added { node: NodeId::at(c), prev: NodeId::of(prev), next: NodeId::of(next) };
            self.script_logged(parent, w, change);
        }
    }

    /// Start the record of a change to attribute `local` in `ns` of `el`,
    /// its value now kept.
    pub(crate) fn attr_watch(&mut self, el: u32, ns: AttrNamespace, local: Atom) -> Option<(Watch, ScriptChange)> {
        let w = self.script_watch(el)?;
        let old = self.attributes(NodeId::at(el)).find(|a| a.ns == ns && a.local == local).map(|a| a.value.clone());
        Some((w, ScriptChange::Attribute { ns, local, old }))
    }

    /// [`Dom::attr_watch`] for the attribute at `k`.
    pub(crate) fn attr_watch_at(&mut self, el: u32, k: usize) -> Option<(Watch, ScriptChange)> {
        self.script_log.as_ref()?;
        let a = self.attributes(NodeId::at(el)).nth(k).map(|a| (a.ns, a.local)).expect("an attribute at k");
        self.attr_watch(el, a.0, a.1)
    }

    /// Start the record of a change to the data of `n`, its data now kept.
    pub(crate) fn text_watch(&mut self, n: u32) -> Option<(Watch, ScriptChange)> {
        let w = self.script_watch(n)?;
        Some((w, ScriptChange::Text { old: self.char_data(n).clone() }))
    }

    /// Finish a record [`Dom::attr_watch`] or [`Dom::text_watch`] started.
    pub(crate) fn log_watched(&mut self, target: u32, w: Option<(Watch, ScriptChange)>) {
        if let Some((w, change)) = w {
            self.script_logged(target, w, change);
        }
    }
}

#[cfg(test)]
mod tests {
    use madcawl_str::atom;

    use super::*;

    fn s(x: &str) -> DomString {
        DomString::from_wtf8(x.as_bytes())
    }

    #[test]
    fn changes_below_a_marked_node_come_with_what_they_replaced() {
        let mut dom = Dom::new();
        let doc = dom.document();
        let (body, el) = (dom.new_element(b"body").unwrap(), dom.new_element(b"p").unwrap());
        dom.insert_node(doc, body, None);
        dom.log_for_script(true);
        dom.set_script_observed(body, true);
        dom.insert_node(body, el, None);
        dom.set_attribute(el, atom!("id"), b"a");
        dom.set_attribute(el, atom!("id"), b"b");
        let t = dom.new_text(s("x")).unwrap();
        dom.insert_node(el, t, None);
        dom.set_text(t, s("y"));
        dom.remove_node(el);
        dom.set_text(t, s("z"));
        let (mut out, mut hits) = (Vec::new(), Vec::new());
        assert_eq!(dom.take_script_mutations(&mut out, &mut hits), 0);
        let changes: Vec<_> = out.iter().map(|m| (m.target, m.change.clone(), hits[m.hits.clone()].to_vec())).collect();
        let attr = |old: Option<&str>| ScriptChange::Attribute { ns: AttrNamespace::None, local: atom!("id"), old: old.map(s) };
        assert_eq!(
            changes,
            [
                (body, ScriptChange::Added { node: el, prev: None, next: None }, vec![body]),
                (el, attr(None), vec![body]),
                (el, attr(Some("a")), vec![body]),
                (el, ScriptChange::Added { node: t, prev: None, next: None }, vec![body]),
                (t, ScriptChange::Text { old: s("x") }, vec![body]),
                (body, ScriptChange::Removed { node: el, prev: None, next: None }, vec![body]),
                (t, ScriptChange::Text { old: s("y") }, vec![el]),
            ]
        );
        assert!(!dom.has_script_mutations());
    }

    #[test]
    fn nothing_unmarked_is_recorded_and_an_overflow_is_counted() {
        let mut dom = Dom::new();
        let doc = dom.document();
        let el = dom.new_element(b"p").unwrap();
        dom.insert_node(doc, el, None);
        dom.log_for_script(true);
        dom.set_attribute(el, atom!("id"), b"a");
        assert!(!dom.has_script_mutations(), "no node marked");
        dom.set_script_observed(el, true);
        for _ in 0..MAX_LOGGED + 2 {
            dom.set_attribute(el, atom!("title"), b"t");
        }
        let (mut out, mut hits) = (Vec::new(), Vec::new());
        assert_eq!(dom.take_script_mutations(&mut out, &mut hits), 2);
        assert_eq!((out.len(), hits.len()), (MAX_LOGGED, MAX_LOGGED));
        dom.log_for_script(false);
        dom.set_attribute(el, atom!("title"), b"u");
        assert!(!dom.has_script_mutations());
    }

    #[test]
    fn the_changes_of_one_operation_carry_its_number() {
        let mut dom = Dom::new();
        let doc = dom.document();
        let body = dom.new_element(b"body").unwrap();
        dom.insert_node(doc, body, None);
        dom.log_for_script(true);
        dom.set_script_observed(body, true);
        let [a, b, c] = [b"a" as &[u8], b"b", b"c"].map(|n| dom.new_element(n).unwrap());
        dom.insert_node(body, a, None);
        dom.begin_script_op();
        dom.insert_node(body, b, None);
        dom.insert_node(body, c, None);
        dom.end_script_op();
        dom.begin_script_op();
        dom.remove_node(a);
        dom.end_script_op();
        dom.set_attribute(b, atom!("id"), b"x");
        let (mut out, mut hits) = (Vec::new(), Vec::new());
        dom.take_script_mutations(&mut out, &mut hits);
        assert_eq!(out.iter().map(|m| m.op).collect::<Vec<_>>(), [0, 1, 1, 2, 0]);
    }
}
