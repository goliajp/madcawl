//! The boxes script reads geometry from: the document laid out with
//! the computed styles (`computed_style.rs`) for the viewport the
//! embedder gives, the way a browser flushes layout when script asks.
//! Nothing is laid out until script reads a box or an observer looks;
//! what layout gave is kept, in CSS pixels on the canvas, until the
//! tree, an attribute, a text, the stylesheets or the viewport changed,
//! and the next read lays the document out again. Only the window's own
//! document is laid out: a node of any other has no box.

use std::collections::HashMap;

use madcawl_css::style::{Device, Lp, Styles};
use madcawl_dom::{Dom, NodeId};
use madcawl_js::Engine;
use madcawl_layout::tree::Kind;
use madcawl_layout::{Au, Child, FragKind, Layout, Point};

use crate::host::DomHost;

/// A rectangle in CSS pixels: x, y, width, height.
pub(crate) type Px = [f64; 4];

/// What script reads of one element's boxes.
#[derive(Clone, Debug, Default)]
pub(crate) struct NodeBox {
    /// The union of its border boxes, on the canvas
    pub border: Px,
    /// Each of its fragments' border boxes, in fragment order
    pub pieces: Vec<Px>,
    /// Its first fragment's border widths and padding, top, right,
    /// bottom, left
    pub borders: [f64; 4],
    pub padding: [f64; 4],
    /// The right and bottom edges of its border box and what overflows
    /// it, on the canvas
    pub reach: (f64, f64),
    /// It is a non-replaced inline box
    pub inline: bool,
}

impl NodeBox {
    /// The width and height of its first fragment's padding box.
    pub fn client(&self) -> (f64, f64) {
        let b = self.pieces.first().copied().unwrap_or_default();
        ((b[2] - self.borders[1] - self.borders[3]).max(0.0), (b[3] - self.borders[0] - self.borders[2]).max(0.0))
    }

    /// The width and height of its first fragment's content box.
    pub fn content(&self) -> (f64, f64) {
        let (w, h) = self.client();
        ((w - self.padding[1] - self.padding[3]).max(0.0), (h - self.padding[0] - self.padding[2]).max(0.0))
    }
}

/// What a layout was made from.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Stamp {
    tree: u64,
    attributes: u64,
    text: u64,
    linked: u64,
    device: Device,
}

pub(crate) struct GeometryState<E: Engine> {
    stamp: Option<Stamp>,
    boxes: HashMap<NodeId, NodeBox>,
    /// How many times the document was laid out for script
    pub layouts: u64,
    /// The intersection and resize observers (`observe.rs`)
    pub observers: crate::observe::Observers<E>,
}

impl<E: Engine> Default for GeometryState<E> {
    fn default() -> Self {
        GeometryState { stamp: None, boxes: HashMap::new(), layouts: 0, observers: Default::default() }
    }
}

fn px(a: Au) -> f64 {
    f64::from(a.px())
}

/// A length-percentage of `base` CSS px.
fn lp(v: Lp, base: f64) -> f64 {
    let fixed = f64::from(v.px) / 64.0;
    if v.has_pct() { fixed + f64::from(v.pct()) / 100.0 * base } else { fixed }
}

/// Every element box under `root`, its percentage padding resolved
/// against the content width of the nearest element box above it, the
/// root's against the viewport's `width`.
fn walk(styles: &Styles, root: &Child, width: f64, out: &mut HashMap<NodeId, NodeBox>) {
    let mut stack = vec![(root.offset, root.frag.clone(), width)];
    while let Some((at, f, cw)) = stack.pop() {
        let mut inner = cw;
        if let (FragKind::Box, Some(n)) = (f.kind, f.node) {
            let r = [px(at.x), px(at.y), px(f.size.w), px(f.size.h)];
            let b = out.entry(n).or_default();
            if b.pieces.is_empty() {
                if let Some(s) = styles.get(n) {
                    b.borders = s.boxm.border_width.map(|w| f64::from(w) / 64.0);
                    b.padding = s.boxm.padding.map(|p| lp(p, cw).max(0.0));
                }
                b.reach = (f64::MIN, f64::MIN);
            }
            b.pieces.push(r);
            let (o, x, y) = (f.overflow, px(at.x), px(at.y));
            b.reach = (b.reach.0.max(x + px(o.x + o.w)), b.reach.1.max(y + px(o.y + o.h)));
            inner = (r[2] - b.borders[1] - b.borders[3] - b.padding[1] - b.padding[3]).max(0.0);
        }
        for c in f.children.iter().rev() {
            stack.push((Point { x: at.x + c.offset.x, y: at.y + c.offset.y }, c.frag.clone(), inner));
        }
    }
}

fn lay_out(dom: &Dom, styles: &Styles, d: Device) -> HashMap<NodeId, NodeBox> {
    let mut layout = Layout::new(dom, styles, d.width as f32, d.height as f32).with_scale(d.scale as f32);
    let mut out = HashMap::new();
    if let Some(root) = layout.fragments() {
        walk(styles, root, d.width, &mut out);
    }
    for (n, r) in layout.border_boxes().into_iter().flatten() {
        out.entry(*n).or_default().border = [px(r.x), px(r.y), px(r.w), px(r.h)];
    }
    let tree = layout.boxes();
    for b in 0..tree.len() as u32 {
        let x = tree.get(b);
        if x.kind == Kind::Inline && x.pseudo == 0
            && let Some(nb) = out.get_mut(&x.node)
        {
            nb.inline = true;
        }
    }
    out
}

impl<E: Engine> DomHost<E> {
    /// The element boxes of the window's document, laid out now if
    /// anything they depend on changed since they were.
    pub(crate) fn layout_boxes(&mut self) -> &HashMap<NodeId, NodeBox> {
        self.computed_styles();
        let stamp = self.geometry_stamp();
        if self.geometry.stamp != Some(stamp) {
            let styles = &self.css.kept.as_ref().expect("styled just now").styles;
            self.geometry.boxes = lay_out(&self.dom, styles, stamp.device);
            self.geometry.stamp = Some(stamp);
            self.geometry.layouts += 1;
        }
        &self.geometry.boxes
    }

    /// What the boxes depend on, as it is now.
    pub(crate) fn geometry_stamp(&self) -> Stamp {
        let d = &self.dom;
        Stamp { tree: d.tree_version(), attributes: d.attribute_version(), text: d.text_version(), linked: self.css.linked.1, device: self.media.device }
    }

    /// `n`'s boxes, when it has any.
    pub(crate) fn node_box(&mut self, n: NodeId) -> Option<&NodeBox> {
        self.layout_boxes().get(&n).filter(|b| !b.pieces.is_empty())
    }

    /// How many times the document was laid out for script and observers.
    pub fn script_layouts(&self) -> u64 {
        self.geometry.layouts
    }
}
