//! The DOM Standard's mutation observers, over the record of changes the
//! DOM keeps while script observes a node (`Dom::log_for_script`). The
//! DOM marks a change with the observed nodes at or above its target as
//! it happens; the host matches those against the registrations as the
//! call into the host that made the change returns (the parser's: as its
//! step ends, before the script it stops for), and queues the records
//! for the interested observers and, for the first, the microtask that
//! notifies them, so that it runs in order with the microtasks script
//! queued. The insertions and removals one operation makes at one parent
//! (innerHTML, textContent, a fragment's insertion) are one record, as
//! in the standard (`mutation_queue.rs`).
//!
//! A registration is held by its node: the observer's wrapper is a member
//! of the node's wrapper (`Registration::keep`), so an observer lives as
//! long as a node it observes is in the document or reachable, and one
//! whose detached nodes script let go of goes with them and with what its
//! callback holds, the collector seeing the whole cycle. An observer with
//! records or transient registrations is held by `Mutations::pending`
//! until it is notified. An observer whose wrapper died has its
//! registrations dropped; a node freed has its own dropped.
//!
//! An observer keeps at most `MAX_RECORDS` records not yet delivered;
//! later ones are dropped and counted (`DomHost::mutation_records_dropped`),
//! though a change that joins a record already queued still joins it, as
//! are changes past the DOM's own bound (`madcawl_dom::MAX_LOGGED`). The
//! records go, with the nodes they hold, as they are delivered or taken,
//! on `disconnect` and with the observer.

use std::collections::HashMap;
use std::rc::Rc;

use madcawl_dom::{NodeId, ScriptMutation};
use madcawl_js::{Engine, Member, Root};
use madcawl_str::DomString;

use crate::event::Held;
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

/// The most records an observer keeps between two deliveries.
pub(crate) const MAX_RECORDS: usize = 8192;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    ChildList,
    Attributes,
    CharacterData,
}

/// What a record says, its nodes held.
pub(crate) struct Record {
    pub kind: Kind,
    pub target: Held,
    pub added: Vec<Held>,
    pub removed: Vec<Held>,
    pub prev: Option<Held>,
    pub next: Option<Held>,
    pub name: Option<DomString>,
    pub ns: Option<DomString>,
    pub old: Option<DomString>,
    /// The DOM's number of the operation a childList record is of, which
    /// its later changes at the same target join; 0 for none.
    pub op: u32,
}

impl Record {
    fn held(&self, f: &mut impl FnMut(&Held)) {
        f(&self.target);
        self.added.iter().chain(&self.removed).chain(&self.prev).chain(&self.next).for_each(f);
    }

    fn release(&mut self, out: &mut Vec<Held>) {
        out.push(std::mem::replace(&mut self.target, Held::Window(0)));
        out.append(&mut self.added);
        out.append(&mut self.removed);
        out.extend(self.prev.take().into_iter().chain(self.next.take()));
    }
}

/// The side objects of this module.
pub(crate) enum MutationSide {
    /// An observer: its records not delivered yet, oldest first, and its
    /// number, in the order observers were made.
    Observer(Vec<Record>, u64),
    /// A record script was given, with its `addedNodes` and
    /// `removedNodes` once read, by a count.
    Record(Record, Option<Held>, Option<Held>),
}

impl MutationSide {
    pub(crate) fn held(&self, f: &mut impl FnMut(&Held)) {
        match self {
            MutationSide::Observer(q, _) => q.iter().for_each(|r| r.held(f)),
            MutationSide::Record(r, a, b) => {
                r.held(f);
                a.iter().chain(b).for_each(f);
            }
        }
    }

    pub(crate) fn release(&mut self, out: &mut Vec<Held>) {
        match self {
            MutationSide::Observer(q, _) => q.iter_mut().for_each(|r| r.release(out)),
            MutationSide::Record(r, a, b) => {
                r.release(out);
                out.extend(a.take().into_iter().chain(b.take()));
            }
        }
    }

    pub(crate) fn class<E: Engine>(&self) -> &'static madcawl_js::ClassDef<E, DomHost<E>> {
        match self {
            MutationSide::Observer(..) => &crate::generated::MutationObserverClass::<E>::DEF,
            MutationSide::Record(..) => &crate::generated::MutationRecordClass::<E>::DEF,
        }
    }
}

/// `MutationObserverInit`, checked.
#[derive(Debug, Default)]
pub(crate) struct Options {
    pub child_list: bool,
    pub attributes: bool,
    pub character_data: bool,
    pub subtree: bool,
    pub attribute_old: bool,
    pub character_data_old: bool,
    pub filter: Option<Vec<DomString>>,
}

pub(crate) struct Registration<E: Engine> {
    pub observer: SideRef,
    pub options: Rc<Options>,
    /// For a transient one, the node of the registration it came from.
    pub source: Option<u32>,
    /// The observer's wrapper as a member of the node's; empty for a
    /// transient one (its observer is pending) and while the node has no
    /// live wrapper.
    pub keep: Member<E>,
}

