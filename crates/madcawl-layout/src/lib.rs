//! Layout: the box tree from the DOM and its computed values (`tree`), and the fragment tree layout makes of
//! it (`fragment`). Each layout algorithm is a function from a box and its constraint space to a fragment;
//! a box keeps its last (space, result) and hands it back while it is not dirty and the space is the same.
//!
//! Block layout (`block`) does widths and heights with their limits and `box-sizing`, percentages, and
//! margin collapsing; inline layout (`inline`) flattens an inline formatting context, shapes it through
//! `madcawl-text`, breaks it into lines and builds line boxes from the inline boxes and atomic inlines on
//! them. Out-of-flow boxes are placed against their containing block (`position`).
//!
//! Nothing is laid out until something asks for geometry: a [`Layout`] holds the document and does no work
//! until [`Layout::fragments`] or [`Layout::border_box`] is called.
//!
//! Lengths are 1/64 px fixed point and saturate. The box tree's depth is bounded (`tree::MAX_DEPTH`), which
//! bounds the recursion of layout over it.

mod au;
mod block;
mod cache;
mod cx;
mod flex;
mod float;
mod fragment;
mod grid;
mod inline;
mod intrinsic;
mod position;
mod replaced;
mod sizing;
mod sticky;
mod style;
mod table;
pub mod tree;

use std::collections::HashMap;

use madcawl_css::style::Styles;
use madcawl_dom::{Dom, NodeId};
use madcawl_text::{Paragraph, Shaper};

pub use au::{Au, Point, Rect, Size};
pub use cx::{Counters, Space};
pub use fragment::{Child, FragKind, Fragment};
pub use inline::{InlineText, TextItem, TextSeg};
pub use tree::{BoxTree, MAX_DEPTH};

use cx::Cx;
use style::FontTable;

struct State {
    tree: BoxTree,
    cache: Vec<cache::Slots>,
    measures: Vec<cache::Slots>,
    height_readers: Vec<bool>,
    intrinsic: Vec<Option<(Au, Au)>>,
    /// The root element's fragment and where it is on the canvas
    root: Option<Child>,
    rects: Option<HashMap<NodeId, Rect>>,
    /// By image with natural pixels, its content box's distance in from its border box, top, right, bottom,
    /// left, as last laid out
    insets: HashMap<NodeId, [Au; 4]>,
}

/// The layout of one document, made when first asked for.
pub struct Layout<'d> {
    dom: &'d Dom,
    styles: &'d Styles,
    viewport: Size,
    shaper: Shaper,
    fonts: FontTable,
    para: Paragraph,
    state: Option<State>,
    counters: Counters,
    runs: u64,
    reuse: bool,
    scale: f32,
    images: HashMap<NodeId, (u32, u32)>,
}

impl<'d> Layout<'d> {
    /// The layout of `dom` under `styles` in a viewport of `width` by `height` CSS px; nothing is done yet.
    pub fn new(dom: &'d Dom, styles: &'d Styles, width: f32, height: f32) -> Self {
        Layout {
            dom,
            styles,
            viewport: Size {
                w: Au::from_px(width),
                h: Au::from_px(height),
            },
            shaper: Shaper::default(),
            fonts: FontTable::default(),
            para: Paragraph::new(),
            state: None,
            counters: Counters::default(),
            runs: 0,
            reuse: true,
            scale: 1.0,
            images: HashMap::new(),
        }
    }

    /// The same with the natural sizes, in pixels, of the `img` elements whose images loaded; every other
    /// image is laid out as one that did not load.
    pub fn with_images(mut self, sizes: HashMap<NodeId, (u32, u32)>) -> Self {
        self.images = sizes;
        self.state = None;
        self
    }

    /// The distance in from the border box to the content box of an image given a natural size, top, right,
    /// bottom, left, once it is laid out.
    pub fn content_inset(&self, n: NodeId) -> Option<[Au; 4]> {
        self.state.as_ref()?.insets.get(&n).copied()
    }

