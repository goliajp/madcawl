//! What IntersectionObserver and ResizeObserver share: their
//! registrations, and the rendering step that updates them.
//!
//! The rendering step runs on the animation frame clock
//! (`event_loop/frames.rs`), after the frame's callbacks: the resize
//! observations first (`observe_ro.rs`), then the intersection ones
//! (`observe_io.rs`), each observer's callback called with its entries
//! as the step finds them. A frame is asked for only when an observer
//! has a new target, or when the boxes may have changed since the last
//! step: anything the host settles after (a task, an event the embedder
//! fired, a message, the parser) changed the document, a stylesheet
//! came, the viewport changed. Observed boxes that stay put never wake. Each step updates every observation once; changes the
//! callbacks make are seen in the next frame (the standard loops within
//! the frame over deeper targets).
//!
//! A registration is held by its target, as a mutation observer's is
//! (`mutation.rs`): the observer's wrapper is a member of the target's
//! wrapper, so an observer lives while a node it observes is reachable,
//! and goes with what its callback holds when script let go of both.
//! At most `MAX_OBSERVERS` observers with targets and `MAX_TARGETS`
//! registrations a window; `observe` past them throws.

use std::collections::HashMap;

use madcawl_dom::NodeId;
use madcawl_js::{Engine, Halt, Member, Owned};

use crate::event::Held;
use crate::geometry::Stamp;
use crate::host::DomHost;
use crate::observe_io::{IoEntry, IoState};
use crate::observe_ro::{RoEntry, RoState};
use crate::side::{SideData, SideRef};

/// The observers with targets one window may have at once.
pub(crate) const MAX_OBSERVERS: usize = 4096;
/// The registrations of all of a window's observers at once.
pub(crate) const MAX_TARGETS: usize = 65536;

/// The side objects of the two observers.
pub(crate) enum ObsSide {
    Intersection(Box<IoState>),
    IoEntry(Box<IoEntry>),
    Resize(Box<RoState>),
    RoEntry(Box<RoEntry>),
    /// A ResizeObserverSize: inline and block size
    Size([f64; 2]),
}

impl ObsSide {
    pub(crate) fn held(&self, f: &mut impl FnMut(&Held)) {
        match self {
            ObsSide::Intersection(s) => s.held(f),
            ObsSide::IoEntry(x) => x.held(f),
            ObsSide::RoEntry(x) => x.held(f),
            ObsSide::Resize(_) | ObsSide::Size(_) => {}
        }
    }

    pub(crate) fn release(&mut self, out: &mut Vec<Held>) {
        match self {
            ObsSide::Intersection(s) => s.release(out),
            ObsSide::IoEntry(x) => x.release(out),
            ObsSide::RoEntry(x) => x.release(out),
            ObsSide::Resize(_) | ObsSide::Size(_) => {}
        }
    }

    pub(crate) fn class<E: Engine>(&self) -> &'static madcawl_js::ClassDef<E, DomHost<E>> {
        use crate::generated as g;
        match self {
            ObsSide::Intersection(_) => &g::IntersectionObserverClass::<E>::DEF,
            ObsSide::IoEntry(_) => &g::IntersectionObserverEntryClass::<E>::DEF,
            ObsSide::Resize(_) => &g::ResizeObserverClass::<E>::DEF,
            ObsSide::RoEntry(_) => &g::ResizeObserverEntryClass::<E>::DEF,
            ObsSide::Size(_) => &g::ResizeObserverSizeClass::<E>::DEF,
        }
    }

    /// The nodes it observes, when it is an observer.
    fn targets(&self) -> Vec<NodeId> {
        match self {
            ObsSide::Intersection(s) => s.targets.iter().map(|t| t.node).collect(),
            ObsSide::Resize(s) => s.targets.iter().map(|t| t.node).collect(),
            _ => Vec::new(),
        }
    }

    fn drop_target(&mut self, n: NodeId) {
        match self {
            ObsSide::Intersection(s) => s.targets.retain(|t| t.node != n),
            ObsSide::Resize(s) => s.targets.retain(|t| t.node != n),
            _ => {}
        }
    }
}