pub(crate) struct Mutations<E: Engine> {
    /// By node index.
    pub regs: HashMap<u32, Vec<Registration<E>>>,
    /// Observers with records or transient registrations since the last
    /// notification, each once, its wrapper held.
    pub pending: Vec<(SideRef, Root<E>)>,
    /// The microtask that notifies them, made once.
    pub job: Option<Root<E>>,
    pub queued: bool,
    pub log: Vec<ScriptMutation>,
    pub hits: Vec<NodeId>,
    pub dropped: u64,
    /// How many observers were made.
    pub made: u64,
}

impl<E: Engine> Default for Mutations<E> {
    fn default() -> Self {
        let (log, hits) = (Vec::new(), Vec::new());
        Mutations { regs: HashMap::new(), pending: Vec::new(), job: None, queued: false, log, hits, dropped: 0, made: 0 }
    }
}

impl<E: Engine> DomHost<E> {
    /// Records dropped since the host was made, as an observer's queue
    /// or the DOM's record was full.
    pub fn mutation_records_dropped(&self) -> u64 {
        self.mutations.dropped
    }

    /// Register `observer` on `target` with `options`, or give its
    /// registration there the new options.
    pub(crate) fn register_observer(&mut self, e: &mut E, observer: SideRef, target: NodeId, options: Options) {
        self.queue_mutation_records(e);
        let (t, options) = (target.index(), Rc::new(options));
        let list = self.mutations.regs.entry(t).or_default();
        if let Some(reg) = list.iter_mut().find(|r| r.observer == observer && r.source.is_none()) {
            reg.options = options;
            return self.drop_registrations(e, |r| r.observer == observer && r.source == Some(t));
        }
        let keep = self.keep_member(e, target, observer);
        let reg = Registration { observer, options, source: None, keep };
        self.mutations.regs.entry(t).or_default().push(reg);
        self.dom.set_script_observed(target, true);
        self.dom.log_for_script(true);
    }

    /// `disconnect`: every registration of `observer` gone, its records
    /// with them.
    pub(crate) fn disconnect_observer(&mut self, e: &mut E, observer: SideRef) {
        self.queue_mutation_records(e);
        self.drop_registrations(e, |r| r.observer == observer);
        let records = self.take_queue(observer);
        self.let_go_records(records);
    }

    /// The records `observer` has not been given, taken.
    pub(crate) fn take_queue(&mut self, observer: SideRef) -> Vec<Record> {
        std::mem::take(self.queue_mut(observer))
    }

    pub(crate) fn queue_mut(&mut self, observer: SideRef) -> &mut Vec<Record> {
        let SideData::Mutation(m) = &mut self.sides.get_mut(observer).data else { unreachable!("an observer") };
        let MutationSide::Observer(q, _) = &mut **m else { unreachable!("an observer") };
        q
    }

    pub(crate) fn let_go_records(&mut self, records: Vec<Record>) {
        let mut held = Vec::new();
        for mut r in records {
            r.release(&mut held);
        }
        held.into_iter().for_each(|h| self.let_go_held(h));
    }

    /// Remove the registrations `drop` picks; the nodes left with none
    /// are unmarked.
    pub(crate) fn drop_registrations(&mut self, e: &mut E, drop: impl Fn(&Registration<E>) -> bool) {
        for mut r in self.take_registrations(drop) {
            r.keep.clear(e);
        }
    }

    /// The registrations on node `n`, freed, gone.
    pub(crate) fn forget_observed(&mut self, e: &mut E, n: NodeId) {
        if self.mutations.regs.is_empty() {
            return;
        }
        for mut r in self.mutations.regs.remove(&n.index()).into_iter().flatten() {
            // its wrapper may be one the engine freed
            r.keep.close(e);
        }
        self.log_while_observed();
    }

    /// Every registration and pending observer and the notifying
    /// microtask let go, as the document closes; the queues go with their
    /// observers.
    pub(crate) fn close_mutations(&mut self, e: &mut E) {
        for mut r in std::mem::take(&mut self.mutations.regs).into_values().flatten() {
            r.keep.close(e);
        }
        self.dom.log_for_script(false);
        for (_, root) in std::mem::take(&mut self.mutations.pending) {
            root.release(e);
        }
        if let Some(job) = self.mutations.job.take() {
            job.release(e);
        }
    }

    /// Take out the registrations `drop` picks, unmarking the nodes left
    /// with none.
    pub(crate) fn take_registrations(&mut self, drop: impl Fn(&Registration<E>) -> bool) -> Vec<Registration<E>> {
        let (mut gone, mut emptied) = (Vec::new(), Vec::new());
        self.mutations.regs.retain(|&n, list| {
            gone.extend(list.extract_if(.., |r| drop(r)));
            if list.is_empty() {
                emptied.push(n);
            }
            !list.is_empty()
        });
        // a node with registrations is live: a freed one's went with it
        for n in emptied {
            self.dom.set_script_observed(NodeId::from_index(n).expect("a node index"), false);
        }
        self.log_while_observed();
        gone
    }

    fn log_while_observed(&mut self) {
        if self.mutations.regs.is_empty() {
            self.dom.log_for_script(false);
        }
    }
}
