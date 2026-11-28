//! The User Timing entries of the window's performance timeline: marks
//! and measures, kept in the order they were made, at most `LIMIT` of
//! them, the oldest dropped past it. The buffer holds each entry's
//! wrapper, so the detail kept beside it lives while it is buffered.

use std::collections::VecDeque;

use madcawl_js::{Engine, Root};
use madcawl_str::DomString;

use crate::host::DomHost;
use crate::side::{SideData, SideRef};

/// How many entries the timeline keeps.
pub(crate) const LIMIT: usize = 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryKind {
    Mark,
    Measure,
}

impl EntryKind {
    /// The entry type an entry of this kind has.
    pub(crate) fn name(self) -> &'static str {
        match self {
            EntryKind::Mark => "mark",
            EntryKind::Measure => "measure",
        }
    }

    /// The kind entry type `ty` names; `None` for one not kept here.
    pub(crate) fn of(ty: &DomString) -> Option<EntryKind> {
        [EntryKind::Mark, EntryKind::Measure].into_iter().find(|k| *ty == DomString::from_wtf8(k.name().as_bytes()))
    }
}

pub(crate) struct EntryState {
    pub name: DomString,
    pub kind: EntryKind,
    pub start: f64,
    pub duration: f64,
}

impl EntryState {
    pub(crate) fn class<E: Engine>(&self) -> &'static madcawl_js::ClassDef<E, DomHost<E>> {
        match self.kind {
            EntryKind::Mark => &crate::generated::PerformanceMarkClass::<E>::DEF,
            EntryKind::Measure => &crate::generated::PerformanceMeasureClass::<E>::DEF,
        }
    }
}

pub(crate) struct Timeline<E: Engine> {
    entries: VecDeque<(SideRef, Root<E>)>,
}

impl<E: Engine> Timeline<E> {
    pub(crate) fn new() -> Self {
        Timeline { entries: VecDeque::new() }
    }
}

impl<E: Engine> DomHost<E> {
    pub(crate) fn entry(&self, r: SideRef) -> &EntryState {
        match &self.sides.get(r).data {
            SideData::Entry(s) => s,
            _ => unreachable!("a performance entry"),
        }
    }

    /// Keep entry `r`, whose wrapper is `wrapper`, in the timeline.
    pub(crate) fn buffer_entry(&mut self, e: &mut E, r: SideRef, wrapper: E::Value) {
        self.timeline.entries.push_back((r, Root::new(e.retain(wrapper))));
        if self.timeline.entries.len() > LIMIT {
            let (_, w) = self.timeline.entries.pop_front().expect("past the limit");
            w.release(e);
        }
    }

    /// The buffered entries of `kind` named `name` (any for `None`), by
    /// start time, those starting together in the order they were made.
    pub(crate) fn timeline_entries(&self, kind: Option<EntryKind>, name: Option<&DomString>) -> Vec<SideRef> {
        let mut out: Vec<SideRef> = self
            .timeline
            .entries
            .iter()
            .map(|&(r, _)| r)
            .filter(|&r| self.entry_is(r, kind, name))
            .collect();
        out.sort_by(|&a, &b| self.entry(a).start.total_cmp(&self.entry(b).start));
        out
    }

    fn entry_is(&self, r: SideRef, kind: Option<EntryKind>, name: Option<&DomString>) -> bool {
        let s = self.entry(r);
        kind.is_none_or(|k| s.kind == k) && name.is_none_or(|n| s.name == *n)
    }

    /// Drop the buffered entries of `kind` named `name` (all of the kind
    /// for `None`).
    pub(crate) fn clear_entries(&mut self, e: &mut E, kind: EntryKind, name: Option<&DomString>) {
        let mut kept = VecDeque::with_capacity(self.timeline.entries.len());
        for (r, w) in std::mem::take(&mut self.timeline.entries) {
            if self.entry_is(r, Some(kind), name) {
                w.release(e);
            } else {
                kept.push_back((r, w));
            }
        }
        self.timeline.entries = kept;
    }

    /// The start time of the last buffered mark named `name`.
    pub(crate) fn mark_time(&self, name: &DomString) -> Option<f64> {
        let mut marks = self.timeline.entries.iter().rev().map(|&(r, _)| self.entry(r));
        marks.find(|s| s.kind == EntryKind::Mark && s.name == *name).map(|s| s.start)
    }

    pub(crate) fn close_timeline(&mut self, e: &mut E) {
        for (_, w) in std::mem::take(&mut self.timeline.entries) {
            w.release(e);
        }
    }
}
