//! IntersectionObserver's state and its "update intersection
//! observations" step (`observe.rs` runs it). The root is the viewport
//! (no `root`, or the window's document) or an element; its rectangle is
//! the viewport, or the element's padding box when it clips its overflow
//! and its content box when it does not, grown by `rootMargin`. A
//! target's rectangle is its border box; its intersection is clipped by
//! every ancestor between it and the root that clips its overflow, then
//! by the root's rectangle, rectangles that only touch intersecting with
//! no area. A target with no box, outside the root, or of another
//! document does not intersect. Nothing scrolls, so `scrollMargin`
//! changes nothing. An observer keeps at most `MAX_ENTRIES` entries not
//! yet delivered or taken; later ones are dropped.

use madcawl_css::style::Overflow;
use madcawl_dom::{NodeId, NodeKind};
use madcawl_js::Engine;

use crate::event::{Held, Target};
use crate::geometry::Px;
use crate::host::DomHost;
use crate::observe::ObsSide;
use crate::side::{SideData, SideRef};

/// The entries an observer keeps between two deliveries.
pub(crate) const MAX_ENTRIES: usize = 4096;

/// A side of `rootMargin` or `scrollMargin`: CSS px, or a percentage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Margin {
    Px(f64),
    Pct(f64),
}

pub(crate) struct IoTarget {
    pub node: NodeId,
    /// The threshold index and whether it intersected at the last
    /// update; -1 before the first
    pub index: i32,
    pub intersecting: bool,
}

pub(crate) struct IoState {
    /// `root` as given, an element or a document, by a count
    pub root: Option<Held>,
    /// Top, right, bottom, left
    pub margin: [Margin; 4],
    pub scroll_margin: [Margin; 4],
    /// In ascending order, at least one
    pub thresholds: Vec<f64>,
    pub delay: i32,
    pub track_visibility: bool,
    pub targets: Vec<IoTarget>,
    /// The entries not yet delivered, each by a count
    pub queue: Vec<Held>,
}

impl IoState {
    pub(crate) fn held(&self, f: &mut impl FnMut(&Held)) {
        self.root.iter().chain(&self.queue).for_each(f);
    }

    pub(crate) fn release(&mut self, out: &mut Vec<Held>) {
        out.extend(self.root.take());
        out.append(&mut self.queue);
    }
}

pub(crate) struct IoEntry {
    pub time: f64,
    /// DOMRectReadOnly objects, by a count
    pub root_bounds: Option<Held>,
    pub bounds: Held,
    pub intersection: Held,
    pub intersecting: bool,
    pub visible: bool,
    pub ratio: f64,
    pub target: Held,
}

impl IoEntry {
    pub(crate) fn held(&self, f: &mut impl FnMut(&Held)) {
        [&self.bounds, &self.intersection, &self.target].into_iter().chain(&self.root_bounds).for_each(f);
    }

    pub(crate) fn release(&mut self, out: &mut Vec<Held>) {
        for h in [&mut self.bounds, &mut self.intersection, &mut self.target] {
            out.push(std::mem::replace(h, Held::Window(0)));
        }
        out.extend(self.root_bounds.take());
    }
}

/// The intersection of `a` and `b`, edges that only touch included;
/// `None` when they are apart.
fn intersect(a: Px, b: Px) -> Option<Px> {
    let (x0, y0) = (a[0].max(b[0]), a[1].max(b[1]));
    let (x1, y1) = ((a[0] + a[2]).min(b[0] + b[2]), (a[1] + a[3]).min(b[1] + b[3]));
    (x1 >= x0 && y1 >= y0).then_some([x0, y0, x1 - x0, y1 - y0])
}

fn grow(r: Px, m: &[Margin; 4]) -> Px {
    let side = |m: Margin, base: f64| match m {
        Margin::Px(v) => v,
        Margin::Pct(p) => p / 100.0 * base,
    };
    let (t, rt, b, l) = (side(m[0], r[3]), side(m[1], r[2]), side(m[2], r[3]), side(m[3], r[2]));
    [r[0] - l, r[1] - t, (r[2] + l + rt).max(0.0), (r[3] + t + b).max(0.0)]
}

/// What one update found for a target.
struct Found {
    bounds: Px,
    intersection: Px,
    intersecting: bool,
    ratio: f64,
}

impl<E: Engine> DomHost<E> {
    fn clips(&self, n: NodeId) -> bool {
        let st = &self.css.kept.as_ref().expect("styled with the boxes").styles;
        st.get(n).is_some_and(|s| s.place.overflow_x != Overflow::Visible || s.place.overflow_y != Overflow::Visible)
    }

    /// The padding box of `n`, or with `content` its content box, on the canvas.
    fn inner_box(&mut self, n: NodeId, content: bool) -> Option<Px> {
        let b = self.node_box(n)?;
        let first = b.pieces[0];
        let (w, h) = if content { b.content() } else { b.client() };
        let (dx, dy) = if content { (b.borders[3] + b.padding[3], b.borders[0] + b.padding[0]) } else { (b.borders[3], b.borders[0]) };
        Some([first[0] + dx, first[1] + dy, w, h])
    }

    /// The root's rectangle, grown by the margin; `None` for an element
    /// root with no box or of another document.
    fn root_bounds(&mut self, s: SideRef) -> Option<(Px, Option<NodeId>)> {
        let ObsSide::Intersection(st) = self.obs(s) else { unreachable!("an intersection observer") };
        let (margin, root) = (st.margin, st.root.as_ref().map(Held::target));
        let root = root.and_then(|t| if let Target::Node(n) = t { Some(n) } else { None });
        let root = root.filter(|&n| self.dom.kind(n) == NodeKind::Element);
        let rect = match root {
            None => {
                let d = self.media.device;
                [0.0, 0.0, d.width, d.height]
            }
            Some(n) if self.dom.in_main_tree(n) => {
                let clip = self.clips(n);
                self.inner_box(n, !clip)?
            }
            Some(_) => return None,
        };
        Some((grow(rect, &margin), root))
    }