pub(crate) struct Observers<E: Engine> {
    /// The observers with targets, in the order they got their first
    pub list: Vec<SideRef>,
    /// By target node index: each observer of it, its wrapper a member
    /// of the target's wrapper (empty while the target has none)
    pub keeps: HashMap<u32, Vec<(SideRef, Member<E>)>>,
    pub targets: usize,
    /// A rendering step is asked for
    pub render_due: bool,
    /// What the boxes were at the last rendering step
    seen: Option<Stamp>,
    /// How many observers were made, numbering them
    pub made: u64,
}

impl<E: Engine> Default for Observers<E> {
    fn default() -> Self {
        Observers { list: Vec::new(), keeps: HashMap::new(), targets: 0, render_due: false, seen: None, made: 0 }
    }
}

impl<E: Engine> DomHost<E> {
    pub(crate) fn obs(&self, r: SideRef) -> &ObsSide {
        match &self.sides.get(r).data {
            SideData::Observe(o) => o,
            _ => unreachable!("an observer's side object"),
        }
    }

    pub(crate) fn obs_mut(&mut self, r: SideRef) -> &mut ObsSide {
        match &mut self.sides.get_mut(r).data {
            SideData::Observe(o) => o,
            _ => unreachable!("an observer's side object"),
        }
    }

    /// Room for one more registration of `observer`.
    pub(crate) fn has_room(&self, observer: SideRef) -> bool {
        let listed = self.geometry.observers.list.contains(&observer);
        self.geometry.observers.targets < MAX_TARGETS && (listed || self.geometry.observers.list.len() < MAX_OBSERVERS)
    }

    /// `observer` observes `target` from now on (its state already
    /// says so); a rendering step is asked for.
    pub(crate) fn add_registration(&mut self, e: &mut E, observer: SideRef, target: NodeId) {
        let m = self.keep_member(e, target, observer);
        self.geometry.observers.keeps.entry(target.index()).or_default().push((observer, m));
        self.geometry.observers.targets += 1;
        if !self.geometry.observers.list.contains(&observer) {
            self.geometry.observers.list.push(observer);
        }
        self.want_render();
    }

    /// `observer` no longer observes `target` (its state already says
    /// so); an observer left with none leaves the list.
    pub(crate) fn drop_registration(&mut self, e: &mut E, observer: SideRef, target: NodeId) {
        let k = target.index();
        if let Some(list) = self.geometry.observers.keeps.get_mut(&k)
            && let Some(i) = list.iter().position(|(o, _)| *o == observer)
        {
            list.swap_remove(i).1.clear(e);
            self.geometry.observers.targets -= 1;
            if list.is_empty() {
                self.geometry.observers.keeps.remove(&k);
            }
        }
        if self.obs(observer).targets().is_empty() {
            self.geometry.observers.list.retain(|&o| o != observer);
        }
    }

    /// Ask for a rendering step at the next frame.
    pub(crate) fn want_render(&mut self) {
        self.geometry.observers.render_due = true;
        let f = &self.event_loop.frames;
        if f.timer.is_none() && !f.stopped {
            self.set_frame_timer();
        }
    }

    /// Ask for a rendering step when an observer is registered and the
    /// boxes may have changed since the last.
    pub(crate) fn note_render_change(&mut self) {
        if !self.geometry.observers.list.is_empty() && !self.geometry.observers.render_due && self.geometry.observers.seen != Some(self.geometry_stamp()) {
            self.want_render();
        }
    }

    /// The rendering step, when one is due: the resize observations,
    /// then the intersection ones.
    pub(crate) fn render_step(&mut self, e: &mut E) {
        if !std::mem::take(&mut self.geometry.observers.render_due) || self.geometry.observers.list.is_empty() {
            return;
        }
        self.layout_boxes();
        self.geometry.observers.seen = Some(self.geometry_stamp());
        let time = crate::impls::performance::coarsen(self.now_ms());
        self.resize_step(e);
        self.intersection_step(e, time);
    }

    /// The observers listed now that are still listed, in order.
    pub(crate) fn listed(&self) -> Vec<SideRef> {
        self.geometry.observers.list.clone()
    }