    /// The same at `scale` device pixels per CSS px, which lengths WebKit draws in whole device pixels
    /// round to.
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self.state = None;
        self
    }

    /// How many times the document has been laid out.
    pub fn runs(&self) -> u64 {
        self.runs
    }

    /// Lays every box out every time it is asked for instead of reusing its last result, to check that reuse
    /// changes nothing.
    #[doc(hidden)]
    pub fn set_reuse(&mut self, on: bool) {
        self.reuse = on;
        self.state = None;
    }

    /// Whether the box tree has been built.
    pub fn has_boxes(&self) -> bool {
        self.state.is_some()
    }

    /// Boxes laid out and results reused, over every run.
    pub fn counters(&self) -> Counters {
        self.counters
    }

    pub fn boxes(&mut self) -> &BoxTree {
        &self.state().tree
    }

    fn state(&mut self) -> &mut State {
        self.state.get_or_insert_with(|| {
            let tree = tree::build_tree(self.dom, self.styles);
            let n = tree.len();
            let height_readers = cache::height_readers(self.dom, self.styles, &tree);
            State {
                tree,
                cache: vec![cache::EMPTY; n],
                measures: vec![cache::EMPTY; n],
                height_readers,
                intrinsic: vec![None; n],
                root: None,
                rects: None,
                insets: HashMap::new(),
            }
        })
    }

    /// The root element's fragment and its offset on the canvas, laying the document out if it is not.
    pub fn fragments(&mut self) -> Option<&Child> {
        if self.state.as_ref().is_none_or(|s| s.root.is_none()) {
            self.run();
        }
        self.state.as_ref().and_then(|s| s.root.as_ref())
    }

    fn run(&mut self) {
        self.state();
        let st = self.state.as_mut().expect("built above");
        let Some(root) = st.tree.root() else { return };
        self.runs += 1;
        let mut cx = Cx {
            dom: self.dom,
            styles: self.styles,
            tree: &st.tree,
            shaper: &mut self.shaper,
            fonts: &mut self.fonts,
            para: &mut self.para,
            cache: &mut st.cache,
            measures: &mut st.measures,
            height_readers: &st.height_readers,
            intrinsic: &mut st.intrinsic,
            icb: self.viewport,
            excl: &mut Vec::new(),
            counters: &mut self.counters,
            reuse: self.reuse,
            scale: self.scale,
            measuring: false,
            inexact: 0,
            images: &self.images,
            insets: &mut st.insets,
        };
        let space = Space::new(self.viewport.w, Some(self.viewport.h));
        let r = block::layout(&mut cx, root, space);
        let mut placed = Child {
            offset: Point {
                x: r.ml,
                y: r.mt.resolve(),
            },
            frag: r.frag,
        };
        if st.tree.sticky {
            let port = Rect {
                x: Au::ZERO,
                y: Au::ZERO,
                w: self.viewport.w,
                h: self.viewport.h,
            };
            placed = sticky::apply(self.styles, self.scale, placed, port);
        }
        st.root = Some(placed);
        st.rects = None;
    }

    /// The union of the border boxes of `n`'s fragments on the canvas, as `getBoundingClientRect` gives it
    /// with nothing scrolled; `None` when it has no box.
    pub fn border_box(&mut self, n: NodeId) -> Option<Rect> {
        self.border_boxes()?.get(&n).copied()
    }

    /// [`Layout::border_box`] of every node that has a box, laying the document out if it is not.
    pub fn border_boxes(&mut self) -> Option<&HashMap<NodeId, Rect>> {
        self.fragments()?;
        let st = self.state.as_mut()?;
        let root = st.root.as_ref()?;
        let rects = st.rects.get_or_insert_with(|| {
            let mut m: HashMap<NodeId, Rect> = HashMap::new();
            root.frag.walk(|at, f| {
                let Some(node) = f.node else { return };
                if f.kind == FragKind::Text {
                    return;
                }
                let at = at + root.offset;
                let r = Rect {
                    x: at.x,
                    y: at.y,
                    w: f.size.w,
                    h: f.size.h,
                };
                m.entry(node).and_modify(|o| *o = o.union(r)).or_insert(r);
            });
            for &(b, n) in &st.tree.hoisted {
                if let Some(&r) = m.get(&st.tree.get(b).node) {
                    m.entry(n).and_modify(|o| *o = o.union(r)).or_insert(r);
                }
            }
            m
        });
        Some(rects)
    }

    /// Marks `n`'s computed values as changed: its boxes and their ancestors are laid out again on the next
    /// request, every other box reusing its last result.
    pub fn invalidate(&mut self, n: NodeId) {
        let Some(st) = self.state.as_mut() else {
            return;
        };
        for b in 0..st.tree.len() as u32 {
            if st.tree.get(b).node != n {
                continue;
            }
            cache::mark(self.dom, self.styles, &st.tree, &mut st.height_readers, b);
            let mut up = b;
            while up != tree::NONE {
                st.cache[up as usize] = cache::EMPTY;
                st.measures[up as usize] = cache::EMPTY;
                st.intrinsic[up as usize] = None;
                up = st.tree.get(up).parent;
            }
        }
        st.root = None;
        st.rects = None;
    }

    /// Drops the box tree, for a change to the document's structure.
    pub fn rebuild(&mut self) {
        self.state = None;
    }
}
