//! ResizeObserver's state and its rendering step (`observe.rs` runs
//! it): each observation whose observed box size differs from the one
//! last reported is gathered, its new size becomes the reported one,
//! and each observer with any is called with their entries, in the
//! order of the list. The last reported size starts at -1 by -1, as
//! the standard's observation does, so every target gets a first entry,
//! one with no box too. A target with no box, and a non-replaced inline
//! one (whose content rectangle the standard keeps empty), has every
//! size 0, as browsers report it. The device pixel content box is the
//! content box times the viewport's scale, rounded.

use madcawl_dom::NodeId;
use madcawl_js::Engine;

use crate::event::{Held, Target};
use crate::geometry::Px;
use crate::host::DomHost;
use crate::observe::ObsSide;
use crate::side::{SideData, SideRef};

/// Which box an observation watches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BoxKind {
    Content,
    Border,
    DevicePixelContent,
}

pub(crate) struct RoTarget {
    pub node: NodeId,
    pub kind: BoxKind,
    /// The inline and block size last reported, -1 by -1 before the
    /// first
    pub last: [f64; 2],
}

pub(crate) struct RoState {
    pub targets: Vec<RoTarget>,
}

/// One entry's numbers: its content rectangle and its three sizes.
#[derive(Clone, Copy, Default)]
pub(crate) struct Sizes {
    pub content_rect: Px,
    pub border: [f64; 2],
    pub content: [f64; 2],
    pub device: [f64; 2],
}

pub(crate) struct RoEntry {
    pub target: Held,
    /// A DOMRectReadOnly, by a count
    pub content_rect: Held,
    pub sizes: Sizes,
}

impl RoEntry {
    pub(crate) fn held(&self, f: &mut impl FnMut(&Held)) {
        f(&self.target);
        f(&self.content_rect);
    }

    pub(crate) fn release(&mut self, out: &mut Vec<Held>) {
        out.push(std::mem::replace(&mut self.target, Held::Window(0)));
        out.push(std::mem::replace(&mut self.content_rect, Held::Window(0)));
    }
}

impl Sizes {
    fn of(&self, kind: BoxKind) -> [f64; 2] {
        match kind {
            BoxKind::Content => self.content,
            BoxKind::Border => self.border,
            BoxKind::DevicePixelContent => self.device,
        }
    }
}

impl<E: Engine> DomHost<E> {
    /// `n`'s sizes now; all 0 when it has no box or is a non-replaced
    /// inline box.
    fn sizes(&mut self, n: NodeId) -> Sizes {
        let scale = self.media.device.scale;
        let Some(b) = self.node_box(n).filter(|b| !b.inline) else { return Sizes::default() };
        let (w, h) = b.content();
        let border = b.pieces[0];
        Sizes {
            content_rect: [b.padding[3], b.padding[0], w, h],
            border: [border[2], border[3]],
            content: [w, h],
            device: [(w * scale).round(), (h * scale).round()],
        }
    }

    /// Observer `s`'s active observations, their new sizes now reported,
    /// as entries.
    fn gather_resizes(&mut self, s: SideRef) -> Vec<SideRef> {
        let ObsSide::Resize(st) = self.obs(s) else { unreachable!("a resize observer") };
        let targets: Vec<(NodeId, BoxKind, [f64; 2])> = st.targets.iter().map(|t| (t.node, t.kind, t.last)).collect();
        let mut out = Vec::new();
        for (i, (n, kind, last)) in targets.into_iter().enumerate() {
            let sizes = if self.dom.in_main_tree(n) { self.sizes(n) } else { Sizes::default() };
            let size = sizes.of(kind);
            if size == last {
                continue;
            }
            let ObsSide::Resize(st) = self.obs_mut(s) else { unreachable!("a resize observer") };
            st.targets[i].last = size;
            let rect = self.new_rect(sizes.content_rect, false);
            let content_rect = self.hold_target(Target::Side(rect));
            let target = self.hold_target(Target::Node(n));
            let entry = RoEntry { target, content_rect, sizes };
            let r = self.sides.add(SideData::Observe(ObsSide::RoEntry(Box::new(entry))));
            out.push(r);
        }
        out
    }

    /// The resize observations gathered, then each observer with entries
    /// called with them.
    pub(crate) fn resize_step(&mut self, e: &mut E) {
        let list = self.listed();
        let ro = |h: &Self, s: SideRef| h.geometry.observers.list.contains(&s) && matches!(h.obs(s), ObsSide::Resize(_));
        let mut found = Vec::new();
        for s in list {
            if ro(self, s) {
                let entries = self.gather_resizes(s);
                if !entries.is_empty() {
                    // held while other callbacks run before its own
                    entries.iter().for_each(|&r| self.sides.inc(r));
                    found.push((s, entries));
                }
            }
        }
        for (s, entries) in found {
            let values = entries.iter().map(|&r| self.wrap_side(e, r)).collect();
            entries.iter().for_each(|&r| self.sides.dec(r));
            match ro(self, s) {
                true => self.call_observer(e, s, values),
                false => values.into_iter().for_each(|v: madcawl_js::Owned<E::Value>| e.release(v)),
            }
        }
    }
}