    fn find(&mut self, target: NodeId, root: Option<NodeId>, root_rect: Px) -> Option<Found> {
        if !self.dom.in_main_tree(target) {
            return None;
        }
        let bounds = self.node_box(target)?.border;
        let mut rect = Some(bounds);
        let mut up = self.dom.parent(target);
        while let Some(a) = up.filter(|&a| Some(a) != root && self.dom.kind(a) == NodeKind::Element) {
            if self.clips(a) {
                let clip = self.inner_box(a, false);
                rect = rect.zip(clip).and_then(|(r, c)| intersect(r, c));
            }
            up = self.dom.parent(a);
        }
        if root.is_some() && up != root {
            return None;
        }
        let rect = rect.and_then(|r| intersect(r, root_rect));
        let area = bounds[2] * bounds[3];
        let (intersection, intersecting) = rect.map_or(([0.0; 4], false), |r| (r, true));
        let ratio = if area > 0.0 { (intersection[2] * intersection[3] / area).min(1.0) } else { f64::from(u8::from(intersecting)) };
        Some(Found { bounds, intersection, intersecting, ratio })
    }

    /// Update observer `s`'s observations, queueing an entry for each
    /// target whose threshold index or intersecting changed.
    fn update_intersections(&mut self, s: SideRef, time: f64) {
        let root = self.root_bounds(s);
        let ObsSide::Intersection(st) = self.obs(s) else { unreachable!("an intersection observer") };
        let nodes: Vec<NodeId> = st.targets.iter().map(|t| t.node).collect();
        for (i, n) in nodes.into_iter().enumerate() {
            let found = root.and_then(|(r, root)| self.find(n, root, r));
            let ObsSide::Intersection(st) = self.obs(s) else { unreachable!("an intersection observer") };
            // the standard skips a target outside the root to the ratio
            // steps, so its index comes from ratio 0 as a target's in the
            // root that does not intersect: moving between the two, or to
            // no box, is no change
            let ratio = found.as_ref().map_or(0.0, |f| f.ratio);
            let index = st.thresholds.iter().position(|&t| t > ratio).unwrap_or(st.thresholds.len()) as i32;
            let intersecting = found.as_ref().is_some_and(|f| f.intersecting);
            let t = &st.targets[i];
            if t.index == index && t.intersecting == intersecting {
                continue;
            }
            let full = st.queue.len() >= crate::observe_io::MAX_ENTRIES;
            let ObsSide::Intersection(st) = self.obs_mut(s) else { unreachable!("an intersection observer") };
            st.targets[i].index = index;
            st.targets[i].intersecting = intersecting;
            if full {
                continue;
            }
            let f = found.unwrap_or(Found { bounds: [0.0; 4], intersection: [0.0; 4], intersecting: false, ratio: 0.0 });
            let visible = st.track_visibility && f.intersecting;
            let entry = self.new_entry(time, root.map(|r| r.0), &f, visible, n);
            let held = self.hold_target(Target::Side(entry));
            let ObsSide::Intersection(st) = self.obs_mut(s) else { unreachable!("an intersection observer") };
            st.queue.push(held);
        }
    }

    fn new_entry(&mut self, time: f64, root: Option<Px>, f: &Found, visible: bool, target: NodeId) -> SideRef {
        let rect = |h: &mut Self, r: Px| {
            let s = h.new_rect(r, false);
            h.hold_target(Target::Side(s))
        };
        let root_bounds = root.map(|r| rect(self, r));
        let (bounds, intersection) = (rect(self, f.bounds), rect(self, f.intersection));
        let target = self.hold_target(Target::Node(target));
        let entry = IoEntry { time, root_bounds, bounds, intersection, intersecting: f.intersecting, visible, ratio: f.ratio, target };
        self.sides.add(SideData::Observe(ObsSide::IoEntry(Box::new(entry))))
    }

    /// The entries of `s` not yet delivered, taken, as their wrappers.
    pub(crate) fn take_entries(&mut self, e: &mut E, s: SideRef) -> Vec<madcawl_js::Owned<E::Value>> {
        let ObsSide::Intersection(st) = self.obs_mut(s) else { unreachable!("an intersection observer") };
        let queue = std::mem::take(&mut st.queue);
        let mut out = Vec::with_capacity(queue.len());
        for h in queue {
            let Held::Side(r) = h else { unreachable!("an entry") };
            out.push(self.wrap_side(e, r));
            self.let_go_held(h);
        }
        out
    }

    /// The update intersection observations steps, then each observer
    /// with entries called with them, in the order of the list.
    pub(crate) fn intersection_step(&mut self, e: &mut E, time: f64) {
        let list = self.listed();
        let io = |h: &Self, s: SideRef| h.geometry.observers.list.contains(&s) && matches!(h.obs(s), ObsSide::Intersection(_));
        for &s in &list {
            if io(self, s) {
                self.update_intersections(s, time);
            }
        }
        for s in list {
            if !io(self, s) {
                continue;
            }
            let ObsSide::Intersection(st) = self.obs(s) else { unreachable!("an intersection observer") };
            if st.queue.is_empty() {
                continue;
            }
            let entries = self.take_entries(e, s);
            self.call_observer(e, s, entries);
        }
    }
}
