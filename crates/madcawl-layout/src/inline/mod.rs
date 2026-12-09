//! Inline layout: an inline formatting context flattened (`collect`) and shaped (`shape`), broken into lines
//! greedily at its break opportunities (`breaking`), and each line box given its height from the inline
//! boxes and atomic inlines on it (`line`).

mod breaking;
mod collect;
mod line;
mod painting;
mod pieces;
mod shape;
mod shift;
mod trailing;

use std::ops::Range;

use madcawl_css::style::Float;

use crate::au::{Au, Point};
use crate::block;
use crate::cx::{Cx, Laid, Space};
use crate::fragment::Child;

pub use breaking::content_widths;
pub use collect::{Ifc, ItemKind};
pub use painting::{InlineText, TextItem, TextSeg};

/// The lines of an inline formatting context.
pub struct Lines {
    pub lines: Vec<Child>,
    pub height: Au,
    /// The last line's baseline, from the top of the first
    pub baseline: Option<Au>,
    /// Every line is empty: the context takes no room
    pub empty: bool,
    /// Out-of-flow boxes among the lines, from the content box corner
    pub statics: Vec<(u32, Point)>,
}

/// A line: its segments and the width of what does not hang at its end.
pub struct LineRange {
    pub segs: Range<usize>,
    pub width: Au,
}

/// The advance of segment `s` when it starts `at` from the start of its line: for a tab, to the next tab
/// stop, the one after when that is nearer than half a space (as WebKit does)
pub(super) fn advance_at(s: &collect::Seg, at: Au) -> Au {
    if s.tab <= Au::ZERO {
        return s.adv;
    }
    let (step, pos) = (s.tab.0, (at + s.lead).0.max(0));
    let left = step - pos % step;
    Au(if left * 2 * collect::TAB_SIZE < step {
        left + step
    } else {
        left
    })
}

// the atomic inlines laid out at the context's width, by item, and their margin box widths
fn atomics(cx: &mut Cx, ifc: &Ifc, inner: Space) -> (Vec<Option<Laid>>, Vec<Au>) {
    let mut laid = Vec::with_capacity(ifc.items.len());
    let mut widths = Vec::with_capacity(ifc.items.len());
    for it in &ifc.items {
        if it.kind == ItemKind::Atomic {
            // its baseline places it on the line: not measured
            let r = cx.measure(false, |cx| block::layout(cx, it.b, inner));
            widths.push(r.frag.size.w + r.ml + r.mr);
            laid.push(Some(r));
        } else {
            widths.push(Au::ZERO);
            laid.push(None);
        }
    }
    (laid, widths)
}

// lays out a float and places it in the formatting context at `y` or below; its fragment, from the
// content box of the block whose lines it is among
fn float(
    cx: &mut Cx,
    f: u32,
    (inner, at, y): (Space, Point, Au),
    statics: &mut Vec<(u32, Point)>,
) -> Child {
    let r = block::layout(cx, f, inner);
    let s = cx.style(f);
    let e = cx.edges(s, inner.width);
    let w = r.ml + r.frag.size.w + r.mr;
    let h = e.m(0) + r.frag.size.h + e.m(2);
    let left = s.float != Float::Right;
    let ex = cx.excl.last_mut().expect("a formatting context");
    let y = ex.clear(at.y + y, s.place.clear);
    let p = ex.place(left, w, h, y, at.x, at.x + inner.width);
    let offset = Point {
        x: p.x - at.x + r.ml,
        y: p.y - at.y + e.m(0),
    };
    statics.extend(r.statics.iter().map(|&(a, q)| (a, q + offset)));
    Child {
        offset,
        frag: r.frag,
    }
}

/// Lays out the inline-level children of block container `b`, whose content box is `inner` and sits at `at`
/// in its formatting context.
pub fn layout(cx: &mut Cx, b: u32, inner: Space, at: Point) -> Lines {
    let mut ifc = Ifc::default();
    collect::collect(cx, b, &mut ifc);
    let (laid, widths) = atomics(cx, &ifc, inner);
    shape::shape(cx, b, &mut ifc, &widths);
    let indent = crate::style::lp(cx.style(b).text.text_indent, inner.width);
    let mut lb = line::Builder::new(cx, b, &ifc, &laid, inner);
    let (mut floats, mut fstatics) = (Vec::new(), Vec::new());
    let (mut k, mut fl, mut first) = (0, 0, true);
    while k < ifc.segs.len() {
        while fl < ifc.floats.len() && ifc.floats[fl].0 <= ifc.segs[k].range.start {
            floats.push(float(
                cx,
                ifc.floats[fl].1,
                (inner, at, lb.y()),
                &mut fstatics,
            ));
            fl += 1;
        }
        let ind = if first { indent } else { Au::ZERO };
        let (left, avail) = room(cx, at, inner, lb.y(), lb.strut_height());
        let r = breaking::next_line(&ifc.segs, k, avail - ind);
        // a float among the line's content goes at the line's top when it fits, and the line is broken
        // again in the room left
        let end = ifc.segs[r.segs.end - 1].range.end;
        if fl < ifc.floats.len() && ifc.floats[fl].0 < end {
            while fl < ifc.floats.len() && ifc.floats[fl].0 < end {
                floats.push(float(
                    cx,
                    ifc.floats[fl].1,
                    (inner, at, lb.y()),
                    &mut fstatics,
                ));
                fl += 1;
            }
            continue;
        }
        // a line that does not fit beside floats goes below them
        if r.width > avail - ind
            && let Some(ex) = cx.excl.last()
            && let Some(below) = ex.next_bottom(at.y + lb.y())
            && avail < inner.width
        {
            lb.move_to(below - at.y);
            continue;
        }
        k = r.segs.end;
        lb.line(cx, &r, left + ind, avail - ind);
        first = false;
    }
    for &(_, f) in &ifc.floats[fl..] {
        floats.push(float(cx, f, (inner, at, lb.y()), &mut fstatics));
    }
    let mut out = lb.finish();
    shift::place_in_inlines(cx, b, &mut out, inner.width);
    out.lines.extend(floats);
    out.statics.extend(fstatics);
    out
}

// the left edge and width a line at `y` gets beside the floats
fn room(cx: &Cx, at: Point, inner: Space, y: Au, h: Au) -> (Au, Au) {
    match cx.excl.last().filter(|e| !e.is_empty()) {
        None => (Au::ZERO, inner.width),
        Some(ex) => {
            let (l, r) = ex.band(at.y + y, h, at.x, at.x + inner.width);
            (l - at.x, (r - l).max(Au::ZERO))
        }
    }
}
