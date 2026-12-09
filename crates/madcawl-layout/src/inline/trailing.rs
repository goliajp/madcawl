//! White space at the end of a line: where its segments go on the line, and which of them the line's
//! inline box fragments cover.
//!
//! Collapsible spaces at a line's end are removed (CSS Text 3, 4.1.2 step 3), and so is U+1680 OGHAM SPACE
//! MARK where `white-space` is `normal`, `nowrap` or `pre-line`; spaces, other space separators and
//! preserved tabs left there hang or take room as `white-space` says (step 4). A hanging glyph is still
//! enclosed in its parent inline box (8.2), so only the removed white space is outside the box fragments.
//!
//! Bidi reordering puts the white space at a line's end at the paragraph's embedding level (UAX #9, L1), so
//! it comes last in the paragraph's direction, after the rest of the line in visual order (L2): in a right
//! to left paragraph it goes to the line's left. Layout otherwise places a line's segments left to right in
//! logical order, so that white space is moved there on its own; the removed white space, which draws
//! nothing and is in no box, and a forced break, which takes no room, come after the rest of the line.

use std::ops::Range;

use madcawl_text::Kind as SegKind;

use super::advance_at;
use super::collect::Seg;
use crate::au::Au;

// where the white space removed at the end of `segs` starts, and a forced break after it
fn removed_from(segs: &[Seg], text: &[u16]) -> usize {
    let hard = segs.last().is_some_and(|s| s.kind == SegKind::Hard);
    let before = segs.len() - usize::from(hard);
    let k = segs[..before]
        .iter()
        .rposition(|s| !s.removed_in(text))
        .map_or(0, |k| k + 1);
    if k == before { segs.len() } else { k }
}

/// How many of a line's segments its box fragments cover: all but the white space removed at its end, and
/// the forced break after it; a line of only those keeps its first segment, as the line's start.
pub(super) fn kept(segs: &[Seg], text: &[u16]) -> usize {
    removed_from(segs, text).max(1)
}

/// The segments of a line in a right to left paragraph that bidi reordering moves to the line's left: the
/// white space at its end, but the removed white space. A forced break after it is not: it takes no room,
/// and stays at the line's right end, where an inline box ending at the break ends.
fn moved(segs: &[Seg], text: &[u16]) -> Range<usize> {
    let mut end = removed_from(segs, text);
    if end > 0 && segs[end - 1].kind == SegKind::Hard {
        end -= 1;
    }
    let start = segs[..end]
        .iter()
        .rposition(|s| !s.is_ws())
        .map_or(0, |k| k + 1);
    start..end
}

/// Where a line's segments are, and which of them bidi reordering moved to its left.
pub(super) struct Placed {
    /// Each segment's x before its lead, after its lead, and after its advance
    pub xs: Vec<(Au, Au, Au)>,
    /// The segments moved, in a right to left paragraph (see `moved`)
    pub moved: Range<usize>,
}

/// Places a line from `x0` whose content without the white space hanging at its end is `width` wide.
/// Segments moved in a right to left paragraph go to the left of the rest in reverse order; the rest ends
/// at `x0 + width`, and a forced break or removed white space after the moved segments comes after the
/// rest.
pub(super) fn place(segs: &[Seg], x0: Au, width: Au, rtl: bool, text: &[u16]) -> Placed {
    let mut x = x0;
    let mut xs: Vec<(Au, Au, Au)> = segs
        .iter()
        .map(|s| {
            let before = x;
            let start = before + s.lead;
            let adv = advance_at(s, before - x0);
            x = start + adv + s.trail;
            (before, start, start + adv)
        })
        .collect();
    let moved = if rtl { moved(segs, text) } else { 0..0 };
    if moved.is_empty() {
        return Placed { xs, moved };
    }
    // the rest is as wide as the line's content without the moved segments
    let rest = xs[moved.start].0 - x0;
    let dx = width - rest;
    let wide = xs[moved.end - 1].2 + segs[moved.end - 1].trail - xs[moved.start].0;
    for (k, x) in xs.iter_mut().enumerate() {
        let d = if k < moved.start {
            dx
        } else if k >= moved.end {
            dx - wide
        } else {
            continue;
        };
        *x = (x.0 + d, x.1 + d, x.2 + d);
    }
    let mut at = x0 + dx;
    for k in moved.clone() {
        let (b, s, e) = xs[k];
        let w = e + segs[k].trail - b;
        let shift = at - w - b;
        xs[k] = (b + shift, s + shift, e + shift);
        at -= w;
    }
    Placed { xs, moved }
}

impl Placed {
    /// Where the line ends on the right: after the last segment not moved and its trailing edges, or the
    /// rightmost moved one on a line of only those.
    pub(super) fn end(&self, segs: &[Seg]) -> Au {
        let k = (0..segs.len())
            .rev()
            .find(|k| !self.moved.contains(k))
            .unwrap_or(self.moved.start);
        self.xs.get(k).map_or(Au::ZERO, |x| x.2 + segs[k].trail)
    }
}