    /// Call observer `r`'s callback with `entries` and the observer, as a
    /// task's work; nothing when its wrapper went with its callback.
    pub(crate) fn call_observer(&mut self, e: &mut E, r: SideRef, entries: Vec<Owned<E::Value>>) {
        let callback = self.details.get(&r).and_then(Member::get);
        let (Some(callback), Halt::Running) = (callback, e.halt()) else {
            return entries.into_iter().for_each(|v| e.release(v));
        };
        let f = e.retain(callback);
        let array = crate::convert::array_of(e, self, entries);
        let this = self.wrap_side(e, r);
        let res = e.call(self, f.get(), this.get(), &[array.get(), this.get()]);
        e.release(f);
        e.release(array);
        e.release(this);
        self.finish_task(e, res);
    }

    /// Node `n` was freed: its registrations go.
    pub(crate) fn forget_observed_box(&mut self, e: &mut E, n: NodeId) {
        let Some(list) = self.geometry.observers.keeps.remove(&n.index()) else { return };
        for (o, mut m) in list {
            // its wrapper may be one the engine freed
            m.close(e);
            self.geometry.observers.targets -= 1;
            self.obs_mut(o).drop_target(n);
            if self.obs(o).targets().is_empty() {
                self.geometry.observers.list.retain(|&x| x != o);
            }
        }
    }

    /// `n`'s wrapper died, and the members it held with it.
    pub(crate) fn forget_kept_boxes(&mut self, n: NodeId) {
        for (_, m) in self.geometry.observers.keeps.get_mut(&n.index()).into_iter().flatten() {
            m.forget();
        }
    }

    /// `n` has a new wrapper, `node`: the observers of it that are alive
    /// become its members again.
    pub(crate) fn keep_boxes_again(&mut self, e: &mut E, n: NodeId, node: E::Value) {
        let Some(list) = self.geometry.observers.keeps.get(&n.index()) else { return };
        let lost: Vec<SideRef> = list.iter().filter(|(_, m)| m.get().is_none()).map(|(o, _)| *o).collect();
        for o in lost {
            let Some(obs) = self.live_side_wrapper(e, o) else { continue };
            let m = Member::of(e, node, obs.get());
            e.release(obs);
            if let Some(slot) = self.geometry.observers.keeps.get_mut(&n.index()).and_then(|l| l.iter_mut().find(|(x, _)| *x == o)) {
                slot.1 = m;
            }
        }
    }

    pub(crate) fn trace_kept_boxes(&self, n: NodeId, t: &mut E::Tracer) {
        for (_, m) in self.geometry.observers.keeps.get(&n.index()).into_iter().flatten() {
            m.trace(t);
        }
    }

    pub(crate) fn unlink_kept_boxes(&mut self, n: NodeId, u: &mut E::Unlinker) {
        for (_, m) in self.geometry.observers.keeps.get_mut(&n.index()).into_iter().flatten() {
            m.unlink(u);
        }
    }

    /// Side object `r`'s wrapper died: if it is an observer, no wrapper of
    /// a node it observes held it, and its registrations go.
    pub(crate) fn forget_box_observer(&mut self, r: SideRef) {
        if !matches!(&self.sides.get(r).data, SideData::Observe(_)) {
            return;
        }
        for n in self.obs(r).targets() {
            let list = self.geometry.observers.keeps.get_mut(&n.index()).expect("a target's registrations");
            if let Some(i) = list.iter().position(|(o, _)| *o == r) {
                // a member of a wrapper that died too, or none
                list.swap_remove(i).1.forget();
                self.geometry.observers.targets -= 1;
            }
            if list.is_empty() {
                self.geometry.observers.keeps.remove(&n.index());
            }
            self.obs_mut(r).drop_target(n);
        }
        self.geometry.observers.list.retain(|&o| o != r);
    }

    /// Every registration let go, as the document closes.
    pub(crate) fn close_observers(&mut self, e: &mut E) {
        for (_, mut m) in std::mem::take(&mut self.geometry.observers.keeps).into_values().flatten() {
            m.close(e);
        }
        self.geometry.observers.list.clear();
        self.geometry.observers.targets = 0;
        self.geometry.observers.render_due = false;
    }
}
